//! The SECOND LOCK: `EventRules` refuse a bot and a stranger on their own. The first lock (fs-rpc refuses a bot without a run) would
//! hide a missing second one, so it is not in the way here.
//!
//! The direct tests ask the `EventCore` that `Guarded` wraps with a hand-made `Context` (`Guarded` itself takes no context from
//! outside): the verdict `Guarded` asks before every write, and the page the core answers. The core does not ask its rules in
//! `apply` (that is the step of `Guarded`), so "nothing is written" for a bot is shown by the one test through the door: a bot
//! that HAS a run seat whose profile permits the command.
//!
//! MISSING: `no-connection`. `Caller` has only the variant `Connection` and is `non_exhaustive`, so no context without a connection
//! can be made outside fs-interfaces; that branch of `EventRules` has no test.
//!
//! Pattern: Scenario test + counter-proof (`AllowAll`) + Test double (Fake of the port `Permits`).
#![cfg(unix)]
#![allow(clippy::field_reassign_with_default)] // `PageQuery` is `#[non_exhaustive]`: built by Default plus assignment

mod common;

use std::sync::Arc;

use common::{AllowAll, berlin, core, invoke, local, me, page_with};
use fs_events::draft::{AppointmentQuery, Appointments, ObjectId, Trash};
use fs_events::ids::person;
use fs_interfaces::formsource_capnp::form_source;
use fs_interfaces::module::{
    Actor, Ask, Caller, Connection, Context, ModuleCore, ModuleRead, PageQuery, Verdict,
};
use fs_interfaces::object::{Budget, Frame, Permit, Permits, ProfileRef, Reply, SECONDS, STEPS};
use fs_module_event::LocalAppointments;
use fs_module_event_service::{
    COMMAND_CALENDAR_CREATE, COMMAND_CALENDAR_DELETE, COMMAND_CALENDAR_LIST,
    COMMAND_CALENDAR_RENAME, COMMAND_CREATE, COMMAND_DELETE, COMMAND_GET, COMMAND_LIST,
    COMMAND_SEARCH, COMMAND_UPDATE, EventCore, FORM_BARS, NOT_A_PERSON, NOT_THE_OWNER,
};
use fs_rpc::{AllBots, FixedPerson, Guarded, OsUserIsPerson, Ports, READ_COMMAND};
use fs_types::{PersonRef, Utc};
use tokio::sync::oneshot;
use tokio::task::LocalSet;

/// Every command of the module (the reads go through `apply` too, so they are a second way to the data) and the page read.
const KEYS: [&str; 11] = [
    READ_COMMAND,
    COMMAND_CREATE,
    COMMAND_UPDATE,
    COMMAND_DELETE,
    COMMAND_GET,
    COMMAND_LIST,
    COMMAND_SEARCH,
    COMMAND_CALENDAR_LIST,
    COMMAND_CALENDAR_CREATE,
    COMMAND_CALENDAR_RENAME,
    COMMAND_CALENDAR_DELETE,
];

const MEET: [(&str, &str); 3] = [
    ("title", "Meet"),
    ("start", "2026-12-01T09:00:00"),
    ("end", "2026-12-01T10:00:00"),
];

/// A context on a living connection (the returned `Connection` keeps it alive).
fn context(actor: Actor, person: PersonRef) -> (Context, Connection) {
    let connection = Connection::new();
    let who = Caller::Connection {
        system_id: "1000".into(),
        system_name: None,
    };
    let cx = Context::from_connection(who, actor, person).over(&connection);
    (cx, connection)
}

/// The reason `core` refuses `command` for `cx`, or `None` when it allows it.
fn reason(core: &EventCore<LocalAppointments>, cx: &Context, command: &str) -> Option<String> {
    match core
        .rules()
        .may(&Ask::new(cx, command, None, Utc::from_millis(0)))
    {
        Verdict::Allow => None,
        Verdict::Deny { reason } => Some(reason),
        _ => Some("unknown verdict".into()),
    }
}

async fn rows(core: &EventCore<LocalAppointments>, cx: &Context) -> usize {
    let mut query = PageQuery::default();
    query.form = FORM_BARS.into();
    query.scope = "all".into();
    query.limit = 100;
    core.page(cx, query).await.unwrap().records.len()
}

/// A store with one appointment, made by the owner through the door; its record id.
async fn with_one_appointment() -> (Arc<LocalAppointments>, ObjectId, String) {
    let dir = tempfile::Builder::new().prefix("fs").tempdir().unwrap();
    let (a, cal) = local().await;
    let (socket, _stop) = common::serve(dir.path(), a.clone(), cal).await;
    let c = fs_rpc::connect::<form_source::Client>(&socket)
        .await
        .unwrap();
    let made = invoke(&c.client, COMMAND_CREATE, "", &MEET).await;
    assert!(!made.failed, "{made:?}");
    (a, cal, made.record)
}

#[tokio::test(flavor = "current_thread")]
async fn the_module_itself_refuses_a_bot_and_a_stranger() {
    LocalSet::new()
        .run_until(async {
            let (a, cal, _) = with_one_appointment().await;
            let core = core(a, cal);
            let (owner, _a) = context(Actor::Person, me());
            let (bot, _b) = context(Actor::Bot, me());
            let (stranger, _c) = context(Actor::Person, person(2));
            for command in KEYS {
                assert_eq!(reason(&core, &owner, command), None, "{command}");
                assert_eq!(reason(&core, &bot, command).as_deref(), Some(NOT_A_PERSON));
                assert_eq!(
                    reason(&core, &stranger, command).as_deref(),
                    Some(NOT_THE_OWNER)
                );
            }
            assert_eq!(rows(&core, &owner).await, 1);
            assert_eq!(rows(&core, &bot).await, 0, "a bot read the appointments");
            assert_eq!(
                rows(&core, &stranger).await,
                0,
                "a stranger read the appointments"
            );
        })
        .await;
}

/// Counter-proof: with rules that allow everything the same bot and stranger are allowed and read.
#[tokio::test(flavor = "current_thread")]
async fn counter_proof_lax_rules_let_the_same_contexts_in() {
    LocalSet::new()
        .run_until(async {
            let (a, cal, _) = with_one_appointment().await;
            let core = EventCore::new(a, cal, Box::new(berlin()), Box::new(AllowAll));
            let (bot, _b) = context(Actor::Bot, me());
            let (stranger, _c) = context(Actor::Person, person(2));
            for cx in [&bot, &stranger] {
                for command in KEYS {
                    assert_eq!(reason(&core, cx, command), None, "{command}");
                }
                assert_eq!(rows(&core, cx).await, 1);
            }
        })
        .await;
}

/// Pattern: Test double (Fake) - every profile lists the keys of this test, with a large budget.
struct AllKeys;

impl Permits for AllKeys {
    fn permit<'a>(&'a self, _: &'a ProfileRef) -> Reply<'a, Permit> {
        let budget = Budget::of([(STEPS, 1000), (SECONDS, 3600)]);
        let permit = Permit::of(KEYS, Vec::new(), budget).expect("permit");
        Box::pin(std::future::ready(Ok(permit)))
    }
}

/// `core` behind the door of ONE run the owner started: every connection on `event.sock` in `dir` is a bot of that run.
async fn serve_run(
    dir: &std::path::Path,
    core: EventCore<LocalAppointments>,
) -> (std::path::PathBuf, oneshot::Sender<()>) {
    let starter = Ports::new(OsUserIsPerson, FixedPerson(me()));
    let own = fs_rpc::Caller::new(fs_rpc::own_user_id().expect("own user id"), None);
    let by = starter.seat(&own, None).expect("a person");
    let run = starter
        .start_run(
            &by,
            ProfileRef::named("test").expect("a name"),
            Frame::new("test", "test"),
            Utc::from_millis(0),
        )
        .await
        .expect("started");
    let ports = Ports::new(AllBots, FixedPerson(me())).with_permits(AllKeys);
    let door = Guarded::new(core, ports).door(run);
    let socket = dir.join("event.sock");
    let bound = fs_rpc::bind_socket(&socket).await.unwrap();
    let (stop, stopped) = oneshot::channel::<()>();
    tokio::task::spawn_local(async move {
        let _ = fs_rpc::serve_callers(bound, door, async {
            let _ = stopped.await;
        })
        .await;
    });
    (socket, stop)
}

/// Both locks in a row: the profile of the run lets the bot through the first, the module refuses it (`not-a-person`).
#[tokio::test(flavor = "current_thread")]
async fn a_bot_whose_run_permits_the_command_is_refused_by_the_module() {
    let dir = tempfile::Builder::new().prefix("fs").tempdir().unwrap();
    LocalSet::new()
        .run_until(async {
            let (a, cal, kept) = with_one_appointment().await;
            let (socket, _stop) = serve_run(dir.path(), core(a.clone(), cal)).await;
            let c = fs_rpc::connect::<form_source::Client>(&socket)
                .await
                .unwrap();
            let s = &c.client;
            let own = fs_module_event_service::record_id(cal);
            let before = a.calendars(Trash::Include).await.unwrap();
            for answer in [
                invoke(s, COMMAND_CREATE, "", &MEET).await,
                invoke(s, COMMAND_UPDATE, &kept, &[("title", "Hacked")]).await,
                invoke(s, COMMAND_DELETE, &kept, &[]).await,
                invoke(s, COMMAND_GET, &kept, &[]).await,
                invoke(s, COMMAND_LIST, "", &[]).await,
                invoke(s, COMMAND_SEARCH, "", &[("text", "Meet")]).await,
                invoke(s, COMMAND_CALENDAR_LIST, "", &[]).await,
                invoke(s, COMMAND_CALENDAR_CREATE, "", &[("title", "Hacked")]).await,
                invoke(s, COMMAND_CALENDAR_RENAME, &own, &[("title", "Hacked")]).await,
                invoke(s, COMMAND_CALENDAR_DELETE, &own, &[]).await,
            ] {
                assert!(answer.failed, "{answer:?}");
                assert_eq!(answer.kind, "form-source-forbidden");
                assert_eq!(answer.detail, NOT_A_PERSON, "{answer:?}");
            }
            let real = a
                .list(&AppointmentQuery::default(), None, 100)
                .await
                .unwrap()
                .items;
            assert!(real.len() == 1 && real[0].title == "Meet", "{real:?}");
            assert_eq!(a.calendars(Trash::Include).await.unwrap(), before);
            // the read passes the door too; the module answers it with nothing
            let shown = page_with(s, FORM_BARS, "all", "", 100).await.unwrap();
            assert!(shown.rows.is_empty() && shown.may.is_empty());
            assert_eq!((shown.total, shown.next.as_str()), (None, ""));
        })
        .await;
}

/// A run on the owner's own seat carries the person, but nobody typed it: the module treats it like a bot.
#[tokio::test(flavor = "current_thread")]
async fn a_run_on_the_owners_seat_gets_no_owner_rules() {
    LocalSet::new()
        .run_until(async {
            let (a, cal, _) = with_one_appointment().await;
            let core = core(a, cal);
            let (seat, _a) = context(Actor::Person, me());
            let run = seat.in_run(ProfileRef::named("test").expect("a name"));
            for command in KEYS {
                assert_eq!(reason(&core, &run, command).as_deref(), Some(NOT_A_PERSON));
            }
            assert_eq!(rows(&core, &run).await, 0, "a run read the appointments");
        })
        .await;
}

/// Nothing can be taken back: no change is named, so the door cannot let a revert through, not even for the owner.
#[tokio::test(flavor = "current_thread")]
async fn no_change_has_a_command_to_take_back() {
    LocalSet::new()
        .run_until(async {
            let (a, cal, made) = with_one_appointment().await;
            let core = core(a, cal);
            let (owner, _a) = context(Actor::Person, me());
            for change in [made.as_str(), "", "no-change"] {
                assert_eq!(core.command_of(&owner, change).await.unwrap(), None);
            }
        })
        .await;
}
