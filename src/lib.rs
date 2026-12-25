//! BuildGate evaluates only explicit, caller-declared evidence. It neither
//! validates the real environment nor invokes tools. A positive result is
//! solely a precondition label for a human-reviewed future attempt.
use std::collections::BTreeMap;

const MAX_ARGS: usize = 32;
const MAX_TOKEN: usize = 512;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Version(u32, u32, u32);

impl Version {
    fn parse(s: &str) -> Option<Self> {
        fn part(s: &str) -> Option<u32> {
            if s.is_empty()
                || (s.len() > 1 && s.starts_with('0'))
                || !s.bytes().all(|b| b.is_ascii_digit())
            {
                return None;
            }
            s.parse().ok()
        }
        let mut parts = s.split('.');
        let result = Self(
            part(parts.next()?)?,
            part(parts.next()?)?,
            part(parts.next()?)?,
        );
        if parts.next().is_some() {
            None
        } else {
            Some(result)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum VersionFact {
    Stable(Version),
    Missing,
    Unknown,
    Unsupported,
}

fn version_fact(s: &str) -> Result<VersionFact, &'static str> {
    match s {
        "missing" => return Ok(VersionFact::Missing),
        "unknown" => return Ok(VersionFact::Unknown),
        "stable" | "nightly" | "beta" => return Ok(VersionFact::Unsupported),
        _ => {}
    }
    if let Some(v) = Version::parse(s) {
        return Ok(VersionFact::Stable(v));
    }
    // We intentionally do not implement prerelease/build-metadata ordering.
    // Recognize a bounded SemVer-like suffix as unsupported, not as stable.
    let base_end = s.find(['-', '+']);
    if let Some(i) = base_end {
        let suffix = &s[i + 1..];
        let valid_suffix = !suffix.is_empty()
            && suffix
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'+'));
        if Version::parse(&s[..i]).is_some() && valid_suffix {
            return Ok(VersionFact::Unsupported);
        }
    }
    Err("invalid version fact: supply X.Y.Z, missing, unknown, or a channel")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Policy {
    Exact,
    Minimum,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Json,
    Text,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Satisfied,
    Missing,
    Unknown,
    Incompatible,
    Blocked,
}
impl State {
    fn name(self) -> &'static str {
        match self {
            Self::Satisfied => "satisfied",
            Self::Missing => "missing",
            Self::Unknown => "unknown",
            Self::Incompatible => "incompatible",
            Self::Blocked => "blocked",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Check {
    id: &'static str,
    state: State,
    reason: &'static str,
    next: &'static str,
}
impl Check {
    pub fn id(&self) -> &'static str {
        self.id
    }
    pub fn state(&self) -> State {
        self.state
    }
    pub fn reason(&self) -> &'static str {
        self.reason
    }
    pub fn next(&self) -> &'static str {
        self.next
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    checks: Vec<Check>,
}
impl Report {
    pub fn checks(&self) -> &[Check] {
        &self.checks
    }
    pub fn outcome(&self) -> &'static str {
        for state in [
            State::Blocked,
            State::Incompatible,
            State::Missing,
            State::Unknown,
        ] {
            if self.checks.iter().any(|check| check.state == state) {
                return state.name();
            }
        }
        "preconditions_met"
    }
    pub fn exit_code(&self) -> u8 {
        if self.outcome() == "preconditions_met" {
            0
        } else {
            1
        }
    }
    pub fn render(&self, format: Format) -> String {
        // Every interpolated report field is a fixed constant, never input.
        // This makes the JSON output deterministic and avoids exposing caller data.
        match format {
            Format::Json => {
                let body =
                    self.checks
                        .iter()
                        .map(|c| {
                            format!(
                    "{{\"id\":\"{}\",\"state\":\"{}\",\"reason\":\"{}\",\"next\":\"{}\"}}",
                    c.id, c.state.name(), c.reason, c.next
                )
                        })
                        .collect::<Vec<_>>()
                        .join(",");
                format!("{{\"schema\":1,\"outcome\":\"{}\",\"evidence\":\"caller_declared_unverified\",\"build_executed\":false,\"test_status\":\"not_run\",\"checks\":[{}]}}\n", self.outcome(), body)
            }
            Format::Text => {
                let mut out = format!("BuildGate: {}\nEvidence: caller declared, unverified.\nBuild executed: no. Tests: not run.\n", self.outcome());
                for c in &self.checks {
                    out.push_str(&format!(
                        "- {}: {} ({}) — {}\n",
                        c.id,
                        c.state.name(),
                        c.reason,
                        c.next
                    ));
                }
                out
            }
        }
    }
}

fn check(id: &'static str, state: State, reason: &'static str, next: &'static str) -> Check {
    Check {
        id,
        state,
        reason,
        next,
    }
}

fn version_check(id: &'static str, fact: VersionFact, required: Version, policy: Policy) -> Check {
    match fact {
        VersionFact::Missing => check(
            id,
            State::Missing,
            "tool_reported_missing",
            "Use an authorized environment with the required installed tool",
        ),
        VersionFact::Unknown => check(
            id,
            State::Unknown,
            "version_not_declared",
            "Obtain a verified version observation",
        ),
        VersionFact::Unsupported => check(
            id,
            State::Unknown,
            "channel_or_prerelease_unresolved",
            "Verify the exact stable version and project policy",
        ),
        VersionFact::Stable(v) => {
            let ok = match policy {
                Policy::Exact => v == required,
                Policy::Minimum => v >= required,
            };
            if ok {
                check(
                    id,
                    State::Satisfied,
                    "declared_stable_version_matches",
                    "Verify the observation before attempting a build",
                )
            } else {
                check(
                    id,
                    State::Incompatible,
                    "version_policy_mismatch",
                    "Use a compatible installed toolchain with authorization",
                )
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum DigestFact {
    Known(String),
    Missing,
    Unknown,
}
fn valid_digest(s: &str, allowed: &[usize]) -> bool {
    allowed.contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        && s.bytes().any(|b| b != b'0')
}
fn digest(s: &str, lengths: &[usize]) -> Result<DigestFact, &'static str> {
    match s {
        "missing" => Ok(DigestFact::Missing),
        "unknown" => Ok(DigestFact::Unknown),
        _ if valid_digest(s, lengths) => Ok(DigestFact::Known(s.to_owned())),
        _ => Err("invalid digest fact: expected nonzero lowercase hex, missing, or unknown"),
    }
}
fn digest_check(id: &'static str, expected: &DigestFact, observed: &DigestFact) -> Check {
    match (expected, observed) {
        (DigestFact::Known(a), DigestFact::Known(b)) if a == b => check(
            id,
            State::Satisfied,
            "declared_digests_match",
            "Verify these digests before attempting a build",
        ),
        (DigestFact::Known(_), DigestFact::Known(_)) => check(
            id,
            State::Incompatible,
            "digest_mismatch",
            "Resolve the revision or lockfile mismatch without modifying it",
        ),
        (_, DigestFact::Missing) => check(
            id,
            State::Missing,
            "artifact_reported_missing",
            "Obtain the required artifact from an authorized source",
        ),
        (DigestFact::Missing, _) => check(
            id,
            State::Missing,
            "expected_artifact_missing",
            "Resolve the required artifact before proceeding",
        ),
        _ => check(
            id,
            State::Unknown,
            "digest_not_established",
            "Obtain expected and observed digest evidence",
        ),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Scope {
    commit: String,
    lock: String,
    rustc: Version,
    cargo: Version,
    target: String,
    config: String,
}
#[derive(Debug, Clone, PartialEq, Eq)]
enum Evidence {
    Unknown,
    Missing,
    Denied,
    Insufficient,
    Unreviewed,
    Bound(Scope),
}

// Reserved words cannot be used as target identities, even when a caller
// constructs matching receipts. Apply the same validation to the invocation
// target and every receipt target. A syntactically normalized target is still
// caller-declared; BuildGate does not verify installed/registered targets.
const RESERVED_TARGETS: &[&str] = &[
    "unknown",
    "missing",
    "denied",
    "insufficient",
    "unreviewed",
    "stable",
    "beta",
    "nightly",
    "approved",
    "confirmed",
    "reviewed",
    "verified",
    "none",
    "null",
    "satisfied",
    "blocked",
    "incompatible",
    "not_run",
    "preconditions_met",
    "hold",
];

fn valid_target(s: &str) -> bool {
    // Built-in-style target identifiers must contain at least two nonempty
    // hyphen-delimited tokens. Underscores are permitted only between
    // nonempty alphanumeric token components (e.g. x86_64).
    // A normalized string is not proof of a real Rust target or installation;
    // arbitrary custom target specs and single words are unsupported.
    fn token_valid(token: &str) -> bool {
        token
            .split('_')
            .all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_alphanumeric()))
    }
    (1..=80).contains(&s.len())
        && s.contains('-')
        && s.split('-').all(token_valid)
        && !RESERVED_TARGETS
            .iter()
            .any(|word| s.eq_ignore_ascii_case(word))
}

fn evidence(s: &str, field: &str) -> Result<Evidence, &'static str> {
    match (field, s) {
        (_, "unknown") => return Ok(Evidence::Unknown),
        ("cache", "missing") => return Ok(Evidence::Missing),
        ("authority", "denied") => return Ok(Evidence::Denied),
        ("resources", "insufficient") => return Ok(Evidence::Insufficient),
        ("trust", "unreviewed") => return Ok(Evidence::Unreviewed),
        _ => {}
    }
    // A receipt is an explicit caller declaration bound to all relevant inputs.
    // The final SHA identifies a caller-supplied evidence record; BuildGate
    // does not read, validate, authenticate, or store that record.
    let parts: Vec<&str> = s.split(':').collect();
    if parts.len() != 7
        || !valid_digest(parts[0], &[40, 64])
        || !valid_digest(parts[1], &[64])
        || !valid_target(parts[4])
        || !valid_digest(parts[5], &[64])
        || !valid_digest(parts[6], &[64])
    {
        return Err("invalid scoped evidence: see required seven-part receipt syntax");
    }
    let rustc = Version::parse(parts[2]).ok_or("receipt Rust version must be stable X.Y.Z")?;
    let cargo = Version::parse(parts[3]).ok_or("receipt Cargo version must be stable X.Y.Z")?;
    Ok(Evidence::Bound(Scope {
        commit: parts[0].to_owned(),
        lock: parts[1].to_owned(),
        rustc,
        cargo,
        target: parts[4].to_owned(),
        config: parts[5].to_owned(),
    }))
}

fn evidence_check(id: &'static str, claim: &Evidence, current: Option<&Scope>) -> Check {
    match claim {
        Evidence::Unknown => check(
            id,
            State::Unknown,
            "scoped_receipt_not_declared",
            "Obtain a scoped evidence receipt and independent verification",
        ),
        Evidence::Missing => check(
            id,
            State::Missing,
            "offline_cache_reported_missing",
            "Use an authorized environment with the complete offline locked cache",
        ),
        Evidence::Denied => check(
            id,
            State::Blocked,
            "authority_denied",
            "Stop and respect the access decision",
        ),
        Evidence::Insufficient => check(
            id,
            State::Blocked,
            "resources_insufficient",
            "Wait for a permitted environment with adequate resources",
        ),
        Evidence::Unreviewed => check(
            id,
            State::Blocked,
            "dependency_or_build_script_trust_unreviewed",
            "Review dependencies and build scripts before executing them",
        ),
        Evidence::Bound(scope) => match current {
            None => check(
                id,
                State::Unknown,
                "current_scope_not_established",
                "Resolve version and artifact evidence before relying on this receipt",
            ),
            Some(expected) if expected != scope => check(
                id,
                State::Incompatible,
                "receipt_scope_mismatch",
                "Obtain a receipt scoped to the exact current build inputs",
            ),
            Some(_) => check(
                id,
                State::Satisfied,
                "declared_receipt_scope_matches",
                "Independently verify the receipt before any execution",
            ),
        },
    }
}

pub struct Invocation {
    required_rustc: Version,
    required_cargo: Version,
    policy: Policy,
    rustc: VersionFact,
    cargo: VersionFact,
    target: String,
    config: String,
    expected_commit: DigestFact,
    observed_commit: DigestFact,
    expected_lock: DigestFact,
    observed_lock: DigestFact,
    cache: Evidence,
    authority: Evidence,
    resources: Evidence,
    trust: Evidence,
    pub format: Format,
}

const ALLOWED: &[&str] = &[
    "--required-rustc",
    "--required-cargo",
    "--policy",
    "--rustc",
    "--cargo",
    "--target",
    "--config-sha",
    "--expected-commit",
    "--observed-commit",
    "--expected-lock",
    "--observed-lock",
    "--cache",
    "--authority",
    "--resources",
    "--trust",
    "--format",
];

impl Invocation {
    pub fn parse(args: &[String]) -> Result<Self, &'static str> {
        if args.len() > MAX_ARGS || !args.len().is_multiple_of(2) {
            return Err("expected at most sixteen named flag/value pairs");
        }
        let mut map = BTreeMap::<&str, &str>::new();
        for pair in args.chunks_exact(2) {
            let (key, value) = (pair[0].as_str(), pair[1].as_str());
            if !ALLOWED.contains(&key) {
                return Err("unknown flag");
            }
            if value.is_empty()
                || value.len() > MAX_TOKEN
                || !value.bytes().all(|b| (0x21..=0x7e).contains(&b))
            {
                return Err("empty, oversized, whitespace, control, or non-ASCII argument");
            }
            if map.insert(key, value).is_some() {
                return Err("duplicate flag");
            }
        }
        let get = |k: &str| -> &str { map.get(k).copied().unwrap_or("unknown") };
        let required_rustc = Version::parse(get("--required-rustc"))
            .ok_or("required Rust version must be stable X.Y.Z")?;
        let required_cargo = Version::parse(get("--required-cargo"))
            .ok_or("required Cargo version must be stable X.Y.Z")?;
        let policy = match get("--policy") {
            "exact" => Policy::Exact,
            "minimum" => Policy::Minimum,
            _ => return Err("policy must be explicitly exact or minimum"),
        };
        let target = get("--target");
        if !valid_target(target) {
            return Err("an explicit normalized non-reserved target is required (two or more hyphen-separated tokens)");
        }
        let config = get("--config-sha");
        if !valid_digest(config, &[64]) {
            return Err("an explicit nonzero configuration SHA-256 is required");
        }
        let format = match map.get("--format").copied().unwrap_or("json") {
            "json" => Format::Json,
            "text" => Format::Text,
            _ => return Err("format must be json or text"),
        };
        Ok(Self {
            required_rustc,
            required_cargo,
            policy,
            format,
            rustc: version_fact(get("--rustc"))?,
            cargo: version_fact(get("--cargo"))?,
            target: target.to_owned(),
            config: config.to_owned(),
            expected_commit: digest(get("--expected-commit"), &[40, 64])?,
            observed_commit: digest(get("--observed-commit"), &[40, 64])?,
            expected_lock: digest(get("--expected-lock"), &[64])?,
            observed_lock: digest(get("--observed-lock"), &[64])?,
            cache: evidence(get("--cache"), "cache")?,
            authority: evidence(get("--authority"), "authority")?,
            resources: evidence(get("--resources"), "resources")?,
            trust: evidence(get("--trust"), "trust")?,
        })
    }

    pub fn evaluate(&self) -> Report {
        let mut checks = vec![
            version_check("rustc", self.rustc, self.required_rustc, self.policy),
            version_check("cargo", self.cargo, self.required_cargo, self.policy),
            digest_check("checkout", &self.expected_commit, &self.observed_commit),
            digest_check("lockfile", &self.expected_lock, &self.observed_lock),
        ];
        let scope = if checks.iter().all(|c| c.state == State::Satisfied) {
            match (
                &self.observed_commit,
                &self.observed_lock,
                self.rustc,
                self.cargo,
            ) {
                (
                    DigestFact::Known(commit),
                    DigestFact::Known(lock),
                    VersionFact::Stable(rustc),
                    VersionFact::Stable(cargo),
                ) => Some(Scope {
                    commit: commit.clone(),
                    lock: lock.clone(),
                    rustc,
                    cargo,
                    target: self.target.clone(),
                    config: self.config.clone(),
                }),
                _ => None,
            }
        } else {
            None
        };
        // Fixed order and no user-supplied text in output.
        checks.push(evidence_check(
            "offline_locked_cache",
            &self.cache,
            scope.as_ref(),
        ));
        checks.push(evidence_check("authority", &self.authority, scope.as_ref()));
        checks.push(evidence_check("resources", &self.resources, scope.as_ref()));
        checks.push(evidence_check(
            "dependency_trust",
            &self.trust,
            scope.as_ref(),
        ));
        Report { checks }
    }
}

pub const HELP: &str = "BuildGate 0.1.3 — caller-declared offline Rust preconditions only
Usage: buildgate --required-rustc X.Y.Z --required-cargo X.Y.Z
  --policy exact|minimum --target BUILTIN-STYLE-TARGET --config-sha SHA256 [facts]
Facts (omitted = unknown):
  --rustc X.Y.Z|missing|unknown     --cargo X.Y.Z|missing|unknown
  --expected-commit HEX            --observed-commit HEX|missing|unknown
  --expected-lock SHA256           --observed-lock SHA256|missing|unknown
  --cache RECEIPT|missing|unknown
  --authority RECEIPT|denied|unknown
  --resources RECEIPT|insufficient|unknown
  --trust RECEIPT|unreviewed|unknown
  --format json|text (default json)
Each receipt is commit:lock_sha:rustc:cargo:target:config_sha:receipt_sha
Target syntax requires at least two nonempty hyphen-delimited tokens; custom specs unsupported.
A receipt is caller-declared and unverified, not an authorization token.
PRECONDITIONS_MET is not a build or test result, nor permission to execute.
Exit: 0 preconditions_met (or help, never dispatch); 1 HOLD; 2 malformed arguments; 3 output failure.
No network, files, secrets, tool invocation, or installs by BuildGate.
";
