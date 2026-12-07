//! Cleanup-only rollback for the Antigravity IDE backend setting changed by
//! the retired PAID route. No code in this module configures the setting.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use jsonc_parser::cst::{CstObject, CstRootNode};
use jsonc_parser::{json, ParseOptions};

const SETTING: &str = "antigravity.serverPort";
const RETIRED_PORT: u16 = 42130;

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
enum Setting {
    Missing,
    Number(u16),
    Text(String),
    Null,
}

impl Setting {
    fn read(object: &CstObject) -> Result<Self, String> {
        let Some(property) = object.get(SETTING) else {
            return Ok(Self::Missing);
        };
        let value = property
            .value()
            .ok_or("Antigravity IDE: serverPort is missing")?;
        match serde_json::from_str(&value.to_string()) {
            Ok(serde_json::Value::Number(number)) => number
                .as_u64()
                .and_then(|value| u16::try_from(value).ok())
                .map(Self::Number)
                .ok_or_else(|| "Antigravity IDE: serverPort must be between 0 and 65535".into()),
            Ok(serde_json::Value::String(text)) => Ok(Self::Text(text)),
            Ok(serde_json::Value::Null) => Ok(Self::Null),
            _ => Err("Antigravity IDE: invalid serverPort value".into()),
        }
    }

    fn write(&self, object: &CstObject) {
        let value = match self {
            Self::Number(number) => json!(u32::from(*number)),
            Self::Text(text) => json!(text.clone()),
            Self::Null => json!(null),
            Self::Missing => {
                if let Some(property) = object.get(SETTING) {
                    property.remove();
                }
                return;
            }
        };
        if let Some(property) = object.get(SETTING) {
            property.set_value(value);
        } else {
            object.append(SETTING, value);
        }
    }
}

fn read(path: &Path) -> Result<String, String> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(text),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok("{}".into()),
        Err(error) => Err(format!("{}: {error}", path.display())),
    }
}

fn parse(text: &str) -> Result<(CstRootNode, CstObject), String> {
    let root = CstRootNode::parse(
        text.trim_start_matches('\u{feff}'),
        &ParseOptions::default(),
    )
    .map_err(|error| format!("Antigravity IDE settings: {error}"))?;
    let object = if let Some(object) = root.object_value() {
        object
    } else if root.value().is_none() {
        root.object_value_or_set()
    } else {
        return Err("Antigravity IDE settings must contain a JSONC object".into());
    };
    Ok((root, object))
}

fn write(path: &Path, original: &str, root: &CstRootNode) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|error| format!("{}: {error}", parent.display()))?;
    }
    let mut updated = root.to_string();
    if original.starts_with('\u{feff}') {
        updated.insert(0, '\u{feff}');
    }
    crate::patch_ide::write_atomic(path, &updated)
        .map_err(|error| format!("{}: {error}", path.display()))
}

fn backup_path() -> PathBuf {
    crate::dns_forwarder::log_dir().join("paid-ide-hub-setting.json")
}

fn settings_path() -> Result<PathBuf, String> {
    let root =
        std::env::var_os("APPDATA").ok_or("Antigravity IDE settings directory was not found")?;
    Ok(PathBuf::from(root).join("Antigravity IDE/User/settings.json"))
}

fn backup() -> Result<Option<Setting>, String> {
    match fs::read(backup_path()) {
        Ok(bytes) => serde_json::from_slice(&bytes)
            .map(Some)
            .map_err(|error| error.to_string()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.to_string()),
    }
}

/// Restores only when the setting still has the exact value written by the
/// retired feature. If the user changed it since, their value wins.
pub(super) fn restore() -> Result<(), String> {
    let Some(saved) = backup()? else {
        return Ok(());
    };
    let file = settings_path()?;
    let original = read(&file)?;
    let (root, object) = parse(&original)?;
    if Setting::read(&object)? == Setting::Number(RETIRED_PORT) {
        saved.write(&object);
        write(&file, &original, &root)?;
    }
    fs::remove_file(backup_path()).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retired_backend_setting_restores_only_its_own_value() {
        let source = "{\n  // User comment\n  \"editor.fontSize\": 14,\n  \"antigravity.serverPort\": 42130,\n}\n";
        let (root, object) = parse(source).unwrap();
        let saved = Setting::Number(0);
        if Setting::read(&object).unwrap() == Setting::Number(RETIRED_PORT) {
            saved.write(&object);
        }
        assert_eq!(root.to_string(), source.replace(": 42130,", ": 0,"));

        let user_value = source.replace(": 42130,", ": 45454,");
        let (root, object) = parse(&user_value).unwrap();
        if Setting::read(&object).unwrap() == Setting::Number(RETIRED_PORT) {
            saved.write(&object);
        }
        assert_eq!(root.to_string(), user_value);
    }
}
