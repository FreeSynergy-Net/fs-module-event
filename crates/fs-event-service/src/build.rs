//! The ONE way the event module comes into being, for both composition roots: the service binary (`serve.rs`) and the maker of
//! a linked program (`maker.rs`).
//!
//! Pattern: Factory Method - the data folder, the owner (ready, never asked for here), who on a connection is a person and the
//! zone of new appointments come from the composition root; no owner, a data folder that is not private or a store that fails
//! make no module. Deviation: the store of `fs-event` reads the system clock itself (its `Clock` cannot take the one of the start
//! value), and the zone is not part of the start value, so it is a second argument.

use std::io;
use std::sync::Arc;

use fs_events::draft::Appointments;
use fs_module_event::{Clock, LocalAppointments};
use fs_rpc::{Ports, Start, prepare_data_dir};
use fs_types::PersonRef;

use crate::calendar::ensure_own_calendar;
use crate::core::EventCore;
use crate::errors::refusal_of;
use crate::rules::EventRules;
use crate::service::EventService;
use crate::zone::DefaultZone;

/// The module over its store `objects.db` in [`Start::data`]. Call it inside the `LocalSet` of the program.
///
/// # Errors
/// The start value has no owner (nothing is made or opened then), the data folder is not private to this user or cannot be
/// made, or as [`build_over`].
pub async fn build(
    start: &Start,
    zone: Box<dyn DefaultZone>,
) -> io::Result<EventService<LocalAppointments>> {
    let me = start
        .owner()
        .cloned()
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "the start value has no owner"))?;
    let ports = start.ports()?;
    let data = prepare_data_dir(start.data())?;
    let file = data.join("objects.db");
    let path = file
        .to_str()
        .ok_or_else(|| io::Error::other("the data folder has no text name"))?;
    let store = LocalAppointments::open(path, me.clone(), Clock::system())
        .await
        .map_err(|e| io::Error::other(refusal_of(&e).detail))?;
    build_over(Arc::new(store), me, zone, ports, false).await
}

/// The module over a provider (the store, or the sample data) behind the door: say the default zone, make sure the own calendar
/// is there (told in the log), guard the core with the rules of `me`. A zone that is not known is told, not guessed: new times
/// are then refused.
///
/// # Errors
/// The own calendar cannot be read or made.
///
/// # Panics
/// Outside a `LocalSet`.
pub async fn build_over<A: Appointments + 'static>(
    appointments: Arc<A>,
    me: PersonRef,
    zone: Box<dyn DefaultZone>,
    ports: Ports,
    sample: bool,
) -> io::Result<EventService<A>> {
    let log = |m: &str| eprintln!("{NAME}: {m}");
    let known = match zone.zone() {
        Ok(z) => {
            log(&format!("default zone {} from {}", z.id(), zone.source()));
            Some(z)
        }
        Err(why) => {
            log(&format!("no default zone, new times are refused: {why}"));
            None
        }
    };
    let (calendar, _) = ensure_own_calendar(&*appointments, &me, known.as_ref(), &log)
        .await
        .map_err(|e| io::Error::other(refusal_of(&e).detail))?;
    let rules = Box::new(EventRules::new(me));
    let mut core = EventCore::new(appointments, calendar.id, zone, rules);
    if sample {
        core = core.as_sample();
    }
    Ok(EventService::guarding(core, ports, |why| {
        eprintln!("{NAME}: connection dropped, the system did not say who it is: {why:?}");
    }))
}

/// The name in front of every line of the module.
pub(crate) const NAME: &str = "fs-event-service";
