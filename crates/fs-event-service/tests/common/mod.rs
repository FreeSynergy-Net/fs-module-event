//! Shared by the tests: a real service over a provider in a temporary folder, a page of records, one `invoke`.
#![allow(dead_code)]

use std::sync::Arc;

use fs_events::FakeAppointments;
use fs_events::draft::{Appointments, ObjectId, PersonRef};
use fs_events::ids::person;
use fs_interfaces::formsource_capnp::form_source;
use fs_interfaces::module::RightsRules;
use fs_module_event::{Clock, LocalAppointments};
use fs_module_event_service::{
    EventCore, EventRules, EventService, FixedZone, ensure_own_calendar,
};
use fs_rpc::ActorOfConnection;
use tokio::sync::oneshot;

/// The zone of the tests: fixed, so the times are the same everywhere.
pub fn berlin() -> FixedZone {
    FixedZone(fs_events::zone::iana("Europe/Berlin"))
}

/// The owner of the tests: the sample person 1.
pub fn me() -> PersonRef {
    person(1)
}

/// A real provider over a volatile store (`:memory:`), the own calendar of `me()` made as at the first start.
pub async fn local() -> (Arc<LocalAppointments>, ObjectId) {
    let store = LocalAppointments::open(":memory:", me(), Clock::system())
        .await
        .unwrap();
    let zone = fs_events::zone::iana("Europe/Berlin");
    let (own, made) = ensure_own_calendar(&store, &me(), Some(&zone), &|_| {})
        .await
        .unwrap();
    assert!(made);
    (Arc::new(store), own.id)
}

/// The fake with the sample data (the own calendar "Persönlich" is there already).
pub async fn sample() -> (Arc<FakeAppointments>, ObjectId) {
    let fake = fs_events::sample().fake();
    let (own, made) = ensure_own_calendar(&fake, &me(), None, &|_| {})
        .await
        .unwrap();
    assert!(!made, "the sample has its own calendar");
    (Arc::new(fake), own.id)
}

/// The core with the rules of the owner.
pub fn core<A: Appointments + 'static>(a: Arc<A>, calendar: ObjectId) -> EventCore<A> {
    EventCore::new(
        a,
        calendar,
        Box::new(berlin()),
        Box::new(EventRules::new(me())),
    )
}

/// Serve `core` for the person `owner` on `event.sock` in `dir`; `actor` says person or bot.
pub async fn serve_core<A: Appointments + 'static>(
    dir: &std::path::Path,
    core: EventCore<A>,
    owner: PersonRef,
    actor: impl ActorOfConnection + 'static,
) -> (std::path::PathBuf, oneshot::Sender<()>) {
    let service = EventService::with_actor(core, actor, owner, |_| {});
    let socket = dir.join("event.sock");
    let bound = fs_rpc::bind_socket(&socket).await.unwrap();
    let (stop, stopped) = oneshot::channel::<()>();
    tokio::task::spawn_local(async move {
        let _ = fs_rpc::serve_callers(bound, service, async {
            let _ = stopped.await;
        })
        .await;
    });
    (socket, stop)
}

/// The usual service: the owner is the person on the connection.
pub async fn serve<A: Appointments + 'static>(
    dir: &std::path::Path,
    a: Arc<A>,
    calendar: ObjectId,
) -> (std::path::PathBuf, oneshot::Sender<()>) {
    serve_core(dir, core(a, calendar), me(), fs_rpc::OsUserIsPerson).await
}

/// A rules value that says yes to everything (the wrong one, to show what the right one is for).
pub struct AllowAll;

impl RightsRules for AllowAll {
    fn may(&self, _: &fs_interfaces::module::Ask<'_>) -> fs_interfaces::module::Verdict {
        fs_interfaces::module::Verdict::Allow
    }
    fn hidden(
        &self,
        _: &fs_interfaces::module::Context,
        _: &str,
        _: &str,
    ) -> Option<fs_interfaces::module::HiddenReason> {
        None
    }
}

/// The records of one page: id, the commands the record may run, the values by field name; and the commands of the set.
/// One record: id, the commands it may run, the values by field name.
pub type Row = (String, Vec<String>, Vec<(String, String)>);

/// The answer of one `invoke`.
#[derive(Debug, PartialEq, Eq)]
pub struct Answer {
    pub failed: bool,
    pub kind: String,
    pub detail: String,
    pub record: String,
    pub text: String,
}

pub async fn invoke(
    source: &form_source::Client,
    command: &str,
    record: &str,
    pairs: &[(&str, &str)],
) -> Answer {
    invoke_expect(source, command, record, pairs, "").await
}

/// One call that also sends `expect` (the revision the caller saw; empty = none, then it is plain `invoke`, else `invokeIf`).
pub async fn invoke_expect(
    source: &form_source::Client,
    command: &str,
    record: &str,
    pairs: &[(&str, &str)],
    expect: &str,
) -> Answer {
    macro_rules! run {
        ($request:ident, |$q:ident| $set:expr) => {{
            {
                let mut p = $request.get();
                p.set_command(command);
                p.set_record(record);
                let mut args = p.reborrow().init_args(u32::try_from(pairs.len()).unwrap());
                for (i, (k, v)) in pairs.iter().enumerate() {
                    let mut a = args.reborrow().get(u32::try_from(i).unwrap());
                    a.set_path(k);
                    a.set_text(v);
                }
                let $q = &mut p;
                let () = $set;
            }
            let answer = $request.send().promise.await.unwrap();
            let answer = answer.get().unwrap();
            let text = |r: capnp::Result<capnp::text::Reader<'_>>| r.unwrap().to_string().unwrap();
            Answer {
                failed: answer.get_failed(),
                kind: text(answer.get_problem().unwrap().get_type()),
                detail: text(answer.get_problem().unwrap().get_detail()),
                record: text(answer.get_result().unwrap().get_record()),
                text: text(answer.get_result().unwrap().get_text()),
            }
        }};
    }
    if expect.is_empty() {
        let mut request = source.invoke_request();
        run!(request, |_q| ())
    } else {
        let mut request = source.invoke_if_request();
        run!(request, |q| q.set_expect(expect))
    }
}

pub fn field<'a>(row: &'a Row, name: &str) -> &'a str {
    row.2
        .iter()
        .find(|(p, _)| p == name)
        .map_or("", |(_, t)| t.as_str())
}

/// One page with scope, cursor and limit; what the wire says of it.
pub struct Shown {
    pub rows: Vec<Row>,
    pub may: Vec<String>,
    pub total: Option<u64>,
    pub next: String,
}

pub async fn page_with(
    source: &form_source::Client,
    form: &str,
    scope: &str,
    cursor: &str,
    limit: u32,
) -> Result<Shown, capnp::Error> {
    let mut request = source.page_request();
    {
        let mut p = request.get();
        p.set_form(form);
        p.set_scope(scope);
        p.set_limit(limit);
        p.init_cursor().set_opaque(cursor.as_bytes());
    }
    let answer = request.send().promise.await?;
    let answer = answer.get()?;
    let next = String::from_utf8(answer.get_next()?.get_opaque()?.to_vec()).unwrap();
    let page = answer.get_page()?;
    let texts = |l: capnp::text_list::Reader<'_>| {
        l.iter()
            .map(|t| t?.to_string().map_err(capnp::Error::from))
            .collect::<capnp::Result<Vec<_>>>()
    };
    let mut rows = Vec::new();
    for r in page.get_records()? {
        let values = r
            .get_values()?
            .iter()
            .map(|v| Ok((v.get_path()?.to_string()?, v.get_text()?.to_string()?)))
            .collect::<capnp::Result<Vec<_>>>()?;
        rows.push((r.get_id()?.to_string()?, texts(r.get_may()?)?, values));
    }
    Ok(Shown {
        rows,
        may: texts(page.get_may()?)?,
        total: page.get_has_total().then(|| page.get_total()),
        next,
    })
}

/// The values of one path of a row, in order (a repeated value comes several times).
pub fn all<'a>(row: &'a Row, name: &str) -> Vec<&'a str> {
    row.2
        .iter()
        .filter(|(p, _)| p == name)
        .map(|(_, t)| t.as_str())
        .collect()
}

#[macro_export]
macro_rules! connected {
    ($s:ident, $body:block) => {{
        let dir = tempfile::Builder::new().prefix("fs").tempdir().unwrap();
        LocalSet::new()
            .run_until(async {
                let (a, cal) = local().await;
                let (socket, _stop) = serve(dir.path(), a, cal).await;
                let c = fs_rpc::connect::<form_source::Client>(&socket)
                    .await
                    .unwrap();
                let $s = &c.client;
                $body
            })
            .await;
    }};
}

/// The first lock, fs-rpc: a read of a bot without a run is refused at the door, before the module is asked.
pub fn refused_at_the_door<T>(answer: Result<T, capnp::Error>) {
    let why = answer.err().expect("the door let a bot read").to_string();
    assert!(why.contains("403\u{1f}form-source-forbidden"), "{why}");
    assert!(why.contains(NO_RUN), "{why}");
}

/// What fs-rpc says to a bot without a run.
pub const NO_RUN: &str = "outside profile: no profile";
