# rust-utils

**Small, dependable Rust crates for problems worth solving twice.**

[![CI](https://github.com/Vider06/rust-utils/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/Vider06/rust-utils/actions/workflows/ci.yml)
[![Security](https://github.com/Vider06/rust-utils/actions/workflows/codeql.yml/badge.svg?branch=main)](https://github.com/Vider06/rust-utils/actions/workflows/codeql.yml)
[![License: Apache-2.0](https://img.shields.io/badge/license-Apache--2.0-blue.svg)](LICENSE)

rust-utils is a collection of focused, reusable Rust libraries. Each crate has one responsibility, a standalone public API, and an independent version/release lifecycle.

## Crates

| Package | Purpose |
| --- | --- |
| [rsutil-artifact](crates/artifact-guard/README.md) | SHA-256, Ed25519, and SemVer verification |
| [rsutil-bytes](crates/byte-tools/README.md) | Bounded binary reads, byte formatting, and exact SI/IEC parsing |
| [rsutil-runner](crates/cmd-runner/README.md) | Controlled child-process execution with bounded output readers |
| [rsutil-config](crates/config-tools/README.md) | Environment parsing, compound duration parsing, and validation |
| [rsutil-clip](crates/crossclip/README.md) | Cross-platform text clipboard |
| [rsutil-fs](crates/fs-guard/README.md) | Atomic writes, bounded reads, path validation |
| [rsutil-lock](crates/process-lock/README.md) | Cross-process advisory locks |
| [rsutil-redact](crates/redact-kit/README.md) | Secret wrappers and overlapping-match-safe redaction |
| [rsutil-retry](crates/retry-kit/README.md) | Retry policies, backoff, jitter, deadlines |
| [rsutil-shutdown](crates/shutdown-kit/README.md) | Cooperative shutdown |
| [rsutil-system](crates/system-info/README.md) | OS, host, CPU, and memory snapshots |

## Requirements and getting started

Rust 1.95 or newer and Cargo are required. Clipboard use also needs a live desktop session and native clipboard backend.

~~~bash
git clone https://github.com/Vider06/rust-utils.git
cd rust-utils
cargo test --workspace --all-targets --all-features
~~~

Add only the package you need:

~~~toml
[dependencies]
rsutil-bytes = "0.2"
~~~

Each crate README documents its exact public API, examples, errors, recovery guidance, and limitations.

## Development and policies

Read [CONTRIBUTING.md](CONTRIBUTING.md) before contributing. See [accessibility](ACCESSIBILITY.md), [development and CI](docs/DEVELOPMENT.md), [architecture](docs/ARCHITECTURE.md), [crate guidelines](docs/CRATE_GUIDELINES.md), [crate catalogue](crates/README.md), [release policy](docs/RELEASE_POLICY.md), [roadmap](ROADMAP.md), and [changelog](CHANGELOG.md).

## Security and license

Report vulnerabilities privately as described in [SECURITY.md](SECURITY.md). Licensed under [Apache-2.0](LICENSE).
