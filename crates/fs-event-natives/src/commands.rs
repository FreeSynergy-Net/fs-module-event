//! The three write commands of the module: `event.create`, `event.update`, `event.delete`.
//!
//! Pattern: Command (one method per command over the port `Appointments`) – the text values of the wire as `EventArgs`, a failure of
//! the port as a `Refusal`. The actor is the connection, never an argument; whether the caller may is asked by `Guarded`
//! (`EventRules`) before `apply`. An `expect` is refused (no compare-and-set yet), the sample data is read only.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract `ModuleCore`

use fs_events::draft::{Appointments, ObjectId, SeriesScope};
use fs_kernel_interfaces::module::{Applied, Invocation, Refusal};

use crate::args::{CREATE_ARGS, DELETE_ARGS, EventArgs, UPDATE_ARGS};
use crate::core::EventCore;
use crate::errors::{no_expect, refusal_of};
use crate::forms::{COMMAND_CREATE, refuse};
use crate::rows::record_id;

impl<A: Appointments + 'static> EventCore<A> {
    pub(crate) async fn create(&self, c: &Invocation) -> Result<Applied, Refusal> {
        let args = EventArgs::collect(c, &CREATE_ARGS)?;
        if c.record.as_deref().is_some_and(|r| !r.is_empty()) {
            return Err(refuse(
                "bad-arguments",
                400,
                format!("{COMMAND_CREATE} is about the set: `record` must be empty"),
            ));
        }
        no_expect(c)?;
        self.writable()?;
        let draft = args.build_draft(self.calendar, self.zone().as_ref())?;
        self.known_calendar(draft.calendar).await?;
        let made = self
            .appointments
            .create(draft)
            .await
            .map_err(|e| refusal_of(&e))?;
        Ok(done(made.id, "event-created"))
    }

    pub(crate) async fn update(&self, c: &Invocation) -> Result<Applied, Refusal> {
        let args = EventArgs::collect(c, &UPDATE_ARGS)?;
        no_expect(c)?;
        self.writable()?;
        let id = args
            .id
            .ok_or_else(|| refuse("bad-arguments", 400, "id: is missing (or the record)"))?;
        let old = self.one(id).await?;
        let patch = args.build_patch(&old, self.zone().as_ref())?;
        let made = self
            .appointments
            .update(id, old.revision, patch, SeriesScope::Whole)
            .await
            .map_err(|e| refusal_of(&e))?;
        Ok(done(made.id, "event-updated"))
    }

    pub(crate) async fn delete(&self, c: &Invocation) -> Result<Applied, Refusal> {
        let args = EventArgs::collect(c, &DELETE_ARGS)?;
        no_expect(c)?;
        self.writable()?;
        let id = args
            .id
            .ok_or_else(|| refuse("bad-arguments", 400, "id: is missing (or the record)"))?;
        let old = self.one(id).await?;
        self.appointments
            .delete(id, old.revision, SeriesScope::Whole)
            .await
            .map_err(|e| refusal_of(&e))?;
        let mut gone = Applied::default();
        "event-deleted".clone_into(&mut gone.text);
        Ok(gone)
    }
}

fn done(id: ObjectId, text: &str) -> Applied {
    let mut done = Applied::default();
    done.record = record_id(id);
    text.clone_into(&mut done.text);
    done
}
