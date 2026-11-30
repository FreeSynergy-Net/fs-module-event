//! Waiting for the person "me": the module person creates it at its first start, so a missing one is mostly "not yet".
//!
//! Pattern: Retry with a deadline (bounded polling) over the `LocalOwner` Strategy; the one message when it does not come. The same
//! as the planning module (`wait_owner.rs`, copied: planning is a program, not a library of this one).

use std::time::{Duration, Instant};

use fs_interfaces::owner::{LocalOwner, OwnerProblem};
use fs_types::PersonRef;

/// How long to wait between two questions to the module person.
pub const OWNER_RETRY_EVERY: Duration = Duration::from_secs(1);
/// How long to ask at most before the service gives up.
pub const OWNER_RETRY_FOR: Duration = Duration::from_secs(30);

/// Ask `owner` every `every` until it answers or `within` has passed (it is asked at least once, and once more at the end).
///
/// # Errors
/// The last problem of the source, when the time is over.
pub fn wait_for_owner(
    owner: &dyn LocalOwner,
    every: Duration,
    within: Duration,
) -> Result<PersonRef, OwnerProblem> {
    let end = Instant::now() + within;
    loop {
        match owner.owner() {
            Ok(me) => return Ok(me),
            Err(why) if Instant::now() >= end => return Err(why),
            Err(_) => std::thread::sleep(every.min(end.saturating_duration_since(Instant::now()))),
        }
    }
}

/// The one sentence for the person (and for the host that shows the cause) when no "me" came.
#[must_use]
pub fn no_me_message(last: &OwnerProblem) -> String {
    format!(
        "person service has no \"me\" yet: start the person module first, it creates the anchor at its first start ({last})"
    )
}
