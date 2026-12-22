//! The stored word of a kind of person: four explicit words, anything else is refused, never taken as a person.

mod common;

use common::fx;
use fs_events::draft::{Appointments, Error, PersonArt};
use fs_module_event::codec::{art_of, art_word};

#[tokio::test]
async fn a_kind_of_person_is_read_from_its_own_word_and_a_foreign_word_is_refused() {
    let f = fx().await;
    let a = f.make_berlin("Treffen", 17, 9).await;
    for (art, word) in [
        (PersonArt::Profile, "profile"),
        (PersonArt::Person, "person"),
        (PersonArt::Group, "group"),
        (PersonArt::Organization, "organization"),
    ] {
        assert_eq!(art_word(art).unwrap(), word);
        assert_eq!(art_of(word).unwrap(), art);
        let changed = f
            .exec(&format!("UPDATE activity SET actor_art = '{word}'"))
            .await
            .unwrap();
        assert!(changed > 0, "there is a log entry to change");
        let got = f.p.history(a.id, None, 10).await.unwrap();
        assert_eq!(got.items[0].actor.art, art, "{word}");
    }
    // The store itself refuses a foreign word, so a row with one cannot be built here.
    let got = f.exec("UPDATE activity SET actor_art = 'service'").await;
    assert!(matches!(&got, Err(Error::Invalid(_))), "{got:?}");
    assert!(matches!(art_of("service"), Err(Error::Unavailable(_))));
}
