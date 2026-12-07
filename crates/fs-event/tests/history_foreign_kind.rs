//! A kind of activity the calendar has no word for is refused, never shown as another kind.

mod common;

use common::fx;
use fs_events::draft::{Appointments, Error};
use fs_objects::v5::log::Kind;

#[tokio::test]
async fn an_activity_of_a_foreign_kind_is_refused_not_shown_as_an_update() {
    let f = fx().await;
    let a = f.make_berlin("Treffen", 17, 9).await;
    for kind in [Kind::Add, Kind::Remove, Kind::Join, Kind::Leave, Kind::Move] {
        let word = kind.word();
        let changed = f
            .exec(&format!("UPDATE activity SET kind = '{word}'"))
            .await
            .unwrap();
        assert!(changed > 0, "there is a log entry to change");
        let got = f.p.history(a.id, None, 10).await;
        assert!(
            matches!(&got, Err(Error::Unsupported { capability, .. }) if capability.contains(word)),
            "{word}: {got:?}"
        );
    }
}
