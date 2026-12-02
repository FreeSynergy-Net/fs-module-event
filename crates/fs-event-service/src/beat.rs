//! The heartbeat of the service (ADR 0104): the work is in fs-rpc; this file only keeps the 0.1.1 names for callers of that version.
//!
//! Pattern: Adapter (a thin wrapper, no logic of its own: every call goes to `fs_rpc::Beating`); to be removed in the next breaking
//! bundle. The service itself no longer uses it: `Serving::with_heartbeat()` of fs-rpc 0.3.1 starts the heartbeat, on every system.

use std::io;
use std::path::Path;

/// What keeps the heartbeat alive (the type of 0.1.1); it holds the `fs_rpc::Beating` and ends it when dropped.
#[deprecated(
    since = "0.1.2",
    note = "use fs_rpc::Serving::with_heartbeat() / fs_rpc::Beating"
)]
pub struct Beating(#[allow(dead_code)] fs_rpc::Beating);

/// Start the heartbeat next to `socket` (as in 0.1.1): `fs_rpc::Beating::start`.
///
/// # Errors
/// As for `fs_rpc::Beating::start`.
///
/// # Panics
/// Not called on a `tokio::task::LocalSet`.
#[deprecated(
    since = "0.1.2",
    note = "use fs_rpc::Serving::with_heartbeat() / fs_rpc::Beating"
)]
#[allow(deprecated)]
pub fn start_beat(socket: &Path) -> io::Result<Beating> {
    fs_rpc::Beating::start(socket).map(Beating)
}
