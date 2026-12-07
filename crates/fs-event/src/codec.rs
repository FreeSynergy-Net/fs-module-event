//! Between the trait's types and the stored values: ids, times, enum words, rows.
//!
//! Pattern: Adapter (the layer's codec, `fs_objects::v5::codec`, under the trait's error). The stored forms are the
//! layer's; what stays here is what the trait needs differently. A stored value that cannot be read back is
//! `Unavailable("damaged row ...")`, never a guess.

use chrono::{DateTime, NaiveDate, NaiveDateTime};
use fs_events::draft::{
    BasicValue, Date, Error, LocalDateTime, ObjectId, PersonArt, PersonRef, Reference, Result, Utc,
    Zone,
};
use fs_events::zone::{local, plain};
use fs_objects::v5::{self, codec as layer};
use turso::Value;

use crate::convert::adapt;

// What does not touch a trait type is the layer's own code (one place): rows and engine values.
pub use layer::{Row, boolean, int, opt_int, opt_text, text};

// Wrappers, not `pub use`: the semver gate counts a re-export of another crate's function as removed.
/// The UUID text of an object id (`8-4-4-4-12`, lower case).
#[must_use]
pub fn id_text(id: ObjectId) -> String {
    layer::id_text(id)
}
/// The object id of UUID text; `None` when it is not one.
#[must_use]
pub fn parse_id(text: &str) -> Option<ObjectId> {
    layer::parse_id(text)
}
#[must_use]
pub fn id_value(id: ObjectId) -> Value {
    layer::id_value(id)
}
/// The wall clock as seconds (as-if-UTC) of a naive time.
#[must_use]
pub fn naive_secs(n: NaiveDateTime) -> i64 {
    layer::naive_secs(n)
}

/// A constructor or reader of the layer as the trait's: the text of a damaged row stays as the layer wrote it.
fn own(e: v5::Error) -> Error {
    match e {
        v5::Error::Unavailable(why) => Error::Unavailable(why),
        other => adapt(other),
    }
}

#[must_use]
pub fn invalid(field: &str, reason: &str) -> Error {
    own(layer::invalid(field, reason))
}

/// The error for an attendee kind this provider cannot store or write (`Attendee` is `#[non_exhaustive]`): never a silent mapping.
#[must_use]
pub fn unknown_attendee(who: &fs_events::draft::Attendee) -> Error {
    invalid(
        "participant.who",
        &format!("unknown kind of attendee: {who:?}"),
    )
}

/// A value of a growing (`#[non_exhaustive]`) type of fs-jscalendar that this version of the module does not know: refused, never guessed.
#[must_use]
pub fn unsupported(what: &str) -> Error {
    Error::Unsupported {
        capability: what.to_owned(),
        reason: "this version of the module cannot store it".to_owned(),
    }
}

#[must_use]
pub fn damaged(what: &str) -> Error {
    own(layer::damaged(what))
}

/// Reading a column of a row (the layer's readers; a damaged row is the same `Unavailable`).
pub fn get_int(row: &Row, i: usize) -> Result<i64> {
    layer::get_int(row, i).map_err(adapt)
}
pub fn get_text(row: &Row, i: usize) -> Result<String> {
    layer::get_text(row, i).map_err(adapt)
}
pub fn get_opt_text(row: &Row, i: usize) -> Result<Option<String>> {
    layer::get_opt_text(row, i).map_err(adapt)
}
pub fn get_opt_int(row: &Row, i: usize) -> Result<Option<i64>> {
    layer::get_opt_int(row, i).map_err(adapt)
}
pub fn get_bool(row: &Row, i: usize) -> Result<bool> {
    layer::get_bool(row, i).map_err(adapt)
}
pub fn get_id(row: &Row, i: usize) -> Result<ObjectId> {
    layer::get_id(row, i).map_err(own)
}

/// `LOCAL`: seconds since 1970-01-01T00:00:00, read as wall clock.
pub fn local_to_int(l: LocalDateTime) -> Result<i64> {
    layer::local_to_int(&l).map_err(own)
}
pub fn int_to_local(v: i64) -> Result<LocalDateTime> {
    DateTime::from_timestamp(v, 0)
        .map(|d| local(d.naive_utc()))
        .ok_or_else(|| damaged("local time out of range"))
}
/// `DATE`: days since 1970-01-01.
pub fn date_to_int(d: Date) -> Result<i64> {
    Ok(layer::date_to_int(&d))
}
pub fn int_to_date(v: i64) -> Result<Date> {
    let days = v
        .checked_add(EPOCH_DAYS)
        .and_then(|d| i32::try_from(d).ok())
        .ok_or_else(|| damaged("date out of range"))?;
    NaiveDate::from_num_days_from_ce_opt(days)
        .map(plain)
        .ok_or_else(|| damaged("date out of range"))
}
const EPOCH_DAYS: i64 = 719_163;

pub fn zone_of(text: &str) -> Result<Zone> {
    layer::zone_of(text).map_err(own)
}
pub fn reference_of(text: &str) -> Result<Reference> {
    layer::reference_of(text).map_err(own)
}
pub fn utc_of(v: i64) -> Utc {
    Utc::from_millis(v)
}

const ARTS: [(PersonArt, &str); 4] = [
    (PersonArt::Profile, "profile"),
    (PersonArt::Person, "person"),
    (PersonArt::Group, "group"),
    (PersonArt::Organization, "organization"),
];
/// The stored word of a kind of person.
///
/// # Errors
/// `Unsupported` for a kind this version does not know (`PersonArt` is `non_exhaustive`): refused, never stored as another.
pub fn art_word(a: PersonArt) -> Result<&'static str> {
    ARTS.iter()
        .find(|(x, _)| *x == a)
        .map(|(_, w)| *w)
        .ok_or_else(|| unsupported(&format!("person.art.{a:?}")))
}
pub fn art_of(word: &str) -> Result<PersonArt> {
    layer::art_of(word).map_err(own)
}
/// The three columns of a `PERSON` (id, art, abzug).
///
/// # Errors
/// `Unsupported` for a kind of person without a stored word, see [`art_word`].
pub fn person_values(p: &PersonRef) -> Result<[Value; 3]> {
    Ok([
        text(&p.id.canonical()),
        text(art_word(p.art)?),
        p.abzug.map_or(Value::Null, id_value),
    ])
}
pub fn person_of(row: &Row, at: usize) -> Result<PersonRef> {
    layer::person_of(row, at).map_err(own)
}
