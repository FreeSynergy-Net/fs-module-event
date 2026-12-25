//! `fs-event-service`: the event module as a service (one process per person) over fs-rpc. It serves the form source of the module
//! `event` as `Guarded<EventCore<A>>` (rights: `EventRules`): the forms `bars-in-time@1.1.0` and `single-record@1.2.0` and the
//! commands `event.create`, `event.update`, `event.delete`, `calendar.create` and the reads `event.get`, `event.list`, `event.search`, `calendar.list`. The appointments are the port `Appointments` (here `LocalAppointments`
//! of `fs-event`).
//!
//! Nobody names the actor: the connection only decides who may call (fs-rpc admits the same user, read from the system), the owner is
//! the person "me" of the module person (the service stays up and says `not-set-up-yet` until it exists). The data lives in
//! `$XDG_DATA_HOME/freesynergy/modules/event/`, the socket is `event.sock`.
//!
//! A program that links the module in gets it through [`maker()`] (feature `maker`) and [`build`]; asking the module `person`
//! for the owner is the work of the service binary (feature `service`), started through the shell (`start.rs`: [`EventModule`]).
//!
//! Pattern: Facade – this file only declares modules and re-exports.

#![deny(missing_docs)]
#![warn(clippy::pedantic)]
// The generated `Server` trait is async for every method, also those that never wait.
#![allow(clippy::unused_async_trait_impl)]

mod args;
mod args_parts;
mod args_people;
mod args_when;
mod beat;
mod build;
mod calendar;
mod calendar_cmds;
mod calendar_edit;
mod catalog_file;
mod commands;
mod core;
mod describe;
mod errors;
mod forms;
#[cfg(feature = "maker")]
mod maker;
mod names;
mod reads;
mod rows;
mod rules;
mod service;
#[cfg(feature = "service")]
mod start;
mod wall;
mod zone;

pub use args::{CREATE_ARGS, DELETE_ARGS, EventArgs, UPDATE_ARGS};
#[allow(deprecated)] // the wrapper of 0.1.1, to go in the next breaking bundle
pub use beat::{Beating, start_beat};
pub use build::{build, build_over};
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
    FORM_BARS, FORM_RECORD, FORM_ROWS, LEVEL, PAGE_MAX, PROVIDER, SCOPE_ALL, SCOPE_CALENDARS,
};
#[cfg(feature = "maker")]
pub use maker::{EventMaker, maker};
pub use names::{PROGRAM, SAMPLE_PROGRAM, socket_program};
pub use reads::{GET_ARGS, LIST_ARGS, SEARCH_ARGS};
pub use rows::{bar, record_id, whole};
pub use rules::{EventRules, NO_CONNECTION, NOT_A_PERSON, NOT_THE_OWNER};
pub use service::EventService;
#[cfg(feature = "service")]
pub use start::EventModule;
pub use wall::{date_of, day_of, local_of, rfc3339, wall_of, wall_text};
pub use zone::{DefaultZone, FixedZone, SystemZone};
