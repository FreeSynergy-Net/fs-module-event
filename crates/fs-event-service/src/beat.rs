//! The heartbeat of the service (ADR 0104, a duty of every module service): kept for callers of 0.1.1, the work is in fs-rpc.
//!
//! Pattern: Facade (re-export) – the service no longer starts the heartbeat itself: `Serving::with_heartbeat()` of fs-rpc 0.3.1
//! does, right after the socket is bound, on every system. `Beating` is the type of fs-rpc; `start_beat` stays as a deprecated
//! one-liner so no caller breaks.

use std::io;
use std::path::Path;

pub use fs_rpc::Beating;

/// Start the heartbeat next to `socket`.
///
/// # Errors
/// As for [`Beating::start`].
///
/// # Panics
/// Not called on a `tokio::task::LocalSet`.
#[deprecated(
    since = "0.1.2",
    note = "use `fs_rpc::Serving::with_heartbeat()` (the service does) or `fs_rpc::Beating::start`"
)]
pub fn start_beat(socket: &Path) -> io::Result<Beating> {
    Beating::start(socket)
}
