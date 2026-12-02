# Crates

Eleven independently versioned Cargo packages make up rust-utils. Package names use the rsutil- namespace; source directories use descriptive names.

| Package | Source directory | Responsibility | API guide |
| --- | --- | --- | --- |
| rsutil-artifact | artifact-guard | SHA-256, Ed25519, SemVer | [README](artifact-guard/README.md) |
| rsutil-bytes | byte-tools | Bounded binary reads, byte formatting, exact SI/IEC parsing | [README](byte-tools/README.md) |
| rsutil-runner | cmd-runner | Controlled child processes, timeouts, bounded output readers | [README](cmd-runner/README.md) |
| rsutil-config | config-tools | Environment parsing, compound durations, validation | [README](config-tools/README.md) |
| rsutil-clip | crossclip | Desktop text clipboard | [README](crossclip/README.md) |
| rsutil-fs | fs-guard | Atomic writes, bounded reads, path validation | [README](fs-guard/README.md) |
| rsutil-lock | process-lock | Cross-process advisory locks | [README](process-lock/README.md) |
| rsutil-redact | redact-kit | Secret wrappers and overlap-safe redaction | [README](redact-kit/README.md) |
| rsutil-retry | retry-kit | Retry policies and backoff | [README](retry-kit/README.md) |
| rsutil-shutdown | shutdown-kit | Cooperative shutdown | [README](shutdown-kit/README.md) |
| rsutil-system | system-info | System information snapshots | [README](system-info/README.md) |

Each crate README is its quick-start and API guide: installation, public entry points, error categories, examples, and known limitations.

## Adding a crate

Confirm the functionality is reusable and not already served well by an established dependency. Follow [crate design guidelines](../docs/CRATE_GUIDELINES.md), add tests and a complete README, then update the workspace, catalogue, roadmap, and changelog. Do not add placeholder packages.
