//! Change and delete over the real service (a volatile store, a fixed zone), and what the service says of forms it does not draw.
//!
//! Pattern: Scenario test (given a service with one appointment, when a person changes it, then the page shows exactly that).

#[macro_use]
mod common;

use common::{all, field, invoke, page_with};

const BARS: &str = "bars-in-time@1.1.0";
const ONE: &str = "single-record@1.2.0";
const MEET: [(&str, &str); 4] = [
    ("title", "Meet"),
    ("start", "2026-12-01T09:00:00"),
    ("end", "2026-12-01T10:30:00"),
    ("location", "Café"),
];

async fn bars(s: &common::World) -> Vec<common::Row> {
    page_with(s, BARS, "all", "", 100).await.unwrap().rows
}

#[tokio::test(flavor = "current_thread")]
async fn update_changes_only_what_is_given_and_keeps_the_time_otherwise() {
    connected!(s, {
        let made = invoke(s, "event.create", "", &MEET).await;
        let id = made.record.as_str();
        let moved = invoke(
            s,
            "event.update",
            id,
            &[
                ("start", "2026-12-02T09:00:00"),
                ("end", "2026-12-02T10:30:00"),
            ],
        )
        .await;
        assert!(!moved.failed, "{moved:?}");
        let r = bars(s).await.remove(0);
        assert_eq!(
            (field(&r, "title"), field(&r, "start")),
            ("Meet", "2026-12-02T09:00:00+01:00")
        );
        let titled = invoke(s, "event.update", "", &[("id", id), ("title", "Meeting")]).await;
        assert!(!titled.failed, "{titled:?}");
        let r = bars(s).await.remove(0);
        assert_eq!(
            (field(&r, "title"), field(&r, "start"), field(&r, "end")),
            (
                "Meeting",
                "2026-12-02T09:00:00+01:00",
                "2026-12-02T10:30:00+01:00"
            )
        );
        let rec = &page_with(s, ONE, id, "", 10).await.unwrap().rows[0];
        assert_eq!(field(rec, "location"), "Café", "the place stayed");
        let cleared = invoke(s, "event.update", id, &[("location", "")]).await;
        assert!(!cleared.failed);
        let rec = &page_with(s, ONE, id, "", 10).await.unwrap().rows[0];
        assert!(all(rec, "location").is_empty(), "an empty place removes it");
        for (args, kind) in [
            (vec![], "form-source-bad-arguments"),
            (vec![("title", "")], "form-source-bad-arguments"),
            (
                vec![("end", "2026-12-02T08:00:00")],
                "form-source-bad-arguments",
            ),
        ] {
            let a = invoke(s, "event.update", id, &args).await;
            assert_eq!(a.kind, kind, "{args:?}");
        }
        let none = invoke(
            s,
            "event.update",
            "urn:uuid:00000000-0000-7000-8000-00000000abcd",
            &[("title", "x")],
        )
        .await;
        assert_eq!(none.kind, "form-source-unknown-record");
        let wrong = invoke(s, "event.update", "nonsense", &[("title", "x")]).await;
        assert_eq!(wrong.kind, "form-source-unknown-record");
    });
}

#[tokio::test(flavor = "current_thread")]
async fn delete_removes_the_bar_and_a_second_delete_is_unknown() {
    connected!(s, {
        let made = invoke(s, "event.create", "", &MEET).await;
        let gone = invoke(s, "event.delete", &made.record, &[]).await;
        assert!(!gone.failed, "{gone:?}");
        assert_eq!(
            (gone.text.as_str(), gone.record.as_str()),
            ("event-deleted", "")
        );
        assert_eq!(bars(s).await.len(), 0);
        let again = invoke(s, "event.delete", &made.record, &[]).await;
        assert_eq!(again.kind, "form-source-unknown-record");
        let nothing = invoke(s, "event.delete", "", &[]).await;
        assert_eq!(nothing.kind, "form-source-bad-arguments");
        // An undeclared key never reaches a native: the host has no handler for it (the door answers `unknown-command`).
        assert!(
            fs_rpc::handled::Parts::handlers(&s.host)
                .get("event.nope")
                .is_none()
        );
    });
}

#[tokio::test(flavor = "current_thread")]
async fn unknown_forms_and_scopes_are_told() {
    // An unknown scope word is refused `unknown-scope` (rule 6 of the contract), as before the conversion; a VALID record scope that
    // names nothing is an empty page.
    connected!(s, {
        let scope_word = |p: Result<common::Shown, fs_kernel_interfaces::module::Refusal>| {
            p.err().is_some_and(|no| {
                fs_kernel_interfaces::object::Keyed::key(no.kind()) == "unknown-scope"
            })
        };
        assert!(scope_word(page_with(s, "rows@1.0.0", "all", "", 10).await));
        assert!(
            scope_word(page_with(s, BARS, "2026-12", "", 10).await),
            "the only scope is `all` for now"
        );
        assert!(scope_word(page_with(s, ONE, "nonsense", "", 10).await));
        let nothing = page_with(
            s,
            ONE,
            "urn:uuid:00000000-0000-0000-0000-0000000000ee",
            "",
            10,
        )
        .await
        .unwrap();
        assert!(
            nothing.rows.is_empty(),
            "a valid id that names nothing is an empty page"
        );
        assert!(page_with(s, "board@1.0.0", "all", "", 10).await.is_err());
        assert!(
            page_with(s, BARS, "", "", 10).await.is_ok(),
            "no scope means all"
        );
    });
}

#[tokio::test(flavor = "current_thread")]
async fn switching_a_timed_appointment_to_all_day_keeps_its_days() {
    connected!(s, {
        let one = [
            ("title", "Short"),
            ("start", "2026-12-01T09:00:00"),
            ("end", "2026-12-01T10:00:00"),
        ];
        let made = invoke(s, "event.create", "", &one).await;
        let id = made.record.as_str();
        let done = invoke(s, "event.update", id, &[("all-day", "true")]).await;
        assert!(!done.failed, "{done:?}");
        let r = bars(s).await.remove(0);
        assert_eq!(
            (field(&r, "start"), field(&r, "end"), field(&r, "all-day")),
            ("2026-12-01", "2026-12-01", "true")
        );
        // over two days: the second day must not be lost
        let long = [
            ("title", "Long"),
            ("start", "2026-12-10T09:00:00"),
            ("end", "2026-12-11T10:00:00"),
        ];
        let made = invoke(s, "event.create", "", &long).await;
        let done = invoke(s, "event.update", &made.record, &[("all-day", "true")]).await;
        assert!(!done.failed, "{done:?}");
        let rows = bars(s).await;
        let r = rows.iter().find(|r| r.0 == made.record).unwrap();
        assert_eq!(
            (field(r, "start"), field(r, "end")),
            ("2026-12-10", "2026-12-11")
        );
    });
}

#[tokio::test(flavor = "current_thread")]
async fn switching_an_all_day_appointment_to_a_time_uses_the_default_zone() {
    connected!(s, {
        let days = [
            ("title", "Trip"),
            ("start", "2026-12-01"),
            ("end", "2026-12-03"),
            ("all-day", "true"),
        ];
        let made = invoke(s, "event.create", "", &days).await;
        let timed = [
            ("all-day", "false"),
            ("start", "2026-12-01T09:00:00"),
            ("end", "2026-12-01T10:00:00"),
        ];
        let done = invoke(s, "event.update", &made.record, &timed).await;
        assert!(!done.failed, "{done:?}");
        let r = bars(s).await.remove(0);
        assert_eq!(
            (field(&r, "start"), field(&r, "end"), field(&r, "all-day")),
            (
                "2026-12-01T09:00:00+01:00",
                "2026-12-01T10:00:00+01:00",
                "false"
            )
        );
    });
}

#[tokio::test(flavor = "current_thread")]
async fn changing_only_the_end_over_a_change_of_the_clock_is_exact() {
    connected!(s, {
        let spring = [
            ("title", "Night"),
            ("start", "2026-03-29T00:00:00"),
            ("end", "2026-03-29T01:00:00"),
        ];
        let made = invoke(s, "event.create", "", &spring).await;
        assert!(!made.failed, "{made:?}");
        let done = invoke(
            s,
            "event.update",
            &made.record,
            &[("end", "2026-03-29T04:00:00")],
        )
        .await;
        assert!(!done.failed, "{done:?}");
        let r = bars(s).await.remove(0);
        assert_eq!(field(&r, "end"), "2026-03-29T04:00:00+02:00");
        // a change of the title keeps the exact length (three real hours), end stays 04:00
        let t = invoke(s, "event.update", &made.record, &[("title", "Night 2")]).await;
        assert!(!t.failed, "{t:?}");
        let r = bars(s).await.remove(0);
        assert_eq!(field(&r, "end"), "2026-03-29T04:00:00+02:00");
    });
}

#[tokio::test(flavor = "current_thread")]
async fn an_edit_dialog_filled_by_parameter_name_keeps_an_all_day_appointment() {
    connected!(s, {
        let day = [
            ("title", "Dentist"),
            ("start", "2026-12-09"),
            ("end", "2026-12-09"),
            ("all-day", "true"),
        ];
        let made = invoke(s, "event.create", "", &day).await;
        let r = bars(s).await.remove(0);
        // a host fills the dialog of `event.update` with the row values of the same names; a flag it finds nothing for is off
        let args = [
            ("title", "Dentist Dr X"),
            ("start", field(&r, "start")),
            ("end", field(&r, "end")),
            ("all-day", field(&r, "all-day")),
        ];
        let done = invoke(s, "event.update", &made.record, &args).await;
        assert!(!done.failed, "{done:?}");
        let r = bars(s).await.remove(0);
        assert_eq!(
            (field(&r, "title"), field(&r, "start"), field(&r, "all-day")),
            ("Dentist Dr X", "2026-12-09", "true")
        );
    });
}
