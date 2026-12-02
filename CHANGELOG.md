# Changelog

Notable workspace and crate changes are documented here. Each crate is independently versioned. The project follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [Unreleased]

### Added

- Add exact SI/IEC byte-count parsing to rsutil-bytes, with fractional-byte validation and explicit unit/overflow errors.
- Add compound human-readable duration parsing to rsutil-config, with exact nanosecond precision and no additional dependencies.
- Complete crate-level README documentation for all eleven packages: purpose, installation, public API, examples, errors, recovery, and limitations.
- A manual release matrix connecting full/selected dispatch inputs to concrete package, version, and tag targets.
- Independent publication jobs with per-crate outcomes and non-cancelling matrix behavior.

### Changed

- Connected the existing release target selector to the manual workflow so full and selected modes publish their requested packages after preflight.
- Kept tag-triggered publication as a one-crate path and aligned the release policy, root documentation, crate catalogue, and development guidance.
- Validated immutable release tags against the exact main commit before creating GitHub Releases.
- Prepared independent SemVer updates for rsutil-bytes (0.2.0), rsutil-config (0.2.0), and rsutil-runner (0.2.0), plus a compatible patch release for rsutil-redact (0.1.1).

### Fixed

- rsutil-runner: output capture now retries a pipe read interrupted by a signal instead of failing the run with `OutputRead`.
- rsutil-runner: `Runner::run` no longer waits indefinitely for processes started by the child that inherited the output pipes. Output readers are now bounded process-wide; once 64 readers are still active, new runs fail before spawning a child until reader capacity becomes available. Reader-thread creation failures are reported and the direct child is terminated.
- rsutil-runner: inherited-pipe integration tests now use the Rust test executable as a portable process helper, so the timeout, descendant-drain, and large-output scenarios run on Linux, macOS, and Windows.
- rsutil-redact: `Redactor::redact` now removes overlapping secret matches completely and does not let short secrets corrupt markers already inserted.
