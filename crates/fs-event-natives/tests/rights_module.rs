//! The SECOND LOCK on its own: the module itself refuses everybody but the owner in person, whatever the door let through. Port of the
//! old `rights_module.rs` (which asked `EventRules`); the one rule is now `sees.rs`, asked by every native and every page.
//!
//! Pattern: Scenario test + counter-proof (the same rule over another owner lets that person in, so the refusal is the rule and not a
//! missing path).

mod common;

use common::{conn, invoke, me, owner, world};
use fs_events::ids::person;
use fs_kernel_interfaces::module::{Actor, Context, Initiator};
use fs_kernel_interfaces::object::ProfileRef;
use fs_module_event_natives::{NOT_A_PERSON, NOT_THE_OWNER, may_write, sees};
use fs_rpc::handled::Parts as _;

fn run_of(cx: Context) -> Context {
    cx.started_by(Initiator::Person)
        .in_run(ProfileRef::named("test").expect("a name"))
}

fn reason(cx: &Context, of: &fs_events::draft::PersonRef) -> Option<String> {
    may_write(cx, of).err().map(|no| no.detail().to_owned())
}

#[test]
fn the_module_itself_refuses_a_bot_a_stranger_and_a_run() {
    let bot = conn("1000", Actor::Bot, me());
    let stranger = conn("2000", Actor::Person, person(2));
    let run = run_of(owner());
    assert_eq!(reason(&owner(), &me()), None);
    assert_eq!(reason(&bot, &me()).as_deref(), Some(NOT_A_PERSON));
    assert_eq!(reason(&stranger, &me()).as_deref(), Some(NOT_THE_OWNER));
    assert_eq!(
        reason(&run, &me()).as_deref(),
        Some(NOT_A_PERSON),
        "a run on the owner's seat gets no owner rules for a write"
    );
    assert!(sees(&owner(), &me()));
    assert!(!sees(&bot, &me()) && !sees(&stranger, &me()));
}

/// Counter-proof: the same rule over the stranger as the owner lets the stranger in (so the refusal above is the rule).
#[test]
fn counter_proof_the_rule_over_another_owner_lets_that_person_in() {
    let stranger = conn("2000", Actor::Person, person(2));
    assert_eq!(reason(&stranger, &person(2)), None);
    assert!(sees(&stranger, &person(2)));
}

/// Nothing can be taken back: no change is named, so the door cannot let a revert through, not even for the owner.
#[tokio::test(flavor = "current_thread")]
async fn no_change_has_a_command_to_take_back() {
    let w = world().await;
    let made = invoke(
        &w,
        "event.create",
        "",
        &[
            ("title", "Meet"),
            ("start", "2026-12-01T09:00:00"),
            ("end", "2026-12-01T10:00:00"),
        ],
    )
    .await;
    for change in [made.record.as_str(), "", "no-change"] {
        assert_eq!(w.host.command_of(&owner(), change).await.unwrap(), None);
    }
}
