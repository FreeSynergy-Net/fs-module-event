//! Review points K1 (cancelled futures), K4 (custom zones), K5 (window faults, Unicode text), K6 (purge API).

#![allow(clippy::many_single_char_names, clippy::assert_is_empty)]

mod common;

use common::{fx, ms, utc};
use fs_events::draft::Trash;
use fs_events::draft::{AppointmentQuery, Appointments, Error, Span, When};
use fs_events::sample::at;
use fs_events::zone::{custom, iana};

#[tokio::test]
async fn custom_zones_are_refused_as_unsupported_everywhere() {
    let f = fx().await;
    let when = When::Timed {
        start: at(2026, 11, 20, 9, 0),
        zone: custom("/Custom/X"),
        length: Span {
            days: 0,
            seconds: 60,
        },
        end_zone: None,
        zone_assumed: false,
    };
    let r = f.p.create(f.draft("x", when)).await;
    assert!(
        matches!(r, Err(Error::Unsupported { ref capability, .. }) if capability == "event.create"),
        "{r:?}"
    );
    let c =
        f.p.create_calendar("K", None, Some(custom("/Custom/Y")), None)
            .await;
    assert!(
        matches!(c, Err(Error::Unsupported { ref capability, .. }) if capability == "calendar.create"),
        "{c:?}"
    );
    assert_eq!(f.p.calendars(Trash::Exclude).await.unwrap().len(), 1);
}

#[tokio::test]
async fn a_length_zero_appointment_at_the_window_start_belongs_to_it() {
    let f = fx().await;
    let w0 = When::Timed {
        start: at(2026, 11, 20, 9, 0),
        zone: iana("UTC"),
        length: Span {
            days: 0,
            seconds: 0,
        },
        end_zone: None,
        zone_assumed: false,
    };
    let a = f.make("Moment", w0).await;
    let from = utc(ms(2026, 11, 20, 9, 0));
    let w =
        f.p.window(from, utc(ms(2026, 11, 20, 10, 0)), &iana("UTC"), &[])
            .await
            .unwrap();
    assert_eq!(
        w.instances
            .iter()
            .map(|i| i.appointment)
            .collect::<Vec<_>>(),
        [a.id]
    );
    let before =
        f.p.window(
            utc(ms(2026, 11, 20, 9, 1)),
            utc(ms(2026, 11, 20, 10, 0)),
            &iana("UTC"),
            &[],
        )
        .await
        .unwrap();
    assert_eq!(before.instances.len(), 0);
}

#[tokio::test]
async fn a_damaged_row_costs_only_itself_in_the_window() {
    let f = fx().await;
    let good = f.make_berlin("gut", 20, 9).await;
    let bad = f.make_berlin("kaputt", 20, 10).await;
    f.exec(&format!(
        "UPDATE calendar_appointment SET when_zone = 'Mars/Base' WHERE id = '{}'",
        fs_module_event::codec::id_text(bad.id)
    ))
    .await
    .unwrap();
    f.exec(&format!(
        "UPDATE calendar_appointment SET status = 'weird' WHERE id = '{}'",
        fs_module_event::codec::id_text(good.id)
    ))
    .await
    .unwrap_err();
    let w =
        f.p.window(
            utc(ms(2026, 11, 20, 0, 0)),
            utc(ms(2026, 11, 21, 0, 0)),
            &iana("UTC"),
            &[],
        )
        .await
        .unwrap();
    assert_eq!(
        w.instances
            .iter()
            .map(|i| i.appointment)
            .collect::<Vec<_>>(),
        [good.id]
    );
    assert_eq!(w.damaged.len(), 1);
    assert_eq!(w.damaged[0].appointment, bad.id);
}

#[tokio::test]
async fn text_search_lower_cases_the_same_way_on_both_sides() {
    let f = fx().await;
    f.make_berlin("Ärzte-Treffen", 2, 9).await;
    f.make_berlin("Straße", 3, 9).await;
    for needle in ["ärzte", "ÄRZTE", "Ärz"] {
        let q = AppointmentQuery {
            text: Some(needle.to_owned()),
            ..AppointmentQuery::default()
        };
        assert_eq!(
            f.p.list(&q, None, 10).await.unwrap().items.len(),
            1,
            "{needle}"
        );
    }
}
