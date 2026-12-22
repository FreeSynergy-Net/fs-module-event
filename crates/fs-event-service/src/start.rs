//! What the event module tells the shell of every module service about its start.
//!
//! Pattern: Factory Method (`DoorStart::doors`) over the one [`build`]: the doors are the same ones a linked program gets
//! ([`EventMaker`](crate::EventMaker)), made from the start value of the shell (its data folder, owner and ports). The wait for the
//! person "me" is the shell's (`serve_late`), not the module's.

use std::io;

use fs_kernel_service_shell::{About, DoorStart, ModuleName, ModuleService};
use fs_rpc::{ServerIdentity, Start};

use crate::build::build;
use crate::names::PROGRAM;
use crate::service::EventService;
use crate::zone::SystemZone;

/// The event module as a service. It has no sample (see the CHANGELOG) and never starts without its owner.
#[derive(Clone, Copy, Debug, Default)]
pub struct EventModule;

impl ModuleService for EventModule {
    fn module(&self) -> ModuleName {
        ModuleName::new(PROGRAM)
    }

    fn identity(&self) -> ServerIdentity {
        ServerIdentity::new(crate::build::NAME, env!("CARGO_PKG_VERSION"))
    }

    fn about(&self) -> About {
        About(
            "Serves the form source of the module event (forms bars-in-time, single-record; commands event.create, event.update, event.delete); the actor is the connection.",
        )
    }
}

impl DoorStart for EventModule {
    type Doors = EventService<fs_module_event::LocalAppointments>;

    async fn doors(&self, start: &Start) -> io::Result<Self::Doors> {
        build(start, Box::new(SystemZone)).await
    }
}
