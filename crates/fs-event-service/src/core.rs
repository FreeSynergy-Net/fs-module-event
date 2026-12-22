//! The event module as a `ModuleCore` for `fs_rpc::Guarded`: the forms `bars-in-time` and `single-record`, and the commands
//! `event.create`, `event.update`, `event.delete`, `calendar.create` and the reads `event.get`, `event.list`, `event.search`, `calendar.list`, and nothing else.
//!
//! Pattern: Adapter – binds `FormSource` (`page`, `invoke`) to the port `Appointments` (generic, so the sample data with
//! `FakeAppointments` runs the very same core). The order check -> change -> report stands once in `Guarded<EventCore>`.
//! Deviation: nothing can be taken back yet (the taking back of a delete comes with the trash view): `changes` is empty and
//! `command_of` names nothing, so the door answers `unknown-change` to every revert; the
//! actor is the provider's (the owner, read once at the start), never an argument. Rights are asked by `Guarded` (`rules.rs`) and,
//! once more before any read of the store, by `page`.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract `ModuleCore`
#![allow(clippy::unused_async_trait_impl)] // the trait is async, some methods have nothing to await

use std::sync::Arc;

use fs_events::draft::{Appointment, Appointments, ObjectId, Place, Trash, Zone};
use fs_interfaces::module::{
    Applied, Blob, ChangeFeed, ChangePage, ChangesQuery, ClearedRevert, Context, Declaration,
    ModuleCore, ModuleRead, Page, PageQuery, Refusal, RightsRules, SAMPLE_PROVIDER, StepRef,
};
use fs_interfaces::object::Stamped;
use fs_module::{CommandKind, declaration, read_commands};
use fs_types::Utc;

use crate::calendar_cmds::{COMMAND_CALENDAR_CREATE, COMMAND_CALENDAR_LIST};
use crate::calendar_edit::{COMMAND_CALENDAR_DELETE, COMMAND_CALENDAR_RENAME};
use crate::errors::refusal_of;
use crate::forms::{
    COMMAND_CREATE, COMMAND_DELETE, COMMAND_GET, COMMAND_LIST, COMMAND_SEARCH, COMMAND_UPDATE,
    LEVEL, PAGE_MAX, PROVIDER, Served, refuse, served,
};
use crate::reads::Reading;
use crate::rows::{CalendarNames, bar, record_id, whole};
use crate::zone::DefaultZone;

/// The event module over one provider of appointments, the own calendar of its owner and the source of the default zone.
pub struct EventCore<A> {
    pub(crate) appointments: Arc<A>,
    pub(crate) calendar: ObjectId,
    zone: Box<dyn DefaultZone>,
    rules: Box<dyn RightsRules>,
    declared: Declaration,
    sample: bool,
}

/// What `catalog/commands.json` declares, from the copy the crate embeds (a test holds the two equal).
fn declared() -> Declaration {
    // `declaration` reads the key, kind, activity and the flags; record or set plays no part in it
    let commands = read_commands(include_str!("../data/commands.json"), |_| CommandKind::Set)
        .expect("the embedded commands.json reads");
    declaration(&commands).expect("the embedded commands.json declares every command completely")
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
            declared: declared(),
            sample: false,
        }
    }

    /// The same module as the sample data: read only, `hello` says `fake`.
    #[must_use]
    pub fn as_sample(mut self) -> Self {
        self.sample = true;
        self
    }

    pub(crate) fn is_sample(&self) -> bool {
        self.sample
    }

    pub(crate) fn writable(&self) -> Result<(), Refusal> {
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
    pub(crate) fn zone(&self) -> Option<Zone> {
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

    pub(crate) async fn one(&self, id: ObjectId) -> Result<Appointment, Refusal> {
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
        let query = Reading::of_scope(&q.scope)?.query(self.zone().as_ref())?;
        let size = (if q.limit == 0 {
            PAGE_MAX
        } else {
            q.limit.min(PAGE_MAX)
        }) as usize;
        let after = (!q.cursor.is_empty()).then(|| Place(q.cursor.clone()));
        let listed = self
            .appointments
            .list(&query, after.as_ref(), size)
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
        let Some(id) = fs_module_event::codec::parse_id(bare) else {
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
}

impl<A: Appointments + 'static> ModuleRead for EventCore<A> {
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

    fn declared(&self) -> &Declaration {
        &self.declared
    }

    async fn page(&self, cx: &Context, q: PageQuery) -> Result<Page, Refusal> {
        let Some(form) = served(&q.form) else {
            return Err(refuse(
                "unknown-form",
                404,
                "this module draws bars-in-time@1.1.0, single-record@1.2.0 and rows@1.0.0 (calendars)",
            ));
        };
        if self.rules.hidden(cx, "", "").is_some() {
            return Ok(Page::default());
        }
        match form {
            Served::Bars => self.bars_page(&q).await,
            Served::Record => self.record_page(&q.scope).await,
            Served::Rows => self.calendar_page(&q).await,
        }
    }

    async fn blob(&self, _cx: &Context, _record: &str, _field: &str) -> Result<Blob, Refusal> {
        Err(refuse(
            "unsupported",
            501,
            "this module has no image or file field",
        ))
    }

    async fn changes(&self, _cx: &Context, _q: ChangesQuery) -> Result<ChangePage, Refusal> {
        Ok(ChangePage::default())
    }

    fn feed(&self, _sink: ChangeFeed) {
        // No change feed yet: the answer of a command tells the new record.
    }
}

impl<A: Appointments + 'static> ModuleCore for EventCore<A> {
    async fn apply(&self, sent: &Stamped) -> Result<Applied, Refusal> {
        let c = &sent.command().what;
        match c.command.as_str() {
            COMMAND_CREATE => self.create(c).await,
            COMMAND_UPDATE => self.update(c).await,
            COMMAND_DELETE => self.delete(c).await,
            COMMAND_GET => self.get(c).await,
            COMMAND_LIST => self.list(c).await,
            COMMAND_SEARCH => self.search(c).await,
            COMMAND_CALENDAR_CREATE => self.create_calendar(c).await,
            COMMAND_CALENDAR_LIST => self.list_calendars(c).await,
            COMMAND_CALENDAR_RENAME => self.rename_calendar(c).await,
            COMMAND_CALENDAR_DELETE => self.delete_calendar_cmd(c).await,
            other => Err(refuse(
                "unknown-command",
                404,
                format!("no command {other:?}"),
            )),
        }
    }

    /// No command of this module can be taken back yet. The door gets no further than `command_of`, which names nothing.
    async fn revert(
        &self,
        _cleared: ClearedRevert<'_>,
        _step: StepRef,
        _at: Utc,
    ) -> Result<Applied, Refusal> {
        Err(refuse(
            "not-revertible",
            422,
            "taking back comes with the trash view",
        ))
    }

    /// No change is recorded with its command (`changes` is empty): `None` for every change and every caller.
    async fn command_of(&self, _cx: &Context, _change: &str) -> Result<Option<String>, Refusal> {
        Ok(None)
    }
}
