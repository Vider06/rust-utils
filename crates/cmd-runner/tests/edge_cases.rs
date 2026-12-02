use rsutil_runner::{CommandSpec, RunError, Runner};
use std::io::Write;
use std::process::{Command as ProcessCommand, Stdio};
use std::thread;
use std::time::{Duration, Instant};

const HELPER_MODE: &str = "RSUTIL_RUNNER_PIPE_HELPER";
const DESCENDANT_MODE: &str = "RSUTIL_RUNNER_PIPE_DESCENDANT";
const DESCENDANT_DELAY: &str = "RSUTIL_RUNNER_PIPE_DESCENDANT_DELAY_MS";

fn helper_spec(mode: &str, descendant_delay: Duration) -> CommandSpec {
    CommandSpec::new(std::env::current_exe().expect("integration test executable path"))
        .args(["--exact", "inherited_pipe_parent_helper", "--nocapture"])
        .env(HELPER_MODE, mode)
        .env(DESCENDANT_DELAY, descendant_delay.as_millis().to_string())
}

#[test]
fn inherited_pipe_parent_helper() {
    let Ok(mode) = std::env::var(HELPER_MODE) else {
        return;
    };

    let executable = std::env::current_exe().expect("integration test executable path");
    let mut descendant = ProcessCommand::new(executable)
        .args(["--exact", "inherited_pipe_descendant_helper", "--nocapture"])
        .env(DESCENDANT_MODE, "1")
        .env(
            DESCENDANT_DELAY,
            std::env::var(DESCENDANT_DELAY).unwrap_or_else(|_| "3000".to_owned()),
        )
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit())
        .spawn()
        .expect("spawn descendant with inherited output pipes");

    // Reap the deliberately detached descendant asynchronously. Waiting here
    // would keep the direct child alive and defeat the inherited-pipe scenario.
    thread::spawn(move || {
        let _ = descendant.wait();
    });

    // In timeout mode, keep the direct child alive so Runner must terminate it.
    if mode == "timeout" {
        thread::sleep(Duration::from_secs(3));
    }
}

#[test]
fn inherited_pipe_descendant_helper() {
    if std::env::var_os(DESCENDANT_MODE).is_none() {
        return;
    }

    let delay = std::env::var(DESCENDANT_DELAY)
        .ok()
        .and_then(|value| value.parse::<u64>().ok())
        .unwrap_or(3_000);
    thread::sleep(Duration::from_millis(delay));
    println!("descendant-finished");
}

#[test]
fn large_output_helper() {
    if std::env::var_os(HELPER_MODE).as_deref() != Some(std::ffi::OsStr::new("large-output")) {
        return;
    }

    let mut stdout = std::io::stdout().lock();
    let bytes = vec![b'x'; 300_000];
    stdout.write_all(&bytes).expect("write large helper output");
}

#[test]
fn timeout_is_honored_when_a_descendant_keeps_the_output_pipes_open() {
    let started = Instant::now();
    let result = Runner::new()
        .run(helper_spec("timeout", Duration::from_secs(5)).timeout(Duration::from_secs(1)));

    assert!(
        matches!(result, Err(RunError::TimedOut { .. })),
        "{result:?}"
    );
    assert!(
        started.elapsed() < Duration::from_secs(3),
        "run blocked for {:?} after the timeout",
        started.elapsed()
    );
}

#[test]
fn a_child_that_exited_keeps_its_status_when_its_pipes_stay_open() {
    let started = Instant::now();
    let output = Runner::new()
        .run(helper_spec("exit-early", Duration::from_secs(3)).timeout(Duration::from_millis(800)))
        .expect("the direct child exited before the timeout");

    assert!(
        started.elapsed() < Duration::from_secs(2),
        "run blocked for {:?} after the drain deadline",
        started.elapsed()
    );
    assert_eq!(output.exit_code(), Some(0));
    assert!(output.stdout_truncated && output.stderr_truncated);
}

#[test]
fn output_of_a_descendant_that_finishes_within_the_grace_period_is_complete() {
    let output = Runner::new()
        .run(helper_spec("exit-early", Duration::from_millis(50)).timeout(Duration::from_secs(3)))
        .expect("process runs");

    assert!(
        output.stdout_lossy().contains("descendant-finished"),
        "captured output: {:?}",
        output.stdout_lossy()
    );
    assert!(!output.stdout_truncated && !output.stderr_truncated);
}

#[test]
fn output_larger_than_a_pipe_buffer_is_drained_on_every_platform() {
    let output = Runner::new()
        .run(
            CommandSpec::new(std::env::current_exe().expect("integration test executable path"))
                .args(["--exact", "large_output_helper", "--nocapture"])
                .env(HELPER_MODE, "large-output")
                .timeout(Duration::from_secs(10))
                .max_output_bytes(400_000),
        )
        .expect("large-output helper runs");

    assert!(output.success());
    assert!(output.stdout.iter().filter(|&&byte| byte == b'x').count() >= 300_000);
    assert!(!output.stdout_truncated);
}
