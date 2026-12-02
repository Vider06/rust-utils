# rsutil-redact

Literal replacement of explicitly registered secret strings and a wrapper whose Debug output never reveals its contents.

## Install

~~~toml
[dependencies]
rsutil-redact = "0.1"
~~~

## Public API

`Secret::new(value)` wraps a value; `expose(&self)` borrows it; `into_inner(self)` consumes the wrapper. Debug for `Secret<T>` prints exactly `Secret([REDACTED])`. `Redactor::new()` creates an empty redactor; `register_secret(secret)` registers a unique non-empty string; `with_secret(secret)` is the builder form; `redact(input)` replaces every literal occurrence with `[REDACTED]`; `secret_count()` returns the number of registered strings.

## Usage

~~~rust
use rsutil_redact::{Redactor, Secret};

fn main() {
    let token = Secret::new(String::from("token-value"));
    let redactor = Redactor::new().with_secret(token.expose().clone());
    let line = format!("Authorization: {}", token.expose());
    println!("{}", redactor.redact(&line));
    println!("{token:?}");
}
~~~

## Errors and recovery

The public API is infallible and has no crate-specific error. Empty registrations are ignored. If a value remains in output, register its exact literal before redacting. Matching is case-sensitive and does not discover unregistered, transformed, or encoded secrets. All matches are found in the original input, so inserted markers are never matched. Overlapping matches are removed together: registering `abcd` and `cdef` redacts all of `abcdef`; occurrences that only touch each get their own marker.

`Secret` protects Debug only; it does not prevent explicit formatting through `expose`, serialization, cloning, memory inspection, or logging the raw inner value. Treat `expose` and `into_inner` as sensitive operations.
