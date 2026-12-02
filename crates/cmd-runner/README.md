# rsutil-runner

Runs child processes without implicit shell parsing, with a wall-clock timeout and independent stdout/stderr retention limits.

## Install

~~~toml
[dependencies]
rsutil-runner = "0.2"
~~~

## Public API

`CommandSpec::new(program)` builds a request. Consuming builders: `arg`, `args`, `current_dir`, `env`, `env_remove`, `clear_env(bool)`, `timeout(Duration)`, `max_output_bytes(usize)`, and `poll_interval(Duration)`. Defaults: 30-second timeout, 1 MiB retained per stream, 10 ms polling. Stdin is null; stdout/stderr are piped.

`Runner::new().run(spec)` returns `CommandOutput` with status, stdout/stderr bytes, `stdout_truncated`/`stderr_truncated`, `success()`, `exit_code()`, `stdout_lossy()`, and `stderr_lossy()`. `RunError` variants: `Spawn`, `Wait`, `Terminate`, `PipeUnavailable`, `ReaderPanicked`, `OutputReadersExhausted { limit }`, `OutputReaderSpawn`, `OutputRead`, and `TimedOut { timeout }`.

## Usage

~~~rust
use rsutil_runner::{CommandSpec, Runner};
use std::time::Duration;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let output = Runner::new().run(
        CommandSpec::new("git")
            .args(["status", "--short"])
            .timeout(Duration::from_secs(5))
            .max_output_bytes(64 * 1024),
    )?;
    if !output.success() {
        eprintln!("git exited {:?}: {}", output.exit_code(), output.stderr_lossy());
    }
    Ok(())
}
~~~

Pass executable and arguments separately. To use a shell, invoke it explicitly and treat interpolated data as untrusted.

## Errors and recovery

| Error | Meaning | Recovery |
| --- | --- | --- |
| `Spawn(io)` | Executable did not start. | Check PATH, permissions, working directory, OS policy. |
| `Wait(io)` | Process status wait failed. | Inspect OS error and process state. |
| `Terminate(io)` | Timed-out child could not be killed. | Check permissions and platform restrictions. |
| `PipeUnavailable` | Expected output pipe missing. | Report runner/internal failure. |
| `ReaderPanicked` | Output reader thread panicked. | Capture diagnostics and investigate panic. |
| `OutputReadersExhausted { limit }` | The process-wide reader-thread limit was reached because earlier descendants still hold inherited pipes open. | Wait for those descendants to exit, then retry. No new child process is spawned when this limit is reached. |
| `OutputReaderSpawn(io)` | The operating system could not create an output reader thread. | Inspect OS thread/resource limits. The direct child is terminated. |
| `OutputRead(io)` | Pipe read failed. | Check OS resource and process errors. |
| `TimedOut { timeout }` | Direct child exceeded timeout and was terminated. | Increase timeout only when justified or optimize operation. |

The cap limits retained bytes, not bytes drained; truncation flags identify incomplete output.

Only the direct child is supervised and killed on timeout. A process it started can inherit the stdout/stderr pipes and keep them open after the child has exited or been killed. After a timeout the run returns `TimedOut` without waiting for the pipes. After a normal exit the runner waits for the pipes to close until the timeout expires, and for at least 250 ms after the exit; it then returns the exit status with the output captured so far and sets the truncation flag of every stream that was still open. In both cases that process keeps running, and until it closes each pipe the runner keeps one thread draining it and discarding the data. To prevent unbounded resource growth, the runner permits at most 64 active output-reader threads process-wide (32 runs with both readers). A run reserves both reader slots before spawning its child; if capacity is exhausted, it returns `OutputReadersExhausted` without starting another process. Slots are released automatically when the corresponding readers reach EOF.
