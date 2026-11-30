//! The rights of the event module, for `fs_rpc::Guarded`.
//!
//! Pattern: Strategy – the `RightsRules` of the data kind Appointment: writing and reading only the owner (the person "me" of
//! this installation), on a living connection, as a person; a bot or an AI is refused, every actor that is not proven a person is
//! refused (`!=`, never `== Bot`). Honest: the transport admits only the OS user of the service, so these rules are the second
//! lock. Deviation from "unknown is Deny": a command that is not one of this module is not refused for the owner, the core answers
//! `unknown-command` 404 (as the suite of the contract wants); for everybody else it is refused like every command.

use fs_interfaces::module::{Actor, Ask, Caller, Context, HiddenReason, RightsRules, Verdict};
use fs_types::PersonRef;

/// The reason when the caller is not proven a person.
pub const NOT_A_PERSON: &str = "not-a-person";
/// The reason when there is no living connection behind the context.
pub const NO_CONNECTION: &str = "no-connection";
/// The reason when the context acts for another person than the owner of this installation.
pub const NOT_THE_OWNER: &str = "not-the-owner";

/// The rules of the event module: the owner, and only the owner.
#[derive(Clone, Debug)]
pub struct EventRules {
    owner: PersonRef,
}

impl EventRules {
    /// The rules for the installation whose person is `owner`.
    #[must_use]
    pub fn new(owner: PersonRef) -> Self {
        Self { owner }
    }

    /// Why `who` may not, or `None` if `who` is the owner.
    fn refusal(&self, who: &Context) -> Option<&'static str> {
        if who.actor != Actor::Person {
            return Some(NOT_A_PERSON);
        }
        if !matches!(who.caller, Caller::Connection { .. }) {
            return Some(NO_CONNECTION);
        }
        (who.person != self.owner).then_some(NOT_THE_OWNER)
    }
}

impl RightsRules for EventRules {
    fn may(&self, ask: &Ask<'_>) -> Verdict {
        self.refusal(ask.who).map_or(Verdict::Allow, Verdict::deny)
    }

    fn hidden(&self, who: &Context, _record: &str, _field: &str) -> Option<HiddenReason> {
        self.refusal(who).map(|_| HiddenReason::NoRight)
    }
}
