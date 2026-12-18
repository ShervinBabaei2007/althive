use serde::{Deserialize, Serialize};

/// Snapshot of a running Roblox client process.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RunningClient {
    pub pid: u32,
    pub name: String,
    pub cpu_percent: Option<f32>,
    pub memory_bytes: u64,
}

pub const fn is_monitoring_supported() -> bool {
    cfg!(target_os = "linux")
}

/// Returns Roblox client processes currently visible on this machine.
pub fn scan_clients() -> Vec<RunningClient> {
    #[cfg(target_os = "linux")]
    {
        let uptime = read_uptime_seconds().unwrap_or(0.0);
        scan_clients_in(
            std::path::Path::new("/proc"),
            clock_ticks_per_second(),
            page_size_bytes(),
            uptime,
        )
    }
    #[cfg(not(target_os = "linux"))]
    {
        Vec::new()
    }
}

/// True for process names that belong to a supported Roblox client runtime.
pub fn is_client_process_name(name: &str) -> bool {
    let lower = name.trim().to_ascii_lowercase();
    if lower.is_empty() {
        return false;
    }
    let stem = lower.strip_suffix(".exe").unwrap_or(&lower);
    stem.contains("robloxplayer")
        || stem == "sober"
        || stem.starts_with("sober-")
        || stem.starts_with("vinegar")
}

/// Parses a `/proc` tree with explicit system constants so it can be tested with fixtures.
#[cfg(target_os = "linux")]
pub fn scan_clients_in(
    proc_root: &std::path::Path,
    clk_tck: f64,
    page_size: u64,
    uptime_seconds: f64,
) -> Vec<RunningClient> {
    let Ok(entries) = std::fs::read_dir(proc_root) else {
        return Vec::new();
    };
    let mut clients = Vec::new();
    for entry in entries.flatten() {
        let Some(pid) = entry
            .file_name()
            .to_str()
            .and_then(|name| name.parse::<u32>().ok())
        else {
            continue;
        };
        if let Some(client) = read_process(proc_root, pid, clk_tck, page_size, uptime_seconds) {
            clients.push(client);
        }
    }
    clients.sort_by_key(|client| client.pid);
    clients
}

#[cfg(target_os = "linux")]
fn read_process(
    proc_root: &std::path::Path,
    pid: u32,
    clk_tck: f64,
    page_size: u64,
    uptime_seconds: f64,
) -> Option<RunningClient> {
    let stat = std::fs::read_to_string(proc_root.join(pid.to_string()).join("stat")).ok()?;
    let open = stat.find('(')?;
    let close = stat.rfind(')')?;
    if close <= open {
        return None;
    }
    let name = stat[open + 1..close].trim();
    if !is_client_process_name(name) {
        return None;
    }
    let fields: Vec<&str> = stat[close + 1..].split_whitespace().collect();
    if fields.len() < 22 {
        return None;
    }
    if fields[0] == "Z" {
        return None;
    }
    let utime: u64 = fields[11].parse().ok()?;
    let stime: u64 = fields[12].parse().ok()?;
    let start_ticks: u64 = fields[19].parse().ok()?;
    let rss_pages: i64 = fields[21].parse().ok()?;

    let cpu_percent = if clk_tck > 0.0 {
        let elapsed = uptime_seconds - (start_ticks as f64 / clk_tck);
        if elapsed > 0.05 {
            let cpu_seconds = (utime + stime) as f64 / clk_tck;
            Some(((cpu_seconds / elapsed * 100.0) as f32).clamp(0.0, 1600.0))
        } else {
            None
        }
    } else {
        None
    };
    let memory_bytes = (rss_pages.max(0) as u64).saturating_mul(page_size);

    Some(RunningClient {
        pid,
        name: name.to_string(),
        cpu_percent,
        memory_bytes,
    })
}

#[cfg(target_os = "linux")]
fn read_uptime_seconds() -> Option<f64> {
    let content = std::fs::read_to_string("/proc/uptime").ok()?;
    content.split_whitespace().next()?.parse::<f64>().ok()
}

#[cfg(target_os = "linux")]
fn clock_ticks_per_second() -> f64 {
    // SAFETY: sysconf has no pointer arguments and is always safe to query.
    let value = unsafe { libc::sysconf(libc::_SC_CLK_TCK) };
    if value > 0 {
        value as f64
    } else {
        100.0
    }
}

#[cfg(target_os = "linux")]
fn page_size_bytes() -> u64 {
    // SAFETY: sysconf has no pointer arguments and is always safe to query.
    let value = unsafe { libc::sysconf(libc::_SC_PAGESIZE) };
    if value > 0 {
        value as u64
    } else {
        4_096
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn process_name_matching_is_narrow() {
        assert!(is_client_process_name("sober"));
        assert!(is_client_process_name("RobloxPlayerBeta.exe"));
        assert!(is_client_process_name("RobloxPlayerBeta"));
        assert!(is_client_process_name("sober-helper"));
        assert!(!is_client_process_name("firefox"));
        assert!(!is_client_process_name("sobering-thoughts"));
        assert!(!is_client_process_name(""));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn scans_fixture_proc_tree() {
        let dir = tempfile::tempdir().unwrap();
        let proc_root = dir.path();

        let write_proc = |pid: &str, content: &str| {
            let path = proc_root.join(pid);
            std::fs::create_dir(&path).unwrap();
            std::fs::write(path.join("stat"), content).unwrap();
        };

        // Fields after comm: state ppid pgrp session tty tpgid flags minflt cminflt majflt cmajflt utime stime cutime cstime prio nice threads itreal start vsize rss
        write_proc(
            "100",
            "1234 (RobloxPlayerBeta.exe) S 1 1 1 0 -1 4194304 0 0 0 0 250 150 0 0 20 0 5 0 100 100000 2048 0",
        );
        write_proc(
            "101",
            "1235 (firefox) S 1 1 1 0 -1 4194304 0 0 0 0 250 150 0 0 20 0 5 0 100 100000 2048 0",
        );
        write_proc(
            "102",
            "1236 (sober) Z 1 1 1 0 -1 4194304 0 0 0 0 250 150 0 0 20 0 5 0 100 100000 2048 0",
        );
        write_proc(
            "103",
            "1237 (sober-helper) R 1 1 1 0 -1 4194304 0 0 0 0 50 50 0 0 20 0 1 0 500 10000 256 0",
        );

        // clk_tck 100, uptime 200s: pid 100 started at 1s, used 4s CPU over 199s => ~2.01%.
        let clients = scan_clients_in(proc_root, 100.0, 4096, 200.0);
        assert_eq!(clients.len(), 2);
        assert_eq!(clients[0].pid, 100);
        assert_eq!(clients[0].name, "RobloxPlayerBeta.exe");
        assert_eq!(clients[0].memory_bytes, 2048 * 4096);
        let cpu = clients[0].cpu_percent.unwrap();
        assert!((cpu - 2.01).abs() < 0.05, "unexpected cpu {cpu}");
        assert_eq!(clients[1].pid, 103);
        assert_eq!(clients[1].name, "sober-helper");
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn malformed_entries_are_ignored() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("55");
        std::fs::create_dir(&path).unwrap();
        std::fs::write(path.join("stat"), "garbage").unwrap();
        assert!(scan_clients_in(dir.path(), 100.0, 4096, 50.0).is_empty());
    }
}
