//! The kit rows of the start (written FIRST, before any other row of the natives): the host starts only when the words the sheet
//! declares and the natives of this crate are the same set. A native the sheet does not declare is no start; a declared word without
//! a native is no start, for every one of the words (the six of the appointments with the `participants` and `status` arguments of
//! `event.create` and `event.update`, and the four of the calendars).
//!
//! Pattern: Conformance kit (one row per word).
#![allow(clippy::result_large_err)]

mod common;

use std::sync::Arc;

use fs_kernel_interfaces::module::{Applied, ModuleRead as _};
use fs_kernel_interfaces::object::{Handler, Keyed, Reply, Stamped};
use fs_module_event_natives::{EventCore, Native, Word, core_over, host_with, open_store};
use fs_object_host::{HostUnit, reason};

async fn core() -> Arc<EventCore<fs_module_event::LocalAppointments>> {
    let store = open_store(":memory:", &common::me()).await.unwrap();
    core_over(store, common::me(), Box::new(common::berlin()), false)
        .await
        .unwrap()
}

fn all_but(
    core: &Arc<EventCore<fs_module_event::LocalAppointments>>,
    left_out: Word,
) -> Vec<Box<dyn Handler<HostUnit>>> {
    Word::ALL
        .iter()
        .filter(|w| **w != left_out)
        .map(|w| Box::new(Native::new(*w, Arc::clone(core))) as Box<dyn Handler<HostUnit>>)
        .collect()
}

/// A word nobody declared.
struct Stray;

impl Keyed for Stray {
    fn key(&self) -> &'static str {
        "event.cancel"
    }
}

impl Handler<HostUnit> for Stray {
    fn run<'a>(&'a self, _unit: &'a HostUnit, _sent: &'a Stamped) -> Reply<'a, Applied> {
        Box::pin(async { Ok(Applied::default()) })
    }
}

#[tokio::test(flavor = "current_thread")]
async fn every_declared_word_has_its_native_and_the_host_starts() {
    let core = core().await;
    let host = fs_module_event_natives::host_of(core).expect("the host starts");
    let declared: Vec<String> = host.declared().keys().map(ToString::to_string).collect();
    let words: Vec<String> = Word::ALL.iter().map(|w| w.key().to_owned()).collect();
    let (mut a, mut b) = (declared.clone(), words.clone());
    a.sort();
    b.sort();
    assert_eq!(a, b, "the sheet declares exactly the words of the natives");
}

#[tokio::test(flavor = "current_thread")]
async fn a_declared_word_without_its_native_is_no_start_for_every_word() {
    let core = core().await;
    for word in Word::ALL {
        let Err(problem) = host_with(Arc::clone(&core), all_but(&core, word)) else {
            panic!("{}: the host started without its native", word.key());
        };
        assert_eq!(
            problem.says,
            reason::DECLARED_WITHOUT_HANDLER,
            "{}",
            word.key()
        );
        assert_eq!(problem.part, word.key(), "{}", word.key());
    }
}

#[tokio::test(flavor = "current_thread")]
async fn a_native_the_sheet_does_not_declare_is_no_start() {
    let core = core().await;
    let mut handlers = all_but(&core, Word::CalendarDelete);
    handlers.push(Box::new(Native::new(
        Word::CalendarDelete,
        Arc::clone(&core),
    )));
    handlers.push(Box::new(Stray));
    let Err(problem) = host_with(core, handlers) else {
        panic!("the host started with an undeclared native");
    };
    assert_eq!(problem.says, reason::NATIVE_UNDECLARED);
    assert_eq!(problem.part, "event.cancel");
}

#[tokio::test(flavor = "current_thread")]
async fn the_participants_and_status_arguments_are_declared_for_create_and_update() {
    let sheet: serde_json::Value = serde_json::from_str(fs_module_event_natives::COMMANDS).unwrap();
    for key in ["event.create", "event.update"] {
        let command = sheet["commands"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["capability"] == key)
            .unwrap_or_else(|| panic!("{key} is declared"));
        let paths: Vec<&str> = command["params"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p["path"].as_str().unwrap())
            .collect();
        for arg in ["participants", "status"] {
            assert!(paths.contains(&arg), "{key} declares {arg}: {paths:?}");
        }
    }
}
