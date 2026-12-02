//! `fs-event-service serve`: the options, the data folder, the store, the serving.
//!
//! Pattern: Template method over fs-rpc `run_until_signal_serving` – registers the signals, binds the socket (a second server on the
//! same socket does not start: it is served by somebody else, so one service per person), starts the heartbeat
//! (`Serving::with_heartbeat`), opens the store, serves until a signal or
//! `Control.stop`. The data lives in `$XDG_DATA_HOME/freesynergy/modules/event/` (0700). Returns the exit code. Without the person
//! "me" of the module person the service does not start (it waits a while, then says so in one line).

use std::ffi::OsString;
use std::io::{self, Write};
use std::sync::Arc;
use std::time::Duration;

use fs_event::{Clock, LocalAppointments};
use fs_events::draft::Appointments;
use fs_interfaces::owner::LocalOwner;
use fs_rpc::{
    ServerIdentity, ServerOptions, Serving, default_data_dir, prepare_data_dir,
    run_until_signal_serving,
};
use fs_types::PersonRef;

use crate::calendar::ensure_own_calendar;
use crate::core::EventCore;
use crate::errors::refusal_of;
use crate::rules::EventRules;
use crate::service::EventService;
use crate::wait_me::{OWNER_RETRY_EVERY, OWNER_RETRY_FOR, no_me_message, wait_for_owner};
use crate::zone::{DefaultZone, FixedZone, SystemZone};

/// The name of the module for the socket (`$XDG_RUNTIME_DIR/freesynergy/event.sock`), for `Control.version` and for the data folder
/// `modules/event`: the module name is the contract name.
pub const PROGRAM: &str = crate::forms::PROVIDER;
/// The name of the sample service for its socket (`event-sample.sock`): never the file of the real module.
pub const SAMPLE_PROGRAM: &str = "event-sample";

const NAME: &str = "fs-event-service";
const USAGE: &str = "fs-event-service [serve] [--socket PATH] [--data DIR] [--instance DOMAIN] [--sample]\nDefaults: $XDG_RUNTIME_DIR/freesynergy/event.sock (event-sample.sock with --sample), $XDG_DATA_HOME/freesynergy/modules/event\nServes the form source of the module event (forms bars-in-time, single-record; commands event.create, event.update, event.delete); the actor of a request is the user of the connection.\n--sample serves the fixed sample appointments (read only, nothing is written; hello says fake; its own socket). Without --sample the service waits up to 30 s for the person \"me\" of the module person.";

/// The socket name of the service: the real one, or the sample one.
#[must_use]
pub const fn socket_program(sample: bool) -> &'static str {
    if sample { SAMPLE_PROGRAM } else { PROGRAM }
}

/// The words of `serve` with the data folder of this module where none was given; a leading `serve` is dropped.
fn words(args: impl IntoIterator<Item = OsString>) -> Vec<OsString> {
    let mut args: Vec<OsString> = args.into_iter().collect();
    if args.first().is_some_and(|a| a == "serve") {
        args.remove(0);
    }
    if !args.iter().any(|a| a == "--data")
        && let Some(dir) = default_data_dir(&format!("modules/{PROGRAM}"))
    {
        args.push("--data".into());
        args.push(dir.into_os_string());
    }
    args
}

/// The words without `--sample`, and whether it was there (the one word of this module that fs-rpc does not know).
fn take_sample(args: Vec<OsString>) -> (bool, Vec<OsString>) {
    let sample = args.iter().any(|a| a == "--sample");
    (
        sample,
        args.into_iter().filter(|a| a != "--sample").collect(),
    )
}

/// Run the server with `args` for the person `owner` names; the exit code: 0 after a signal or `--help`, 2 for a mistake in the
/// words, 1 when there is no owner or serving failed.
#[must_use]
pub fn serve_command(args: impl IntoIterator<Item = OsString>, owner: &dyn LocalOwner) -> i32 {
    serve_with(args, owner, &mut io::stderr())
}

/// [`serve_command`] with the words for the person written to `err` (a test reads them).
#[must_use]
pub fn serve_with(
    args: impl IntoIterator<Item = OsString>,
    owner: &dyn LocalOwner,
    err: &mut dyn Write,
) -> i32 {
    serve_waiting(args, owner, err, (OWNER_RETRY_EVERY, OWNER_RETRY_FOR))
}

/// [`serve_with`] with the time to wait for the person "me" as `(every, within)`; a test makes it short.
#[must_use]
pub fn serve_waiting(
    args: impl IntoIterator<Item = OsString>,
    owner: &dyn LocalOwner,
    err: &mut dyn Write,
    (every, within): (Duration, Duration),
) -> i32 {
    let (sample, args) = take_sample(words(args));
    let options = match ServerOptions::parse(socket_program(sample), args) {
        Ok(Some(options)) => options,
        Ok(None) => {
            println!("{USAGE}");
            return 0;
        }
        Err(problem) => {
            let _ = writeln!(err, "{NAME}: {problem}");
            return 2;
        }
    };
    let (socket, data) = (options.socket, options.data);
    // The heartbeat starts right after the bind, before the store is opened (fs-rpc `Serving::with_heartbeat`), on every system.
    let serving =
        Serving::new(ServerIdentity::new(NAME, env!("CARGO_PKG_VERSION"))).with_heartbeat();
    let served = if sample {
        run_until_signal_serving(&socket, serving, || async move {
            let sample = fs_events::sample();
            let me = sample.calendars[0].owner.clone();
            let fixed = FixedZone(fs_events::zone::iana("Europe/Berlin"));
            start(Arc::new(sample.fake()), me, Box::new(fixed), true).await
        })
    } else {
        // Without a "me" the service does not start: no anonymous owner, no placeholder. The module person makes "me" at its first start.
        let me = match wait_for_owner(owner, every, within) {
            Ok(me) => me,
            Err(why) => {
                let _ = writeln!(err, "{NAME}: {}", no_me_message(&why));
                return 1;
            }
        };
        run_until_signal_serving(&socket, serving, || async move {
            let data = prepare_data_dir(&data)?;
            let file = data.join("objects.db");
            let path = file
                .to_str()
                .ok_or_else(|| io::Error::other("the data folder has no text name"))?;
            let store = LocalAppointments::open(path, me.clone(), Clock::system())
                .await
                .map_err(|e| io::Error::other(refusal_of(&e).detail))?;
            start(Arc::new(store), me, Box::new(SystemZone), false).await
        })
    };
    match served {
        Ok(()) => 0,
        Err(e) if e.kind() == io::ErrorKind::Interrupted => {
            let _ = writeln!(err, "{NAME}: {e}");
            0
        }
        Err(e) => {
            let _ = writeln!(err, "{NAME}: {e}");
            1
        }
    }
}

/// The one start of the service over a provider: say the default zone, make sure the own calendar is there (told in the log), build
/// the guarded core. A zone that is not known is told, not guessed: new times are then refused.
async fn start<A: Appointments + 'static>(
    appointments: Arc<A>,
    me: PersonRef,
    zone: Box<dyn DefaultZone>,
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
    let rules = Box::new(EventRules::new(me.clone()));
    let mut core = EventCore::new(appointments, calendar.id, zone, rules);
    if sample {
        core = core.as_sample();
    }
    let service = EventService::new(core, me, |why| log_dropped(&format!("{why:?}")));
    Ok(service)
}

fn log_dropped(why: &str) {
    eprintln!("{NAME}: connection dropped, the system did not say who it is: {why}");
}
