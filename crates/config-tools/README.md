# rsutil-config

Environment-variable parsing and validation helpers. Error messages identify the setting but never retain or print its raw value.

## Install

~~~toml
[dependencies]
rsutil-config = "0.2"
~~~

## Public API

`required_var(name)` reads a required Unicode variable; `optional_var(name)` returns `None` if absent. `parse_var::<T>(name)` parses a required variable through `FromStr`. `parse_bool(name, value)` accepts true/false, 1/0, yes/no, on/off (case-insensitive, trimmed). `parse_port(name, value)` accepts 1..=65535. `parse_duration(name, value)` parses ns/us/ms/s/m/h/d components, including compound values such as `1h30m`, with exact nanosecond precision. `validate_non_empty(name, value)` rejects whitespace-only values. `validate_existing_file(name, path)` and `validate_existing_directory(name, path)` check filesystem type.

`ConfigError` has public `name` and `kind` fields. `ConfigErrorKind` variants: `Missing`, `NotUnicode`, `InvalidValue`.

## Usage

~~~rust
use rsutil_config::{parse_bool, parse_duration, parse_port, required_var, validate_non_empty};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let endpoint = required_var("SERVICE_ENDPOINT")?;
    validate_non_empty("SERVICE_ENDPOINT", &endpoint)?;
    let port = parse_port("SERVICE_PORT", "8443")?;
    let enabled = parse_bool("FEATURE_ENABLED", "yes")?;
    let timeout = parse_duration("REQUEST_TIMEOUT", "1m30s")?;
    println!("{endpoint}:{port}, enabled={enabled}, timeout={timeout:?}");
    Ok(())
}
~~~

`parse_bool`, `parse_port`, and `parse_duration` parse supplied strings; they do not read environment themselves. Use `parse_var` for `FromStr` types.

## Errors and recovery

| Kind | Meaning | Recovery |
| --- | --- | --- |
| `Missing` | Required variable absent. | Define it or use `optional_var` if absence is valid. |
| `NotUnicode` | OS value is not valid Unicode. | Avoid assuming text; normalize at process boundary. |
| `InvalidValue` | Parsing or validation failed. | Check format, range, path existence, and expected file/directory type. |

Raw values are intentionally excluded from `Display`. Log the setting name and kind, not secrets or the full environment.
