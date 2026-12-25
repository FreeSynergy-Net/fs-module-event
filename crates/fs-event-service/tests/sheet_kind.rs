//! The kind `event` of the sheet (`catalog/commands.json` `kinds`) and the description of the type (`EventType`) say the same fields.
//!
//! Pattern: Contract test – the field list exists twice today (code and sheet); this row keeps them equal until one of the two is
//! generated from the other: same names, same basic words, same required and read-only flags, same order, same label keys.

use fs_module_event_service::EventType;
use fs_types::DescribesType as _;
use serde_json::Value;

const COMMANDS: &str = include_str!("../../../catalog/commands.json");

fn sheet_fields() -> Vec<Value> {
    let file: Value = serde_json::from_str(COMMANDS).expect("commands.json is JSON");
    let kinds = file["kinds"].as_array().expect("the sheet has kinds");
    assert_eq!(kinds.len(), 1, "one kind: event");
    assert_eq!(kinds[0]["kind"], "event");
    assert_eq!(kinds[0]["object"], "Event");
    assert!(
        kinds[0]
            .get("sets")
            .is_none_or(|sets| sets.as_array().is_some_and(Vec::is_empty)),
        "the kind joins no set yet"
    );
    kinds[0]["fields"].as_array().expect("fields").clone()
}

#[test]
fn the_sheet_kind_says_the_fields_of_the_event_type() {
    let described = EventType::describe();
    let sheet = sheet_fields();
    assert_eq!(sheet.len(), described.fields.len(), "same number of fields");
    for (row, field) in sheet.iter().zip(&described.fields) {
        let name = &field.name;
        assert_eq!(row["name"], name.as_str(), "same order, same name");
        assert_eq!(row["basic"], field.basic.word(), "{name}: basic word");
        assert_eq!(row["label"], field.label.as_str(), "{name}: label key");
        assert_eq!(
            row["required"].as_bool().unwrap_or(false),
            field.required,
            "{name}: required"
        );
        assert_eq!(
            row["read_only"].as_bool().unwrap_or(false),
            field.read_only,
            "{name}: read only"
        );
    }
}

#[test]
fn the_sheet_kind_names_the_standard_and_label_of_the_type() {
    let described = EventType::describe();
    let file: Value = serde_json::from_str(COMMANDS).unwrap();
    assert_eq!(file["kinds"][0]["standard"], described.standard.as_str());
    assert_eq!(file["kinds"][0]["label"], described.label.as_str());
}
