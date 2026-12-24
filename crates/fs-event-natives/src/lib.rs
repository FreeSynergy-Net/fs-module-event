//! `fs-module-event-natives`: the event module as sheet plus natives. The object host serves the sheet (`catalog/commands.json`, made
//! from `commands.toml`): its declaration, its rights rule (`owner-only`) and the door; the words of the appointments and the calendars
//! are the natives of this crate (`natives.rs`, one handler per command key), over the provider `LocalAppointments` of `fs-module-event`.
//! The three forms (`bars-in-time@1.1.0`, `single-record@1.2.0`, the calendars as `rows@1.0.0`) are answered by [`EventHost`].
//!
//! Nobody names the actor: the connection only decides who may call, the owner is the person "me" of the module person (the service
//! stays up and says `not-set-up-yet` until it exists). Who reads and who writes is ONE decision (`sees.rs`). The data lives in
//! `$XDG_DATA_HOME/freesynergy/modules/event/objects.db`, the socket is `event.sock`.
//!
//! A program that links the module in gets it through [`maker()`] (feature `maker`).
//!
//! Pattern: Facade – this file only declares modules and re-exports.

#![deny(missing_docs)]
#![warn(clippy::pedantic)]

mod args;
mod args_parts;
mod args_people;
mod calendar;
mod calendar_cmds;
mod calendar_edit;
mod catalog_file;
mod commands;
mod core;
mod describe;
mod errors;
mod forms;
mod host;
#[cfg(feature = "maker")]
mod maker;
mod names;
mod natives;
mod reads;
mod rows;
mod sees;
mod service;
mod start;
mod wall;
mod zone;

pub use args::{CREATE_ARGS, DELETE_ARGS, EventArgs, UPDATE_ARGS};
pub use args_people::{ROLE_WORDS, max_participants, participants_of, participants_text};
pub use calendar::{OWN_CALENDAR, ensure_own_calendar};
pub use calendar_cmds::{
    CALENDAR_CREATE_ARGS, CALENDAR_LIST_ARGS, COMMAND_CALENDAR_CREATE, COMMAND_CALENDAR_LIST,
};
pub use calendar_edit::{
    CALENDAR_DELETE_ARGS, CALENDAR_RENAME_ARGS, COMMAND_CALENDAR_DELETE, COMMAND_CALENDAR_RENAME,
};
pub use catalog_file::{read_type_catalog, type_catalog_bytes, type_registry};
pub use core::EventCore;
pub use describe::{EVENT, EventType, PROGRAM as TYPE_PROGRAM};
pub use errors::refusal_of;
pub use forms::{
    COMMAND_CREATE, COMMAND_DELETE, COMMAND_GET, COMMAND_LIST, COMMAND_SEARCH, COMMAND_UPDATE,
    FORM_BARS, FORM_RECORD, FORM_ROWS, PAGE_MAX, PROVIDER, SCOPE_ALL, SCOPE_CALENDARS,
};
pub use host::{EventHost, LEVEL};
#[cfg(feature = "maker")]
pub use maker::{EventMaker, maker};
pub use names::{PROGRAM, SAMPLE_PROGRAM, socket_program};
pub use natives::{Native, Word, natives};
pub use reads::{GET_ARGS, LIST_ARGS, SEARCH_ARGS};
pub use rows::{bar, record_id, whole};
pub use sees::{NO_CONNECTION, NOT_A_PERSON, NOT_THE_OWNER, may_write, sees};
pub use service::{EventService, STORE_FILE};
pub use start::{COMMANDS, FORMS, core_over, host_of, host_with, open_store};
pub use wall::{date_of, day_of, exists, local_of, rfc3339, wall_of};
pub use zone::{DefaultZone, FixedZone, SystemZone};
