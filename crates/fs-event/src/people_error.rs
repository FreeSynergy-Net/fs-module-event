//! The people directory's answers, as the errors of the appointments port.
//!
//! Pattern: Adapter (a function, not a `From`: both error types are foreign, the orphan rule forbids the impl). One place, so every
//! call of the directory maps the same way; a refusal of the directory stays a refusal (`Forbidden`, `Unsupported`), never a plain
//! "unavailable".

use fs_events::draft::Error;
use fs_kernel_person_directory::Error as PeopleError;

/// Map one refusal of the directory.
pub(crate) fn people_error(e: PeopleError) -> Error {
    match e {
        PeopleError::Unsupported { capability, reason } => {
            Error::Unsupported { capability, reason }
        }
        PeopleError::Forbidden { capability } => Error::Forbidden { capability },
        PeopleError::Invalid(problems) => Error::Invalid(problems),
        other => Error::Unavailable(other.to_string()),
    }
}
