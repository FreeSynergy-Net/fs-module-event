//! The ONE way the event module comes into being, for the service, the sample and a linked program.
//!
//! Pattern: Factory Method - the sheet (the embedded copy of `catalog/commands.json`, held byte for byte equal by a test) is read once
//! by the typed catalog; the declaration, the rights rule and the parameters of the natives come from it, never from code. The natives
//! are registered into the host's handlers by the host's own start (`ObjectHost::start_with`: the shared handlers of the sheet's kinds,
//! then every native under the secret floor, then the check that the declared words and the handlers are the same set). Fail closed:
//! a native the sheet does not declare, a declared word without a native, a sheet without a rights rule and a store that does not open
//! are no start.

use std::io;
use std::sync::Arc;

use fs_events::draft::{Appointments, PersonRef};
use fs_kernel_interfaces::object::Handler;
use fs_kernel_module::{CommandKind, ModuleCatalog, declaration};
use fs_kernel_rights::RightsCatalog;
use fs_module_event::LocalAppointments;
use fs_object_host::{
    HostRights, HostUnit, JsonSheet, Natives, ObjectHost, SheetSource as _, StartProblem,
    shipped_words,
};
use fs_objects::{OpenOptions, TursoStore};

use crate::calendar::ensure_own_calendar;
use crate::core::EventCore;
use crate::errors::refusal_of;
use crate::forms::PROVIDER;
use crate::host::EventHost;
use crate::natives::natives;
use crate::zone::DefaultZone;

/// The embedded copy of `catalog/commands.json` (the sheet).
pub const COMMANDS: &str = include_str!("../data/commands.json");
/// The embedded copy of `catalog/forms.json`.
pub const FORMS: &str = include_str!("../data/forms.json");

/// The name in front of every line of the module.
pub(crate) const NAME: &str = "fs-event-service";

fn start_problem(says: &'static str, part: &str) -> StartProblem {
    StartProblem {
        says,
        kind: String::new(),
        part: part.into(),
    }
}

/// The host of `core` with these `handlers` as its natives (the real ones are [`natives`]; a kit row hands in fewer or more).
///
/// # Errors
/// [`StartProblem`]: the sheet does not read or names no rights rule, the declaration is refused, or the host does not start (a native
/// the sheet does not declare, a declared word without a handler, a key taken twice).
pub fn host_with<A: Appointments + 'static>(
    core: Arc<EventCore<A>>,
    handlers: Vec<Box<dyn Handler<HostUnit>>>,
) -> Result<EventHost<A>, StartProblem> {
    let sheet = JsonSheet::parse(PROVIDER, COMMANDS, FORMS)?;
    let catalog = ModuleCatalog::parse(COMMANDS)
        .map_err(|e| start_problem("host.sheet.json", &e.to_string()))?;
    let declared = declaration(&catalog.declared_commands(|_| CommandKind::Set))
        .map_err(|e| start_problem("host.sheet.declaration", e.detail()))?;
    let kinds = sheet.kinds()?;
    let rule = sheet
        .rights_name()?
        .ok_or_else(|| start_problem("host.sheet.rights", "the sheet names no rights rule"))?;
    let owner = core.owner().clone();
    let rights = HostRights::named(&rule, &RightsCatalog::standard(), &owner)?;
    // The host's own store holds nothing (the sheet declares no kind; the appointments are the provider's): in memory, owned by the owner.
    let options = OpenOptions::default()
        .with_sensitive_unencrypted()
        .with_owner(owner.clone());
    let store = futures_executor::block_on(TursoStore::open_with(":memory:", options))
        .map_err(|e| start_problem("host.store", &e.to_string()))?;
    let forms = sheet.form_entries()?;
    let host = ObjectHost::start_with(
        PROVIDER,
        Arc::new(store),
        owner,
        rights,
        declared,
        kinds,
        &shipped_words(),
        Natives::of(handlers, sheet.declared_params()),
    )?;
    Ok(EventHost::new(host.with_forms(forms), core))
}

/// The host of `core` with all its natives.
///
/// # Errors
/// As [`host_with`].
pub fn host_of<A: Appointments + 'static>(
    core: Arc<EventCore<A>>,
) -> Result<EventHost<A>, StartProblem> {
    let handlers = natives(&core);
    host_with(core, handlers)
}

/// The module over a provider (the store, or the sample data): say the default zone, make sure the own calendar is there (told in the
/// log). A zone that is not known is told, not guessed: new times are then refused.
///
/// # Errors
/// The own calendar cannot be read or made.
pub async fn core_over<A: Appointments + 'static>(
    appointments: Arc<A>,
    me: PersonRef,
    zone: Box<dyn DefaultZone>,
    sample: bool,
) -> io::Result<Arc<EventCore<A>>> {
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
        .map_err(|e| io::Error::other(refusal_of(&e).detail().to_owned()))?;
    let core = EventCore::new(appointments, me, calendar.id, zone);
    Ok(Arc::new(if sample { core.as_sample() } else { core }))
}

/// The provider over the store at `path` (`:memory:` is volatile), acting for `me`, on the clock of the system.
///
/// # Errors
/// The store does not open (a damaged file, a folder that is not there): the module does not start, nothing is set aside or made new.
pub async fn open_store(path: &str, me: &PersonRef) -> io::Result<Arc<LocalAppointments>> {
    let store = LocalAppointments::open(path, me.clone(), Arc::new(fs_types::SystemClock))
        .await
        .map_err(|e| io::Error::other(refusal_of(&e).detail().to_owned()))?;
    Ok(Arc::new(store))
}

/// A [`StartProblem`] as the error of a start.
#[allow(clippy::needless_pass_by_value)] // used as a `map_err` function: it takes the error by value
pub(crate) fn unusable(problem: StartProblem) -> io::Error {
    io::Error::other(problem.to_string())
}
