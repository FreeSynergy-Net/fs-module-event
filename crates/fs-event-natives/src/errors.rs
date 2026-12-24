//! Errors of the port and of a call as the refusals of the contract.
//!
//! Pattern: Adapter – an `Error` of `Appointments` as the `Refusal` of the module contract, each with its status and its reason.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract `ModuleCore`

use fs_events::draft::Error;
use fs_kernel_interfaces::module::{Invocation, Refusal};

use crate::forms::refuse;
use crate::rows::record_id;

/// None of the commands knows a compare-and-set yet: an `expect` is refused, never silently dropped.
///
/// # Errors
/// `unsupported` 501 when `expect` is given.
pub fn no_expect(c: &Invocation) -> Result<(), Refusal> {
    if c.expect.is_some() {
        return Err(refuse(
            "unsupported",
            501,
            format!(
                "{} has no compare-and-set yet: `expect` is not taken",
                c.command
            ),
        ));
    }
    Ok(())
}

/// An error of the port as the refusal of the contract, with its reason.
#[must_use]
pub fn refusal_of(e: &Error) -> Refusal {
    match e {
        Error::Invalid(problems) => {
            let text: Vec<String> = problems
                .iter()
                .map(|p| format!("{}: {}", p.field, p.reason))
                .collect();
            refuse("rejected", 422, text.join("; "))
        }
        Error::NotFound(id) => refuse(
            "unknown-record",
            404,
            format!("no appointment {}", record_id(*id)),
        ),
        Error::Changed { current } => refuse(
            "conflict",
            409,
            format!("changed by someone else (revision {})", current.number()),
        ),
        Error::Forbidden { capability } => {
            refuse("forbidden", 403, format!("not allowed: {capability}"))
        }
        Error::ReadOnly { .. } => refuse("forbidden", 403, "the calendar is read only"),
        Error::Unsupported { capability, reason } => {
            refuse("unsupported", 501, format!("{capability}: {reason}"))
        }
        Error::Unavailable(why) => refuse(
            "internal",
            500,
            format!("the store of the module failed: {why}"),
        ),
        _ => refuse("internal", 500, "the store of the module failed"),
    }
}
