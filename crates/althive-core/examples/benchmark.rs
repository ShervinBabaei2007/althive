use std::hint::black_box;
use std::time::Instant;

use althive_core::backup;
use althive_core::launch::{build_launch_uri, LaunchTarget};
use althive_core::process;
use althive_core::vault::{ImportMode, Vault};
use althive_core::window;
use althive_core::Account;

const PASSWORD: &str = "benchmark-password";

fn account(index: i64) -> Account {
    Account::new(
        100_000 + index,
        format!("user{index}"),
        format!("User {index}"),
        format!("fixture-cookie-{index:020}"),
    )
    .expect("fixture account")
}

fn accounts(count: usize) -> Vec<Account> {
    (0..count as i64).map(account).collect()
}

fn measure<F: FnMut()>(iterations: usize, mut task: F) -> (f64, f64) {
    let mut samples = Vec::with_capacity(iterations.max(1));
    for _ in 0..iterations.max(1) {
        let started = Instant::now();
        task();
        samples.push(started.elapsed());
    }
    samples.sort_unstable();
    let median = samples[samples.len() / 2];
    (
        median.as_secs_f64() * 1000.0,
        samples[0].as_secs_f64() * 1000.0,
    )
}

fn report(name: &str, (median, min): (f64, f64)) {
    println!("{name:<32} median {median:>9.3} ms   min {min:>9.3} ms");
}

fn legacy_json(count: usize) -> Vec<u8> {
    let records: Vec<_> = (0..count as i64)
        .map(|index| {
            serde_json::json!({
                "UserID": 100_000 + index,
                "Username": format!("user{index}"),
                "DisplayName": format!("User {index}"),
                "SecurityToken": format!("fixture-cookie-{index:020}"),
                "Alias": format!("Alt {index}"),
                "Group": "Default",
                "Valid": true,
                "LastUse": null,
                "Description": ""
            })
        })
        .collect();
    serde_json::to_vec(&records).expect("legacy fixture JSON")
}

fn main() {
    report(
        "vault create (Argon2id)",
        measure(5, || {
            let dir = tempfile::tempdir().expect("temp dir");
            black_box(Vault::create(&dir.path().join("vault.json"), PASSWORD).expect("create"));
        }),
    );

    let dir = tempfile::tempdir().expect("temp dir");
    let vault_path = dir.path().join("vault.json");
    let mut vault = Vault::create(&vault_path, PASSWORD).expect("create");
    let import_started = Instant::now();
    vault
        .import_accounts(accounts(1_000), ImportMode::Replace)
        .expect("import");
    let import_ms = import_started.elapsed().as_secs_f64() * 1000.0;
    report("vault import 1k accounts", (import_ms, import_ms));
    drop(vault);

    report(
        "vault unlock 1k accounts",
        measure(5, || {
            black_box(Vault::open(&vault_path, PASSWORD).expect("open"));
        }),
    );

    let summarize_dir = tempfile::tempdir().expect("temp dir");
    let mut large_vault =
        Vault::create(&summarize_dir.path().join("vault.json"), PASSWORD).expect("create");
    large_vault
        .import_accounts(accounts(5_000), ImportMode::Replace)
        .expect("import");
    report(
        "vault summaries 5k accounts",
        measure(100, || {
            black_box(large_vault.summaries());
        }),
    );
    let replacements = accounts(1_000);
    report(
        "merge 1k into 5k accounts",
        measure(3, || {
            large_vault
                .import_accounts(replacements.clone(), ImportMode::Merge)
                .expect("merge");
        }),
    );

    let sample_accounts = accounts(1_000);
    let backup_bytes = backup::export_backup(&sample_accounts, PASSWORD).expect("export");
    report(
        "backup export 1k accounts",
        measure(5, || {
            black_box(backup::export_backup(&sample_accounts, PASSWORD).expect("export"));
        }),
    );
    report(
        "backup import 1k accounts",
        measure(5, || {
            black_box(backup::decode_import(&backup_bytes, Some(PASSWORD)).expect("import"));
        }),
    );

    let legacy = legacy_json(1_000);
    report(
        "legacy JSON import 1k",
        measure(10, || {
            black_box(backup::decode_import(&legacy, None).expect("decode"));
        }),
    );

    report(
        "process scan",
        measure(50, || {
            black_box(process::scan_clients());
        }),
    );

    let target = LaunchTarget::Place {
        place_id: 1818,
        job_id: None,
    };
    report(
        "launch URI build x1000",
        measure(10, || {
            for _ in 0..1_000 {
                black_box(
                    build_launch_uri(&target, "fixture-ticket", "12345", 1_700_000_000_000)
                        .expect("uri"),
                );
            }
        }),
    );

    #[cfg(not(target_os = "windows"))]
    {
        let sample_windows = (0..100)
            .map(|index| format!("0x{index:08x}  0 1234 host Roblox {index}"))
            .collect::<Vec<_>>()
            .join("\n");
        report(
            "parse 100 wmctrl rows x100",
            measure(100, || {
                black_box(window::parse_wmctrl_output(&sample_windows));
            }),
        );
    }

    #[cfg(target_os = "windows")]
    {
        report(
            "windows list_windows",
            measure(100, || {
                black_box(window::list_windows().unwrap_or_default());
            }),
        );
    }
}
