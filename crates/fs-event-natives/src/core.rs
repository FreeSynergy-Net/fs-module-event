//! The appointments of one owner as the natives see them: the provider, the own calendar, the source of the default zone and
//! whether this is the sample.
//!
//! Pattern: Adapter – binds the natives (one handler per word, `natives.rs`) and the three forms (`host.rs`) to the port
//! `Appointments` (generic, so the sample data runs the very same code). Who may ask is decided once before (`sees.rs`); this file
//! only reads and writes. Deviation: nothing can be taken back yet (the taking back of a delete comes with the trash view).

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract

use std::sync::Arc;

use fs_events::draft::{Appointment, Appointments, ObjectId, Place, Trash, Zone};
use fs_kernel_interfaces::module::{Page, PageQuery, Refusal};
use fs_kernel_interfaces::object::Keyed as _;
use fs_types::PersonRef;

/// The word of a scope this module does not know.
const UNKNOWN_SCOPE: &str = "unknown-scope";

use crate::errors::refusal_of;
use crate::forms::{COMMAND_CREATE, COMMAND_DELETE, COMMAND_UPDATE, PAGE_MAX, Served, refuse};
use crate::reads::Reading;
use crate::rows::{CalendarNames, bar, record_id, whole};
use crate::zone::DefaultZone;

/// The event module over one provider of appointments, the own calendar of its owner and the source of the default zone.
pub struct EventCore<A> {
    pub(crate) appointments: Arc<A>,
    pub(crate) calendar: ObjectId,
    owner: PersonRef,
    zone: Box<dyn DefaultZone>,
    sample: bool,
}

impl<A: Appointments + 'static> EventCore<A> {
    /// The module of `owner` over `appointments`; new appointments go to `calendar`, their zone is the one `zone` says.
    #[must_use]
    pub fn new(
        appointments: Arc<A>,
        owner: PersonRef,
        calendar: ObjectId,
        zone: Box<dyn DefaultZone>,
    ) -> Self {
        Self {
            appointments,
            calendar,
            owner,
            zone,
            sample: false,
        }
    }

    /// The same module as the sample data: read only, `hello` says `fake`.
    #[must_use]
    pub fn as_sample(mut self) -> Self {
        self.sample = true;
        self
    }

    /// Whether this is the sample data.
    #[must_use]
    pub fn is_sample(&self) -> bool {
        self.sample
    }

    /// The own calendar: where a new appointment goes when the call names none.
    #[must_use]
    pub fn calendar_id(&self) -> ObjectId {
        self.calendar
    }

    /// The provider of the appointments.
    #[must_use]
    pub fn appointments(&self) -> &Arc<A> {
        &self.appointments
    }

    /// The owner of the installation: the one person whose appointments these are.
    #[must_use]
    pub fn owner(&self) -> &PersonRef {
        &self.owner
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

    /// The page of one of the three forms, for a reader that sees the appointments (asked before). Changed (behaviour): a scope
    /// this module does not know (another form's, another module's, a part it has no word for) is an EMPTY page, as in person, not
    /// `unknown-scope` 404; a bad value inside a known scope (a time, a cursor) is still refused with its reason.
    pub(crate) async fn page_of(&self, form: Served, q: &PageQuery) -> Result<Page, Refusal> {
        let answer = match form {
            Served::Bars => self.bars_page(q).await,
            Served::Record => self.record_page(&q.scope).await,
            Served::Rows => self.calendar_page(q).await,
        };
        match answer {
            Err(no) if no.kind().key() == UNKNOWN_SCOPE => Ok(Page::default()),
            other => other,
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

    /// One appointment as a whole. Changed (behaviour): a scope that is no id of an appointment (malformed, unknown or another
    /// module's) is the SAME empty page as an id that is not there, so nothing tells them apart (the old core refused a malformed
    /// scope with `unknown-scope` 404).
    async fn record_page(&self, scope: &str) -> Result<Page, Refusal> {
        let bare = scope.strip_prefix("urn:uuid:").unwrap_or(scope);
        let found = match fs_module_event::codec::parse_id(bare) {
            Some(id) => self
                .appointments
                .get(id)
                .await
                .map_err(|e| refusal_of(&e))?,
            None => None,
        };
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
