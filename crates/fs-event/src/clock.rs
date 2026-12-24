//! Time and ids: the clock and the `UUIDv7` ids of the shared layer, the id in the trait's type.
//!
//! Pattern: Adapter (`Clock` is the one of `fs-kernel-types`, a trait the program hands in; `new_id` maps the layer's id and error to the stand-ins of the trait).

use fs_events::draft::{ObjectId, Result};
use std::sync::Arc;

pub use fs_types::{Clock, FixedClock, SystemClock};

/// The clock of the store as the milliseconds its tables count in.
pub(crate) trait Millis {
    /// Now, in Unix milliseconds.
    fn now_ms(&self) -> i64;
}

impl Millis for Arc<dyn Clock> {
    fn now_ms(&self) -> i64 {
        self.now().millis()
    }
}

use crate::convert::adapt;

/// A new object id, `UUIDv7` (RFC 9562), from the shared layer.
///
/// # Errors
/// `Unavailable` when the OS gives no randomness.
pub fn new_id(now_ms: i64) -> Result<ObjectId> {
    fs_objects::v5::new_id(now_ms).map_err(adapt)
}
