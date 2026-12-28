use serde::{Deserialize, Serialize};

#[cfg(not(target_os = "windows"))]
use std::path::{Path, PathBuf};
#[cfg(not(target_os = "windows"))]
use std::process::Command;

use crate::error::CoreError;

/// A top-level window reported by the optional `wmctrl` integration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClientWindow {
    pub id: String,
    pub pid: u32,
    pub title: String,
}

/// Lists windows when `wmctrl` is installed (Linux) or through the Win32
/// window API (Windows); returns an unsupported error otherwise.
pub fn list_windows() -> Result<Vec<ClientWindow>, CoreError> {
    #[cfg(target_os = "windows")]
    {
        Ok(list_windows_win32())
    }
    #[cfg(not(target_os = "windows"))]
    {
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
}

/// True for window titles that belong to a Roblox client or a supported runner.
#[cfg(target_os = "windows")]
fn is_roblox_window_title(title: &str) -> bool {
    let lower = title.trim().to_ascii_lowercase();
    lower.contains("roblox") || lower.starts_with("sober") || lower.starts_with("vinegar")
}

/// Collects visible top-level windows owned by Roblox client processes.
#[cfg(target_os = "windows")]
fn list_windows_win32() -> Vec<ClientWindow> {
    use windows_sys::core::BOOL;
    use windows_sys::Win32::UI::WindowsAndMessaging::EnumWindows;

    struct WindowCollector {
        client_pids: std::collections::HashSet<u32>,
        windows: Vec<ClientWindow>,
    }

    // SAFETY: the callback receives a valid pointer for its whole lifetime.
    unsafe extern "system" fn collect(
        hwnd: windows_sys::Win32::Foundation::HWND,
        lparam: isize,
    ) -> BOOL {
        let collector = &mut *(lparam as *mut WindowCollector);
        // SAFETY: `hwnd` comes from the enumeration and is valid for this call.
        if unsafe { windows_sys::Win32::UI::WindowsAndMessaging::IsWindowVisible(hwnd) } == 0 {
            return 1;
        }
        let mut pid: u32 = 0;
        // SAFETY: `pid` is a valid output parameter.
        unsafe {
            windows_sys::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId(hwnd, &mut pid)
        };
        let mut buffer = [0u16; 256];
        let length = unsafe {
            windows_sys::Win32::UI::WindowsAndMessaging::GetWindowTextW(
                hwnd,
                buffer.as_mut_ptr(),
                buffer.len() as i32,
            )
        };
        if length <= 0 {
            return 1;
        }
        let title: String = String::from_utf16_lossy(&buffer[..length as usize])
            .trim()
            .chars()
            .take(200)
            .collect();
        if title.is_empty() {
            return 1;
        }
        if collector.client_pids.contains(&pid) || is_roblox_window_title(&title) {
            collector.windows.push(ClientWindow {
                id: format!("0x{:x}", hwnd as usize),
                pid,
                title,
            });
        }
        1
    }

    let client_pids: std::collections::HashSet<u32> = crate::process::scan_clients()
        .into_iter()
        .map(|client| client.pid)
        .collect();
    let mut collector = WindowCollector {
        client_pids,
        windows: Vec::new(),
    };

    // SAFETY: the collector outlives the synchronous enumeration call.
    unsafe {
        EnumWindows(
            Some(collect),
            (&mut collector as *mut WindowCollector) as isize,
        )
    };

    collector
        .windows
        .sort_by(|left, right| (&left.title, left.pid).cmp(&(&right.title, right.pid)));
    collector.windows
}

/// Focuses a window by its validated `0x...` identifier.
pub fn focus_window(window_id: &str) -> Result<(), CoreError> {
    if !is_valid_window_id(window_id) {
        return Err(CoreError::InvalidInput(
            "The window identifier is not valid".into(),
        ));
    }

    #[cfg(target_os = "windows")]
    {
        focus_window_win32(window_id)
    }
    #[cfg(not(target_os = "windows"))]
    {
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
}

/// Brings a window to the foreground through the Win32 messaging API.
#[cfg(target_os = "windows")]
fn focus_window_win32(window_id: &str) -> Result<(), CoreError> {
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{keybd_event, KEYEVENTF_KEYUP, VK_MENU};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetForegroundWindow, GetWindowThreadProcessId, IsIconic, SetForegroundWindow, ShowWindow,
        SW_RESTORE,
    };

    let hex = window_id.strip_prefix("0x").unwrap_or(window_id);
    let Ok(value) = usize::from_str_radix(hex, 16) else {
        return Err(CoreError::InvalidInput(
            "The window identifier is not valid".into(),
        ));
    };
    let hwnd = value as HWND;

    // SAFETY: every handle comes from the Win32 API and is used once here.
    unsafe {
        if IsIconic(hwnd) != 0 {
            ShowWindow(hwnd, SW_RESTORE);
        }
        // A simulated Alt press releases the foreground lock for this call.
        keybd_event(VK_MENU as u8, 0, 0, 0);
        keybd_event(VK_MENU as u8, 0, KEYEVENTF_KEYUP, 0);
        if SetForegroundWindow(hwnd) != 0 {
            return Ok(());
        }
        // Last resort: attach to the foreground thread's input queue and retry.
        let mut foreground_pid = 0;
        let foreground_thread =
            GetWindowThreadProcessId(GetForegroundWindow(), &mut foreground_pid);
        let current_thread = GetCurrentThreadId();
        if foreground_thread != 0
            && foreground_thread != current_thread
            && AttachThreadInput(current_thread, foreground_thread, 1) != 0
        {
            let focused = SetForegroundWindow(hwnd) != 0;
            AttachThreadInput(current_thread, foreground_thread, 0);
            if focused {
                return Ok(());
            }
        }
    }
    Err(CoreError::Unsupported(
        "The window could not be focused".into(),
    ))
}

pub fn window_management_available() -> bool {
    #[cfg(target_os = "windows")]
    {
        true
    }
    #[cfg(not(target_os = "windows"))]
    {
        wmctrl_executable().is_ok()
    }
}

/// Parses `wmctrl -lp` output into client windows.
#[cfg(not(target_os = "windows"))]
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

#[cfg(not(target_os = "windows"))]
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

#[cfg(not(target_os = "windows"))]
fn wmctrl_executable() -> Result<PathBuf, CoreError> {
    let path_env = std::env::var("PATH").unwrap_or_default();
    find_executable("wmctrl", &path_env).ok_or_else(|| {
        CoreError::Unsupported("Window management requires wmctrl to be installed".into())
    })
}

#[cfg(not(target_os = "windows"))]
fn find_executable(name: &str, path_env: &str) -> Option<PathBuf> {
    std::env::split_paths(path_env)
        .filter(|dir| !dir.as_os_str().is_empty())
        .map(|dir| dir.join(name))
        .find(|candidate| is_executable_file(candidate))
}

#[cfg(not(target_os = "windows"))]
fn is_executable_file(path: &Path) -> bool {
    std::fs::metadata(path).is_ok_and(is_runnable_file)
}

#[cfg(unix)]
fn is_runnable_file(metadata: std::fs::Metadata) -> bool {
    use std::os::unix::fs::PermissionsExt;
    metadata.is_file() && metadata.permissions().mode() & 0o111 != 0
}

#[cfg(all(not(unix), not(target_os = "windows")))]
fn is_runnable_file(metadata: std::fs::Metadata) -> bool {
    metadata.is_file()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(not(target_os = "windows"))]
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

    #[cfg(target_os = "windows")]
    #[test]
    fn roblox_window_titles_are_recognized() {
        assert!(is_roblox_window_title("Roblox"));
        assert!(is_roblox_window_title("Adopt Me! - Roblox"));
        assert!(is_roblox_window_title("Sober"));
        assert!(is_roblox_window_title("Vinegar"));
        assert!(!is_roblox_window_title("Notepad"));
        assert!(!is_roblox_window_title(""));
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn windows_window_list_is_usable_and_sorted() {
        let windows = list_windows().unwrap();
        for window in &windows {
            assert!(is_valid_window_id(&window.id));
            assert!(!window.title.is_empty());
        }
        let titles: Vec<&str> = windows.iter().map(|window| window.title.as_str()).collect();
        let mut sorted = titles.clone();
        sorted.sort_unstable();
        assert_eq!(titles, sorted);
    }
}
