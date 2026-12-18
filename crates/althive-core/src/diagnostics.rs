use serde::{Deserialize, Serialize};

use crate::error::CoreError;
use crate::launch::{detect_runner, RunnerKind};
use crate::paths::AppPaths;
use crate::{process, window};

pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Sanitized environment and capability summary safe to display or copy.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CapabilityReport {
    pub app_version: String,
    pub platform: String,
    pub arch: String,
    pub process_monitoring: bool,
    pub window_management: bool,
    pub launcher_kind: Option<RunnerKind>,
    pub vault_initialized: bool,
}

impl CapabilityReport {
    pub fn collect(paths: &AppPaths, launcher_kind: Option<RunnerKind>) -> Self {
        Self {
            app_version: APP_VERSION.into(),
            platform: std::env::consts::OS.into(),
            arch: std::env::consts::ARCH.into(),
            process_monitoring: process::is_monitoring_supported(),
            window_management: window::window_management_available(),
            launcher_kind,
            vault_initialized: paths.vault_path().exists(),
        }
    }

    pub fn render_text(&self) -> String {
        let launcher = self
            .launcher_kind
            .map(runner_label)
            .unwrap_or("not detected");
        format!(
            "AltHive {}\nPlatform: {} ({})\nProcess monitoring: {}\nWindow management: {}\nLauncher: {}\nVault initialized: {}\n",
            self.app_version,
            self.platform,
            self.arch,
            yes_no(self.process_monitoring),
            yes_no(self.window_management),
            launcher,
            yes_no(self.vault_initialized),
        )
    }
}

fn yes_no(value: bool) -> &'static str {
    if value {
        "available"
    } else {
        "unavailable"
    }
}

fn runner_label(kind: RunnerKind) -> &'static str {
    match kind {
        RunnerKind::Custom => "custom",
        RunnerKind::Sober => "sober",
        RunnerKind::Vinegar => "vinegar",
        RunnerKind::XdgOpen => "xdg-open",
        RunnerKind::Open => "open",
        RunnerKind::CmdStart => "cmd",
    }
}

/// Detects the configured/installed launcher without failing diagnostics when none exists.
pub fn detect_launcher_kind(configured_command: &str) -> Option<RunnerKind> {
    detect_runner(Some(configured_command), None)
        .ok()
        .map(|runner| runner.kind)
}

/// Produces a capability report including launcher detection status.
pub fn collect_report(paths: &AppPaths, configured_command: &str) -> CapabilityReport {
    CapabilityReport::collect(paths, detect_launcher_kind(configured_command))
}

/// Renders a diagnostics text block, refusing if an unexpected secret marker appears.
pub fn export_report_text(report: &CapabilityReport) -> Result<String, CoreError> {
    let text = report.render_text();
    if text.to_ascii_lowercase().contains("roblosecurity")
        || text.to_ascii_lowercase().contains("securitytoken")
    {
        return Err(CoreError::Crypto(
            "Diagnostics export was blocked because it appeared to contain credentials".into(),
        ));
    }
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn report_text_contains_no_paths_or_secrets() {
        let dir = tempfile::tempdir().unwrap();
        let paths = AppPaths::rooted(dir.path().to_path_buf());
        std::fs::write(paths.vault_path(), b"placeholder").unwrap();
        let report = CapabilityReport::collect(&paths, Some(RunnerKind::Sober));
        assert!(report.vault_initialized);
        assert_eq!(report.launcher_kind, Some(RunnerKind::Sober));

        let text = export_report_text(&report).unwrap();
        assert!(text.contains("AltHive"));
        assert!(text.contains("Launcher: sober"));
        assert!(text.contains("Vault initialized: available"));
        assert!(!text.contains(&dir.path().to_string_lossy().to_string()));
        assert!(!text.to_ascii_lowercase().contains("cookie"));
    }

    #[test]
    fn report_marks_missing_launcher() {
        let dir = tempfile::tempdir().unwrap();
        let paths = AppPaths::rooted(dir.path().to_path_buf());
        let report = CapabilityReport::collect(&paths, None);
        assert!(report.render_text().contains("Launcher: not detected"));
        assert!(!report.vault_initialized);
    }
}
