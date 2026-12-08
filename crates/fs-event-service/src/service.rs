//! The factory of the capability of one connection.
//!
//! Pattern: Factory – `EventService` hands every connection fs-rpc accepts the `FormSource` of the one `Guarded<EventCore>` (rights
//! asked by `EventRules` before every change and every read, never by this file). The caller is read by the system (`SO_PEERCRED`
//! on Unix); a connection whose caller the system does not tell is dropped by fs-rpc and reported to `refused`. Every admitted
//! connection acts for the one person of this installation (`FixedPerson`), the owner read once at the start.

use std::rc::Rc;

use fs_events::draft::Appointments;
use fs_rpc::{
    ActorOfConnection, Caller, CallerError, FixedPerson, Guarded, OsUserIsPerson, PerConnection,
    Ports,
};
use fs_types::PersonRef;

use crate::core::EventCore;

/// The service: one provider behind one guarded core, one `FormSource` per connection.
pub struct EventService<A: Appointments + 'static> {
    guarded: Guarded<EventCore<A>>,
    refused: Rc<dyn Fn(&CallerError)>,
    /// What lives as long as the service (the heartbeat); dropped with it.
    keep: Vec<Box<dyn std::any::Any>>,
}

impl<A: Appointments + 'static> EventService<A> {
    /// Serve `core`: every admitted connection is a person (the OS user of the service) acting for `owner`.
    ///
    /// # Panics
    /// Outside a `LocalSet`: `Guarded::new` starts the pump of the change feed as a local task.
    pub fn new(
        core: EventCore<A>,
        owner: PersonRef,
        refused: impl Fn(&CallerError) + 'static,
    ) -> Self {
        Self::with_actor(core, OsUserIsPerson, owner, refused)
    }

    /// [`new`](Self::new) with another source of "person or bot" (a test that shows a bot is refused).
    ///
    /// # Panics
    /// As [`new`](Self::new).
    pub fn with_actor(
        core: EventCore<A>,
        actor: impl ActorOfConnection + 'static,
        owner: PersonRef,
        refused: impl Fn(&CallerError) + 'static,
    ) -> Self {
        Self::guarding(core, Ports::new(actor, FixedPerson(owner)), refused)
    }

    /// Serve `core` behind the wrapper with the `ports` of a composition root (the one way `FormSource` leaves this module).
    ///
    /// # Panics
    /// As [`new`](Self::new).
    pub fn guarding(
        core: EventCore<A>,
        ports: Ports,
        refused: impl Fn(&CallerError) + 'static,
    ) -> Self {
        Self {
            guarded: Guarded::new(core, ports),
            refused: Rc::new(refused),
            keep: Vec::new(),
        }
    }

    /// Keep `thing` alive as long as the service serves.
    #[must_use]
    pub fn keeping(mut self, thing: impl std::any::Any) -> Self {
        self.keep.push(Box::new(thing));
        self
    }
}

impl<A: Appointments + 'static> PerConnection for EventService<A> {
    fn bootstrap(&mut self, caller: &Caller) -> capnp::capability::Client {
        self.guarded.connect(caller).client
    }

    fn refused(&mut self, why: &CallerError) {
        (self.refused)(why);
    }
}
