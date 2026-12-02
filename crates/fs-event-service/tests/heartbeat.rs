//! The sign of life of the service (ADR 0104): the real service and the sample service answer `alive` through the heartbeat that
//! `Serving::with_heartbeat()` starts, and it is gone when the service ends. Platform neutral (a socket on Unix, a pipe on Windows).
//!
//! Pattern: Scenario test (the whole `serve` in a thread, real socket, real heartbeat). Mutant: `.with_heartbeat()` removed from
//! `serve.rs` turns all three red (nothing answers, the wait ends in "no heartbeat").

mod common;

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use fs_interfaces::owner::{LocalOwner, OwnerProblem};
use fs_rpc::{Beat, ask_beat, stop_server};
use fs_types::PersonRef;

/// The stop request of a run is one per process, so the runs of these tests go one after the other.
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

const LIMIT: Duration = Duration::from_millis(500);
const WAIT: Duration = Duration::from_secs(20);

struct Me;

impl LocalOwner for Me {
    fn owner(&self) -> Result<PersonRef, OwnerProblem> {
        Ok(common::me())
    }
}

#[cfg(unix)]
fn place(dir: &Path, _test: &str) -> PathBuf {
    dir.join("e.sock")
}

#[cfg(windows)]
fn place(_dir: &Path, test: &str) -> PathBuf {
    format!(
        r"\\.\pipe\freesynergy-test-event-{}-{test}",
        std::process::id()
    )
    .into()
}

fn rt() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
}

/// Start `serve` in a thread (`sample` or the real one over `data`), the exit code comes with the join.
fn serve(socket: &Path, data: &Path, sample: bool) -> JoinHandle<i32> {
    let mut args: Vec<OsString> = vec!["serve".into(), "--socket".into(), socket.into()];
    args.push("--data".into());
    args.push(data.into());
    if sample {
        args.push("--sample".into());
    }
    std::thread::spawn(move || {
        let mut err = Vec::new();
        fs_event_service::serve_waiting(
            args,
            &Me,
            &mut err,
            (Duration::from_millis(5), Duration::from_millis(50)),
        )
    })
}

/// Ask until the heartbeat says `alive` (the service starts in its thread), or say what it said last.
fn alive_within(socket: &Path) -> Result<(), String> {
    let rt = rt();
    let end = Instant::now() + WAIT;
    let mut last = String::from("not asked");
    while Instant::now() < end {
        match rt.block_on(ask_beat(socket, LIMIT)) {
            Ok(pulse) if pulse.beat == Beat::Alive => return Ok(()),
            other => last = format!("{other:?}"),
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    Err(format!("no heartbeat within {WAIT:?}: {last}"))
}

/// Stop the service the way the host does (`Control.stop`) and take its exit code.
fn stop(socket: &Path, thread: JoinHandle<i32>) -> i32 {
    let rt = rt();
    tokio::task::LocalSet::new().block_on(&rt, async {
        stop_server(socket).await.unwrap();
    });
    thread.join().unwrap()
}

#[test]
fn the_real_service_answers_alive_and_the_heartbeat_ends_with_it() {
    let _one = ONE_AT_A_TIME
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = tempfile::Builder::new().prefix("fs").tempdir().unwrap();
    let socket = place(dir.path(), "real");
    let thread = serve(&socket, &dir.path().join("data"), false);
    alive_within(&socket).unwrap();
    assert_eq!(stop(&socket, thread), 0);
    let gone = rt().block_on(ask_beat(&socket, LIMIT));
    assert!(
        gone.is_err(),
        "the heartbeat outlived the service: {gone:?}"
    );
}

#[test]
fn the_sample_service_answers_alive_too() {
    let _one = ONE_AT_A_TIME
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = tempfile::Builder::new().prefix("fs").tempdir().unwrap();
    let socket = place(dir.path(), "sample");
    let thread = serve(&socket, &dir.path().join("data"), true);
    alive_within(&socket).unwrap();
    assert_eq!(stop(&socket, thread), 0);
}

#[test]
fn a_second_service_on_the_same_socket_does_not_take_the_heartbeat() {
    let _one = ONE_AT_A_TIME
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = tempfile::Builder::new().prefix("fs").tempdir().unwrap();
    let socket = place(dir.path(), "second");
    let first = serve(&socket, &dir.path().join("data"), true);
    alive_within(&socket).unwrap();
    // The second one ends with a failure (the socket is served), the first one keeps answering.
    let second = serve(&socket, &dir.path().join("data2"), true)
        .join()
        .unwrap();
    assert_ne!(second, 0, "a second server started on the same socket");
    alive_within(&socket).unwrap();
    assert_eq!(stop(&socket, first), 0);
}
