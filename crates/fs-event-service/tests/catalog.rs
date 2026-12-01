//! The files of `catalog/` agree with the contract and with the code: forms.txt, the capability list, the form source level, the
//! commands as the host reads them (golden), the type catalog (golden file) and the words in both languages.
//!
//! Pattern: Contract test + golden file test – the files are the declaration, `fs_interfaces`/`fs_module` the contract; `FS_BLESS=1`
//! renews `catalog/types.bin`, nothing else does.

use std::collections::BTreeSet;
use std::path::PathBuf;

use fs_event_service::{
    CREATE_ARGS, DELETE_ARGS, EventType, GET_ARGS, LIST_ARGS, SEARCH_ARGS, UPDATE_ARGS,
    read_type_catalog, type_catalog_bytes,
};
use fs_interfaces::capabilities::{is_known, is_well_formed};
use fs_interfaces::forms::{Art, find_key};
use fs_module::{Access, CommandKind, ParamKind, read_commands};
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

/// The read commands whose keys fs-interfaces does not know yet (see the test below).
const PENDING_CAPABILITY_KEYS: [&str; 3] = ["event.get", "event.list", "event.search"];

#[test]
fn the_capability_is_on_the_list_and_the_level_is_the_contracts() {
    assert!(
        is_known("events") && is_well_formed("events"),
        "the topic `events` is the capability of this module"
    );
    assert_eq!(json(COMMANDS)["provides"][0], "events");
    // The capability keys `event.create`, `event.update`, `event.delete` are on the list of fs-interfaces (schema/capabilities.txt): the host knows them all.
    let unknown: Vec<String> = keys().into_iter().filter(|k| !is_known(k)).collect();
    // Card: `event.get`, `event.list`, `event.search` are not on the list of fs-interfaces 0.4.0 yet (an append of `schema/capabilities.txt`
    // is a change of THAT repo: fs-interfaces 0.4.1). Until then the host would refuse the module with `command-capability-unknown`;
    // this test says exactly those three, and goes red when they are known (then PENDING goes, the line below becomes plain).
    assert_eq!(
        unknown, PENDING_CAPABILITY_KEYS,
        "keys unknown to the host (an empty list when fs-interfaces knows the three reads: then remove PENDING_CAPABILITY_KEYS)"
    );
    assert_eq!(
        json(COMMANDS)["form_source_level"].as_u64(),
        Some(u64::from(fs_interfaces::forms::FORM_SOURCE_LEVEL))
    );
}

/// The golden of the commands as the host reads them: key, label, access, kind, parameters (path, art, required, group, hint, order), `one_of`, no revert.
#[test]
fn the_commands_are_what_the_host_reads() {
    let read = read_commands(COMMANDS, |k| {
        if matches!(k, "event.create" | "event.list" | "event.search") {
            CommandKind::Set
        } else {
            CommandKind::Record
        }
    })
    .unwrap();
    let shape: Vec<String> = read
        .iter()
        .map(|c| {
            let params: Vec<String> = c
                .params
                .iter()
                .map(|p| {
                    let art = match &p.kind {
                        Some(ParamKind::Other(w)) => w.clone(),
                        Some(k) => format!("{k:?}"),
                        None => "-".into(),
                    };
                    format!(
                        "{}:{art}:{}:{}:{}",
                        p.name,
                        p.required,
                        p.group.as_deref().unwrap_or("-"),
                        p.order.unwrap_or(0.0)
                    )
                })
                .collect();
            format!(
                "{} {:?} {:?} {:?} {:?} {:?} [{}]",
                c.key,
                c.label,
                c.access,
                c.kind,
                c.revert,
                c.one_of,
                params.join(" ")
            )
        })
        .collect();
    assert_eq!(
        shape,
        [
            "event.create Some(\"event.cmd.create\") Some(Write) Set None [] [title:Art(Text):true:event.group.basic:1 start:Art(Time):true:event.group.when:2 end:Art(Time):true:event.group.when:3 all-day:Art(Flag):false:event.group.when:4 location:Art(Text):false:event.group.where:5 note:multiline:false:event.group.note:6]",
            "event.update Some(\"event.cmd.update\") Some(Write) Record None [[\"id\", \"record\"]] [id:Art(Text):false:-:1 title:Art(Text):false:event.group.basic:2 start:Art(Time):false:event.group.when:3 end:Art(Time):false:event.group.when:4 all-day:Art(Flag):false:event.group.when:5 location:Art(Text):false:event.group.where:6 note:multiline:false:event.group.note:7]",
            "event.delete Some(\"event.cmd.delete\") Some(Delete) Record None [[\"id\", \"record\"]] [id:Art(Text):false:-:1]",
            "event.get Some(\"event.cmd.get\") Some(Read) Record None [[\"id\", \"record\"]] [id:Art(Text):false:-:1]",
            "event.list Some(\"event.cmd.list\") Some(Read) Set None [] [from:Art(Time):false:event.group.when:1 to:Art(Time):false:event.group.when:2 trash:Art(Text):false:-:3 cursor:Art(Text):false:-:4 limit:Art(Number):false:-:5]",
            "event.search Some(\"event.cmd.search\") Some(Read) Set None [] [text:Art(Text):true:-:1 from:Art(Time):false:event.group.when:2 to:Art(Time):false:event.group.when:3 trash:Art(Text):false:-:4 cursor:Art(Text):false:-:5 limit:Art(Number):false:-:6]",
        ]
    );
    assert_eq!(read[2].access, Some(Access::Delete));
    assert!(
        read[2].revert.is_none(),
        "delete has no revert: the host asks every time"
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
    assert_eq!(names("event.get"), GET_ARGS);
    assert_eq!(names("event.list"), LIST_ARGS);
    assert_eq!(names("event.search"), SEARCH_ARGS);
}

fn file() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/types.bin")
}

#[test]
fn types_bin_is_what_the_code_writes_and_reads_back() {
    let bytes = type_catalog_bytes();
    if std::env::var_os("FS_BLESS").is_some() {
        std::fs::write(file(), &bytes).unwrap();
    }
    assert!(
        std::fs::read(file()).expect("catalog/types.bin is missing: FS_BLESS=1 creates it")
            == bytes,
        "types.bin differs: FS_BLESS=1 renews it"
    );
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
    // both languages hold exactly the same ids (the labels), so they pair up; the variables of a word are not compared (no fs-components dependency here)
    let d = EventType::describe();
    let mut labels = BTreeSet::from([d.label.clone()]);
    for c in commands() {
        labels.extend(c["label"].as_str().map(str::to_owned));
        labels.extend(c["question"].as_str().map(str::to_owned));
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
    for c in read_commands(COMMANDS, |_| CommandKind::Record).unwrap() {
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
    for c in read_commands(COMMANDS, |_| CommandKind::Record).unwrap() {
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
