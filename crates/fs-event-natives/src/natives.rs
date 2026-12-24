//! The words this module answers itself on the object host: one `Handler<HostUnit>` per command key of the sheet.
//!
//! Pattern: Command (one object per word, registered under its key; the host starts only when the declared words and these handlers are
//! the same set) over the port `Appointments` of the shared [`EventCore`]. Deviation: the appointments live in the module's own typed
//! tables (`LocalAppointments`), not in the host's store, so a native reads and writes through the provider and not through the unit;
//! the unit is only the host's frame around the word (the secret floor, the stamp). Who may ask is decided once, in `sees.rs`, before
//! the word runs: a write by anyone but the owner in person is `forbidden`; a read by a reader who does not see the appointments is
//! NOT FOUND (`event.get` answers `unknown-record` 404, a list answers zero).

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract

use std::sync::Arc;

use fs_events::draft::Appointments;
use fs_kernel_interfaces::module::{Applied, Invocation, Refusal};
use fs_kernel_interfaces::object::{Handler, Keyed, Reply, Stamped};
use fs_object_host::HostUnit;

use crate::calendar_cmds::{COMMAND_CALENDAR_CREATE, COMMAND_CALENDAR_LIST};
use crate::calendar_edit::{COMMAND_CALENDAR_DELETE, COMMAND_CALENDAR_RENAME};
use crate::core::EventCore;
use crate::forms::{
    COMMAND_CREATE, COMMAND_DELETE, COMMAND_GET, COMMAND_LIST, COMMAND_SEARCH, COMMAND_UPDATE,
    refuse,
};
use crate::sees::{may_write, sees};

/// What a word does: a change (only the owner in person) or a read (only a reader who sees the appointments).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Does {
    Change,
    Read,
}

/// The words of the module, as the sheet names them, and what each does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Word {
    /// `event.create`.
    Create,
    /// `event.update`.
    Update,
    /// `event.delete`.
    Delete,
    /// `event.get`.
    Get,
    /// `event.list`.
    List,
    /// `event.search`.
    Search,
    /// `calendar.create`.
    CalendarCreate,
    /// `calendar.list`.
    CalendarList,
    /// `calendar.rename`.
    CalendarRename,
    /// `calendar.delete`.
    CalendarDelete,
}

impl Word {
    /// Every word, in the order of the sheet.
    pub const ALL: [Self; 10] = [
        Self::Create,
        Self::Update,
        Self::Delete,
        Self::Get,
        Self::List,
        Self::Search,
        Self::CalendarCreate,
        Self::CalendarList,
        Self::CalendarRename,
        Self::CalendarDelete,
    ];

    /// The command key of the word (the capability of `catalog/commands.json`).
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Create => COMMAND_CREATE,
            Self::Update => COMMAND_UPDATE,
            Self::Delete => COMMAND_DELETE,
            Self::Get => COMMAND_GET,
            Self::List => COMMAND_LIST,
            Self::Search => COMMAND_SEARCH,
            Self::CalendarCreate => COMMAND_CALENDAR_CREATE,
            Self::CalendarList => COMMAND_CALENDAR_LIST,
            Self::CalendarRename => COMMAND_CALENDAR_RENAME,
            Self::CalendarDelete => COMMAND_CALENDAR_DELETE,
        }
    }

    const fn does(self) -> Does {
        match self {
            Self::Get | Self::List | Self::Search | Self::CalendarList => Does::Read,
            _ => Does::Change,
        }
    }
}

/// One native word over the shared module.
pub struct Native<A> {
    word: Word,
    core: Arc<EventCore<A>>,
}

impl<A> Native<A> {
    /// The word `word` over `core`.
    #[must_use]
    pub fn new(word: Word, core: Arc<EventCore<A>>) -> Self {
        Self { word, core }
    }
}

impl<A> Keyed for Native<A> {
    fn key(&self) -> &str {
        self.word.key()
    }
}

impl<A: Appointments + 'static> Handler<HostUnit> for Native<A> {
    fn run<'a>(&'a self, _unit: &'a HostUnit, sent: &'a Stamped) -> Reply<'a, Applied> {
        Box::pin(async move {
            let c = &sent.command().what;
            let who = sent.who();
            let owner = self.core.owner();
            match self.word.does() {
                Does::Change => may_write(who, owner)?,
                Does::Read if !sees(who, owner) => return hidden(self.word, c),
                Does::Read => {}
            }
            self.core.apply(self.word, c).await
        })
    }
}

/// The answer to a reader who does not see the appointments: `event.get` as for an appointment that is not there, a list as an
/// empty one; nothing is read, so a known and an unknown id answer alike.
fn hidden(word: Word, c: &Invocation) -> Result<Applied, Refusal> {
    let mut done = Applied::default();
    match word {
        Word::Get => {
            return Err(refuse(
                "unknown-record",
                404,
                format!("no appointment {}", c.record.as_deref().unwrap_or_default()),
            ));
        }
        Word::List => "event-list:0".clone_into(&mut done.text),
        Word::Search => "event-search:0".clone_into(&mut done.text),
        _ => "calendar-list:0".clone_into(&mut done.text),
    }
    Ok(done)
}

impl<A: Appointments + 'static> EventCore<A> {
    /// Run `word` with the arguments of `c` (who may was asked before).
    pub(crate) async fn apply(&self, word: Word, c: &Invocation) -> Result<Applied, Refusal> {
        match word {
            Word::Create => self.create(c).await,
            Word::Update => self.update(c).await,
            Word::Delete => self.delete(c).await,
            Word::Get => self.get(c).await,
            Word::List => self.list(c).await,
            Word::Search => self.search(c).await,
            Word::CalendarCreate => self.create_calendar(c).await,
            Word::CalendarList => self.list_calendars(c).await,
            Word::CalendarRename => self.rename_calendar(c).await,
            Word::CalendarDelete => self.delete_calendar_cmd(c).await,
        }
    }
}

/// The handlers of every word over `core`, as the host takes them.
#[must_use]
pub fn natives<A: Appointments + 'static>(
    core: &Arc<EventCore<A>>,
) -> Vec<Box<dyn Handler<HostUnit>>> {
    Word::ALL
        .iter()
        .map(|w| Box::new(Native::new(*w, Arc::clone(core))) as Box<dyn Handler<HostUnit>>)
        .collect()
}
