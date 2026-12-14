//! The names of the service: the module name that socket, catalog and data folder share, and the socket name of the sample.
//!
//! Pattern: Value Object (constants only, no logic beyond the choice of one of the two names).

/// The name of the module for the socket (`$XDG_RUNTIME_DIR/freesynergy/event.sock`), for `Control.version` and for the data folder
/// `modules/event`: the module name is the contract name.
pub const PROGRAM: &str = crate::forms::PROVIDER;
/// The name of the sample service for its socket (`event-sample.sock`): never the file of the real module.
pub const SAMPLE_PROGRAM: &str = "event-sample";

/// The socket name of the service: the real one, or the sample one.
#[must_use]
pub const fn socket_program(sample: bool) -> &'static str {
    if sample { SAMPLE_PROGRAM } else { PROGRAM }
}
