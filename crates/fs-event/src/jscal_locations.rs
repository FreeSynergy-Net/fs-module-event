//! The `locations` map of an event (RFC 8984 section 4.2.5): `{"1": {"@type": "Location", "name": "Room 4"}}`.
//!
//! Pattern: Adapter (JSON map to typed `Location` and back). Only `key` and `name` are stored (table `calendar_location`);
//! every other member of a location is named in the loss list, never dropped quietly.

use fs_events::draft::{Location, Loss};
use serde_json::{Map, Value, json};

use crate::jscal_in::text;

/// The members of a JSON location that are read; any other one is a loss.
const READ: [&str; 2] = ["@type", "name"];

/// The locations of an event as typed values, in the order of their keys. `None` when the event has no `locations`.
#[must_use]
pub fn locations_of(v: &Value, uid: &str, losses: &mut Vec<Loss>) -> Option<Vec<Location>> {
    let m = v.get("locations").and_then(Value::as_object)?;
    let mut out = Vec::new();
    for (key, l) in m {
        let lose = |field: String, reason: &str| Loss {
            uid: Some(uid.to_owned()),
            field,
            reason: reason.to_owned(),
        };
        let Some(name) = text(l, "name") else {
            losses.push(lose(
                format!("locations/{key}"),
                "a location without a name is not stored: kept only in the original",
            ));
            continue;
        };
        for member in l.as_object().into_iter().flat_map(Map::keys) {
            if !READ.contains(&member.as_str()) {
                losses.push(lose(
                    format!("locations/{key}/{member}"),
                    "only the name of a location is stored: kept only in the original",
                ));
            }
        }
        out.push(Location {
            key: key.clone(),
            name: name.to_owned(),
            description: None,
            types: Vec::new(),
            coordinates: None,
            zone: None,
            relative_to: None,
            place: None,
        });
    }
    Some(out)
}

/// The `locations` map of the stored locations; `None` when there are none.
#[must_use]
pub fn locations_json(list: &[Location]) -> Option<Value> {
    if list.is_empty() {
        return None;
    }
    Some(Value::Object(
        list.iter()
            .map(|l| (l.key.clone(), json!({"@type": "Location", "name": l.name})))
            .collect(),
    ))
}

/// Whether an event says more about its locations than their names (or has a location without a name) (so a rewrite without the original loses something).
#[must_use]
pub fn has_extras(v: &Value) -> bool {
    v.get("locations")
        .and_then(Value::as_object)
        .into_iter()
        .flat_map(Map::values)
        .any(|l| {
            text(l, "name").is_none()
                || l.as_object()
                    .into_iter()
                    .flat_map(Map::keys)
                    .any(|k| !READ.contains(&k.as_str()))
        })
}
