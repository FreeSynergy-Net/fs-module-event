//! The golden of the commands as the host reads them (`catalog/commands.json`): its own file, so `catalog.rs` stays small.
//!
//! Pattern: Golden file test – the shape is written out; a change of a parameter is a change of this text.

use fs_kernel_module::{Access, CommandKind, DeclaredCommand, ModuleCatalog, ParamKind};
use fs_types::CheckedName as _;

const COMMANDS: &str = include_str!("../../../catalog/commands.json");

/// The commands as the host reads them, through the typed catalog (fs-kernel-module 0.9 has no `read_commands`).
fn read_commands(
    text: &str,
    kind_of: impl Fn(&str) -> CommandKind,
) -> Result<Vec<DeclaredCommand>, String> {
    let catalog = ModuleCatalog::parse(text).map_err(|e| e.to_string())?;
    Ok(catalog.declared_commands(|k| kind_of(k.as_str())))
}

/// The golden of the commands as the host reads them: key, label, access, kind, parameters (path, art, required, group, hint, order), `one_of`, no revert.
#[test]
fn the_commands_are_what_the_host_reads() {
    let read = read_commands(COMMANDS, |k| {
        if matches!(
            k,
            "event.create" | "event.list" | "event.search" | "calendar.create" | "calendar.list"
        ) {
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
            "event.create Some(\"event.cmd.create\") Some(Write) Set None [] [title:Art(Text):true:event.group.basic:1 start:Art(Time):true:event.group.when:2 end:Art(Time):true:event.group.when:3 all-day:Art(Flag):false:event.group.when:4 location:Art(Text):false:event.group.where:5 note:multiline:false:event.group.note:6 calendar:Art(Text):false:event.group.where:7 participants:multiline:false:event.group.people:8 status:Art(Text):false:event.group.basic:9]",
            "event.update Some(\"event.cmd.update\") Some(Write) Record None [[\"id\", \"record\"]] [id:Art(Text):false:-:1 title:Art(Text):false:event.group.basic:2 start:Art(Time):false:event.group.when:3 end:Art(Time):false:event.group.when:4 all-day:Art(Flag):false:event.group.when:5 location:Art(Text):false:event.group.where:6 note:multiline:false:event.group.note:7 participants:multiline:false:event.group.people:8 status:Art(Text):false:event.group.basic:9]",
            "event.delete Some(\"event.cmd.delete\") Some(Delete) Record None [[\"id\", \"record\"]] [id:Art(Text):false:-:1]",
            "event.get Some(\"event.cmd.get\") Some(Read) Record None [[\"id\", \"record\"]] [id:Art(Text):false:-:1]",
            "event.list Some(\"event.cmd.list\") Some(Read) Set None [] [from:Art(Time):false:event.group.when:1 to:Art(Time):false:event.group.when:2 trash:Art(Text):false:-:3 cursor:Art(Text):false:-:4 limit:Art(Number):false:-:5]",
            "event.search Some(\"event.cmd.search\") Some(Read) Set None [] [text:Art(Text):true:-:1 from:Art(Time):false:event.group.when:2 to:Art(Time):false:event.group.when:3 trash:Art(Text):false:-:4 cursor:Art(Text):false:-:5 limit:Art(Number):false:-:6]",
            "calendar.create Some(\"event.cmd.calendar-create\") Some(Write) Set None [] [title:Art(Text):true:-:1 color:Art(Text):false:-:2]",
            "calendar.list Some(\"event.cmd.calendar-list\") Some(Read) Set None [] [trash:Art(Text):false:-:1 cursor:Art(Text):false:-:2 limit:Art(Number):false:-:3]",
            "calendar.rename Some(\"event.cmd.calendar-rename\") Some(Write) Record None [[\"id\", \"record\"]] [id:Art(Text):false:-:1 title:Art(Text):false:-:2 color:Art(Text):false:-:3]",
            "calendar.delete Some(\"event.cmd.calendar-delete\") Some(Delete) Record None [[\"id\", \"record\"]] [id:Art(Text):false:-:1]",
        ]
    );
    assert_eq!(read[2].access, Some(Access::Delete));
    assert!(
        read[2].revert.is_none(),
        "delete has no revert: the host asks every time"
    );
}

/// Only the parameter `calendar` of `event.create` is bound to the page context (`calendars`); every other parameter has none.
#[test]
fn only_the_calendar_of_event_create_is_bound_to_the_page_context() {
    let read = read_commands(COMMANDS, |_| CommandKind::Record).unwrap();
    let mut bound = Vec::new();
    for c in &read {
        for p in &c.params {
            if let Some(ctx) = p.context.as_deref() {
                bound.push((c.key.as_str(), p.name.as_str(), ctx));
            }
        }
    }
    assert_eq!(bound, [("event.create", "calendar", "calendars")]);
}
