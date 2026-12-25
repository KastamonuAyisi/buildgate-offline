use std::process::Command;

#[test]
fn real_entrypoint_reports_hold_without_invoking_any_build() {
    let config = "c".repeat(64);
    let result = Command::new(env!("CARGO_BIN_EXE_buildgate"))
        .args([
            "--required-rustc",
            "1.95.0",
            "--required-cargo",
            "1.95.0",
            "--policy",
            "exact",
            "--target",
            "x86_64-unknown-linux-gnu",
            "--config-sha",
            config.as_str(),
            "--rustc",
            "missing",
            "--cargo",
            "missing",
        ])
        .output()
        .expect("run the built BuildGate binary");
    assert_eq!(result.status.code(), Some(1));
    let out = String::from_utf8(result.stdout).unwrap();
    assert!(out.starts_with("{\"schema\":1,\"outcome\":\"missing\""));
    assert!(out.contains("\"build_executed\":false"));
    assert!(out.contains("\"test_status\":\"not_run\""));
    assert!(result.stderr.is_empty());
}
#[test]
fn real_entrypoint_help_and_malformed_inputs() {
    let help = Command::new(env!("CARGO_BIN_EXE_buildgate"))
        .arg("--help")
        .output()
        .unwrap();
    assert!(help.status.success());
    assert!(String::from_utf8(help.stdout)
        .unwrap()
        .contains("not a build or test result"));
    let bad = Command::new(env!("CARGO_BIN_EXE_buildgate"))
        .args(["--execute", "secret-value"])
        .output()
        .unwrap();
    assert_eq!(bad.status.code(), Some(2));
    assert!(bad.stdout.is_empty());
    assert!(!String::from_utf8(bad.stderr)
        .unwrap()
        .contains("secret-value"));
}

#[test]
fn real_entrypoint_rejects_reserved_target_even_if_receipts_match() {
    let commit = "a".repeat(40);
    let lock = "b".repeat(64);
    let config = "c".repeat(64);
    let receipt_id = "d".repeat(64);
    let receipt = format!(
        "{}:{}:1.95.0:1.95.0:MISSING:{}:{}",
        commit, lock, config, receipt_id
    );
    let result = Command::new(env!("CARGO_BIN_EXE_buildgate"))
        .args([
            "--required-rustc",
            "1.95.0",
            "--required-cargo",
            "1.95.0",
            "--policy",
            "exact",
            "--rustc",
            "1.95.0",
            "--cargo",
            "1.95.0",
            "--target",
            "MISSING",
            "--config-sha",
            config.as_str(),
            "--expected-commit",
            commit.as_str(),
            "--observed-commit",
            commit.as_str(),
            "--expected-lock",
            lock.as_str(),
            "--observed-lock",
            lock.as_str(),
            "--cache",
            receipt.as_str(),
            "--authority",
            receipt.as_str(),
            "--resources",
            receipt.as_str(),
            "--trust",
            receipt.as_str(),
        ])
        .output()
        .unwrap();
    assert_eq!(result.status.code(), Some(2));
    assert!(result.stdout.is_empty());
    assert!(String::from_utf8(result.stderr)
        .unwrap()
        .contains("non-reserved target"));
}

#[test]
fn real_entrypoint_complete_synthetic_declarations_never_claim_execution() {
    let commit = "a".repeat(40);
    let lock = "b".repeat(64);
    let config = "c".repeat(64);
    let target = "aarch64-unknown-linux-gnu";
    let receipt_id = "d".repeat(64);
    let receipt = format!(
        "{}:{}:1.95.0:1.95.0:{}:{}:{}",
        commit, lock, target, config, receipt_id
    );
    let result = Command::new(env!("CARGO_BIN_EXE_buildgate"))
        .args([
            "--required-rustc",
            "1.95.0",
            "--required-cargo",
            "1.95.0",
            "--policy",
            "exact",
            "--rustc",
            "1.95.0",
            "--cargo",
            "1.95.0",
            "--target",
            target,
            "--config-sha",
            config.as_str(),
            "--expected-commit",
            commit.as_str(),
            "--observed-commit",
            commit.as_str(),
            "--expected-lock",
            lock.as_str(),
            "--observed-lock",
            lock.as_str(),
            "--cache",
            receipt.as_str(),
            "--authority",
            receipt.as_str(),
            "--resources",
            receipt.as_str(),
            "--trust",
            receipt.as_str(),
        ])
        .output()
        .unwrap();
    assert_eq!(result.status.code(), Some(0));
    let output = String::from_utf8(result.stdout).unwrap();
    assert!(output.starts_with("{\"schema\":1,\"outcome\":\"preconditions_met\""));
    assert!(output.contains("\"evidence\":\"caller_declared_unverified\""));
    assert!(output.contains("\"build_executed\":false"));
    assert!(output.contains("\"test_status\":\"not_run\""));
    assert!(result.stderr.is_empty());
}

#[test]
fn real_entrypoint_single_word_and_malformed_targets_are_invalid() {
    let config = "c".repeat(64);
    for target in [
        "true",
        "false",
        "custom",
        "x86_64--linux",
        "x86__64-linux",
        "x86_64-linux-",
    ] {
        let result = Command::new(env!("CARGO_BIN_EXE_buildgate"))
            .args([
                "--required-rustc",
                "1.95.0",
                "--required-cargo",
                "1.95.0",
                "--policy",
                "exact",
                "--target",
                target,
                "--config-sha",
                config.as_str(),
            ])
            .output()
            .unwrap();
        assert_eq!(result.status.code(), Some(2));
        assert!(result.stdout.is_empty());
    }
}

// /dev/full is a Linux output sink that consistently rejects writes.
// This tests actual process exit behavior, not a simulated readiness fact.
#[cfg(target_os = "linux")]
#[test]
fn real_entrypoint_output_failure_is_controlled_for_help_hold_and_complete() {
    use std::fs::OpenOptions;
    let commit = "a".repeat(40);
    let lock = "b".repeat(64);
    let config = "c".repeat(64);
    let target = "x86_64-unknown-linux-gnu";
    let receipt = format!(
        "{commit}:{lock}:1.95.0:1.95.0:{target}:{config}:{}",
        "d".repeat(64)
    );
    let hold = [
        "--required-rustc",
        "1.95.0",
        "--required-cargo",
        "1.95.0",
        "--policy",
        "exact",
        "--target",
        target,
        "--config-sha",
        config.as_str(),
        "--rustc",
        "missing",
        "--cargo",
        "missing",
    ];
    let complete = [
        "--required-rustc",
        "1.95.0",
        "--required-cargo",
        "1.95.0",
        "--policy",
        "exact",
        "--target",
        target,
        "--config-sha",
        config.as_str(),
        "--rustc",
        "1.95.0",
        "--cargo",
        "1.95.0",
        "--expected-commit",
        commit.as_str(),
        "--observed-commit",
        commit.as_str(),
        "--expected-lock",
        lock.as_str(),
        "--observed-lock",
        lock.as_str(),
        "--cache",
        receipt.as_str(),
        "--authority",
        receipt.as_str(),
        "--resources",
        receipt.as_str(),
        "--trust",
        receipt.as_str(),
    ];
    for args in [&["--help"][..], &hold[..], &complete[..]] {
        let sink = OpenOptions::new()
            .write(true)
            .open("/dev/full")
            .expect("Linux /dev/full");
        let out = Command::new(env!("CARGO_BIN_EXE_buildgate"))
            .args(args)
            .stdout(sink)
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(3));
        assert!(out.stdout.is_empty());
        assert_eq!(out.stderr, b"BuildGate: unable to write complete output\n");
    }
}

#[cfg(target_os = "linux")]
#[test]
fn real_entrypoint_unwritable_diagnostics_do_not_panic_or_change_failure_code() {
    use std::fs::OpenOptions;
    let sink = || {
        OpenOptions::new()
            .write(true)
            .open("/dev/full")
            .expect("Linux /dev/full")
    };
    let invalid = Command::new(env!("CARGO_BIN_EXE_buildgate"))
        .args(["--unknown", "value"])
        .stderr(sink())
        .output()
        .unwrap();
    assert_eq!(invalid.status.code(), Some(2));
    assert!(invalid.stdout.is_empty());
    let help = Command::new(env!("CARGO_BIN_EXE_buildgate"))
        .arg("--help")
        .stdout(sink())
        .stderr(sink())
        .output()
        .unwrap();
    assert_eq!(help.status.code(), Some(3));
}
