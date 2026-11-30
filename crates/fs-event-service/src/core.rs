//! The event module as a `ModuleCore` for `fs_rpc::Guarded`: the forms `bars-in-time` and `single-record`, and the commands
//! `event.create`, `event.update` and `event.delete`, and nothing else.
//!
//! Pattern: Adapter – binds `FormSource` (`page`, `invoke`) to the port `Appointments` (generic, so the sample data with
//! `FakeAppointments` runs the very same core). The order check -> change -> report stands once in `Guarded<EventCore>`.
//! Deviation: `revert` answers `not-revertible` and `changes` is empty (the taking back of a delete comes with the trash view); the
//! actor is the provider's (the owner, read once at the start), never an argument. Rights are asked by `Guarded` (`rules.rs`) and,
//! once more before any read of the store, by `page`.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract `ModuleCore`
#![allow(clippy::unused_async_trait_impl)] // the trait is async, some methods have nothing to await

use std::sync::Arc;

use fs_events::draft::{
    Appointment, AppointmentQuery, Appointments, ObjectId, Place, SeriesScope, Trash, Zone,
};
use fs_interfaces::module::{
    Applied, Blob, ChangeFeed, ChangePage, ChangesQuery, Context, Invocation, ModuleCore, Page,
    PageQuery, Refusal, RightsRules, SAMPLE_PROVIDER, StepRef,
};

use crate::args::{CREATE_ARGS, DELETE_ARGS, EventArgs, UPDATE_ARGS};
use crate::errors::{no_expect, refusal_of};
use crate::forms::{
    COMMAND_CREATE, COMMAND_DELETE, COMMAND_UPDATE, LEVEL, PAGE_MAX, PROVIDER, SCOPE_ALL, Served,
    refuse, served,
};
use crate::rows::{CalendarNames, bar, record_id, whole};
use crate::zone::DefaultZone;

/// The event module over one provider of appointments, the own calendar of its owner and the source of the default zone.
pub struct EventCore<A> {
    appointments: Arc<A>,
    calendar: ObjectId,
    zone: Box<dyn DefaultZone>,
    rules: Box<dyn RightsRules>,
    sample: bool,
}

impl<A: Appointments + 'static> EventCore<A> {
    /// The module over `appointments`; new appointments go to `calendar`, their zone is the one `zone` says; `rules` say who may.
    #[must_use]
    pub fn new(
        appointments: Arc<A>,
        calendar: ObjectId,
        zone: Box<dyn DefaultZone>,
        rules: Box<dyn RightsRules>,
    ) -> Self {
        Self {
            appointments,
            calendar,
            zone,
            rules,
            sample: false,
        }
    }

    /// The same module as the sample data: read only, `hello` says `fake`.
    #[must_use]
    pub fn as_sample(mut self) -> Self {
        self.sample = true;
        self
    }

    fn writable(&self) -> Result<(), Refusal> {
        if self.sample {
            return Err(refuse(
                "forbidden",
                403,
                "the sample data is read only, nothing is written",
            ));
        }
        Ok(())
    }

    /// The zone of a new time, if there is one (an update of a timed appointment needs none).
    fn zone(&self) -> Option<Zone> {
        self.zone.zone().ok()
    }

    async fn names(&self) -> Result<CalendarNames, Refusal> {
        let all = self
            .appointments
            .calendars(Trash::Exclude)
            .await
            .map_err(|e| refusal_of(&e))?;
        Ok(all.into_iter().map(|c| (c.id, c.name)).collect())
    }

    async fn one(&self, id: ObjectId) -> Result<Appointment, Refusal> {
        let found = self
            .appointments
            .get(id)
            .await
            .map_err(|e| refusal_of(&e))?;
        found.ok_or_else(|| {
            refuse(
                "unknown-record",
                404,
                format!("no appointment {}", record_id(id)),
            )
        })
    }

    /// What this module offers on a page: a new appointment on the set, change and delete on every record (the sample offers nothing).
    fn offer(&self, page: &mut Page) {
        if self.sample {
            return;
        }
        page.may = vec![COMMAND_CREATE.to_owned()];
        for r in &mut page.records {
            r.may = vec![COMMAND_UPDATE.to_owned(), COMMAND_DELETE.to_owned()];
        }
    }

    async fn bars_page(&self, q: &PageQuery) -> Result<Page, Refusal> {
        if !(q.scope.is_empty() || q.scope == SCOPE_ALL) {
            return Err(refuse(
                "unknown-scope",
                404,
                format!("the bars have the scope {SCOPE_ALL:?}, not {:?}", q.scope),
            ));
        }
        let size = (if q.limit == 0 {
            PAGE_MAX
        } else {
            q.limit.min(PAGE_MAX)
        }) as usize;
        let after = (!q.cursor.is_empty()).then(|| Place(q.cursor.clone()));
        let listed = self
            .appointments
            .list(&AppointmentQuery::default(), after.as_ref(), size)
            .await
            .map_err(|e| refusal_of(&e))?;
        let (names, view) = (self.names().await?, self.zone());
        let mut page = Page::default();
        page.records = listed
            .items
            .iter()
            .map(|a| bar(a, &names, view.as_ref()))
            .collect();
        page.next = listed.next.map(|n| n.0).unwrap_or_default();
        self.offer(&mut page);
        Ok(page)
    }

    async fn record_page(&self, scope: &str) -> Result<Page, Refusal> {
        let bare = scope.strip_prefix("urn:uuid:").unwrap_or(scope);
        let Some(id) = fs_event::codec::parse_id(bare) else {
            return Err(refuse(
                "unknown-scope",
                404,
                "the scope of a single appointment is its id (urn:uuid:...)",
            ));
        };
        let found = self
            .appointments
            .get(id)
            .await
            .map_err(|e| refusal_of(&e))?;
        let names = self.names().await?;
        let mut page = Page::default();
        page.records = found
            .iter()
            .map(|a| whole(a, &names, self.zone().as_ref()))
            .collect();
        page.total = Some(u64::from(!page.records.is_empty()));
        self.offer(&mut page);
        page.may.clear(); // the set of one record has no new one
        Ok(page)
    }

    async fn create(&self, c: &Invocation) -> Result<Applied, Refusal> {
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
        let made = self
            .appointments
            .create(draft)
            .await
            .map_err(|e| refusal_of(&e))?;
        Ok(done(made.id, "event-created"))
    }

    async fn update(&self, c: &Invocation) -> Result<Applied, Refusal> {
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

    async fn delete(&self, c: &Invocation) -> Result<Applied, Refusal> {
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

impl<A: Appointments + 'static> ModuleCore for EventCore<A> {
    fn level(&self) -> u32 {
        LEVEL
    }

    /// `event`, or `fake` (`SAMPLE_PROVIDER`) for the sample data: a host shows it as sample data, never as real.
    fn provider(&self) -> &str {
        if self.sample {
            SAMPLE_PROVIDER
        } else {
            PROVIDER
        }
    }

    fn rules(&self) -> &dyn RightsRules {
        self.rules.as_ref()
    }

    async fn page(&self, cx: &Context, q: PageQuery) -> Result<Page, Refusal> {
        let Some(form) = served(&q.form) else {
            return Err(refuse(
                "unknown-form",
                404,
                "this module draws bars-in-time@1.1.0 and single-record@1.2.0",
            ));
        };
        if self.rules.hidden(cx, "", "").is_some() {
            return Ok(Page::default());
        }
        match form {
            Served::Bars => self.bars_page(&q).await,
            Served::Record => self.record_page(&q.scope).await,
        }
    }

    async fn blob(&self, _cx: &Context, _record: &str, _field: &str) -> Result<Blob, Refusal> {
        Err(refuse(
            "unsupported",
            501,
            "this module has no image or file field",
        ))
    }

    async fn apply(&self, _cx: &Context, c: Invocation) -> Result<Applied, Refusal> {
        match c.command.as_str() {
            COMMAND_CREATE => self.create(&c).await,
            COMMAND_UPDATE => self.update(&c).await,
            COMMAND_DELETE => self.delete(&c).await,
            other => Err(refuse(
                "unknown-command",
                404,
                format!("no command {other:?}"),
            )),
        }
    }

    async fn revert(
        &self,
        _cx: &Context,
        _change: &str,
        _step: StepRef,
    ) -> Result<Applied, Refusal> {
        Err(refuse(
            "not-revertible",
            422,
            "taking back comes with the trash view",
        ))
    }

    async fn changes(&self, _cx: &Context, _q: ChangesQuery) -> Result<ChangePage, Refusal> {
        Ok(ChangePage::default())
    }

    fn feed(&self, _sink: ChangeFeed) {
        // No change feed yet: the answer of a command tells the new record.
    }
}
