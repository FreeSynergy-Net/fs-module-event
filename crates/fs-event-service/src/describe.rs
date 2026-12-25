//! The description of an event: what a generated frontend is told (ADR 0066).
//!
//! Pattern: Registry entry (trait first) – [`EventType`] implements `DescribesType` from `fs-types`, so
//! `TypeRegistry::register::<EventType>()` puts it in the catalog the module serves. The fields are the values of the commands
//! and of the single record (not the whole JSCalendar object: only what this version of the module writes); labels are `event.<field>`.
//! The times are wall times (`start`, `end`: `localDateTime`) and the zone is a field of its own (`timeZone`), as JSCalendar says.

use fs_types::{BasicType, DescribesType, FieldDescription, TypeDescription};

/// The name of the type in the catalog (the AS2 type of what is stored).
pub const EVENT: &str = "Event";

/// The module that owns it (ADR 0050).
pub const PROGRAM: &str = "fs-event";

/// The appointment as a data type: the JSCalendar `Event` (RFC 8984), as far as this module writes it.
pub struct EventType;

impl DescribesType for EventType {
    fn describe() -> TypeDescription {
        let field = |name: &str, basic| {
            FieldDescription::new(name, basic).label(&format!("event.{}", kebab(name)))
        };
        TypeDescription::new(EVENT, PROGRAM, "RFC 8984 Event", "event")
            .field(field("title", BasicType::Text).required())
            .field(field("start", BasicType::LocalDateTime).required())
            .field(field("end", BasicType::LocalDateTime).required())
            .field(field("allDay", BasicType::Flag))
            .field(field("zone", BasicType::TimeZone))
            .field(field("location", BasicType::Text))
            .field(field("note", BasicType::MultilineText))
            .field(field("participants", BasicType::MultilineText))
            .field(field("status", BasicType::Text))
            .field(field("calendar", BasicType::Text).read_only())
    }
}

/// `allDay` -> `all-day`: the translation key part of a field name.
fn kebab(name: &str) -> String {
    name.chars().fold(String::new(), |mut out, c| {
        if c.is_ascii_uppercase() {
            out.push('-');
        }
        out.push(c.to_ascii_lowercase());
        out
    })
}
