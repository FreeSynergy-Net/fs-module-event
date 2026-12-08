//! Who may: only the owner; a bot, another person and the sample data may not write. Two locks: fs-rpc refuses a bot without a run
//! at the door, `EventRules` refuse everybody but the owner (proven on their own in `rights_module.rs`). The counter-proof: rules
//! that say yes to everything let another person through, a bot without a run still gets nothing. Also: no "me" means no start.
//!
//! Pattern: Scenario test + counter-proof (mutant `AllowAll`).
#![cfg(unix)]

mod common;

use std::sync::Arc;
use std::time::Duration;

use common::{
    AllowAll, NO_RUN, core, invoke, local, me, page_with, refused_at_the_door, sample, serve_core,
};
use fs_event_service::EventCore;
use fs_events::draft::Appointments;
use fs_events::ids::person;
use fs_interfaces::formsource_capnp::form_source;
use fs_interfaces::owner::{LocalOwner, OwnerProblem};
use fs_rpc::{AllBots, OsUserIsPerson};
use fs_types::PersonRef;
use tokio::task::LocalSet;

#[derive(Clone, Copy)]
enum Stranger {
    Bot,
    OtherPerson,
}

const MEET: [(&str, &str); 3] = [
    ("title", "Meet"),
    ("start", "2026-12-01T09:00:00"),
    ("end", "2026-12-01T10:00:00"),
];

/// What a stranger gets for the three commands over a store with one appointment: whether each was refused, whether the store is as
/// it was, and how many rows it sees. A bot must be refused by the door, in its words, for the three commands and the read.
async fn stranger_runs(stranger: Stranger, lax: bool) -> ([bool; 3], bool, usize) {
    let dir = tempfile::Builder::new().prefix("fs").tempdir().unwrap();
    let (a, cal) = local().await;
    let kept = {
        let (s, _stop) = serve_core(dir.path(), core(a.clone(), cal), me(), OsUserIsPerson).await;
        let c = fs_rpc::connect::<form_source::Client>(&s).await.unwrap();
        let made = invoke(&c.client, "event.create", "", &MEET).await;
        assert!(!made.failed, "{made:?}");
        made.record
    };
    let second = dir.path().join("second");
    std::fs::create_dir(&second).unwrap();
    let rules: Box<dyn fs_interfaces::module::RightsRules> = if lax {
        Box::new(AllowAll)
    } else {
        Box::new(fs_event_service::EventRules::new(me()))
    };
    let core = EventCore::new(a.clone(), cal, Box::new(common::berlin()), rules);
    let (socket, _stop) = match stranger {
        Stranger::Bot => serve_core(&second, core, me(), AllBots).await,
        Stranger::OtherPerson => serve_core(&second, core, person(2), OsUserIsPerson).await,
    };
    let c = fs_rpc::connect::<form_source::Client>(&socket)
        .await
        .unwrap();
    let s = &c.client;
    let made = invoke(
        s,
        "event.create",
        "",
        &[
            ("title", "Intruder"),
            ("start", "2026-12-02T09:00:00"),
            ("end", "2026-12-02T10:00:00"),
        ],
    )
    .await;
    let changed = invoke(s, "event.update", &kept, &[("title", "Hacked")]).await;
    let deleted = invoke(s, "event.delete", &kept, &[]).await;
    let forbidden = |a: &common::Answer| a.failed && a.kind == "form-source-forbidden";
    let shown = page_with(s, "bars-in-time@1.1.0", "all", "", 100).await;
    let seen = match stranger {
        Stranger::Bot => {
            for answer in [&made, &changed, &deleted] {
                assert_eq!(answer.detail, NO_RUN, "{answer:?}");
            }
            refused_at_the_door(shown);
            0
        }
        Stranger::OtherPerson => shown.unwrap().rows.len(),
    };
    let real = a
        .list(&fs_events::draft::AppointmentQuery::default(), None, 100)
        .await
        .unwrap()
        .items;
    let untouched = real.len() == 1 && real[0].title == "Meet";
    (
        [forbidden(&made), forbidden(&changed), forbidden(&deleted)],
        untouched,
        seen,
    )
}

#[tokio::test(flavor = "current_thread")]
async fn a_bot_and_another_person_are_refused_and_see_nothing() {
    for stranger in [Stranger::Bot, Stranger::OtherPerson] {
        LocalSet::new()
            .run_until(async {
                let (refused, untouched, seen) = stranger_runs(stranger, false).await;
                assert_eq!(refused, [true; 3]);
                assert!(untouched, "the store changed");
                assert_eq!(seen, 0, "a stranger sees no appointment");
            })
            .await;
    }
}

/// Counter-proof (mutant): with rules that allow everything another person gets through, so that refusal above is the rules; a bot
/// without a run still gets nothing (the door).
#[tokio::test(flavor = "current_thread")]
async fn rules_that_allow_everything_let_another_person_through() {
    LocalSet::new()
        .run_until(async {
            let (refused, untouched, seen) = stranger_runs(Stranger::OtherPerson, true).await;
            assert_eq!(refused, [false; 3], "the mutant must not refuse");
            assert!(!untouched);
            assert_eq!(seen, 1);
            let (refused, untouched, seen) = stranger_runs(Stranger::Bot, true).await;
            assert_eq!(refused, [true; 3], "the door let a bot write");
            assert!(untouched, "the store changed");
            assert_eq!(seen, 0);
        })
        .await;
}

#[tokio::test(flavor = "current_thread")]
async fn the_sample_is_read_only_says_fake_and_offers_nothing() {
    let dir = tempfile::Builder::new().prefix("fs").tempdir().unwrap();
    LocalSet::new()
        .run_until(async {
            let (a, cal) = sample().await;
            let before = a
                .list(&fs_events::draft::AppointmentQuery::default(), None, 500)
                .await
                .unwrap()
                .items
                .len();
            let (socket, _stop) = serve_core(
                dir.path(),
                core(a.clone(), cal).as_sample(),
                me(),
                OsUserIsPerson,
            )
            .await;
            let c = fs_rpc::connect::<form_source::Client>(&socket)
                .await
                .unwrap();
            let s = &c.client;
            let shown = page_with(s, "bars-in-time@1.1.0", "all", "", 500)
                .await
                .unwrap();
            assert_eq!(shown.rows.len(), before);
            assert!(
                shown.may.is_empty() && shown.rows.iter().all(|r| r.1.is_empty()),
                "the sample offers no command"
            );
            let id = shown.rows[0].0.clone();
            for (cmd, rec, args) in [
                ("event.create", "", MEET.to_vec()),
                ("event.update", id.as_str(), vec![("title", "x")]),
                ("event.delete", id.as_str(), vec![]),
            ] {
                let a = invoke(s, cmd, rec, &args).await;
                assert!(
                    a.failed && a.kind == "form-source-forbidden",
                    "{cmd}: {a:?}"
                );
            }
            let after = a
                .list(&fs_events::draft::AppointmentQuery::default(), None, 500)
                .await
                .unwrap()
                .items
                .len();
            assert_eq!(before, after, "the sample was written");
        })
        .await;
}

struct Never;

impl LocalOwner for Never {
    fn owner(&self) -> Result<PersonRef, OwnerProblem> {
        Err(OwnerProblem::Unreachable {
            reason: "not yet".into(),
        })
    }
}

#[test]
fn without_the_person_me_the_service_says_so_in_one_line_and_exits_1() {
    let mut err = Vec::new();
    let tick = Duration::from_millis(5);
    let code = fs_event_service::serve_waiting(
        [
            "serve".into(),
            "--socket".into(),
            "/nonexistent/e.sock".into(),
        ],
        &Never,
        &mut err,
        (tick, Duration::from_millis(30)),
    );
    let text = String::from_utf8(err).unwrap();
    assert_eq!(code, 1, "{text}");
    assert_eq!(text.lines().count(), 1, "{text}");
    assert!(text.contains("start the person module first"), "{text}");
}

#[test]
fn the_own_calendar_is_made_once_and_found_after() {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    rt.block_on(async {
        let (a, first) = local().await;
        let zone = fs_events::zone::iana("Europe/Berlin");
        let lines = std::cell::RefCell::new(Vec::new());
        let (again, made) = fs_event_service::ensure_own_calendar(&*a, &me(), Some(&zone), &|m| {
            lines.borrow_mut().push(m.to_owned());
        })
        .await
        .unwrap();
        assert!(!made && again.id == first, "a second start writes nothing");
        assert!(lines.borrow()[0].contains("found"), "{:?}", lines.borrow());
        let n = a
            .calendars(fs_events::draft::Trash::Exclude)
            .await
            .unwrap()
            .len();
        assert_eq!(n, 1);
        let _: Arc<_> = a;
    });
}
