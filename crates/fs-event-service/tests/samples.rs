//! The sample file `samples.toml` of the package: the one source of the sample events (generated once, then reviewed as data).
//!
//! Pattern: Contract test – the file is read the way the shelf of the host reads it (one `[[event]]` table per kind key, an `id`
//! per record, the fields of the kind) and checked against the kind of the sheet: only fields the kind has, the values in the shapes
//! the module's own model uses (JSCalendar wall time plus an IANA zone; whole days as dates, the last day inclusive).

use std::collections::BTreeSet;

use chrono::{NaiveDate, NaiveDateTime};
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
fn the_dates_have_the_shape_of_the_model() {
    for row in rows() {
        let id = text(&row, "id");
        let (start, end) = (text(&row, "start"), text(&row, "end"));
        if row["allDay"].as_bool().expect("allDay is a flag") {
            let day = |s: &str| NaiveDate::parse_from_str(s, "%Y-%m-%d").expect(id);
            assert!(
                day(start) <= day(end),
                "{id}: the end is the LAST day, inclusive"
            );
            assert!(row.get("zone").is_none(), "{id}: a whole day has no zone");
        } else {
            let wall = |s: &str| {
                assert_eq!(
                    s.len(),
                    16,
                    "{id}: {s} is YYYY-MM-DDTHH:MM (no offset, no Z)"
                );
                NaiveDateTime::parse_from_str(s, "%Y-%m-%dT%H:%M").expect(id)
            };
            assert!(
                wall(start) <= wall(end),
                "{id}: the end is not before the start"
            );
            if let Some(zone) = row.get("zone") {
                let zone = zone.as_str().expect("zone is a text");
                assert!(
                    zone.parse::<chrono_tz::Tz>().is_ok(),
                    "{id}: {zone} is no IANA zone"
                );
            }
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
        has("2026-03-29T02:30"),
        "the hour that does not exist (spring)"
    );
    assert!(
        has("2026-10-25T02:30"),
        "the hour that happens twice (autumn)"
    );
    assert!(
        rows.iter().any(|r| text(r, "zone") == "America/New_York"),
        "an appointment in another zone"
    );
}
