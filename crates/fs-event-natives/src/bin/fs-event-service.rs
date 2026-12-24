//! The program `fs-event-service`: the composition root of the event module as a process of its own (sheet plus natives).
//!
//! Pattern: Facade - one call into the shell of every module service (words, owner, socket, door, heartbeat, stop signal). The service
//! stays up while it waits for its owner, the person "me" of the module person, asked through the installed person service.

use std::process::ExitCode;

use fs_kernel_service_shell::{Words, installation_source, serve_late};
use fs_module_event_natives::EventService;

fn main() -> ExitCode {
    let running = std::env::current_exe().unwrap_or_default();
    serve_late(
        EventService::new(),
        Words::from_env(),
        installation_source(&running),
        std::io::stderr(),
    )
}
