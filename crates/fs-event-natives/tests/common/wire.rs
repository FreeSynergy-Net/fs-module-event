//! The door half of the harness: the real `Guarded<Handled<EventHost>>` over a fresh world, one in-process connection and the two calls
//! of the wire. Pattern: Object Mother.

use std::sync::Arc;

use fs_events::draft::PersonRef;
use fs_kernel_interfaces::module::Actor;
use fs_module_event::LocalAppointments;
use fs_module_event_natives::EventHost;

use super::{Answer, world_with};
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
