//! The sample file `samples.toml` of the package: the one source of the sample events (generated once, then reviewed as data).
//!
//! Pattern: Contract test – the file is in the shape the shelf of the host reads (one `[[event]]` table per kind key, an `id`
//! per record, the fields of the kind) and checked against the kind of the sheet: only fields the kind has, the values in the shapes
//! the kind says (wall time `YYYY-MM-DDTHH:MM:SS` plus an IANA zone; a whole day from midnight to midnight, the last day inclusive).

use std::collections::BTreeSet;

use chrono::{NaiveDateTime, NaiveTime};
use fs_module_event_service::EventType;
use fs_types::DescribesType as _;

const SAMPLES: &str = include_str!("../../../samples.toml");

fn rows() -> Vec<toml::Table> {
    let file: toml::Table = SAMPLES.parse().expect("samples.toml is TOML");
    assert_eq!(file["source"].as_str(), Some("event.sample"));
    file["event"]
        .as_array()
        .expect("`[[event]]` rows")
        .iter()
        .map(|row| row.as_table().expect("a row is a table").clone())
        .collect()
}

fn text<'a>(row: &'a toml::Table, key: &str) -> &'a str {
    row[key]
        .as_str()
        .unwrap_or_else(|| panic!("{row:?}: `{key}` is a text"))
}

#[test]
fn every_row_has_a_unique_id_and_only_fields_of_the_kind() {
    let fields: BTreeSet<String> = EventType::describe()
        .fields
        .into_iter()
        .map(|f| f.name)
        .collect();
    let mut ids = BTreeSet::new();
    for row in rows() {
        let id = text(&row, "id").to_owned();
        assert!(ids.insert(id.clone()), "{id}: the id is used twice");
        for key in row.keys().filter(|k| k.as_str() != "id") {
            assert!(
                fields.contains(key),
                "{id}: `{key}` is no field of the kind event"
            );
        }
        for required in ["title", "start", "end"] {
            assert!(row.contains_key(required), "{id}: `{required}` is required");
        }
    }
    assert!(
        ids.len() >= 50,
        "the whole set is there ({} rows)",
        ids.len()
    );
}

#[test]
fn the_times_have_the_shape_of_the_kind() {
    for row in rows() {
        let id = text(&row, "id");
        let (start, end) = (text(&row, "start"), text(&row, "end"));
        // the kind says `localDateTime`: YYYY-MM-DDTHH:MM:SS, no offset, no Z, for every row
        let wall = |s: &str| {
            assert_eq!(
                s.len(),
                19,
                "{id}: {s} is YYYY-MM-DDTHH:MM:SS (no offset, no Z)"
            );
            NaiveDateTime::parse_from_str(s, "%Y-%m-%dT%H:%M:%S").expect(id)
        };
        let (first, last) = (wall(start), wall(end));
        if row["allDay"].as_bool().expect("allDay is a flag") {
            for at in [first, last] {
                assert_eq!(
                    at.time(),
                    NaiveTime::MIN,
                    "{id}: a whole day is at midnight"
                );
            }
            assert!(first <= last, "{id}: the end is the LAST day, inclusive");
            assert!(row.get("zone").is_none(), "{id}: a whole day has no zone");
        } else {
            assert!(first <= last, "{id}: the end is not before the start");
            let zone = text(&row, "zone");
            assert!(
                zone.parse::<chrono_tz::Tz>().is_ok(),
                "{id}: {zone} is no IANA zone"
            );
        }
    }
}

#[test]
fn the_clock_changes_of_2026_are_in_the_set() {
    let rows = rows();
    let has = |start: &str| {
        rows.iter()
            .any(|r| text(r, "start") == start && text(r, "zone") == "Europe/Berlin")
    };
    assert!(
        has("2026-03-29T02:30:00"),
        "the hour that does not exist (spring)"
    );
    assert!(
        has("2026-10-25T02:30:00"),
        "the hour that happens twice (autumn)"
    );
    assert!(
        rows.iter().any(|r| text(r, "zone") == "America/New_York"),
        "an appointment in another zone"
    );
}
