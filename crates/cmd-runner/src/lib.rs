//! Controlled execution of external processes with timeouts and bounded output.

use std::ffi::{OsStr, OsString};
use std::fmt;
use std::io::{self, Read};
use std::path::PathBuf;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::thread;
use std::time::{Duration, Instant};

/// Minimum time allowed for the output pipes to close once the child has exited.
const OUTPUT_DRAIN_GRACE: Duration = Duration::from_millis(250);

/// Hard process-wide bound: at most 32 executions can have both readers alive.
const MAX_ACTIVE_OUTPUT_READERS: usize = 64;
static ACTIVE_OUTPUT_READERS: OnceLock<Mutex<usize>> = OnceLock::new();

/// A reservation held for the complete lifetime of one output reader thread.
struct OutputReaderSlot;

impl OutputReaderSlot {
    fn reserve_pair() -> Result<(Self, Self), RunError> {
        let active = ACTIVE_OUTPUT_READERS.get_or_init(|| Mutex::new(0));
        let mut active = active.lock().unwrap_or_else(|error| error.into_inner());
        if *active > MAX_ACTIVE_OUTPUT_READERS - 2 {
            return Err(RunError::OutputReadersExhausted {
                limit: MAX_ACTIVE_OUTPUT_READERS,
            });
        }
        *active += 2;
        Ok((Self, Self))
    }
}

impl Drop for OutputReaderSlot {
    fn drop(&mut self) {
        let active = ACTIVE_OUTPUT_READERS.get_or_init(|| Mutex::new(0));
        let mut active = active.lock().unwrap_or_else(|error| error.into_inner());
        *active = active.saturating_sub(1);
    }
}

/// A process execution request.
#[derive(Debug, Clone)]
pub struct CommandSpec {
    program: OsString,
    args: Vec<OsString>,
    current_dir: Option<PathBuf>,
    environment: Vec<(OsString, OsString)>,
    removed_environment: Vec<OsString>,
    clear_environment: bool,
    timeout: Duration,
    maximum_output_bytes: usize,
    poll_interval: Duration,
}

impl CommandSpec {
    /// Create a request for the given executable.
    pub fn new(program: impl AsRef<OsStr>) -> Self {
        Self {
            program: program.as_ref().to_os_string(),
            args: Vec::new(),
            current_dir: None,
            environment: Vec::new(),
            removed_environment: Vec::new(),
            clear_environment: false,
            timeout: Duration::from_secs(30),
            maximum_output_bytes: 1024 * 1024,
            poll_interval: Duration::from_millis(10),
        }
    }

    /// Append one argument without shell parsing.
    pub fn arg(mut self, argument: impl AsRef<OsStr>) -> Self {
        self.args.push(argument.as_ref().to_os_string());
        self
    }

    /// Append arguments without shell parsing.
    pub fn args<I, S>(mut self, arguments: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        self.args.extend(
            arguments
                .into_iter()
                .map(|argument| argument.as_ref().to_os_string()),
        );
        self
    }

    /// Set the process working directory.
    pub fn current_dir(mut self, path: impl Into<PathBuf>) -> Self {
        self.current_dir = Some(path.into());
        self
    }

    /// Set an environment variable for the child process.
    pub fn env(mut self, key: impl AsRef<OsStr>, value: impl AsRef<OsStr>) -> Self {
        self.environment
            .push((key.as_ref().to_os_string(), value.as_ref().to_os_string()));
        self
    }

    /// Remove an inherited environment variable from the child process.
    pub fn env_remove(mut self, key: impl AsRef<OsStr>) -> Self {
        self.removed_environment.push(key.as_ref().to_os_string());
        self
    }

    /// Do not inherit the parent process environment.
    pub fn clear_env(mut self, clear: bool) -> Self {
        self.clear_environment = clear;
        self
    }

    /// Set the wall-clock timeout. Zero requests an immediate timeout.
    ///
    /// A child that is still running when the timeout expires is terminated.
    /// The timeout also limits how long the runner waits for the output pipes
    /// to close after the child has exited.
    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    /// Set the maximum number of retained bytes for each output stream.
    ///
    /// The pipes are still drained after reaching the limit to avoid blocking
    /// the child process.
    pub fn max_output_bytes(mut self, maximum: usize) -> Self {
        self.maximum_output_bytes = maximum;
        self
    }

    /// Set the interval used while polling the child process.
    pub fn poll_interval(mut self, interval: Duration) -> Self {
        self.poll_interval = interval.max(Duration::from_millis(1));
        self
    }
}

/// Captured result of a completed child process.
#[derive(Debug)]
pub struct CommandOutput {
    /// Operating-system process exit status.
    pub status: ExitStatus,
    /// Retained stdout bytes.
    pub stdout: Vec<u8>,
    /// Retained stderr bytes.
    pub stderr: Vec<u8>,
    /// True when the retained stdout is incomplete: it exceeded the configured
    /// retention limit, or the pipe was still open when the runner stopped
    /// waiting for it.
    pub stdout_truncated: bool,
    /// True when the retained stderr is incomplete: it exceeded the configured
    /// retention limit, or the pipe was still open when the runner stopped
    /// waiting for it.
    pub stderr_truncated: bool,
}

impl CommandOutput {
    /// Return whether the child exited successfully.
    pub fn success(&self) -> bool {
        self.status.success()
    }

    /// Return the numeric exit code, if the platform provides one.
    pub fn exit_code(&self) -> Option<i32> {
        self.status.code()
    }

    /// Decode stdout lossily as UTF-8.
    pub fn stdout_lossy(&self) -> std::borrow::Cow<'_, str> {
        String::from_utf8_lossy(&self.stdout)
    }

    /// Decode stderr lossily as UTF-8.
    pub fn stderr_lossy(&self) -> std::borrow::Cow<'_, str> {
        String::from_utf8_lossy(&self.stderr)
    }
}

/// Errors returned while spawning or supervising a child process.
#[derive(Debug)]
pub enum RunError {
    /// The executable could not be started.
    Spawn(io::Error),
    /// Waiting for the process failed.
    Wait(io::Error),
    /// The process could not be terminated after timeout.
    Terminate(io::Error),
    /// The configured output pipe was unexpectedly unavailable.
    PipeUnavailable,
    /// An output reader thread panicked.
    ReaderPanicked,
    /// The process-wide limit for active output reader threads was reached.
    OutputReadersExhausted { limit: usize },
    /// An output reader thread could not be started.
    OutputReaderSpawn(io::Error),
    /// Reading output failed.
    OutputRead(io::Error),
    /// The direct child exceeded the configured timeout.
    TimedOut {
        /// Configured timeout.
        timeout: Duration,
    },
}

impl fmt::Display for RunError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Spawn(error) => write!(formatter, "could not spawn process: {error}"),
            Self::Wait(error) => write!(formatter, "could not wait for process: {error}"),
            Self::Terminate(error) => {
                write!(formatter, "could not terminate timed-out process: {error}")
            }
            Self::PipeUnavailable => formatter.write_str("child output pipe was unavailable"),
            Self::ReaderPanicked => formatter.write_str("child output reader thread panicked"),
            Self::OutputReadersExhausted { limit } => {
                write!(
                    formatter,
                    "output reader capacity exhausted (maximum {limit} active readers)"
                )
            }
            Self::OutputReaderSpawn(error) => {
                write!(formatter, "could not start child output reader: {error}")
            }
            Self::OutputRead(error) => write!(formatter, "could not read child output: {error}"),
            Self::TimedOut { timeout } => {
                write!(formatter, "process exceeded timeout of {timeout:?}")
            }
        }
    }
}

impl std::error::Error for RunError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Spawn(error)
            | Self::Wait(error)
            | Self::Terminate(error)
            | Self::OutputRead(error)
            | Self::OutputReaderSpawn(error) => Some(error),
            _ => None,
        }
    }
}

/// Stateless child-process runner.
#[derive(Debug, Default, Clone, Copy)]
pub struct Runner;

impl Runner {
    /// Create a runner.
    pub const fn new() -> Self {
        Self
    }

    /// Spawn and supervise a process according to the request.
    ///
    /// Processes started by the child are not supervised. One of them can
    /// inherit the output pipes and keep them open after the child has
    /// exited. The runner waits for the pipes to close until the timeout
    /// expires, and for at least 250 ms after the exit. It then returns the
    /// exit status with the output captured so far and marks each stream
    /// that was still open as truncated.
    ///
    /// Detached output readers are bounded process-wide. If 64 readers remain
    /// active because descendants retain inherited pipes, a new run returns
    /// OutputReadersExhausted before spawning a process. Capacity is released
    /// automatically when a reader reaches EOF.
    pub fn run(&self, spec: CommandSpec) -> Result<CommandOutput, RunError> {
        // Reserve capacity before spawning so inherited pipes cannot cause
        // unbounded growth in processes, reader threads, or pipe handles.
        let (stdout_slot, stderr_slot) = OutputReaderSlot::reserve_pair()?;
        let mut child = spawn_process(&spec)?;
        let started = Instant::now();
        let (stdout_reader, stderr_reader) = start_output_readers(
            &mut child,
            spec.maximum_output_bytes,
            stdout_slot,
            stderr_slot,
        )?;

        let status = wait_for_exit(&mut child, started, spec.timeout, spec.poll_interval)?;
        let deadline = OutputDeadline {
            started,
            timeout: spec.timeout,
            child_exited: Instant::now(),
        };

        collect_output(status, stdout_reader, stderr_reader, deadline)
    }
}

fn spawn_process(spec: &CommandSpec) -> Result<Child, RunError> {
    let mut command = Command::new(&spec.program);
    command
        .args(&spec.args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    if let Some(directory) = &spec.current_dir {
        command.current_dir(directory);
    }
    if spec.clear_environment {
        command.env_clear();
    }
    command.envs(spec.environment.iter().cloned());
    for key in &spec.removed_environment {
        command.env_remove(key);
    }

    command.spawn().map_err(RunError::Spawn)
}

/// Output retained so far, shared between a reader thread and the runner.
#[derive(Default)]
struct Capture {
    bytes: Vec<u8>,
    truncated: bool,
    /// Set once the runner no longer waits; later output is discarded.
    abandoned: bool,
}

struct OutputReader {
    capture: Arc<Mutex<Capture>>,
    finished: Receiver<io::Result<()>>,
}

impl Drop for OutputReader {
    /// Stop retaining output once nobody is waiting for it. The thread keeps
    /// draining the pipe so that its writer is not blocked or signalled.
    fn drop(&mut self) {
        let mut capture = lock_capture(&self.capture);
        capture.abandoned = true;
        capture.bytes = Vec::new();
    }
}

fn lock_capture(capture: &Mutex<Capture>) -> MutexGuard<'_, Capture> {
    capture.lock().unwrap_or_else(|error| error.into_inner())
}

fn start_output_readers(
    child: &mut Child,
    maximum: usize,
    stdout_slot: OutputReaderSlot,
    stderr_slot: OutputReaderSlot,
) -> Result<(OutputReader, OutputReader), RunError> {
    let Some(stdout) = child.stdout.take() else {
        terminate_child(child);
        return Err(RunError::PipeUnavailable);
    };
    let Some(stderr) = child.stderr.take() else {
        terminate_child(child);
        return Err(RunError::PipeUnavailable);
    };

    let stdout_reader = match spawn_output_reader(stdout, maximum, stdout_slot) {
        Ok(reader) => reader,
        Err(error) => {
            terminate_child(child);
            return Err(error);
        }
    };
    let stderr_reader = match spawn_output_reader(stderr, maximum, stderr_slot) {
        Ok(reader) => reader,
        Err(error) => {
            terminate_child(child);
            drop(stdout_reader);
            return Err(error);
        }
    };
    Ok((stdout_reader, stderr_reader))
}

fn spawn_output_reader<R>(
    pipe: R,
    maximum: usize,
    slot: OutputReaderSlot,
) -> Result<OutputReader, RunError>
where
    R: Read + Send + 'static,
{
    let capture = Arc::new(Mutex::new(Capture::default()));
    let (sender, finished) = mpsc::sync_channel(1);

    // The thread is detached rather than joined: a process that inherited the
    // pipe can keep it open long after the direct child has gone, and the
    // runner must be able to return without waiting for it.
    let shared = Arc::clone(&capture);
    thread::Builder::new()
        .name("rsutil-output-reader".to_owned())
        .spawn(move || {
            let _slot = slot;
            let _ = sender.send(read_capped(pipe, maximum, &shared));
        })
        .map_err(RunError::OutputReaderSpawn)?;

    Ok(OutputReader { capture, finished })
}

fn wait_for_exit(
    child: &mut Child,
    started: Instant,
    timeout: Duration,
    poll_interval: Duration,
) -> Result<ExitStatus, RunError> {
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return Ok(status),
            Ok(None) => {
                let elapsed = started.elapsed();
                if elapsed >= timeout {
                    let kill_result = child.kill();
                    let wait_result = child.wait();
                    if let Err(error) = kill_result {
                        if let Err(wait_error) = wait_result {
                            return Err(RunError::Wait(wait_error));
                        }
                        return Err(RunError::Terminate(error));
                    }
                    wait_result.map_err(RunError::Wait)?;
                    return Err(RunError::TimedOut { timeout });
                }

                let remaining = timeout.saturating_sub(elapsed);
                thread::sleep(poll_interval.min(remaining));
            }
            Err(error) => {
                terminate_child(child);
                return Err(RunError::Wait(error));
            }
        }
    }
}

fn terminate_child(child: &mut Child) {
    let _ = child.kill();
    let _ = child.wait();
}

#[derive(Clone, Copy)]
struct OutputDeadline {
    started: Instant,
    timeout: Duration,
    child_exited: Instant,
}

impl OutputDeadline {
    /// Time left to wait for a pipe to close.
    ///
    /// A child that exits just inside the timeout still gets a short grace
    /// period, so output it has already written is not lost to a race with
    /// the reader threads.
    fn remaining(&self) -> Duration {
        let until_timeout = self.timeout.saturating_sub(self.started.elapsed());
        let until_grace_ends = OUTPUT_DRAIN_GRACE.saturating_sub(self.child_exited.elapsed());
        until_timeout.max(until_grace_ends)
    }
}

/// Wait for a pipe to close and return the retained bytes with the
/// truncation flag.
fn receive_output(
    reader: OutputReader,
    deadline: OutputDeadline,
) -> Result<(Vec<u8>, bool), RunError> {
    let closed = match reader.finished.recv_timeout(deadline.remaining()) {
        Ok(Ok(())) => true,
        Ok(Err(error)) => return Err(RunError::OutputRead(error)),
        Err(RecvTimeoutError::Timeout) => false,
        Err(RecvTimeoutError::Disconnected) => return Err(RunError::ReaderPanicked),
    };

    let mut capture = lock_capture(&reader.capture);
    let truncated = capture.truncated || !closed;
    Ok((std::mem::take(&mut capture.bytes), truncated))
}

fn collect_output(
    status: ExitStatus,
    stdout_reader: OutputReader,
    stderr_reader: OutputReader,
    deadline: OutputDeadline,
) -> Result<CommandOutput, RunError> {
    let (stdout, stdout_truncated) = receive_output(stdout_reader, deadline)?;
    let (stderr, stderr_truncated) = receive_output(stderr_reader, deadline)?;

    Ok(CommandOutput {
        status,
        stdout,
        stderr,
        stdout_truncated,
        stderr_truncated,
    })
}

/// Drain a pipe to its end, retaining at most `maximum` bytes in `capture`.
fn read_capped<R: Read>(mut reader: R, maximum: usize, capture: &Mutex<Capture>) -> io::Result<()> {
    let mut buffer = [0_u8; 8192];

    loop {
        let count = match reader.read(&mut buffer) {
            Ok(0) => return Ok(()),
            Ok(count) => count,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error),
        };

        let mut capture = lock_capture(capture);
        if capture.abandoned {
            continue;
        }

        let retained = count.min(maximum.saturating_sub(capture.bytes.len()));
        capture.bytes.extend_from_slice(&buffer[..retained]);
        if retained < count {
            capture.truncated = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Capture, CommandSpec, Runner, lock_capture, read_capped};
    use std::io::{self, Read};
    use std::sync::Mutex;
    use std::time::Duration;

    /// Yields its data one byte at a time and reports an interruption before
    /// every byte, as a blocking read does when a signal arrives.
    struct InterruptedReader<'a> {
        data: &'a [u8],
        interrupt_next: bool,
    }

    impl Read for InterruptedReader<'_> {
        fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
            if std::mem::replace(&mut self.interrupt_next, false) {
                return Err(io::ErrorKind::Interrupted.into());
            }
            self.interrupt_next = true;

            let Some((first, rest)) = self.data.split_first() else {
                return Ok(0);
            };
            buffer[0] = *first;
            self.data = rest;
            Ok(1)
        }
    }

    #[test]
    fn output_capture_retries_interrupted_reads() {
        let reader = InterruptedReader {
            data: b"12345",
            interrupt_next: true,
        };

        let capture = Mutex::new(Capture::default());
        read_capped(reader, 3, &capture).expect("interruptions are retried");

        let capture = lock_capture(&capture);
        assert_eq!(capture.bytes, b"123");
        assert!(capture.truncated);
    }

    #[test]
    fn output_read_after_the_runner_stopped_waiting_is_discarded() {
        let capture = Mutex::new(Capture {
            abandoned: true,
            ..Capture::default()
        });

        read_capped(&b"late"[..], 16, &capture).expect("pipe is drained");

        let capture = lock_capture(&capture);
        assert!(capture.bytes.is_empty());
        assert!(!capture.truncated);
    }

    #[test]
    fn captures_a_successful_child_process() {
        #[cfg(windows)]
        let spec = CommandSpec::new("cmd").args(["/C", "echo", "hello"]);

        #[cfg(not(windows))]
        let spec = CommandSpec::new("sh").args(["-c", "printf hello"]);

        let output = Runner::new()
            .run(spec.timeout(Duration::from_secs(5)))
            .expect("process runs");

        assert!(output.success());
        assert!(output.stdout_lossy().contains("hello"));
    }

    #[cfg(unix)]
    #[test]
    fn truncates_retained_output_without_failing_the_process() {
        let output = Runner::new()
            .run(
                CommandSpec::new("sh")
                    .args(["-c", "printf 123456789"])
                    .max_output_bytes(4),
            )
            .expect("process runs");

        assert_eq!(output.stdout, b"1234");
        assert!(output.stdout_truncated);
    }

    #[cfg(unix)]
    #[test]
    fn kills_a_child_that_exceeds_its_timeout() {
        let result = Runner::new().run(
            CommandSpec::new("sh")
                .args(["-c", "sleep 1"])
                .timeout(Duration::from_millis(20)),
        );

        assert!(matches!(result, Err(super::RunError::TimedOut { .. })));
    }
}
