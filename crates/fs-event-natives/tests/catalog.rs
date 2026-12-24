//! The files of `catalog/` agree with the contract and with the code: forms.txt, the capability list, the form source level, the
//! argument lists, the type catalog (golden file, BOTH copies) and the words in both languages (labels, groups, hints, questions and the
//! help texts the catalog names).
//!
//! Pattern: Contract test + golden file test – the files are the declaration, `fs_kernel_interfaces`/`fs_kernel_module` the contract;
//! `FS_BLESS=1` renews `catalog/types.bin` and its embedded copy `data/types.bin` together, nothing else does.

use std::collections::BTreeSet;
use std::path::PathBuf;

use fs_kernel_interfaces::capabilities::{is_known, is_planned, is_well_formed};
use fs_kernel_interfaces::forms::{Art, FORM_SOURCE_LEVEL, find_key};
use fs_kernel_module::{Access, CommandKind, DeclaredCommand, ModuleCatalog};
use fs_module_event_natives::{
    CALENDAR_CREATE_ARGS, CALENDAR_DELETE_ARGS, CALENDAR_LIST_ARGS, CALENDAR_RENAME_ARGS,
    CREATE_ARGS, DELETE_ARGS, EventType, UPDATE_ARGS, read_type_catalog, type_catalog_bytes,
};
use fs_types::DescribesType as _;
use serde_json::Value;

const EN: &str = include_str!("../../../texts/en.mf2");
const DE: &str = include_str!("../../../texts/de.mf2");
const COMMANDS: &str = include_str!("../../../catalog/commands.json");

fn json(text: &str) -> Value {
    serde_json::from_str(text).unwrap()
}

fn commands() -> Vec<Value> {
    json(COMMANDS)["commands"].as_array().unwrap().clone()
}

fn keys() -> Vec<String> {
    commands()
        .iter()
        .map(|c| c["capability"].as_str().unwrap().to_owned())
        .collect()
}

fn declared() -> Vec<DeclaredCommand> {
    ModuleCatalog::parse(COMMANDS)
        .expect("the typed catalog reads catalog/commands.json")
        .declared_commands(|_| CommandKind::Record)
}

#[test]
fn the_embedded_copies_are_the_installed_files() {
    let here = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    for file in ["commands.json", "forms.json", "settings.toml", "types.bin"] {
        let installed = std::fs::read(here.join("../../catalog").join(file)).unwrap();
        let embedded = std::fs::read(here.join("data").join(file)).unwrap();
        assert!(
            installed == embedded,
            "data/{file} differs from catalog/{file}"
        );
    }
}

#[test]
fn the_forms_agree_with_forms_txt() {
    for f in json(include_str!("../../../catalog/forms.json"))
        .as_array()
        .unwrap()
    {
        let key = format!(
            "{}@{}",
            f["name"].as_str().unwrap(),
            f["version"].as_str().unwrap()
        );
        let form = find_key(&key).unwrap_or_else(|| panic!("{key} is no form of schema/forms.txt"));
        for (name, mapped) in f["map"].as_object().unwrap() {
            let channel = form
                .channel(name)
                .unwrap_or_else(|| panic!("{key}: `{name}` is no channel"));
            let fields: Vec<String> = match mapped {
                Value::String(s) => vec![s.clone()],
                Value::Array(a) => a.iter().map(|s| s.as_str().unwrap().to_owned()).collect(),
                _ => panic!("{key}: `{name}`"),
            };
            assert!(
                channel.count.allows(fields.len()),
                "{key}: `{name}` maps {}",
                fields.len()
            );
            if channel.accepts(Art::Command) {
                assert!(
                    fields.iter().all(|c| keys().contains(c)),
                    "{key}: `{name}` maps {fields:?}, no command of commands.json"
                );
            }
        }
        for c in form.required() {
            assert!(
                f["map"].get(&c.name).is_some(),
                "{key}: required channel `{}` is not mapped",
                c.name
            );
        }
    }
}

#[test]
fn the_capability_is_on_the_list_and_the_level_is_the_contracts() {
    assert!(
        is_known("events") && is_well_formed("events"),
        "the topic `events` is the capability of this module"
    );
    assert_eq!(json(COMMANDS)["provides"][0], "events");
    let unknown: Vec<String> = keys().into_iter().filter(|k| !is_known(k)).collect();
    assert!(unknown.is_empty(), "keys unknown to the list: {unknown:?}");
    let planned: Vec<String> = keys().into_iter().filter(|k| is_planned(k)).collect();
    assert_eq!(
        planned,
        [
            "calendar.create",
            "calendar.list",
            "calendar.rename",
            "calendar.delete"
        ],
        "planned"
    );
    assert_eq!(
        json(COMMANDS)["form_source_level"].as_u64(),
        Some(u64::from(FORM_SOURCE_LEVEL))
    );
}

#[test]
fn the_sheet_names_its_rights_rule_and_no_kind() {
    let sheet = json(COMMANDS);
    assert_eq!(sheet["rights"], "owner-only");
    assert!(
        sheet
            .get("kinds")
            .is_none_or(|k| k.as_array().is_some_and(Vec::is_empty)),
        "the appointments are the provider's, the sheet declares no kind"
    );
}

#[test]
fn the_argument_lists_are_the_parameters_of_the_file() {
    let names = |k: &str| -> Vec<String> {
        let c = commands()
            .into_iter()
            .find(|c| c["capability"] == k)
            .unwrap();
        c["params"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p["path"].as_str().unwrap().to_owned())
            .collect()
    };
    assert_eq!(names("event.create"), CREATE_ARGS);
    assert_eq!(names("event.update"), UPDATE_ARGS);
    assert_eq!(names("event.delete"), DELETE_ARGS);
    assert_eq!(names("calendar.create"), CALENDAR_CREATE_ARGS);
    assert_eq!(names("calendar.list"), CALENDAR_LIST_ARGS);
    assert_eq!(names("calendar.rename"), CALENDAR_RENAME_ARGS);
    assert_eq!(names("calendar.delete"), CALENDAR_DELETE_ARGS);
}

fn files() -> [PathBuf; 2] {
    let here = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    [
        here.join("../../catalog/types.bin"),
        here.join("data/types.bin"),
    ]
}

#[test]
fn types_bin_is_what_the_code_writes_and_reads_back() {
    let bytes = type_catalog_bytes();
    for file in files() {
        if std::env::var_os("FS_BLESS").is_some() {
            std::fs::write(&file, &bytes).unwrap();
        }
        assert!(
            std::fs::read(&file).expect("types.bin is missing: FS_BLESS=1 creates it") == bytes,
            "{} differs: FS_BLESS=1 renews both copies",
            file.display()
        );
    }
    let registry = read_type_catalog(&bytes).unwrap();
    let read = registry.get("Event").expect("the event type");
    let described = EventType::describe();
    assert_eq!(read.fields.len(), described.fields.len());
    assert!(read.fields.iter().all(|f| f.label.starts_with("event.")));
    assert!(read_type_catalog(&bytes[..bytes.len() / 2]).is_err());
}

fn ids(text: &str) -> BTreeSet<String> {
    text.lines()
        .filter(|l| !l.starts_with(['#', ' ', '\t']) && !l.trim().is_empty())
        .filter_map(|l| l.split_once(" = ").map(|(id, _)| id.to_owned()))
        .collect()
}

#[test]
fn the_words_pair_up_and_cover_exactly_the_labels() {
    // both languages hold exactly the same ids (the labels and the help texts), so they pair up
    let d = EventType::describe();
    let mut labels = BTreeSet::from([d.label.clone()]);
    for c in commands() {
        labels.extend(c["label"].as_str().map(str::to_owned));
        labels.extend(c["question"].as_str().map(str::to_owned));
        labels.extend(c["help"]["text"].as_str().map(str::to_owned));
        for p in c["params"].as_array().unwrap() {
            for key in ["group", "hint", "label"] {
                labels.extend(p[key].as_str().map(str::to_owned));
            }
        }
    }
    for f in d.fields {
        labels.extend(f.choices.iter().map(|c| format!("{}.{c}", f.label)));
        labels.insert(f.label);
    }
    for (language, text) in [("en", EN), ("de", DE)] {
        let words = ids(text);
        assert_eq!(
            labels.difference(&words).collect::<Vec<_>>(),
            Vec::<&String>::new(),
            "{language}: missing"
        );
        assert_eq!(
            words.difference(&labels).collect::<Vec<_>>(),
            Vec::<&String>::new(),
            "{language}: left over"
        );
    }
}

#[test]
fn every_word_has_text_in_both_languages() {
    for (language, text) in [("en", EN), ("de", DE)] {
        let empty: Vec<_> = text
            .lines()
            .filter(|l| !l.starts_with(['#', ' ', '\t']) && !l.trim().is_empty())
            .filter_map(|l| l.split_once(" = "))
            .filter(|(_, word)| word.trim().is_empty())
            .map(|(id, _)| id)
            .collect();
        assert!(empty.is_empty(), "{language}: empty text for {empty:?}");
    }
}

/// The text of a word id in a `.mf2` file.
fn word<'a>(text: &'a str, id: &str) -> Option<&'a str> {
    text.lines()
        .find_map(|l| l.strip_prefix(id)?.strip_prefix(" = "))
}

#[test]
fn every_parameter_has_a_label_word_in_both_languages() {
    for c in declared() {
        for p in &c.params {
            let w = p
                .label
                .as_deref()
                .unwrap_or_else(|| panic!("{}: {}: no label", c.key, p.name));
            for text in [EN, DE] {
                let said = word(text, w).unwrap_or_else(|| panic!("{}: no word {w}", p.name));
                assert!(!said.trim().is_empty(), "{w}: empty");
            }
        }
    }
}

#[test]
fn a_delete_without_revert_asks_with_the_name_in_both_languages() {
    for c in declared() {
        let asks = c.access == Some(Access::Delete) && c.revert.is_none();
        assert_eq!(
            c.question.is_some(),
            asks,
            "{}: question only where it asks",
            c.key
        );
        if let Some(w) = c.question.as_deref() {
            for text in [EN, DE] {
                let said = word(text, w).unwrap_or_else(|| panic!("{}: no word {w}", c.key));
                assert!(said.contains("{$name}"), "{w}: no {{$name}} in {said}");
            }
        }
    }
}
