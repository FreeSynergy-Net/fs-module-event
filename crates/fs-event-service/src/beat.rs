//! The heartbeat of the service (ADR 0104, a duty of every module service).
//!
//! Pattern: Active object + RAII (the heartbeat of fs-rpc) with a ticker as its companion; dropped together with the service.
//! Started as the first thing once the socket is bound (before the store is opened, the slow part), ticked every second by the loop
//! that serves, so a loop that stands still is told apart from a healthy one. fs-rpc has it on Unix only; elsewhere nothing is kept.

use std::io;
use std::path::Path;

/// What keeps the heartbeat alive.
#[cfg(unix)]
pub struct Beating {
    beat: std::rc::Rc<fs_rpc::Heartbeat>,
    ticker: tokio::task::JoinHandle<()>,
}

/// Without a heartbeat (not Unix): nothing is kept.
#[cfg(not(unix))]
pub struct Beating;

/// Start the heartbeat next to `socket`.
///
/// # Errors
/// The heartbeat cannot start (the service then does not either).
#[cfg(unix)]
pub fn start_beat(socket: &Path) -> io::Result<Beating> {
    let beat = std::rc::Rc::new(fs_rpc::Heartbeat::start(socket)?);
    let tick = beat.clone();
    let ticker = tokio::task::spawn_local(async move {
        let mut every = tokio::time::interval(std::time::Duration::from_secs(1));
        loop {
            every.tick().await;
            tick.tick();
        }
    });
    Ok(Beating { beat, ticker })
}

/// Without a heartbeat (not Unix).
///
/// # Errors
/// Never.
#[cfg(not(unix))]
#[allow(clippy::unnecessary_wraps)] // the same signature as on Unix
pub fn start_beat(_: &Path) -> io::Result<Beating> {
    Ok(Beating)
}

#[cfg(unix)]
impl Drop for Beating {
    fn drop(&mut self) {
        self.ticker.abort();
        let _ = &self.beat;
    }
}
