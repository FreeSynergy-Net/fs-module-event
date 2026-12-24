//! The three read commands of the module: `event.get`, `event.list` and `event.search`, and the scope of the bars they name.
//!
//! Pattern: Query Object – the filter (text, time span, trash) is ONE value, `Reading`, written as the scope of the form
//! `bars-in-time` (`all?text=..&from=..&to=..&trash=only`) and read back from it. A command checks the filter, asks the port
//! (`get`, `list`; the search is the text filter of `list`) and answers with the record or the scope; the records themselves and
//! the paging come from `page` with that scope, so there is one reader of the data, not two.
//! Deviation: `FormSource.invoke` answers `Applied` (a record and a short text), it carries no list; so a read command answers
//! the scope to open (`record`) and the count of the first page (`text`: `event-list:<n>[:more]`). A list as the answer of a call
//! is a card for the contract.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract `ModuleCore`

use fs_events::draft::{AppointmentQuery, Appointments, Place, Trash, Utc};
use fs_kernel_interfaces::module::{Applied, Invocation, Refusal};

use crate::args::bad;
use crate::args_parts::{collect, target};
use crate::core::EventCore;
use crate::errors::{no_expect, refusal_of};
use crate::forms::{PAGE_MAX, SCOPE_ALL, refuse};
use crate::rows::record_id;
use crate::wall::moment_of;

/// The arguments `event.get` takes: the appointment (`id`, or the record).
pub const GET_ARGS: [&str; 1] = ["id"];
/// The arguments `event.list` takes: a time span (`from` inclusive, `to` exclusive), the trash filter, paging.
pub const LIST_ARGS: [&str; 5] = ["from", "to", "trash", "cursor", "limit"];
/// The arguments `event.search` takes: the text (required) and the same as `event.list`.
pub const SEARCH_ARGS: [&str; 6] = ["text", "from", "to", "trash", "cursor", "limit"];

/// What a read asks for: the filter of the appointments of the bars.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Reading {
    pub text: Option<String>,
    pub from: Option<String>,
    pub to: Option<String>,
    pub trash: Option<String>,
}

impl Reading {
    /// The filter a scope names: `all`, or `all?` and the pairs `text`, `from`, `to`, `trash` (`exclude`, `include`, `only`).
    pub fn of_scope(scope: &str) -> Result<Self, Refusal> {
        let (head, query) = scope.split_once('?').unwrap_or((scope, ""));
        if !(head.is_empty() || head == SCOPE_ALL) {
            return Err(refuse(
                "unknown-scope",
                404,
                format!("the bars have the scope {SCOPE_ALL:?}, not {head:?}"),
            ));
        }
        let mut r = Self::default();
        for (k, v) in form_urlencoded::parse(query.as_bytes()) {
            let slot = match &*k {
                "text" => &mut r.text,
                "from" => &mut r.from,
                "to" => &mut r.to,
                "trash" => &mut r.trash,
                other => {
                    return Err(refuse(
                        "unknown-scope",
                        404,
                        format!("the scope has no part {other:?} (text, from, to, trash)"),
                    ));
                }
            };
            *slot = Some(v.into_owned());
        }
        Ok(r)
    }

    /// The scope that names this filter (`all` when it filters nothing).
    pub fn scope(&self) -> String {
        let mut q = form_urlencoded::Serializer::new(String::new());
        for (k, v) in [
            ("text", &self.text),
            ("from", &self.from),
            ("to", &self.to),
            ("trash", &self.trash),
        ] {
            if let Some(v) = v {
                q.append_pair(k, v);
            }
        }
        let q = q.finish();
        if q.is_empty() {
            SCOPE_ALL.to_owned()
        } else {
            format!("{SCOPE_ALL}?{q}")
        }
    }

    /// The query of the port; times are read in `zone` (a time span without a zone is refused).
    pub fn query(
        &self,
        zone: Option<&fs_events::draft::Zone>,
    ) -> Result<AppointmentQuery, Refusal> {
        let at = |f: &str, t: &Option<String>| -> Result<Option<Utc>, Refusal> {
            t.as_deref()
                .filter(|t| !t.trim().is_empty())
                .map(|t| {
                    let z =
                        zone.ok_or_else(|| bad("zone", "no zone for a time: set fs.time.zone"))?;
                    moment_of(f, t, z)
                })
                .transpose()
        };
        let (from, to) = (at("from", &self.from)?, at("to", &self.to)?);
        if from.zip(to).is_some_and(|(a, b)| b <= a) {
            return Err(bad("to", "must be after from"));
        }
        let trash = trash_of(self.trash.as_deref())?;
        let text = self
            .text
            .as_deref()
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .map(str::to_owned);
        Ok(AppointmentQuery {
            text,
            from,
            to,
            trash,
            ..AppointmentQuery::default()
        })
    }
}

/// The page size a text names (1 to `PAGE_MAX`; none = `PAGE_MAX`).
pub(crate) fn limit_of(l: Option<&String>) -> Result<u32, Refusal> {
    match l.map(|l| l.trim()) {
        None | Some("") => Ok(PAGE_MAX),
        Some(l) => l
            .parse::<u32>()
            .ok()
            .filter(|n| (1..=PAGE_MAX).contains(n))
            .ok_or_else(|| bad("limit", format!("is a number from 1 to {PAGE_MAX}"))),
    }
}

/// The trash filter a text names (`exclude` is the default, `include`, `only`); anything else is refused.
pub(crate) fn trash_of(t: Option<&str>) -> Result<Trash, Refusal> {
    match t.map(str::trim) {
        None | Some("" | "exclude") => Ok(Trash::Exclude),
        Some("include") => Ok(Trash::Include),
        Some("only") => Ok(Trash::Only),
        Some(_) => Err(bad("trash", "is exclude, include or only")),
    }
}

impl<A: Appointments + 'static> EventCore<A> {
    /// `event.get`: the appointment exists and may be read; the answer is its record (the whole record is `page` of
    /// `single-record` with the id as scope).
    pub(crate) async fn get(&self, c: &Invocation) -> Result<Applied, Refusal> {
        let got = collect(&c.args, &GET_ARGS)?;
        no_expect(c)?;
        let id = target(c, got.get("id"))?
            .ok_or_else(|| refuse("bad-arguments", 400, "id: is missing (or the record)"))?;
        let found = self.one(id).await?;
        let mut done = Applied::default();
        done.record = record_id(found.id);
        "event-found".clone_into(&mut done.text);
        Ok(done)
    }

    /// `event.list`: a page of the appointments by time span and trash filter.
    pub(crate) async fn list(&self, c: &Invocation) -> Result<Applied, Refusal> {
        let got = collect(&c.args, &LIST_ARGS)?;
        let reading = Reading {
            text: None,
            from: got.get("from").cloned(),
            to: got.get("to").cloned(),
            trash: got.get("trash").cloned(),
        };
        self.read(c, &got, reading, "event-list").await
    }

    /// `event.search`: a page of the appointments whose text holds the words, by time span and trash filter.
    pub(crate) async fn search(&self, c: &Invocation) -> Result<Applied, Refusal> {
        let got = collect(&c.args, &SEARCH_ARGS)?;
        let text = got.get("text").map(|t| t.trim().to_owned());
        if text.as_deref().is_none_or(str::is_empty) {
            return Err(bad("text", "is missing or empty"));
        }
        let reading = Reading {
            text,
            from: got.get("from").cloned(),
            to: got.get("to").cloned(),
            trash: got.get("trash").cloned(),
        };
        self.read(c, &got, reading, "event-search").await
    }

    async fn read(
        &self,
        c: &Invocation,
        got: &std::collections::BTreeMap<String, String>,
        reading: Reading,
        text: &str,
    ) -> Result<Applied, Refusal> {
        no_expect(c)?;
        let q = reading.query(self.zone().as_ref())?;
        let limit = limit_of(got.get("limit"))?;
        let after = got
            .get("cursor")
            .filter(|c| !c.is_empty())
            .map(|c| Place(c.clone()));
        let page = self
            .appointments
            .list(&q, after.as_ref(), limit as usize)
            .await
            .map_err(|e| refusal_of(&e))?;
        let mut done = Applied::default();
        done.record = reading.scope();
        done.text = format!(
            "{text}:{}{}",
            page.items.len(),
            if page.next.is_some() { ":more" } else { "" }
        );
        Ok(done)
    }
}
