//! What the module says about itself, and the refusals it speaks.
//!
//! Pattern: Adapter – the names of `catalog/forms.json` and `catalog/commands.json` as constants, and a failure of the store or of a
//! call as the `Refusal` of the module contract (`fs_interfaces::module`); the wrapper adds the prefix `form-source-`.

#![allow(clippy::field_reassign_with_default)] // `Refusal` is `#[non_exhaustive]`: built by Default plus assignment
#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract `ModuleCore`

use fs_interfaces::forms::parse_key;
use fs_interfaces::module::Refusal;

/// Who the service says it is in `hello`; the module name, the contract and the socket name (`event.sock`).
pub const PROVIDER: &str = "event";
/// The level of `FormSource` this core says: 1 = page and invoke (the wrapper answers the levels above; nothing is logged for
/// taking back yet, so `revert` is `not-revertible` and `changes` is empty).
pub const LEVEL: u32 = 1;
/// The appointments as bars on a time axis; `catalog/forms.json` declares it as `1.1.0`.
pub const FORM_BARS: &str = "bars-in-time@1.1.0";
/// One appointment as a whole (scope = its id): the preview and the values an edit dialog starts with; declared as `1.2.0`.
pub const FORM_RECORD: &str = "single-record@1.2.0";
/// The scope of the bars: every appointment (the month is cut by the block); `all?text=..&from=..&to=..&trash=..` filters it (`reads.rs`).
pub const SCOPE_ALL: &str = "all";
/// The commands, the capability keys of `catalog/commands.json`.
pub const COMMAND_CREATE: &str = "event.create";
/// `event.update`: change an appointment (only the given fields).
pub const COMMAND_UPDATE: &str = "event.update";
/// `event.delete`: an appointment into the trash.
pub const COMMAND_DELETE: &str = "event.delete";
/// `event.get`: one appointment by id (read).
pub const COMMAND_GET: &str = "event.get";
/// `event.list`: appointments by time span and trash filter, paged (read).
pub const COMMAND_LIST: &str = "event.list";
/// `event.search`: appointments by text, time span and trash filter, paged (read).
pub const COMMAND_SEARCH: &str = "event.search";
/// The calendars as rows (scope `calendars`); `catalog/forms.json` declares it as `1.0.0`.
pub const FORM_ROWS: &str = "rows@1.0.0";
/// The scope of the calendars in the form `rows@1.0.0`; `catalog/forms.json` declares the form (`calendars?trash=only` for the trash).
pub const SCOPE_CALENDARS: &str = "calendars";
/// The most appointments of one page (and the page when the caller names no limit).
pub const PAGE_MAX: u32 = 500;

/// Which of its forms a key names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Served {
    /// `bars-in-time@1.1`.
    Bars,
    /// `single-record@1.2`.
    Record,
    /// `rows@1.0`: the calendars (scope `calendars`).
    Rows,
}

/// The form a key `name@x.y` or `name@x.y.z` names (the patch does not count), if this module draws it.
pub(crate) fn served(form: &str) -> Option<Served> {
    let (name, v) = parse_key(form)?;
    match (name, v.major, v.minor) {
        ("bars-in-time", 1, 1) => Some(Served::Bars),
        ("single-record", 1, 2) => Some(Served::Record),
        ("rows", 1, 0) => Some(Served::Rows),
        _ => None,
    }
}

/// A refusal of `kind` (without the prefix of the wire), with its status and a reason for people.
pub(crate) fn refuse(kind: &str, status: u16, detail: impl Into<String>) -> Refusal {
    let mut r = Refusal::default();
    kind.clone_into(&mut r.kind);
    r.status = status;
    r.detail = detail.into();
    r
}
