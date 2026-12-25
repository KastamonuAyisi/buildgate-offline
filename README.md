# BuildGate

A dependency-free Rust CLI for reviewing **caller-declared** build preconditions.
It turns version requirements, checkout and lockfile identifiers, and scoped
evidence into a deterministic checklist before an operator considers a Rust
build attempt.

**BuildGate does not build, test, install, inspect a machine, or verify evidence.**
It cannot authenticate a target or receipt, authorize a build, grant permission
or certify safety. Never use the report or exit code to dispatch execution.
Every report records `evidence: caller_declared_unverified`,
`build_executed: false` and `test_status: not_run`.

## Build and test

The manifest requires Rust 1.95. The tested source baseline is Rust/Cargo 1.95.0
on Linux x86_64; other versions and operating systems are not verified.
After reviewing the source, with the verified toolchain already installed:

```sh
cargo test --offline --locked
cargo fmt --all -- --check
cargo clippy --offline --locked --all-targets -- -D warnings
cargo build --offline --locked
```

Run `target/debug/buildgate --help` for the argument list. The manifest disables
crates.io publication.

## Example

The following Bash example uses a synthetic digest. These declarations do not
prove anything about the actual machine.

```sh
D=$(printf 'c%.0s' {1..64})
./target/debug/buildgate \
  --required-rustc 1.95.0 --required-cargo 1.95.0 --policy exact \
  --target x86_64-unknown-linux-gnu --config-sha "$D" \
  --rustc missing --cargo missing --format text
```

The result is `missing` (exit 1), with the other six checks unknown.
Output defaults to deterministic JSON (schema 1); `--format text` returns a
human-readable checklist.

## Evidence contract

| Input | Meaning |
| --- | --- |
| `--required-rustc`, `--required-cargo`, `--policy` | Three-part stable numeric versions; one policy, `exact` or `minimum`, applies to both tools. |
| `--rustc`, `--cargo` | Observed stable numeric versions, `missing`, or `unknown`. Supported channel or suffix forms are unknown rather than a stable match. |
| `--expected-commit`, `--observed-commit` | Nonzero 40- or 64-character lowercase hex checkout identifiers. |
| `--expected-lock`, `--observed-lock` | Nonzero 64-character lowercase hex lockfile SHA-256 identifiers. |
| `--target`, `--config-sha` | Syntactic built-in-style target and nonzero lowercase hexadecimal SHA-256 identifier for the exact reviewed build configuration. |
| `--cache`, `--authority`, `--resources`, `--trust` | Four caller-declared scoped receipts described below. |

Each receipt has this format:

```text
commit:lock_sha:rustc:cargo:target:config_sha:receipt_sha
```

These identifiers are declarations, not verified cryptographic evidence.
The scope must match the declared checkout, lockfile, actual tool versions,
target and configuration. Each field represents one claim:

- **Cache:** the complete locked offline dependency/source set is present
  (otherwise `missing` or `unknown`).
- **Authority:** permission exists for this exact attempt (`denied` or
  `unknown` otherwise).
- **Resources:** resources were measured and are sufficient (`insufficient`
  or `unknown` otherwise).
- **Trust:** executable build inputs, including scripts and procedural macros,
  were reviewed (`unreviewed` or `unknown` otherwise).

Omitted optional facts are unknown. Versions are compared numerically;
unsupported requirements and malformed inputs are invalid.
Targets use up to 80 ASCII bytes, at least two nonempty hyphen-separated
tokens, and single internal underscore separators. For example,
`x86_64-unknown-linux-gnu`, `wasm32-wasip1`, `avr-none`.
Single-word placeholders and custom target JSON/spec paths are unsupported.
Syntactic acceptance does not establish that a target exists or is installed.

| Exit | Meaning |
| --- | --- |
| 0 | `preconditions_met`: only the eight caller-declared checks agree. Help also returns 0. Never use exit 0 to dispatch execution. |
| 1 | HOLD: blocked, incompatible, missing or unknown facts. |
| 2 | Invalid CLI input; fixed diagnostic on stderr when writable. |
| 3 | Output could not be delivered; fixed diagnostic on stderr when writable. Discard any partial report. |

A closed pipe or full output destination returns 3 rather than a panic or readiness success. A closed stderr cannot replace the failure status.

Overall precedence: blocked > incompatible > missing > unknown >
preconditions_met. See `tests/readiness.rs` for complete synthetic declarations.

## Privacy and limits

The CLI consumes at most 16 named flag/value pairs with values bounded to
512 printable non-whitespace ASCII bytes. It rejects duplicates, reads no
configuration or project files, launches no subprocesses and makes no network
requests. Reports omit raw inputs, timestamps and receipt identifiers.
CLI arguments may remain visible to local process observers or shell history;
do not enter credentials, secrets, raw logs or sensitive values.

BuildGate cannot infer rustup overrides, checkout cleanliness, dependency
graphs, cache completeness, installed targets, feature-specific compatibility
or safety. Matching declarations can be mistaken or fabricated. Review the
actual toolchain provenance, scope, resources, dependencies, lockfile and
authorization separately. A real build can fail or execute dangerous scripts
despite matching declarations. A report is not a security certificate,
permission, dispatch token, real test result or proof of origin.

## License

MIT. See [LICENSE](LICENSE).
