//! The event service stays up while "me" is missing and says `not-set-up-yet`; with "me" it hands over to its own doors (the rows
//! NS1-NS11 of the shell kit, run against the real `EventService`, the object host with the natives of this crate).
//!
//! Pattern: Template Method (`fs_kernel_service_shell::kit::late_rows`) - the kit holds the rows, the module gives its own data.

use fs_kernel_interfaces::forms::FORM_SOURCE_LEVEL;
use fs_kernel_service_shell::kit::{OwnHello, late_rows};
use fs_module_event_natives::{EventService, FORM_BARS, FORM_RECORD, FORM_ROWS, PROVIDER};

/// The commands the module declares (`data/commands.json`, read from the file the module ships, never copied here).
fn declared_commands() -> Vec<String> {
    let file: serde_json::Value =
        serde_json::from_str(include_str!("../data/commands.json")).expect("commands.json reads");
    file["commands"]
        .as_array()
        .expect("a list of commands")
        .iter()
        .map(|c| c["capability"].as_str().expect("a capability").to_owned())
        .collect()
}

#[test]
fn the_module_waits_for_me_and_hands_over_to_its_own_doors() {
    let commands = declared_commands();
    let commands: Vec<&str> = commands.iter().map(String::as_str).collect();
    assert!(commands.contains(&"event.create"), "{commands:?}");
    late_rows(
        EventService::new(),
        &[FORM_BARS, FORM_RECORD, FORM_ROWS],
        &commands,
        OwnHello {
            level: FORM_SOURCE_LEVEL,
            provider: PROVIDER,
        },
    );
}
