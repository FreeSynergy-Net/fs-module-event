//! The program `fs-event-service`: the service of the event module. Everything of the start (the words, the wait for "me", the
//! socket, the heartbeat, the exit) is the shell of every module service; the module states [`EventModule`](fs_module_event_service::EventModule).
//!
//! Pattern: Facade - one call, with the source of the local owner: the person "me" of the module `person`, asked from its service.
//! Without "me" the service stays up and answers `not-set-up-yet` until the person has made it; no owner is made up.

use std::process::ExitCode;

use fs_kernel_service_shell::{Words, serve_late};
use fs_module_event_service::EventModule;
use fs_person_service::installation_source;

fn main() -> ExitCode {
    let running = std::env::current_exe().unwrap_or_default();
    serve_late(
        EventModule,
        Words::from_env(),
        installation_source(&running),
        std::io::stderr(),
    )
}
