//! The conformance suite of the contract `module_v1` (crate `fs-module` of fs-interfaces) against the real service (`Guarded<EventCore>`
//! over the socket, a volatile store). The core says level 1 (taking back and the change feed are not built), so the rules of level
//! 2 are SKIPPED by the suite, never passed; the test names what was skipped.
//!
//! Pattern: Template Method (the rules are the suite's; the fixture is this file).
#![cfg(unix)]

mod common;

use common::{invoke, local, serve};
use fs_interfaces::formsource_capnp::form_source;
use fs_module::conformance::run_conformance;
use fs_module::{
    CommandKind, DeclaredCommand, DeclaredForm, FormSourceFixture, Sample, Verify, read_commands,
};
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
        fs_event_service::LEVEL
    }

    fn provider(&self) -> Option<&str> {
        Some("event")
    }

    fn forms(&self) -> Vec<DeclaredForm> {
        let forms: serde_json::Value =
            serde_json::from_str(include_str!("../../../catalog/forms.json")).unwrap();
        vec![DeclaredForm {
            key: BARS.into(),
            scope: "all".into(),
            fields: forms[0]["fields"]
                .as_object()
                .unwrap()
                .keys()
                .cloned()
                .collect(),
        }]
    }

    fn commands(&self) -> Vec<DeclaredCommand> {
        read_commands(include_str!("../../../catalog/commands.json"), |k| {
            if k == "event.create" {
                CommandKind::Set
            } else {
                CommandKind::Record
            }
        })
        .unwrap()
    }

    fn samples(&self) -> Vec<Sample> {
        let a = |k: &str, v: &str| (k.to_owned(), v.to_owned());
        let value = |path: &str, text: &str| Verify::Value {
            form: BARS.into(),
            record: None,
            path: path.into(),
            text: text.into(),
        };
        vec![
            Sample {
                command: "event.create".into(),
                record: String::new(),
                args: vec![
                    a("title", "Made"),
                    a("start", "2026-12-03T09:00:00"),
                    a("end", "2026-12-03T10:00:00"),
                ],
                makes_record: true,
                verify: value("title", "Made"),
            },
            Sample {
                command: "event.update".into(),
                record: self.ids[0].clone(),
                args: vec![a("title", "Edited")],
                makes_record: true,
                verify: value("title", "Edited"),
            },
            Sample {
                command: "event.delete".into(),
                record: self.ids[1].clone(),
                args: vec![],
                makes_record: false,
                verify: Verify::Gone {
                    form: BARS.into(),
                    record: self.ids[1].clone(),
                },
            },
        ]
    }

    fn strict_scope(&self) -> bool {
        true
    }

    fn time_fields(&self) -> Vec<(String, String)> {
        vec![(BARS.into(), "start".into()), (BARS.into(), "end".into())]
    }
}

#[tokio::test(flavor = "current_thread")]
async fn the_suite_of_module_v1_passes_on_the_event_service() {
    let dir = tempfile::Builder::new().prefix("fs").tempdir().unwrap();
    LocalSet::new()
        .run_until(async {
            let (a, cal) = local().await;
            let (socket, _stop) = serve(dir.path(), a, cal).await;
            let c = fs_rpc::connect::<form_source::Client>(&socket)
                .await
                .unwrap();
            let mut ids = Vec::new();
            for (t, d) in [("A", "01"), ("B", "02")] {
                let made = invoke(
                    &c.client,
                    "event.create",
                    "",
                    &[
                        ("title", t),
                        ("start", &format!("2026-12-{d}T09:00:00")),
                        ("end", &format!("2026-12-{d}T10:00:00")),
                    ],
                )
                .await;
                ids.push(made.record);
            }
            let report = run_conformance(&Events {
                client: c.client.clone(),
                ids,
            })
            .await;
            assert!(report.failures.is_empty(), "{:#?}", report.failures);
            assert!(report.checked > 10, "{}", report.checked);
            eprintln!("checked {} skipped {:#?}", report.checked, report.skipped);
        })
        .await;
}
