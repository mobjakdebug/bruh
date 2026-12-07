//! Cleanup-only migration helpers for the retired PAID gateway mode.
//!
//! This module deliberately contains no activation, routing, or app-selection
//! API. It only restores user settings and removes firewall state written by
//! older releases.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

const IDE_BOOTSTRAP_START: &str = "/* AI Unlocker paid IDE proxy */";
const IDE_BOOTSTRAP_END: &str = "/* End AI Unlocker paid IDE proxy */";
const FIREWALL_GROUP: &str = "AI Unlocker Paid IDE";
const GEMINI_BOOTSTRAP_START: &str = "/* AI Unlocker paid Gemini proxy */";
const GEMINI_BOOTSTRAP_END: &str = "/* End AI Unlocker paid Gemini proxy */";
const ELECTRON_FUSES_SENTINEL: &[u8] = b"dL7pKGdnNz796PbbjQWNKmHXBZaB9tsX";

fn original_ide_source(source: &str) -> Result<&str, String> {
    if !source.starts_with(IDE_BOOTSTRAP_START) {
        return Ok(source);
    }
    let (_, after) = source
        .split_once(IDE_BOOTSTRAP_END)
        .ok_or_else(|| "Could not read Antigravity IDE launch settings".to_string())?;
    after
        .strip_prefix("\r\n")
        .or_else(|| after.strip_prefix('\n'))
        .ok_or_else(|| "Could not read Antigravity IDE launch settings".to_string())
}

/// Removes only the launch hook installed by the retired PAID mode.
///
/// Kept for the ordinary IDE unpatch path too: old builds could have left this
/// hook in `main.js`, and that file has no backup of its own when the user
/// upgrades before disabling PAID.
pub(crate) fn remove_bootstrap(path: &Path, source: &str) -> Result<bool, String> {
    let original = original_ide_source(source)?;
    if original.len() == source.len() {
        return Ok(false);
    }
    crate::patch_ide::write_atomic(path, original)
        .map_err(|error| format!("{}: {error}", path.display()))?;
    Ok(true)
}

fn run_powershell(script: &str, timeout: Duration) -> Result<(), String> {
    let output = crate::utils::powershell_within(
        &format!("$ErrorActionPreference='Stop'; {script}"),
        timeout,
    )
    .ok_or_else(|| {
        "Windows did not respond while cleaning up previous routing settings".to_string()
    })?;
    if output.status.success() {
        Ok(())
    } else {
        let reason = String::from_utf8_lossy(&output.stderr).trim().to_string();
        if reason.is_empty() {
            Err(format!(
                "Windows cleanup failed with status {}",
                output.status
            ))
        } else {
            Err(reason)
        }
    }
}

/// Removes the managed function block from both PowerShell profile locations,
/// preserving all user-written text and the file's original encoding.
fn remove_codex_profile_hook() -> Result<(), String> {
    const SCRIPT: &str = r#"
$documents = [Environment]::GetFolderPath('MyDocuments')
if (!$documents) { throw 'Windows did not return the Documents folder.' }
$start = '# BEGIN AI Unlocker PAID Codex'
$end = '# END AI Unlocker PAID Codex'
$pattern = '(?ms)\r?\n' + [regex]::Escape($start) + '\r?\n.*?^' + [regex]::Escape($end) + '\r?\n'
foreach ($shell in 'WindowsPowerShell', 'PowerShell') {
    $file = Join-Path (Join-Path $documents $shell) 'profile.ps1'
    if (![IO.File]::Exists($file)) { continue }
    $reader = [IO.StreamReader]::new($file, [Text.UTF8Encoding]::new($false, $true), $true)
    try {
        $text = $reader.ReadToEnd()
        $encoding = $reader.CurrentEncoding
    } finally {
        $reader.Dispose()
    }
    $next = [regex]::Replace($text, $pattern, '')
    if ($next.Contains($start) -or $next.Contains($end)) {
        throw "The managed AI Unlocker block is incomplete in $file."
    }
    if ($next -cne $text) { [IO.File]::WriteAllText($file, $next, $encoding) }
}
"#;
    run_powershell(SCRIPT, Duration::from_secs(30))?;
    let stamp = crate::dns_forwarder::log_dir().join("paid-codex-daemon.stamp");
    remove_file_if_exists(&stamp)
}

fn gemini_app_dirs() -> Vec<PathBuf> {
    let Some(local) = std::env::var_os("LOCALAPPDATA") else {
        return Vec::new();
    };
    let root = PathBuf::from(local).join(r"Google\Gemini");
    let Ok(entries) = fs::read_dir(root) else {
        return Vec::new();
    };
    let mut dirs: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.is_dir()
                && path
                    .file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| name.starts_with("app-"))
                && path.join(r"resources\app.asar").is_file()
        })
        .collect();
    dirs.sort();
    dirs
}

fn strip_gemini_bootstrap(bytes: &[u8]) -> Result<Vec<u8>, String> {
    let source = std::str::from_utf8(bytes)
        .map_err(|_| "Gemini's app.asar entry is not UTF-8".to_string())?;
    if !source.starts_with(GEMINI_BOOTSTRAP_START) {
        return Ok(bytes.to_vec());
    }
    let (_, after) = source
        .split_once(GEMINI_BOOTSTRAP_END)
        .ok_or_else(|| "Could not parse the old Gemini launch hook".to_string())?;
    let original = after
        .strip_prefix("\r\n")
        .or_else(|| after.strip_prefix('\n'))
        .unwrap_or(after);
    Ok(original.as_bytes().to_vec())
}

fn restore_gemini_fuse(exe: &Path) -> Result<(), String> {
    if !exe.is_file() {
        return Ok(());
    }
    let mut bytes = fs::read(exe).map_err(|error| format!("{}: {error}", exe.display()))?;
    let Some(start) = bytes
        .windows(ELECTRON_FUSES_SENTINEL.len())
        .position(|window| window == ELECTRON_FUSES_SENTINEL)
    else {
        // Some old Gemini builds did not use Electron fuses.
        return Ok(());
    };
    let length_index = start + ELECTRON_FUSES_SENTINEL.len() + 1;
    let fuse_count = bytes
        .get(length_index)
        .copied()
        .ok_or_else(|| format!("{}: Electron fuse table is truncated", exe.display()))?;
    if fuse_count <= 4 {
        return Err(format!(
            "{}: Electron fuse table is incomplete",
            exe.display()
        ));
    }
    let index = start + ELECTRON_FUSES_SENTINEL.len() + 2 + 4;
    let Some(slot) = bytes.get_mut(index) else {
        return Err(format!(
            "{}: Electron fuse table is truncated",
            exe.display()
        ));
    };
    if *slot == b'1' {
        return Ok(());
    }
    if *slot != b'0' {
        return Err(format!(
            "{}: Electron fuse #4 has an unknown value",
            exe.display()
        ));
    }
    *slot = b'1';
    let temp = exe.with_extension("exe.aiu-cleanup.tmp");
    fs::write(&temp, bytes).map_err(|error| format!("{}: {error}", temp.display()))?;
    if let Err(error) = fs::rename(&temp, exe) {
        let _ = fs::remove_file(&temp);
        return Err(format!("{}: {error}", exe.display()));
    }
    Ok(())
}

fn legacy_app_was_enabled(app: &str) -> bool {
    let marker = crate::dns_forwarder::log_dir().join("paid-proxy-enabled");
    let Ok(text) = fs::read_to_string(marker) else {
        return false;
    };
    let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) else {
        return false;
    };
    value
        .get("apps")
        .and_then(serde_json::Value::as_array)
        .is_some_and(|apps| apps.iter().any(|id| id.as_str() == Some(app)))
}

fn restore_gemini_desktop(was_enabled: bool) -> Result<(), String> {
    let mut errors = Vec::new();
    for dir in gemini_app_dirs() {
        let asar = dir.join(r"resources\app.asar");
        let entry = crate::asar::read_asar_entry(&asar, "src/main.js");
        let hook_present = entry
            .as_deref()
            .is_some_and(|source| source.starts_with(GEMINI_BOOTSTRAP_START.as_bytes()));
        if entry.is_some() {
            if let Err(error) =
                crate::asar::rewrite_asar_entry(&asar, "src/main.js", strip_gemini_bootstrap)
            {
                errors.push(format!("{}: {error}", asar.display()));
                continue;
            }
        }
        // A disabled fuse alone is not enough evidence that we own it: honor
        // it only when the old app marker or our exact ASAR hook confirms this
        // product changed the installation.
        if was_enabled || hook_present {
            if let Err(error) = restore_gemini_fuse(&dir.join("Gemini.exe")) {
                errors.push(error);
            }
        }
    }
    collect_errors(errors)
}

/// Restores Claude Desktop's managed policy only if its current value still
/// matches the ownership marker written by the retired feature.
fn remove_claude_desktop_policy() -> Result<(), String> {
    const SCRIPT: &str = r#"
$roots = @([Microsoft.Win32.Registry]::CurrentUser, [Microsoft.Win32.Registry]::LocalMachine)
$policyPath = 'SOFTWARE\Policies\Claude'
$statePath = 'SOFTWARE\AI Unlocker\Claude Proxy'
$name = 'egressProxyUrl'
$mark = 'ManagedUrl'
foreach ($hive in $roots) {
    $state = $hive.OpenSubKey($statePath)
    if (!$state) { continue }
    $owned = $state.GetValue($mark)
    $state.Dispose()
    if (!$owned) { continue }
    $policy = $hive.OpenSubKey($policyPath)
    $current = if ($policy) { $policy.GetValue($name) }
    if ($policy) { $policy.Dispose() }
    if ($current -ceq $owned) {
        $writable = $hive.OpenSubKey($policyPath, $true)
        if ($writable) { $writable.DeleteValue($name, $false); $writable.Dispose() }
    }
    $writableState = $hive.OpenSubKey($statePath, $true)
    if ($writableState) { $writableState.DeleteValue($mark, $false); $writableState.Dispose() }
}
"#;
    run_powershell(SCRIPT, Duration::from_secs(20))
}

#[derive(Default, serde::Deserialize)]
struct ClaudeProxyBackup {
    http_proxy: Option<String>,
    https_proxy: Option<String>,
    no_proxy: Option<String>,
}

fn claude_settings_path() -> Option<PathBuf> {
    std::env::var_os("USERPROFILE")
        .map(PathBuf::from)
        .map(|home| home.join(r".claude\settings.json"))
}

fn claude_backup_path() -> PathBuf {
    crate::dns_forwarder::log_dir().join("paid-claude-backup.json")
}

fn restore_claude_code() -> Result<(), String> {
    let backup_path = claude_backup_path();
    let Some(settings_path) = claude_settings_path() else {
        return remove_file_if_exists(&backup_path);
    };
    if !settings_path.exists() {
        return remove_file_if_exists(&backup_path);
    }
    let text = fs::read_to_string(&settings_path)
        .map_err(|error| format!("{}: {error}", settings_path.display()))?;
    let mut root: serde_json::Value = serde_json::from_str(&text)
        .map_err(|error| format!("{}: {error}", settings_path.display()))?;
    let Some(env) = root
        .as_object_mut()
        .and_then(|object| object.get_mut("env"))
        .and_then(serde_json::Value::as_object_mut)
    else {
        return remove_file_if_exists(&backup_path);
    };

    let backup = if backup_path.is_file() {
        Some(
            serde_json::from_slice::<ClaudeProxyBackup>(
                &fs::read(&backup_path).map_err(|error| error.to_string())?,
            )
            .map_err(|error| error.to_string())?,
        )
    } else {
        None
    };
    let retired = crate::endpoint::retired_paid_proxy_urls();
    let is_retired_proxy = |value: &str| retired.iter().any(|url| value.eq_ignore_ascii_case(url));
    let managed_proxy_present = ["HTTP_PROXY", "HTTPS_PROXY"].iter().any(|key| {
        env.get(*key)
            .and_then(serde_json::Value::as_str)
            .is_some_and(|value| is_retired_proxy(value))
    });
    let mut changed = false;
    for key in ["HTTP_PROXY", "HTTPS_PROXY", "NO_PROXY"] {
        let current = env
            .get(key)
            .and_then(serde_json::Value::as_str)
            .map(str::to_owned);
        let managed = if key == "NO_PROXY" {
            managed_proxy_present && current.as_deref() == Some("localhost,127.0.0.1,::1")
        } else {
            current
                .as_deref()
                .is_some_and(|value| is_retired_proxy(value))
        };
        // Restore only the exact values the retired feature wrote. If the user
        // changed a proxy since then, keep it and discard only our stale backup.
        if !managed {
            continue;
        }
        let previous = backup.as_ref().and_then(|saved| match key {
            "HTTP_PROXY" => saved.http_proxy.as_ref(),
            "HTTPS_PROXY" => saved.https_proxy.as_ref(),
            "NO_PROXY" => saved.no_proxy.as_ref(),
            _ => None,
        });
        match previous {
            Some(value) if current.as_deref() != Some(value.as_str()) => {
                env.insert(key.to_string(), serde_json::Value::String(value.clone()));
                changed = true;
            }
            Some(_) => {}
            None => changed |= env.remove(key).is_some(),
        }
    }
    if changed {
        let updated = serde_json::to_string_pretty(&root).map_err(|error| error.to_string())?;
        crate::patch_ide::write_atomic(&settings_path, &updated)
            .map_err(|error| format!("{}: {error}", settings_path.display()))?;
    }
    remove_file_if_exists(&backup_path)
}

fn restore_ide_bootstraps() -> Result<(), String> {
    let mut roots = crate::find_all_installs();
    roots.extend(crate::settings::manual_paths());
    roots.sort();
    roots.dedup();
    let mut errors = Vec::new();
    for root in roots {
        if crate::install_label(&root) != "Antigravity IDE" {
            continue;
        }
        let entry = root.join(r"resources\app\out\main.js");
        if !entry.is_file() {
            continue;
        }
        match fs::read_to_string(&entry) {
            Ok(source) => {
                if let Err(error) = remove_bootstrap(&entry, &source) {
                    errors.push(error);
                }
            }
            Err(error) => errors.push(format!("{}: {error}", entry.display())),
        }
    }
    collect_errors(errors)
}

fn remove_old_firewall_rules() -> Result<(), String> {
    let group = format!("'{}'", FIREWALL_GROUP.replace('\'', "''"));
    run_powershell(
        &format!(
            "$rules=@(Get-NetFirewallRule -PolicyStore PersistentStore -Group {group} -ErrorAction SilentlyContinue); foreach ($rule in $rules) {{ $rule | Remove-NetFirewallRule }}"
        ),
        Duration::from_secs(30),
    )
}

fn remove_wfp_policy() -> Result<(), String> {
    let state_path = crate::dns_forwarder::log_dir().join("paid-wfp-state.json");
    if crate::utils::is_admin() || state_path.is_file() {
        crate::paid_firewall::remove()?;
    }
    remove_file_if_exists(&state_path)
}

fn remove_file_if_exists(path: &Path) -> Result<(), String> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(format!("{}: {error}", path.display())),
    }
}

fn collect_errors(errors: Vec<String>) -> Result<(), String> {
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join("; "))
    }
}

/// Idempotently reverts user settings and persistent policies from old builds.
pub fn clean() -> Result<(), String> {
    if !crate::utils::is_admin() {
        return Err(
            "Administrator privileges are required to remove old paid-routing state.".into(),
        );
    }

    let mut errors = Vec::new();
    for (name, result) in [
        ("PowerShell profile", remove_codex_profile_hook()),
        (
            "Gemini Desktop",
            restore_gemini_desktop(legacy_app_was_enabled("gemini-desktop")),
        ),
        ("Claude Desktop", remove_claude_desktop_policy()),
        ("Claude Code", restore_claude_code()),
        ("Antigravity IDE setting", crate::paid_ide_hub::restore()),
        ("Antigravity IDE launch hook", restore_ide_bootstraps()),
        ("Windows Filtering Platform", remove_wfp_policy()),
        ("Windows Firewall", remove_old_firewall_rules()),
    ] {
        if let Err(error) = result {
            errors.push(format!("{name}: {error}"));
        }
    }

    if let Err(error) = crate::endpoint::remove_retired_paid_proxy_env() {
        errors.push(format!("Previous proxy environment: {error}"));
    }

    let state = crate::dns_forwarder::log_dir();
    let pending = state.join("paid-cleanup-pending");
    if errors.is_empty() {
        for name in [
            "paid-proxy-enabled",
            "paid-ide-enabled",
            "paid-wfp-state.json",
            "paid-ide-hub-setting.json",
            "paid-claude-backup.json",
            "paid_proxy_port",
            "paid-cleanup-pending",
        ] {
            if let Err(error) = remove_file_if_exists(&state.join(name)) {
                errors.push(error);
            }
        }
    }
    if !errors.is_empty() {
        if let Some(parent) = pending.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let _ = fs::write(&pending, b"cleanup required");
        return Err(errors.join("; "));
    }
    Ok(())
}
