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
