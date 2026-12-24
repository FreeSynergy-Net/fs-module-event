//! The event module as the parts of a module service: the object host with the natives of this crate, and the three forms of the
//! appointments.
//!
//! Pattern: Decorator (the shared `ObjectHost` serves the declaration, the rights of the sheet, the handlers of the natives and the
//! unit of every word; this adds the one thing it cannot know, the PAGES of the appointments, which live in the module's own tables).
//! Deviation: a page is answered here and not by a `PageSource` of the host, because a page source is not told who reads, and the
//! appointments are hidden from every reader but the owner (`sees.rs`): the host's `page` would be the place, it gets the context.
//! Nothing is recorded for taking back yet, so `revert` is `not-revertible` and `command_of` names nothing, as in the old core.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract
#![allow(clippy::unused_async_trait_impl)] // the contract methods are async, some have nothing to await

use std::sync::Arc;

use fs_events::draft::Appointments;
use fs_kernel_interfaces::module::{
    Applied, Blob, ChangeFeed, ChangePage, ChangesQuery, ClearedRevert, Context, Declaration,
    FeedBreak, FormEntry, ModuleRead, Page, PageQuery, Refusal, RightsRules, SAMPLE_PROVIDER,
    StepRef,
};
use fs_kernel_interfaces::object::Handlers;
use fs_object_host::{HostUnit, ObjectHost, Reader, Seat};
use fs_rpc::handled::Parts;
use fs_types::Utc;

use crate::core::EventCore;
use crate::forms::{refuse, served};
use crate::sees::sees;

/// The level of `FormSource` the module says (as the old core: page and invoke).
pub const LEVEL: u32 = 1;

/// The host of the event module: the object host plus the appointments it pages.
pub struct EventHost<A> {
    host: ObjectHost,
    core: Arc<EventCore<A>>,
}

impl<A: Appointments + 'static> EventHost<A> {
    /// The `host` (started with the natives over `core`) and the pages of `core`.
    #[must_use]
    pub fn new(host: ObjectHost, core: Arc<EventCore<A>>) -> Self {
        Self { host, core }
    }

    /// The module the natives and the pages share.
    #[must_use]
    pub fn core(&self) -> &Arc<EventCore<A>> {
        &self.core
    }
}

impl<A: Appointments + 'static> ModuleRead for EventHost<A> {
    /// The level the old core said: 1 = page and invoke. Nothing is recorded for taking back and no change is named, so the rules of
    /// level 2 (`invokeIf` with a change, the change feed) are not claimed; the wrapper answers the levels above.
    fn level(&self) -> u32 {
        LEVEL
    }

    /// `event`, or `fake` (`SAMPLE_PROVIDER`) for the sample data: a host shows it as sample data, never as real.
    fn provider(&self) -> &str {
        if self.core.is_sample() {
            SAMPLE_PROVIDER
        } else {
            self.host.provider()
        }
    }

    fn rules(&self) -> &dyn RightsRules {
        self.host.rules()
    }

    fn declared(&self) -> &Declaration {
        self.host.declared()
    }

    fn forms(&self) -> Vec<FormEntry> {
        self.host.forms()
    }

    /// The three forms. A form this module does not draw is `unknown-form`; a reader the host does not place in a person seat (an AI,
    /// a bot, a neighbour or a module seat) gets the same answer, as for every computed form of the host. A person who does not see
    /// the appointments gets an EMPTY page for a valid scope (nothing tells them whether there is anything); an unknown scope word is
    /// `unknown-scope` 404 for every reader in a person seat (rule 6 of the contract).
    async fn page(&self, cx: &Context, q: PageQuery) -> Result<Page, Refusal> {
        let Some(form) = served(&q.form) else {
            return Err(refuse(
                "unknown-form",
                404,
                "this module draws bars-in-time@1.1.0, single-record@1.2.0 and rows@1.0.0 (calendars)",
            ));
        };
        if Reader::of(cx).seat() != Seat::Person {
            return Err(refuse("unknown-form", 404, "unknown-form"));
        }
        // Rule 6 of the contract: an unknown scope word is refused, the same for every reader (no data is read for it).
        EventCore::<A>::scope_grammar(form, &q.scope)?;
        // A valid scope the reader does not see is an empty page: nothing tells whether there is anything.
        if !sees(cx, self.core.owner()) {
            return Ok(Page::default());
        }
        self.core.page_of(form, &q).await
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

    fn on_feed_break(&self, _sink: FeedBreak) {}
}

impl<A: Appointments + 'static> Parts for EventHost<A> {
    type Unit = HostUnit;

    fn handlers(&self) -> &Handlers<HostUnit> {
        Parts::handlers(&self.host)
    }

    fn unit(&self, cx: &Context) -> HostUnit {
        Parts::unit(&self.host, cx)
    }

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

    async fn command_of(&self, _cx: &Context, _change: &str) -> Result<Option<String>, Refusal> {
        Ok(None)
    }
}
