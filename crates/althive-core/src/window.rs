use std::path::{Path, PathBuf};
use std::process::Command;

use serde::{Deserialize, Serialize};

use crate::error::CoreError;

/// A top-level window reported by the optional `wmctrl` integration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClientWindow {
    pub id: String,
    pub pid: u32,
    pub title: String,
}

/// Lists windows when `wmctrl` is installed; returns an unsupported error otherwise.
pub fn list_windows() -> Result<Vec<ClientWindow>, CoreError> {
    let executable = wmctrl_executable()?;
    let output = Command::new(executable)
        .arg("-lp")
        .output()
        .map_err(|_| CoreError::Unsupported("Could not run wmctrl".into()))?;
    if !output.status.success() {
        return Err(CoreError::Unsupported(
            "wmctrl could not read the window list".into(),
        ));
    }
    Ok(parse_wmctrl_output(&String::from_utf8_lossy(
        &output.stdout,
    )))
}

/// Focuses a window by its validated `0x...` identifier.
pub fn focus_window(window_id: &str) -> Result<(), CoreError> {
    if !is_valid_window_id(window_id) {
        return Err(CoreError::InvalidInput(
            "The window identifier is not valid".into(),
        ));
    }
    let executable = wmctrl_executable()?;
    let status = Command::new(executable)
        .args(["-ia", window_id])
        .status()
        .map_err(|_| CoreError::Unsupported("Could not run wmctrl".into()))?;
    if status.success() {
        Ok(())
    } else {
        Err(CoreError::Unsupported(
            "wmctrl could not focus the selected window".into(),
        ))
    }
}

pub fn window_management_available() -> bool {
    wmctrl_executable().is_ok()
}

pub fn parse_wmctrl_output(output: &str) -> Vec<ClientWindow> {
    let mut windows = Vec::new();
    for line in output.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Some((id, rest)) = next_token(trimmed) else {
            continue;
        };
        if !is_valid_window_id(&id) {
            continue;
        }
        let Some((_desktop, rest)) = next_token(rest) else {
            continue;
        };
        let Some((pid_token, rest)) = next_token(rest) else {
            continue;
        };
        let Ok(pid) = pid_token.parse::<u32>() else {
            continue;
        };
        let Some((_host, rest)) = next_token(rest) else {
            continue;
        };
        let title: String = rest.trim().chars().take(200).collect();
        windows.push(ClientWindow { id, pid, title });
    }
    windows
}

pub fn is_valid_window_id(value: &str) -> bool {
    let Some(hex) = value.strip_prefix("0x") else {
        return false;
    };
    !hex.is_empty() && hex.len() <= 16 && hex.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn next_token(input: &str) -> Option<(String, &str)> {
    let trimmed = input.trim_start();
    if trimmed.is_empty() {
        return None;
    }
    match trimmed.find(char::is_whitespace) {
        Some(index) => Some((trimmed[..index].to_string(), &trimmed[index..])),
        None => Some((trimmed.to_string(), "")),
    }
}

fn wmctrl_executable() -> Result<PathBuf, CoreError> {
    let path_env = std::env::var("PATH").unwrap_or_default();
    find_executable("wmctrl", &path_env).ok_or_else(|| {
        CoreError::Unsupported("Window management requires wmctrl to be installed".into())
    })
}

fn find_executable(name: &str, path_env: &str) -> Option<PathBuf> {
    std::env::split_paths(path_env)
        .filter(|dir| !dir.as_os_str().is_empty())
        .map(|dir| dir.join(name))
        .find(|candidate| is_executable_file(candidate))
}

fn is_executable_file(path: &Path) -> bool {
    std::fs::metadata(path).is_ok_and(is_runnable_file)
}

#[cfg(unix)]
fn is_runnable_file(metadata: std::fs::Metadata) -> bool {
    use std::os::unix::fs::PermissionsExt;
    metadata.is_file() && metadata.permissions().mode() & 0o111 != 0
}

#[cfg(not(unix))]
fn is_runnable_file(metadata: std::fs::Metadata) -> bool {
    metadata.is_file()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_wmctrl_output_with_titles_containing_spaces() {
        let output = "\
0x01800007  0 12345 host Roblox Player
0x03e00003 -1 54321 hostname Sober - Roblox
not-a-window line
0x01 0 77 host Title with  double  spaces
";
        let windows = parse_wmctrl_output(output);
        assert_eq!(windows.len(), 3);
        assert_eq!(windows[0].id, "0x01800007");
        assert_eq!(windows[0].pid, 12345);
        assert_eq!(windows[0].title, "Roblox Player");
        assert_eq!(windows[1].pid, 54321);
        assert_eq!(windows[1].title, "Sober - Roblox");
        assert_eq!(windows[2].title, "Title with  double  spaces");
    }

    #[test]
    fn window_ids_are_strictly_validated() {
        assert!(is_valid_window_id("0x01800007"));
        assert!(is_valid_window_id("0xdeadBEEF"));
        assert!(!is_valid_window_id("01800007"));
        assert!(!is_valid_window_id("0x"));
        assert!(!is_valid_window_id("0x1234; rm -rf /"));
        assert!(matches!(
            focus_window("0x1234; echo hacked"),
            Err(CoreError::InvalidInput(_))
        ));
    }
}
