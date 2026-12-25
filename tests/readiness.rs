use buildgate::{Format, Invocation, Report, State};

const TARGET: &str = "x86_64-unknown-linux-gnu";
fn commit() -> String {
    "a".repeat(40)
}
fn lock() -> String {
    "b".repeat(64)
}
fn config() -> String {
    "c".repeat(64)
}

fn receipt_with(
    commit_value: &str,
    lock_value: &str,
    rustc: &str,
    cargo: &str,
    target: &str,
    config: &str,
    id: char,
) -> String {
    format!(
        "{}:{}:{}:{}:{}:{}:{}",
        commit_value,
        lock_value,
        rustc,
        cargo,
        target,
        config,
        id.to_string().repeat(64)
    )
}
fn good_receipt(id: char) -> String {
    receipt_with(
        &commit(),
        &lock(),
        "1.95.0",
        "1.95.0",
        TARGET,
        &config(),
        id,
    )
}
fn good_args() -> Vec<String> {
    [
        ("--required-rustc", "1.95.0".to_owned()),
        ("--required-cargo", "1.95.0".to_owned()),
        ("--policy", "exact".to_owned()),
        ("--rustc", "1.95.0".to_owned()),
        ("--cargo", "1.95.0".to_owned()),
        ("--target", TARGET.to_owned()),
        ("--config-sha", config()),
        ("--expected-commit", commit()),
        ("--observed-commit", commit()),
        ("--expected-lock", lock()),
        ("--observed-lock", lock()),
        ("--cache", good_receipt('d')),
        ("--authority", good_receipt('e')),
        ("--resources", good_receipt('f')),
        ("--trust", good_receipt('1')),
        ("--format", "json".to_owned()),
    ]
    .into_iter()
    .flat_map(|(k, v)| [k.to_owned(), v])
    .collect()
}
fn change(args: &mut [String], key: &str, value: &str) {
    let i = args
        .chunks_exact(2)
        .position(|p| p[0] == key)
        .expect("test flag");
    args[i * 2 + 1] = value.to_owned();
}
fn without(mut args: Vec<String>, key: &str) -> Vec<String> {
    let i = args
        .chunks_exact(2)
        .position(|p| p[0] == key)
        .expect("test flag");
    drop(args.drain(i * 2..i * 2 + 2));
    args
}
fn report(args: &[String]) -> Report {
    Invocation::parse(args).expect("test parse").evaluate()
}
fn state(r: &Report, id: &str) -> State {
    r.checks()
        .iter()
        .find(|c| c.id() == id)
        .expect("test id")
        .state()
}

#[test]
fn complete_declared_evidence_is_only_preconditions_met() {
    let r = report(&good_args());
    assert_eq!(r.outcome(), "preconditions_met");
    assert_eq!(r.exit_code(), 0);
    assert_eq!(r.checks().len(), 8);
    assert!(r.checks().iter().all(|c| c.state() == State::Satisfied));
    let json = r.render(Format::Json);
    assert!(json.contains("\"evidence\":\"caller_declared_unverified\""));
    assert!(json.contains("\"build_executed\":false"));
    assert!(json.contains("\"test_status\":\"not_run\""));
}
#[test]
fn actual_reported_missing_tools_hold() {
    let mut args = good_args();
    change(&mut args, "--rustc", "missing");
    change(&mut args, "--cargo", "missing");
    let r = report(&args);
    assert_eq!(r.outcome(), "missing");
    assert_eq!(state(&r, "rustc"), State::Missing);
    assert_eq!(state(&r, "cargo"), State::Missing);
    assert_eq!(state(&r, "offline_locked_cache"), State::Unknown);
    assert_eq!(r.exit_code(), 1);
}
#[test]
fn missing_authority_or_cache_or_resources_or_trust_never_ready() {
    for flag in ["--cache", "--authority", "--resources", "--trust"] {
        let r = report(&without(good_args(), flag));
        assert_eq!(r.outcome(), "unknown");
        assert_eq!(r.exit_code(), 1);
    }
}
#[test]
fn expected_lock_and_checkout_evidence_required() {
    for flag in [
        "--expected-commit",
        "--observed-commit",
        "--expected-lock",
        "--observed-lock",
    ] {
        assert_eq!(report(&without(good_args(), flag)).outcome(), "unknown");
    }
}
#[test]
fn version_exact_rejects_newer_and_older() {
    for v in ["1.96.0", "1.94.9", "1.95.1", "1.100.0"] {
        let mut args = good_args();
        change(&mut args, "--rustc", v);
        assert_eq!(state(&report(&args), "rustc"), State::Incompatible);
    }
}
#[test]
fn numeric_order_not_lexicographic_minimum() {
    let mut args = good_args();
    change(&mut args, "--policy", "minimum");
    change(&mut args, "--rustc", "1.100.0");
    for (flag, id) in [
        ("--cache", 'd'),
        ("--authority", 'e'),
        ("--resources", 'f'),
        ("--trust", '1'),
    ] {
        change(
            &mut args,
            flag,
            &receipt_with(
                &commit(),
                &lock(),
                "1.100.0",
                "1.95.0",
                TARGET,
                &config(),
                id,
            ),
        );
    }
    assert_eq!(report(&args).outcome(), "preconditions_met");
    change(&mut args, "--required-rustc", "1.101.0");
    assert_eq!(state(&report(&args), "rustc"), State::Incompatible);
}
#[test]
fn cargo_version_independently_checked() {
    let mut args = good_args();
    change(&mut args, "--cargo", "1.94.0");
    let r = report(&args);
    assert_eq!(state(&r, "cargo"), State::Incompatible);
    assert_eq!(r.outcome(), "incompatible");
}
#[test]
fn unsupported_prerelease_channels_and_metadata_fail_closed() {
    for v in [
        "nightly",
        "stable",
        "beta",
        "1.95.0-nightly",
        "1.95.0-beta.1",
        "1.95.0+custom",
    ] {
        let mut args = good_args();
        change(&mut args, "--rustc", v);
        let r = report(&args);
        assert_eq!(state(&r, "rustc"), State::Unknown);
        assert_eq!(r.exit_code(), 1);
    }
}
#[test]
fn malformed_version_facts_rejected() {
    for v in [
        "1.95",
        "1.095.0",
        "1.95.0.1",
        "1.95.0-",
        "1.95.4294967296",
        "1.95.x",
        "+1.95.0",
        "1.95.0!!",
    ] {
        let mut args = good_args();
        change(&mut args, "--rustc", v);
        assert!(Invocation::parse(&args).is_err(), "{}", v);
    }
}
#[test]
fn unsupported_requirement_and_implicit_policy_rejected() {
    let mut args = good_args();
    change(&mut args, "--required-rustc", "1.95");
    assert!(Invocation::parse(&args).is_err());
    assert!(Invocation::parse(&without(good_args(), "--policy")).is_err());
}
#[test]
fn checkout_or_lock_mismatch_holds_even_with_bound_claims() {
    let mut args = good_args();
    change(&mut args, "--observed-commit", &"d".repeat(40));
    let r = report(&args);
    assert_eq!(state(&r, "checkout"), State::Incompatible);
    assert_eq!(state(&r, "authority"), State::Unknown);
    let mut args = good_args();
    change(&mut args, "--observed-lock", &"d".repeat(64));
    assert_eq!(state(&report(&args), "lockfile"), State::Incompatible);
}
#[test]
fn wrong_scope_receipt_detects_each_bound_dimension() {
    let commit_other = "9".repeat(40);
    let lock_other = "9".repeat(64);
    let config_other = "9".repeat(64);
    let c = commit();
    let l = lock();
    let f = config();
    let bad = [
        receipt_with(&commit_other, &l, "1.95.0", "1.95.0", TARGET, &f, 'd'),
        receipt_with(&c, &lock_other, "1.95.0", "1.95.0", TARGET, &f, 'd'),
        receipt_with(&c, &l, "1.95.1", "1.95.0", TARGET, &f, 'd'),
        receipt_with(&c, &l, "1.95.0", "1.95.1", TARGET, &f, 'd'),
        receipt_with(
            &c,
            &l,
            "1.95.0",
            "1.95.0",
            "aarch64-unknown-linux-gnu",
            &f,
            'd',
        ),
        receipt_with(&c, &l, "1.95.0", "1.95.0", TARGET, &config_other, 'd'),
    ];
    for value in bad {
        for (flag, check) in [
            ("--cache", "offline_locked_cache"),
            ("--authority", "authority"),
            ("--resources", "resources"),
            ("--trust", "dependency_trust"),
        ] {
            let mut args = good_args();
            change(&mut args, flag, &value);
            let r = report(&args);
            assert_eq!(state(&r, check), State::Incompatible);
            assert_eq!(r.outcome(), "incompatible");
        }
    }
}
#[test]
fn matching_new_lock_does_not_make_stale_receipt_ready() {
    let mut args = good_args();
    let new_lock = "d".repeat(64);
    change(&mut args, "--expected-lock", &new_lock);
    change(&mut args, "--observed-lock", &new_lock);
    let r = report(&args);
    assert_eq!(state(&r, "lockfile"), State::Satisfied);
    assert_eq!(state(&r, "offline_locked_cache"), State::Incompatible);
    assert_eq!(r.exit_code(), 1);
}
#[test]
fn denied_authority_insufficient_resources_and_unreviewed_trust_block() {
    for (flag, value, id) in [
        ("--authority", "denied", "authority"),
        ("--resources", "insufficient", "resources"),
        ("--trust", "unreviewed", "dependency_trust"),
    ] {
        let mut args = good_args();
        change(&mut args, flag, value);
        let r = report(&args);
        assert_eq!(r.outcome(), "blocked");
        assert_eq!(state(&r, id), State::Blocked);
    }
}
#[test]
fn blocked_precedes_incompatible_missing_unknown_without_hiding_per_check() {
    let mut args = good_args();
    change(&mut args, "--authority", "denied");
    change(&mut args, "--rustc", "1.94.0");
    change(&mut args, "--cargo", "missing");
    let r = report(&args);
    assert_eq!(r.outcome(), "blocked");
    assert_eq!(state(&r, "rustc"), State::Incompatible);
    assert_eq!(state(&r, "cargo"), State::Missing);
    assert_eq!(state(&r, "offline_locked_cache"), State::Unknown);
}
#[test]
fn cache_missing_and_lock_missing_hold() {
    let mut args = good_args();
    change(&mut args, "--cache", "missing");
    assert_eq!(
        state(&report(&args), "offline_locked_cache"),
        State::Missing
    );
    change(&mut args, "--observed-lock", "missing");
    assert_eq!(state(&report(&args), "lockfile"), State::Missing);
    assert_eq!(report(&args).outcome(), "missing");
}
#[test]
fn reject_bad_digest_and_bad_receipt_and_wrong_field_status() {
    for (flag, value) in [
        ("--observed-commit", "abcdef"),
        ("--observed-lock", "ABCDEF"),
        ("--config-sha", "unknown"),
        ("--cache", "verified"),
        ("--cache", "denied"),
        ("--authority", "approved"),
        ("--trust", "reviewed"),
        ("--resources", "confirmed"),
    ] {
        let mut args = good_args();
        change(&mut args, flag, value);
        assert!(Invocation::parse(&args).is_err());
    }
    let mut args = good_args();
    change(&mut args, "--observed-lock", &"0".repeat(64));
    assert!(Invocation::parse(&args).is_err());
    let mut args = good_args();
    change(&mut args, "--cache", &good_receipt('0'));
    assert!(Invocation::parse(&args).is_err());
}
#[test]
fn reject_duplicate_unknown_and_truncated_flags() {
    let mut args = without(good_args(), "--format");
    args.extend(["--rustc".to_owned(), "1.95.0".to_owned()]);
    assert!(Invocation::parse(&args).is_err());
    let mut args = without(good_args(), "--format");
    args.extend(["--execute".to_owned(), "yes".to_owned()]);
    assert!(Invocation::parse(&args).is_err());
    let mut args = good_args();
    args.pop();
    assert!(Invocation::parse(&args).is_err());
}
#[test]
fn reject_controls_non_ascii_oversize_and_unbounded_argument_count() {
    for value in ["x\n", "x y", "x\t", "目标", ""] {
        let mut args = good_args();
        change(&mut args, "--target", value);
        assert!(Invocation::parse(&args).is_err());
    }
    let mut args = good_args();
    change(&mut args, "--cache", &"a".repeat(513));
    assert!(Invocation::parse(&args).is_err());
    let mut args = good_args();
    args.extend(["--cache".to_owned(), "unknown".to_owned()]);
    assert!(Invocation::parse(&args).is_err());
}
#[test]
fn outputs_do_not_echo_digests_receipts_or_target() {
    let r = report(&good_args());
    for format in [Format::Json, Format::Text] {
        let out = r.render(format);
        assert!(!out.contains(&commit()));
        assert!(!out.contains(&lock()));
        assert!(!out.contains(&config()));
        assert!(!out.contains(TARGET));
        assert!(!out.contains(&good_receipt('d')));
    }
}
#[test]
fn deterministic_output_for_reordered_args() {
    let args = good_args();
    let reversed: Vec<String> = args
        .chunks_exact(2)
        .rev()
        .flat_map(|p| p.iter().cloned())
        .collect();
    let a = report(&args);
    let b = report(&reversed);
    assert_eq!(a, b);
    assert_eq!(a.render(Format::Json), b.render(Format::Json));
    assert_eq!(a.render(Format::Text), b.render(Format::Text));
}

#[test]
fn reserved_target_words_cannot_become_ready_with_structurally_matching_receipts() {
    // Original false-ready reproduction: the current target and all receipt
    // targets agree on a placeholder. Both must now be rejected centrally.
    for target in [
        "missing",
        "denied",
        "insufficient",
        "unreviewed",
        "MISSING",
        "unknown",
        "UnKnOwN",
        "DeNiEd",
        "INSUFFICIENT",
        "Unreviewed",
        "stable",
        "BETA",
        "nightly",
        "approved",
        "confirmed",
        "reviewed",
        "verified",
        "none",
        "NULL",
        "satisfied",
        "blocked",
        "incompatible",
        "not_run",
        "PRECONDITIONS_MET",
        "hold",
    ] {
        let mut args = good_args();
        change(&mut args, "--target", target);
        for (flag, id) in [
            ("--cache", 'd'),
            ("--authority", 'e'),
            ("--resources", 'f'),
            ("--trust", '1'),
        ] {
            change(
                &mut args,
                flag,
                &receipt_with(
                    &commit(),
                    &lock(),
                    "1.95.0",
                    "1.95.0",
                    target,
                    &config(),
                    id,
                ),
            );
        }
        assert!(
            Invocation::parse(&args).is_err(),
            "reserved invocation target accepted: {}",
            target
        );
    }
}

#[test]
fn reserved_target_words_rejected_inside_each_receipt_independently() {
    for target in [
        "missing",
        "denied",
        "insufficient",
        "unreviewed",
        "MISSING",
        "unknown",
        "Hold",
    ] {
        for flag in ["--cache", "--authority", "--resources", "--trust"] {
            let mut args = good_args();
            change(
                &mut args,
                flag,
                &receipt_with(
                    &commit(),
                    &lock(),
                    "1.95.0",
                    "1.95.0",
                    target,
                    &config(),
                    'd',
                ),
            );
            assert!(
                Invocation::parse(&args).is_err(),
                "reserved receipt target accepted: {} {}",
                target,
                flag
            );
        }
    }
}

#[test]
fn legitimate_normalized_target_triples_keep_matching_scope_behavior() {
    for target in [
        "x86_64-unknown-linux-gnu",
        "aarch64-unknown-linux-gnu",
        "x86_64-pc-windows-msvc",
        "wasm32-wasip1",
        "riscv64gc-unknown-linux-gnu",
        "thumbv7em-none-eabihf",
    ] {
        let mut args = good_args();
        change(&mut args, "--target", target);
        for (flag, id) in [
            ("--cache", 'd'),
            ("--authority", 'e'),
            ("--resources", 'f'),
            ("--trust", '1'),
        ] {
            change(
                &mut args,
                flag,
                &receipt_with(
                    &commit(),
                    &lock(),
                    "1.95.0",
                    "1.95.0",
                    target,
                    &config(),
                    id,
                ),
            );
        }
        assert_eq!(report(&args).outcome(), "preconditions_met");
    }
}

#[test]
fn single_word_targets_are_invalid_even_with_matching_scoped_receipts() {
    for target in [
        "true", "false", "TRUE", "custom", "local", "unknown", "x86_64", "wasm32", "avr",
        "foo_bar", "json",
    ] {
        let mut args = good_args();
        change(&mut args, "--target", target);
        for (flag, id) in [
            ("--cache", 'd'),
            ("--authority", 'e'),
            ("--resources", 'f'),
            ("--trust", '1'),
        ] {
            change(
                &mut args,
                flag,
                &receipt_with(
                    &commit(),
                    &lock(),
                    "1.95.0",
                    "1.95.0",
                    target,
                    &config(),
                    id,
                ),
            );
        }
        assert!(
            Invocation::parse(&args).is_err(),
            "single-word target accepted: {}",
            target
        );
    }
}

#[test]
fn empty_hyphen_or_underscore_components_and_spec_paths_fail_closed() {
    let invalid = [
        "x86_64--unknown-linux-gnu",
        "-x86_64-linux",
        "x86_64-linux-",
        "x86__64-linux",
        "_x86_64-linux",
        "x86_64_-linux",
        "x86_64-_linux",
        "x86_64-linux_",
        "a--b",
        "a-b__c",
        "a_-b",
        "a-_b",
        "-",
        "--",
        "a-b.json",
        "./a-b.json",
        "C:\\rust\\a-b.json",
        "a/b-c",
        "a.b-c",
    ];
    for target in invalid {
        let mut args = good_args();
        change(&mut args, "--target", target);
        for (flag, id) in [
            ("--cache", 'd'),
            ("--authority", 'e'),
            ("--resources", 'f'),
            ("--trust", '1'),
        ] {
            change(
                &mut args,
                flag,
                &receipt_with(
                    &commit(),
                    &lock(),
                    "1.95.0",
                    "1.95.0",
                    target,
                    &config(),
                    id,
                ),
            );
        }
        assert!(
            Invocation::parse(&args).is_err(),
            "malformed target accepted: {}",
            target
        );
    }
}

#[test]
fn malformed_target_syntax_rejected_in_every_receipt_even_for_valid_current_target() {
    for target in [
        "true",
        "false",
        "custom",
        "x86_64",
        "x86_64--linux",
        "x86__64-linux",
        "x86_64-linux-",
        "_x86_64-linux",
        "a-b.json",
        "a/b-c",
    ] {
        for flag in ["--cache", "--authority", "--resources", "--trust"] {
            let mut args = good_args();
            change(
                &mut args,
                flag,
                &receipt_with(
                    &commit(),
                    &lock(),
                    "1.95.0",
                    "1.95.0",
                    target,
                    &config(),
                    'd',
                ),
            );
            assert!(
                Invocation::parse(&args).is_err(),
                "invalid receipt target accepted: {} {}",
                target,
                flag
            );
        }
    }
}

#[test]
fn normalized_double_and_multi_token_targets_remain_valid_declarations_only() {
    for target in [
        "avr-none",
        "wasm32-wasip1",
        "x86_64-unknown-linux-gnu",
        "aarch64-apple-darwin",
        "x86_64-pc-windows-msvc",
        "thumbv7em-none-eabihf",
        "riscv64gc-unknown-linux-gnu",
    ] {
        let mut args = good_args();
        change(&mut args, "--target", target);
        for (flag, id) in [
            ("--cache", 'd'),
            ("--authority", 'e'),
            ("--resources", 'f'),
            ("--trust", '1'),
        ] {
            change(
                &mut args,
                flag,
                &receipt_with(
                    &commit(),
                    &lock(),
                    "1.95.0",
                    "1.95.0",
                    target,
                    &config(),
                    id,
                ),
            );
        }
        let r = report(&args);
        assert_eq!(r.outcome(), "preconditions_met");
        assert!(r
            .render(Format::Json)
            .contains("\"evidence\":\"caller_declared_unverified\""));
    }
}
