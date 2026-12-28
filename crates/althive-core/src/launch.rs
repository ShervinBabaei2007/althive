use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde::{Deserialize, Serialize};

use crate::error::CoreError;
use crate::validation;

const PLACE_LAUNCHER_URL: &str = "https://assetgame.roblox.com/game/PlaceLauncher.ashx";
const PLAYER_URI_PREFIX: &str = "roblox-player:1+";

/// Describes which game session AltHive should launch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum LaunchTarget {
    Place {
        #[serde(rename = "placeId")]
        place_id: i64,
        #[serde(rename = "jobId", default)]
        job_id: Option<String>,
    },
    Private {
        #[serde(rename = "placeId")]
        place_id: i64,
        #[serde(rename = "linkCode")]
        link_code: String,
    },
}

/// Builds the `roblox-player:` URI that installed Roblox launchers accept.
pub fn build_launch_uri(
    target: &LaunchTarget,
    ticket: &str,
    tracker_id: &str,
    launch_time_ms: u128,
) -> Result<String, CoreError> {
    let ticket = ticket.trim();
    if ticket.is_empty()
        || ticket.len() > 4_096
        || !ticket
            .bytes()
            .all(|byte| byte.is_ascii_graphic() && !byte.is_ascii_whitespace())
    {
        return Err(CoreError::InvalidInput(
            "The authentication ticket is not valid".into(),
        ));
    }
    validation::validate_browser_tracker_id(tracker_id)?;
    if tracker_id.is_empty() {
        return Err(CoreError::InvalidInput(
            "A browser tracker ID is required".into(),
        ));
    }

    let place_launcher_url = match target {
        LaunchTarget::Place { place_id, job_id } => {
            let place_id = validation::validate_place_id(*place_id)?;
            let (request, job_param) = match job_id
                .as_deref()
                .map(str::trim)
                .filter(|job| !job.is_empty())
            {
                Some(job) => {
                    let job = validation::normalize_job_id(job)?;
                    (
                        "RequestGameJob",
                        format!("&gameId={}", urlencoding::encode(&job)),
                    )
                }
                None => ("RequestGame", String::new()),
            };
            format!(
                "{PLACE_LAUNCHER_URL}?request={request}&browserTrackerId={tracker_id}&placeId={place_id}{job_param}&isPlayTogetherGame=false"
            )
        }
        LaunchTarget::Private {
            place_id,
            link_code,
        } => {
            let place_id = validation::validate_place_id(*place_id)?;
            let code = validation::normalize_private_server_code(link_code)?;
            let encoded = urlencoding::encode(&code);
            format!(
                "{PLACE_LAUNCHER_URL}?request=RequestPrivateGame&placeId={place_id}&accessCode={encoded}&linkCode={encoded}"
            )
        }
    };

    Ok(format!(
        "{PLAYER_URI_PREFIX}launchmode:play+gameinfo:{ticket}+launchtime:{launch_time_ms}+placelauncherurl:{}+browsertrackerid:{tracker_id}+robloxLocale:en_us+gameLocale:en_us+channel:+LaunchExp:InApp",
        urlencoding::encode(&place_launcher_url)
    ))
}

/// Supported ways to hand a URI to an installed Roblox client.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RunnerKind {
    Custom,
    Sober,
    Vinegar,
    XdgOpen,
    Open,
    CmdStart,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DetectedRunner {
    pub kind: RunnerKind,
    pub executable: PathBuf,
}

/// Finds the first available launcher without invoking a shell.
pub fn detect_runner(
    custom_command: Option<&str>,
    search_path: Option<&str>,
) -> Result<DetectedRunner, CoreError> {
    if let Some(custom) = validation::normalize_runner_command(custom_command.unwrap_or(""))? {
        let path = PathBuf::from(custom);
        if is_executable_file(&path) {
            return Ok(DetectedRunner {
                kind: RunnerKind::Custom,
                executable: path,
            });
        }
        return Err(CoreError::NoLauncher(
            "The configured launcher path is not an executable file".into(),
        ));
    }

    let path_env = match search_path {
        Some(value) => value.to_string(),
        None => std::env::var("PATH").unwrap_or_default(),
    };

    #[cfg(target_os = "linux")]
    let candidates = [
        (RunnerKind::Sober, "sober"),
        (RunnerKind::Vinegar, "vinegar"),
        (RunnerKind::XdgOpen, "xdg-open"),
    ];
    #[cfg(target_os = "macos")]
    let candidates = [(RunnerKind::Open, "open")];
    #[cfg(all(unix, not(any(target_os = "linux", target_os = "macos"))))]
    let candidates = [(RunnerKind::XdgOpen, "xdg-open")];
    #[cfg(target_os = "windows")]
    let candidates = [(RunnerKind::CmdStart, "cmd.exe")];

    for (kind, name) in candidates {
        if let Some(executable) = find_in_path(name, &path_env) {
            return Ok(DetectedRunner { kind, executable });
        }
    }

    Err(CoreError::NoLauncher(
        "No supported Roblox launcher was found; install Sober or Vinegar, or configure a launcher path"
            .into(),
    ))
}

pub fn runner_arguments(runner: &DetectedRunner, uri: &str) -> Vec<String> {
    match runner.kind {
        RunnerKind::CmdStart => vec!["/C".into(), "start".into(), String::new(), uri.to_string()],
        _ => vec![uri.to_string()],
    }
}

pub fn build_launch_command(runner: &DetectedRunner, uri: &str) -> Command {
    let mut command = Command::new(&runner.executable);
    command
        .args(runner_arguments(runner, uri))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    command
}

/// Starts the launcher for a launch URI and returns the spawned process ID.
pub fn launch_uri(runner: &DetectedRunner, uri: &str) -> Result<u32, CoreError> {
    if !uri.starts_with("roblox-player:1+")
        || uri.len() > 16_384
        || !uri
            .bytes()
            .all(|byte| byte.is_ascii_graphic() || byte == b' ')
    {
        return Err(CoreError::InvalidInput(
            "The launch URI is not valid".into(),
        ));
    }
    let mut child = build_launch_command(runner, uri)
        .spawn()
        .map_err(|_| CoreError::NoLauncher("Failed to start the Roblox launcher".into()))?;
    let pid = child.id();
    // Reap short-lived launcher wrappers in the background without blocking the caller.
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(pid)
}

fn find_in_path(name: &str, path_env: &str) -> Option<PathBuf> {
    std::env::split_paths(OsStr::new(path_env))
        .filter(|dir| !dir.as_os_str().is_empty())
        .flat_map(|dir| {
            #[cfg(target_os = "windows")]
            {
                vec![dir.join(name), dir.join(format!("{name}.exe"))]
            }
            #[cfg(not(target_os = "windows"))]
            {
                vec![dir.join(name)]
            }
        })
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
    fn builds_place_launch_uri() {
        let uri = build_launch_uri(
            &LaunchTarget::Place {
                place_id: 1818,
                job_id: Some("job-123".into()),
            },
            "ticket-value",
            "123456789012345678",
            1_700_000_000_000,
        )
        .unwrap();
        assert!(uri.starts_with("roblox-player:1+launchmode:play+gameinfo:ticket-value+launchtime:1700000000000+placelauncherurl:"));
        assert!(uri.contains("robloxLocale:en_us+gameLocale:en_us+channel:+LaunchExp:InApp"));
        assert!(uri.contains("request%3DRequestGameJob"));
        assert!(uri.contains("gameId%3Djob-123"));
        assert!(uri.contains("placeId%3D1818"));
        assert!(uri.contains("browsertrackerid:123456789012345678"));
        assert!(!uri.contains("https://assetgame.roblox.com"));
    }

    #[test]
    fn builds_private_launch_uri_and_rejects_bad_inputs() {
        let uri = build_launch_uri(
            &LaunchTarget::Private {
                place_id: 42,
                link_code: "abc+code".into(),
            },
            "ticket-value",
            "123456789012345678",
            99,
        )
        .unwrap();
        assert!(uri.contains("request%3DRequestPrivateGame"));
        assert!(uri.contains("accessCode%3Dabc%252Bcode"));
        assert!(uri.contains("linkCode%3Dabc%252Bcode"));

        assert!(build_launch_uri(
            &LaunchTarget::Place {
                place_id: 0,
                job_id: None
            },
            "ticket",
            "123456789012345678",
            1
        )
        .is_err());
        assert!(build_launch_uri(
            &LaunchTarget::Place {
                place_id: 1,
                job_id: Some("bad job id".into())
            },
            "ticket",
            "123456789012345678",
            1
        )
        .is_err());
        assert!(build_launch_uri(
            &LaunchTarget::Place {
                place_id: 1,
                job_id: None
            },
            "ticket\r\nInjected",
            "123456789012345678",
            1
        )
        .is_err());
    }

    #[test]
    fn runner_detection_prefers_sober_then_falls_back() {
        let dir = tempfile::tempdir().unwrap();
        let bin = dir.path().join("bin");
        std::fs::create_dir(&bin).unwrap();
        let path_env = bin.to_string_lossy().to_string();

        assert!(matches!(
            detect_runner(None, Some(&path_env)),
            Err(CoreError::NoLauncher(_))
        ));

        let xdg = bin.join("xdg-open");
        std::fs::write(&xdg, "#!/bin/sh\n").unwrap();
        make_executable(&xdg);
        let detected = detect_runner(None, Some(&path_env)).unwrap();
        assert_eq!(detected.kind, RunnerKind::XdgOpen);
        assert_eq!(detected.executable, xdg);

        let vinegar = bin.join("vinegar");
        std::fs::write(&vinegar, "#!/bin/sh\n").unwrap();
        make_executable(&vinegar);
        assert_eq!(
            detect_runner(None, Some(&path_env)).unwrap().kind,
            RunnerKind::Vinegar
        );

        let sober = bin.join("sober");
        std::fs::write(&sober, "#!/bin/sh\n").unwrap();
        make_executable(&sober);
        assert_eq!(
            detect_runner(None, Some(&path_env)).unwrap().kind,
            RunnerKind::Sober
        );
    }

    #[test]
    fn custom_runner_must_be_executable() {
        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("missing-runner");
        assert!(matches!(
            detect_runner(Some(&missing.to_string_lossy()), None),
            Err(CoreError::NoLauncher(_))
        ));

        let script = dir.path().join("my-runner");
        std::fs::write(&script, "#!/bin/sh\n").unwrap();
        make_executable(&script);
        let detected = detect_runner(Some(&script.to_string_lossy()), None).unwrap();
        assert_eq!(detected.kind, RunnerKind::Custom);
        assert_eq!(detected.executable, script);
    }

    #[cfg(unix)]
    #[test]
    fn launches_uri_through_fake_runner() {
        let dir = tempfile::tempdir().unwrap();
        let output = dir.path().join("captured-uri.txt");
        let script = dir.path().join("fake-runner");
        let content = format!(
            "#!/bin/sh\nprintf '%s' \"$1\" > '{}'\n",
            output.to_string_lossy()
        );
        std::fs::write(&script, content).unwrap();
        make_executable(&script);

        let runner = detect_runner(Some(&script.to_string_lossy()), None).unwrap();
        let uri = "roblox-player:1+launchmode:play+gameinfo:test";
        let pid = launch_uri(&runner, uri).unwrap();
        assert!(pid > 0);

        let mut captured = String::new();
        for _ in 0..100 {
            if let Ok(value) = std::fs::read_to_string(&output) {
                captured = value;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert_eq!(captured, uri);
        assert!(launch_uri(&runner, "https://example.com").is_err());
    }

    #[cfg(unix)]
    fn make_executable(path: &Path) {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }

    #[cfg(not(unix))]
    fn make_executable(_path: &Path) {}
}
