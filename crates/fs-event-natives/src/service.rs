//! What the event module tells the shell of every module service about its start.
//!
//! Pattern: Template Method hooks (`ModuleService`, `ServiceStart` of the shell) over the one start (`start.rs`): the shell owns the
//! words, the owner, the socket, the signals, the heartbeat and the exit code; this says only how the parts are made. The real parts
//! open the store `objects.db` in the private data folder the shell made (the same file the old service wrote, so nothing moves); a
//! store that does not open is no start, never a fresh store in its place. The sample is an in-memory store with its own calendar,
//! read only (`hello` says `fake`).

use std::io;
use std::sync::Arc;

use fs_kernel_service_shell::{About, ModuleName, ModuleService, ServiceStart};
use fs_module_event::LocalAppointments;
use fs_objects::ObjectId;
use fs_rpc::{PrivateDataDir, ServerIdentity};
use fs_types::{BasicValue as _, PersonArt, PersonRef, Reference};

use crate::host::EventHost;
use crate::names::PROGRAM;
use crate::start::{NAME, core_over, host_of, open_store, unusable};
use crate::zone::{DefaultZone, SystemZone};

/// The file of the store inside the private data folder.
pub const STORE_FILE: &str = "objects.db";

/// The event module as a service. It never starts without its owner (the shell waits for "me": `serve_late`).
pub struct EventService {
    zone: Arc<dyn Fn() -> Box<dyn DefaultZone> + Send + Sync>,
}

impl Default for EventService {
    fn default() -> Self {
        Self::new()
    }
}

impl Clone for EventService {
    fn clone(&self) -> Self {
        Self {
            zone: Arc::clone(&self.zone),
        }
    }
}

impl EventService {
    /// The service whose new appointments get the zone of this computer ([`SystemZone`]).
    #[must_use]
    pub fn new() -> Self {
        Self::with_zone(|| Box::new(SystemZone))
    }

    /// The service with another source of the default zone (a test names a fixed zone).
    #[must_use]
    pub fn with_zone(zone: impl Fn() -> Box<dyn DefaultZone> + Send + Sync + 'static) -> Self {
        Self {
            zone: Arc::new(zone),
        }
    }
}

impl ModuleService for EventService {
    fn module(&self) -> ModuleName {
        ModuleName::new(PROGRAM)
    }

    fn identity(&self) -> ServerIdentity {
        ServerIdentity::new(NAME, env!("CARGO_PKG_VERSION"))
    }

    fn about(&self) -> About {
        About(
            "Serves the module event as sheet plus natives (forms bars-in-time, single-record, rows of the calendars; the commands of the appointments and calendars); the actor is the connection.",
        )
    }
}

impl ServiceStart for EventService {
    type Parts = EventHost<LocalAppointments>;

    fn sample(&self) -> io::Result<(Self::Parts, PersonRef)> {
        let me = PersonRef {
            id: Reference::parse(&format!("urn:uuid:{}", ObjectId::new()))
                .map_err(io::Error::other)?,
            art: PersonArt::Person,
            abzug: None,
        };
        // The shell asks for the sample from inside its runtime: a nested runtime would panic, so the future is run by a plain executor
        // (the in-memory store needs no reactor).
        let core = futures_executor::block_on(async {
            let store = open_store(":memory:", &me).await?;
            core_over(store, me.clone(), (self.zone)(), true).await
        })?;
        Ok((host_of(core).map_err(unusable)?, me))
    }

    async fn open(&self, data: &PrivateDataDir, me: &PersonRef) -> io::Result<Self::Parts> {
        let file = data.path().join(STORE_FILE);
        let path = file
            .to_str()
            .ok_or_else(|| io::Error::other("the data folder has no text name"))?;
        let store = open_store(path, me).await?;
        let core = core_over(store, me.clone(), (self.zone)(), false).await?;
        host_of(core).map_err(unusable)
    }
}
