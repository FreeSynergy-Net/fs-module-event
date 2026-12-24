//! Shared by the tests: the event host over a provider in memory (a fixed zone), one `invoke` and one page as a caller.
//!
//! Pattern: Object Mother (the world of one owner) + Test Data Builder (the seven callers). The words run on the host path: the handler
//! the host registered for the key, on the unit the host makes for the caller (as the door hands it over); a page is the module's
//! `page` with the caller's context. The door itself (the declaration, the rights rule of the sheet, the transport) is not in this
//! harness: its rows are the shell's and the host's.
#![allow(dead_code, clippy::result_large_err)]

use std::sync::Arc;

use fs_events::draft::{ObjectId, PersonRef};
use fs_events::ids::person;
use fs_kernel_interfaces::module::{
    Actor, Caller, Context, Initiator, ModuleRead as _, PageQuery, Refusal,
};
use fs_kernel_interfaces::object::{Command, CommandKey, Keyed as _, KindName, ProfileRef};
use fs_module_event::LocalAppointments;
use fs_module_event_natives::{EventCore, EventHost, FixedZone, core_over, host_of, open_store};
use fs_rpc::handled::Parts;
use fs_types::{CheckedName as _, Utc};

/// The zone of the tests: fixed, so the times are the same everywhere.
pub fn berlin() -> FixedZone {
    FixedZone(fs_events::zone::iana("Europe/Berlin"))
}

/// The owner of the tests: the sample person 1.
pub fn me() -> PersonRef {
    person(1)
}

/// The world of one test: the host with the natives over a volatile store whose own calendar is made as at the first start.
pub struct World {
    pub host: EventHost<LocalAppointments>,
}

impl World {
    pub fn core(&self) -> &Arc<EventCore<LocalAppointments>> {
        self.host.core()
    }

    pub fn calendar(&self) -> ObjectId {
        self.core().calendar_id()
    }

    pub fn store(&self) -> &Arc<LocalAppointments> {
        self.core().appointments()
    }
}

/// The world, the store in memory.
pub async fn world() -> World {
    world_with(false).await
}

/// The world as the sample (read only, `hello` says `fake`) when `sample`.
pub async fn world_with(sample: bool) -> World {
    let store = open_store(":memory:", &me()).await.unwrap();
    let core = core_over(store, me(), Box::new(berlin()), sample)
        .await
        .unwrap();
    World {
        host: host_of(core).expect("the host starts"),
    }
}

/// The world over a provider that exists already (a "restart" on the same file); the own calendar is found or made as at a start.
pub async fn world_over(store: Arc<LocalAppointments>) -> World {
    let core = core_over(store, me(), Box::new(berlin()), false)
        .await
        .unwrap();
    World {
        host: host_of(core).expect("the host starts"),
    }
}

/// A connection of the system user `uid`, acting as `actor` for `person`.
pub fn conn(uid: &str, actor: Actor, person: PersonRef) -> Context {
    let caller = Caller::Connection(fs_kernel_way::Caller::made_up(uid, None));
    Context::from_connection(caller, actor, person)
}

/// The owner in person.
pub fn owner() -> Context {
    conn("1000", Actor::Person, me())
}

/// The seven callers of the golden table: (label, context).
pub fn callers() -> Vec<(&'static str, Context)> {
    let run = ProfileRef::named("reader").unwrap();
    vec![
        ("owner", owner()),
        (
            "person run",
            conn("1000", Actor::Person, me())
                .started_by(Initiator::Person)
                .in_run(run.clone()),
        ),
        ("other person", conn("2000", Actor::Person, person(2))),
        ("bot", conn("1000", Actor::Bot, me())),
        ("ai seat", conn("1000", Actor::Person, me()).as_ai()),
        (
            "ai run",
            conn("1000", Actor::Person, me()).as_ai().in_run(run),
        ),
        (
            "neighbour",
            conn("1000", Actor::Bot, me())
                .in_run(ProfileRef::named(fs_rpc::NEIGHBOUR_READ).unwrap()),
        ),
    ]
}

/// The answer of one `invoke`, as the wire says it.
#[derive(Debug, PartialEq, Eq)]
pub struct Answer {
    pub failed: bool,
    pub kind: String,
    pub status: u16,
    pub detail: String,
    pub record: String,
    pub text: String,
}

fn answer_of(r: Result<fs_kernel_interfaces::module::Applied, Refusal>) -> Answer {
    match r {
        Ok(done) => Answer {
            failed: false,
            kind: String::new(),
            status: 0,
            detail: String::new(),
            record: done.record,
            text: done.text,
        },
        Err(no) => Answer {
            failed: true,
            kind: format!("form-source-{}", no.kind().key()),
            status: no.status().code(),
            detail: no.detail().to_owned(),
            record: String::new(),
            text: String::new(),
        },
    }
}

/// One call of the owner in person.
pub async fn invoke(w: &World, command: &str, record: &str, pairs: &[(&str, &str)]) -> Answer {
    invoke_as(w, &owner(), command, record, pairs, None).await
}

/// One call that also sends `expect` (the revision the caller saw).
pub async fn invoke_expect(
    w: &World,
    command: &str,
    record: &str,
    pairs: &[(&str, &str)],
    expect: &str,
) -> Answer {
    invoke_as(w, &owner(), command, record, pairs, Some(expect)).await
}

/// One call of the caller `cx`, on the host path: the handler of the key on the unit of the caller.
pub async fn invoke_as(
    w: &World,
    cx: &Context,
    command: &str,
    record: &str,
    pairs: &[(&str, &str)],
    expect: Option<&str>,
) -> Answer {
    let mut c = Command::new(
        KindName::parse("Event").unwrap(),
        "Update",
        &CommandKey::parse(command).unwrap(),
    );
    for (path, text) in pairs {
        c = c.arg(path, text);
    }
    if !record.is_empty() {
        c = c.on(record);
    }
    c.what.expect = expect.and_then(fs_kernel_interfaces::module::RevisionToken::from_wire_text);
    let sent = c.stamped_by_connection(cx.clone(), Utc::from_millis(0));
    let handler = Parts::handlers(&w.host)
        .get(command)
        .unwrap_or_else(|| panic!("no handler for {command}"));
    assert_eq!(handler.key(), command);
    let unit = Parts::unit(&w.host, cx);
    answer_of(handler.run(&unit, &sent).await)
}

/// One record: id, the commands it may run, the values by field name.
pub type Row = (String, Vec<String>, Vec<(String, String)>);

/// One page with scope, cursor and limit.
pub struct Shown {
    pub rows: Vec<Row>,
    pub may: Vec<String>,
    pub total: Option<u64>,
    pub next: String,
}

/// One page of the owner in person.
pub async fn page_with(
    w: &World,
    form: &str,
    scope: &str,
    cursor: &str,
    limit: u32,
) -> Result<Shown, Refusal> {
    page_as(w, &owner(), form, scope, cursor, limit).await
}

/// One page of the caller `cx`.
pub async fn page_as(
    w: &World,
    cx: &Context,
    form: &str,
    scope: &str,
    cursor: &str,
    limit: u32,
) -> Result<Shown, Refusal> {
    let mut q = PageQuery::default();
    q.form = form.into();
    q.scope = scope.into();
    q.cursor = cursor.into();
    q.limit = limit;
    let page = w.host.page(cx, q).await?;
    Ok(Shown {
        rows: page
            .records
            .into_iter()
            .map(|r| {
                let values = r.values.into_iter().map(|v| (v.path, v.text)).collect();
                (r.id, r.may, values)
            })
            .collect(),
        may: page.may,
        total: page.total,
        next: page.next,
    })
}

pub fn field<'a>(row: &'a Row, name: &str) -> &'a str {
    row.2
        .iter()
        .find(|(p, _)| p == name)
        .map_or("", |(_, t)| t.as_str())
}

/// The values of one path of a row, in order (a repeated value comes several times).
pub fn all<'a>(row: &'a Row, name: &str) -> Vec<&'a str> {
    row.2
        .iter()
        .filter(|(p, _)| p == name)
        .map(|(_, t)| t.as_str())
        .collect()
}

/// The world of one test as `s` (the old tests said `connected!(s, { .. })` over a socket; the words now run on the host path).
#[macro_export]
macro_rules! connected {
    ($s:ident, $body:block) => {{
        let world = $crate::common::world().await;
        let $s = &world;
        $body
    }};
}

/// The real door of the module over a fresh world: `Guarded<Handled<EventHost>>` (the declaration, the rights rule of the sheet and the
/// rules of a run are asked there), one in-process connection of the system user 1000 whose actor `actor` says, acting for `person`.
/// Call inside a `LocalSet`. The `Guarded` is returned so it lives as long as the connection.
pub async fn door(
    sample: bool,
    actor: impl fs_rpc::ActorOfConnection + 'static,
    person: PersonRef,
) -> (
    fs_kernel_interfaces::formsource_capnp::form_source::Client,
    Arc<LocalAppointments>,
    fs_rpc::Guarded<fs_rpc::handled::Handled<EventHost<LocalAppointments>>>,
) {
    let w = world_with(sample).await;
    let store = Arc::clone(w.store());
    let handled = fs_rpc::handled::Handled::new(w.host).expect("the declaration is complete");
    let guarded = fs_rpc::Guarded::new(
        handled,
        fs_rpc::Ports::new(actor, fs_rpc::FixedPerson(person)),
    );
    let client = guarded.connect(&fs_kernel_way::Caller::made_up("1000", None));
    (client, store, guarded)
}

/// Every connection is a person (the door's actor source of a test).
pub fn persons(_: &fs_kernel_way::Caller) -> Actor {
    Actor::Person
}

/// One call over the wire of the door; what the wire says of it.
pub async fn wire_invoke(
    source: &fs_kernel_interfaces::formsource_capnp::form_source::Client,
    command: &str,
    record: &str,
    pairs: &[(&str, &str)],
) -> Answer {
    let mut request = source.invoke_request();
    {
        let mut p = request.get();
        p.set_command(command);
        p.set_record(record);
        let mut args = p.reborrow().init_args(u32::try_from(pairs.len()).unwrap());
        for (i, (k, v)) in pairs.iter().enumerate() {
            let mut a = args.reborrow().get(u32::try_from(i).unwrap());
            a.set_path(k);
            a.set_text(v);
        }
    }
    let answer = request.send().promise.await.unwrap();
    let answer = answer.get().unwrap();
    let text = |r: capnp::Result<capnp::text::Reader<'_>>| r.unwrap().to_string().unwrap();
    let problem = answer.get_problem().unwrap();
    Answer {
        failed: answer.get_failed(),
        kind: text(problem.get_type()),
        status: problem.get_status(),
        detail: text(problem.get_detail()),
        record: text(answer.get_result().unwrap().get_record()),
        text: text(answer.get_result().unwrap().get_text()),
    }
}

/// One page over the wire of the door: the number of records and the commands of the set, or the error of the wire.
pub async fn wire_page(
    source: &fs_kernel_interfaces::formsource_capnp::form_source::Client,
    form: &str,
    scope: &str,
) -> Result<(usize, Vec<String>), capnp::Error> {
    let mut request = source.page_request();
    {
        let mut p = request.get();
        p.set_form(form);
        p.set_scope(scope);
        p.set_limit(100);
    }
    let answer = request.send().promise.await?;
    let answer = answer.get()?;
    let page = answer.get_page()?;
    let may = page
        .get_may()?
        .iter()
        .map(|t| t?.to_string().map_err(capnp::Error::from))
        .collect::<capnp::Result<Vec<_>>>()?;
    Ok((page.get_records()?.len() as usize, may))
}
