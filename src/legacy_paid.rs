//! One-time removal of routing and application settings written by old
//! gateway-enabled releases. This module exposes cleanup only.

use std::path::PathBuf;

#[cfg(windows)]
fn state_file(name: &str) -> PathBuf {
    crate::dns_forwarder::log_dir().join(name)
}

#[cfg(windows)]
fn marker() -> PathBuf {
    state_file("paid-proxy-enabled")
}

#[cfg(windows)]
fn ide_marker() -> PathBuf {
    state_file("paid-ide-enabled")
}

#[cfg(windows)]
pub fn pending() -> bool {
    [
        marker(),
        ide_marker(),
        state_file("paid-wfp-state.json"),
        state_file("paid-ide-hub-setting.json"),
        state_file("paid-claude-backup.json"),
        state_file("paid-codex-daemon.stamp"),
        state_file("paid_proxy_port"),
        state_file("paid-cleanup-pending"),
    ]
    .iter()
    .any(|path| path.exists())
        || crate::endpoint::proxy_env_is_paid()
}

#[cfg(not(windows))]
pub fn pending() -> bool {
    false
}

#[cfg(windows)]
pub fn clean() -> Result<(), String> {
    if !crate::utils::is_admin() {
        return Err(
            "Administrator privileges are required to remove old routing firewall rules.".into(),
        );
    }
    crate::paid_windows::clean()
}

#[cfg(not(windows))]
pub fn clean() -> Result<(), String> {
    Ok(())
}
