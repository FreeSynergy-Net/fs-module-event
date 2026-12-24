//! The golden table PER CALLER, written before the old core is deleted: every word and every form of the module, asked by the owner,
//! a run the owner started, another person, a bot, an AI seat, a run an AI started and a neighbour module.
//!
//! Pattern: Conformance kit (one table, one row per caller; a change of a cell is a change of this text).
//!
//! The old core (`fs-event-service`, `EventRules` behind `Guarded`) answered: the owner everything; every other caller `forbidden` for
//! EVERY command, the reads included (`not-a-person` for a run and a bot, `not-the-owner` for another person), and an empty page.
//! The cells below that differ from it are "Changed (behaviour)" of the conversion, on purpose:
//! 1. the reads (`event.get`, `event.list`, `event.search`, `calendar.list`) go through the ONE rule `sees`: a reader who does not see
//!    the appointments is told NOT FOUND (`unknown-record` 404, a list of zero), never `forbidden`, so nothing says there is anything;
//! 2. a run the owner started reads as the owner (the host's reader: a person-started run reads as that person), it still may not write;
//! 3. a reader the host does not place in a person seat (bot, AI seat, AI run, neighbour) gets `unknown-form` for a page, as for every
//!    computed form of the host; another person gets an empty page as before;
//! 4. scopes are split (A1 ruling, rule 6 of the contract stays on): an UNKNOWN scope word (a grammar error, no data) is
//!    `unknown-scope` 404 for every reader in a person seat, as in the old core; a FOREIGN but valid scope (one the reader does not see,
//!    or a valid id that names nothing) is an EMPTY page. Changed against the old core only for another person: the old core answered
//!    every page of another person with an empty page, an unknown scope word included; now the scope word is refused first;
//! 5. the AI seat and the AI run are callers the old contract did not have: refused alike (`not-a-person`), they see nothing.

mod common;

use common::{World, callers, invoke, invoke_as, page_as, world};

const MEET: [(&str, &str); 3] = [
    ("title", "Meet"),
    ("start", "2026-12-01T09:00:00"),
    ("end", "2026-12-01T10:00:00"),
];

fn said(a: &common::Answer) -> String {
    if a.failed {
        format!("{} {}", a.kind.trim_start_matches("form-source-"), a.detail)
    } else {
        a.text.clone()
    }
}

/// One cell per word: what the caller is answered (the text of the answer, or the kind and reason of the refusal). The record ids
/// differ per run, so a refusal of `unknown-record` drops its detail.
async fn words_of(
    w: &World,
    cx: &fs_kernel_interfaces::module::Context,
    kept: &str,
    cal: &str,
) -> Vec<String> {
    let mut cells = Vec::new();
    for (key, record, args) in [
        ("event.get", kept, vec![]),
        ("event.list", "", vec![]),
        ("event.search", "", vec![("text", "Meet")]),
        ("calendar.list", "", vec![]),
        ("event.create", "", MEET.to_vec()),
        ("event.update", kept, vec![("title", "Changed")]),
        ("calendar.create", "", vec![("title", "Second")]),
        ("calendar.rename", cal, vec![("title", "Renamed")]),
        ("event.delete", kept, vec![]),
        ("calendar.delete", cal, vec![]),
    ] {
        let a = invoke_as(w, cx, key, record, &args, None).await;
        let cell = said(&a);
        let cell = if cell.starts_with("unknown-record") {
            "unknown-record".to_owned()
        } else {
            cell
        };
        cells.push(format!("{key}={cell}"));
    }
    cells
}

async fn pages_of(
    w: &World,
    cx: &fs_kernel_interfaces::module::Context,
    kept: &str,
) -> Vec<String> {
    let mut cells = Vec::new();
    for (form, scope) in [
        ("bars-in-time@1.1.0", "all"),
        ("single-record@1.2.0", kept),
        ("rows@1.0.0", "calendars"),
        (
            "single-record@1.2.0",
            "urn:uuid:00000000-0000-0000-0000-0000000000ee",
        ),
        ("bars-in-time@1.1.0", "tasks"),
        ("rows@1.0.0", "people"),
    ] {
        let cell = match page_as(w, cx, form, scope, "", 100).await {
            Ok(p) => format!("page:{}", p.rows.len()),
            Err(e) => format!(
                "refused:{}",
                fs_kernel_interfaces::object::Keyed::key(e.kind())
            ),
        };
        cells.push(cell);
    }
    cells
}

/// A fresh world per caller with one appointment, a second calendar (to rename and delete) and nothing else.
async fn table_row(label: &str) -> (Vec<String>, Vec<String>) {
    let w = world().await;
    let made = invoke(&w, "event.create", "", &MEET).await;
    assert!(!made.failed, "{made:?}");
    let cal = invoke(&w, "calendar.create", "", &[("title", "Work")]).await;
    assert!(!cal.failed, "{cal:?}");
    let cx = callers().into_iter().find(|(l, _)| *l == label).unwrap().1;
    let pages = pages_of(&w, &cx, &made.record).await;
    let words = words_of(&w, &cx, &made.record, &cal.record).await;
    (words, pages)
}

const WORDS_OWNER: [&str; 10] = [
    "event.get=event-found",
    "event.list=event-list:1",
    "event.search=event-search:1",
    "calendar.list=calendar-list:2",
    "event.create=event-created",
    "event.update=event-updated",
    "calendar.create=calendar-created",
    "calendar.rename=calendar-renamed",
    "event.delete=event-deleted",
    "calendar.delete=calendar-deleted",
];

fn refused_words(why: &str, reads: [&str; 4]) -> Vec<String> {
    let mut cells: Vec<String> = ["event.get", "event.list", "event.search", "calendar.list"]
        .iter()
        .zip(reads)
        .map(|(k, r)| format!("{k}={r}"))
        .collect();
    for key in [
        "event.create",
        "event.update",
        "calendar.create",
        "calendar.rename",
        "event.delete",
        "calendar.delete",
    ] {
        cells.push(format!("{key}=forbidden {why}"));
    }
    cells
}

const HIDDEN: [&str; 4] = [
    "unknown-record",
    "event-list:0",
    "event-search:0",
    "calendar-list:0",
];
const READS: [&str; 4] = [
    "event-found",
    "event-list:1",
    "event-search:1",
    "calendar-list:2",
];

#[tokio::test(flavor = "current_thread")]
async fn the_golden_table_per_caller() {
    let unplaced = vec!["refused:unknown-form".to_owned(); 6];
    let rows: [(&str, Vec<String>, Vec<String>); 7] = [
        (
            "owner",
            WORDS_OWNER.iter().map(ToString::to_string).collect(),
            [
                "page:1",
                "page:1",
                "page:2",
                "page:0",
                "refused:unknown-scope",
                "refused:unknown-scope",
            ]
            .map(String::from)
            .to_vec(),
        ),
        (
            "person run",
            refused_words("not-a-person", READS),
            [
                "page:1",
                "page:1",
                "page:2",
                "page:0",
                "refused:unknown-scope",
                "refused:unknown-scope",
            ]
            .map(String::from)
            .to_vec(),
        ),
        (
            "other person",
            refused_words("not-the-owner", HIDDEN),
            [
                "page:0",
                "page:0",
                "page:0",
                "page:0",
                "refused:unknown-scope",
                "refused:unknown-scope",
            ]
            .map(String::from)
            .to_vec(),
        ),
        (
            "bot",
            refused_words("not-a-person", HIDDEN),
            unplaced.clone(),
        ),
        (
            "ai seat",
            refused_words("not-a-person", HIDDEN),
            unplaced.clone(),
        ),
        (
            "ai run",
            refused_words("not-a-person", HIDDEN),
            unplaced.clone(),
        ),
        ("neighbour", refused_words("not-a-person", HIDDEN), unplaced),
    ];
    for (label, words, pages) in rows {
        let (got_words, got_pages) = table_row(label).await;
        assert_eq!(got_words, words, "{label}: words");
        assert_eq!(got_pages, pages, "{label}: pages");
    }
}

/// A hidden appointment and one that is not there answer alike, for every caller that does not see them.
#[tokio::test(flavor = "current_thread")]
async fn a_hidden_appointment_answers_as_a_missing_one() {
    let w = world().await;
    let made = invoke(&w, "event.create", "", &MEET).await;
    let unknown = "urn:uuid:00000000-0000-0000-0000-0000000000ee";
    for (label, cx) in callers() {
        if label == "owner" || label == "person run" {
            continue;
        }
        let known = invoke_as(&w, &cx, "event.get", &made.record, &[], None).await;
        let missing = invoke_as(&w, &cx, "event.get", unknown, &[], None).await;
        assert_eq!(known.kind, missing.kind, "{label}");
        assert_eq!(known.status, missing.status, "{label}");
        assert_eq!(known.status, 404, "{label}");
    }
}
