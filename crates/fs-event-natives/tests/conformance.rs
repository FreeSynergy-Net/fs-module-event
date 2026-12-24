//! The conformance suite of the contract `module_v1` (crate `fs-kernel-module`) against the real door (`Guarded<Handled<EventHost>>`,
//! connected in process, a volatile store). Rules the module does not serve (taking back, the change feed) are SKIPPED by the suite,
//! never passed; the test prints what was skipped.
//!
//! Pattern: Template Method (the rules are the suite's; the fixture is this file).

mod common;

use common::{door, me, persons, wire_invoke};
use fs_kernel_interfaces::formsource_capnp::form_source;
use fs_kernel_module::conformance::run_conformance;
use fs_kernel_module::{
    CommandKind, DeclaredCommand, DeclaredForm, FormSourceFixture, ModuleCatalog, Sample, Verify,
};
use fs_types::CheckedName as _;
use tokio::task::LocalSet;

const BARS: &str = "bars-in-time@1.1.0";

struct Events {
    client: form_source::Client,
    ids: Vec<String>,
}

impl FormSourceFixture for Events {
    fn client(&self) -> form_source::Client {
        self.client.clone()
    }

    fn level(&self) -> u32 {
        fs_module_event_natives::LEVEL
    }

    fn provider(&self) -> Option<&str> {
        Some("event")
    }

    fn forms(&self) -> Vec<DeclaredForm> {
        let forms: serde_json::Value =
            serde_json::from_str(include_str!("../../../catalog/forms.json")).unwrap();
        let fields: Vec<String> = forms[0]["fields"]
            .as_object()
            .unwrap()
            .keys()
            .cloned()
            .collect();
        let mut form = DeclaredForm::new(BARS, fields);
        form.scope = "all".into();
        vec![form]
    }

    fn commands(&self) -> Vec<DeclaredCommand> {
        ModuleCatalog::parse(include_str!("../../../catalog/commands.json"))
            .unwrap()
            .declared_commands(|k| {
                if k.as_str() == "event.create" {
                    CommandKind::Set
                } else {
                    CommandKind::Record
                }
            })
    }

    fn samples(&self) -> Vec<Sample> {
        let a = |k: &str, v: &str| (k.to_owned(), v.to_owned());
        let value = |path: &str, text: &str| Verify::Value {
            form: BARS.into(),
            record: None,
            path: path.into(),
            text: text.into(),
        };
        let call =
            |command: &str, record: &str, args: Vec<(String, String)>, makes: bool, verify| {
                let mut sample = Sample::new(command, record);
                (sample.args, sample.makes_record, sample.verify) = (args, makes, verify);
                sample
            };
        let made = vec![
            a("title", "Made"),
            a("start", "2026-12-03T09:00:00"),
            a("end", "2026-12-03T10:00:00"),
        ];
        let gone = Verify::Gone {
            form: BARS.into(),
            record: self.ids[1].clone(),
        };
        vec![
            call("event.create", "", made, true, value("title", "Made")),
            call(
                "event.update",
                &self.ids[0],
                vec![a("title", "Edited")],
                true,
                value("title", "Edited"),
            ),
            call("event.delete", &self.ids[1], vec![], false, gone),
        ]
    }

    /// Changed (behaviour) of the conversion: an unknown or foreign scope is an EMPTY page in person (as person), so the rule "6 unknown
    /// scope is an exception" of the suite does not hold any more and is switched off here, on purpose (card in CHECKLIST.md).
    fn strict_scope(&self) -> bool {
        false
    }

    fn time_fields(&self) -> Vec<(String, String)> {
        vec![(BARS.into(), "start".into()), (BARS.into(), "end".into())]
    }
}

#[tokio::test(flavor = "current_thread")]
async fn the_suite_of_module_v1_passes_on_the_event_service() {
    LocalSet::new()
        .run_until(async {
            let (client, _store, _keep) = door(false, persons, me()).await;
            let mut ids = Vec::new();
            for (t, d) in [("A", "01"), ("B", "02")] {
                let made = wire_invoke(
                    &client,
                    "event.create",
                    "",
                    &[
                        ("title", t),
                        ("start", &format!("2026-12-{d}T09:00:00")),
                        ("end", &format!("2026-12-{d}T10:00:00")),
                    ],
                )
                .await;
                assert!(!made.failed, "{made:?}");
                ids.push(made.record);
            }
            let report = run_conformance(&Events {
                client: client.clone(),
                ids,
            })
            .await;
            assert!(report.failures().is_empty(), "{:#?}", report.failures());
            assert!(report.checked() > 10, "{}", report.checked());
            eprintln!(
                "checked {} skipped {:#?}",
                report.checked(),
                report.skipped()
            );
        })
        .await;
}
