//! WHO may read and who may write the appointments of this installation: the one decision every native and every form asks.
//!
//! Pattern: Specification (two rules, each asked in ONE place). Deviation: the reader is classified by the host's own `Reader` (the
//! seat a request sits in, the person it reads as), so this module never puts a reader together from the actor and the run itself.
//!
//! Read (`sees`): a reader sees the appointments when the host places it in a PERSON seat (the person themselves, or a run that person
//! started, which reads as that person) and the person it reads as is the owner. The appointments are the owner's alone (the sheet's
//! rule `owner-only`; the host's policy without `sees` is owner only): an AI seat, an AI-started run, a bot, a neighbour seat, a module
//! seat and every other person see nothing. Hidden is NOT FOUND: a hidden appointment answers as one that is not there, a list is
//! empty, a page is empty; nothing tells a hidden one from a missing one. Participants are persons and are read only inside an
//! appointment, so they are hidden with it.
//!
//! Write (`may_write`): the owner in person only, on a living connection (`Context::in_person`, started by the person themselves): a run
//! on the owner's seat, a bot and every other person are refused `forbidden` 403 with the reason, as the rules of the old service did.
//! An AI seat (`Initiator::Ai`, a caller the old contract did not know) is refused alike with `not-a-person`.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract

use fs_kernel_interfaces::module::{Caller, Context, Initiator, Refusal};
use fs_object_host::{Reader, Seat};
use fs_types::{BasicValue as _, PersonRef};

use crate::forms::refuse;

/// The reason when the caller is not proven a person in person.
pub const NOT_A_PERSON: &str = "not-a-person";
/// The reason when there is no living connection behind the context.
pub const NO_CONNECTION: &str = "no-connection";
/// The reason when the context acts for another person than the owner of this installation.
pub const NOT_THE_OWNER: &str = "not-the-owner";

/// Whether the reader of `cx` sees the appointments of `owner`.
#[must_use]
pub fn sees(cx: &Context, owner: &PersonRef) -> bool {
    let reader = Reader::of(cx);
    reader.seat() == Seat::Person && reader.named() == Some(owner.id.canonical().as_str())
}

/// Whether the caller of `cx` may change the appointments of `owner`.
///
/// # Errors
/// `forbidden` 403 with `not-a-person`, `no-connection` or `not-the-owner`.
pub fn may_write(cx: &Context, owner: &PersonRef) -> Result<(), Refusal> {
    let why = if !cx.in_person() || cx.initiator() != Initiator::Person {
        Some(NOT_A_PERSON)
    } else if !matches!(cx.caller(), Caller::Connection(_)) {
        Some(NO_CONNECTION)
    } else if cx.person() != owner {
        Some(NOT_THE_OWNER)
    } else {
        None
    };
    why.map_or(Ok(()), |why| Err(refuse("forbidden", 403, why)))
}
