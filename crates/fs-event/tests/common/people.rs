//! A people directory that remembers what the import asked of it: the batches it opened and the proposals made in them.
//!
//! Pattern: Proxy over the fake directory (every call goes to the fake) with a recorder (the old fake of fs-interfaces recorded by itself;
//! the kernel fake does not, so the test double does).

use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use fs_kernel_person_directory::{
    Candidate, Capabilities, ContactAddress, DirectoryChange, Excerpt, ExcerptField, FakeDirectory,
    ObjectId, Page, PersonDirectory, PersonRef, PersonView, Place, ProposeEntry, Reference,
    Resolved, Result, Suggest, impl_person_lookup,
};

/// What the import did to the directory.
#[derive(Default)]
struct Seen {
    batches: Vec<(ObjectId, Reference)>,
    proposed: Vec<(ProposeEntry, Option<ObjectId>)>,
}

/// The directory the import talks to, and what it did there.
pub struct RecordingPeople {
    inner: Arc<FakeDirectory>,
    seen: Mutex<Seen>,
}

impl RecordingPeople {
    pub fn new(inner: FakeDirectory) -> Self {
        Self {
            inner: Arc::new(inner),
            seen: Mutex::new(Seen::default()),
        }
    }

    /// The batches that were opened, with the origin each was opened for.
    pub fn batches(&self) -> Vec<(ObjectId, Reference)> {
        self.seen.lock().unwrap().batches.clone()
    }

    /// The proposals, with the batch each was made in.
    pub fn proposed(&self) -> Vec<(ProposeEntry, Option<ObjectId>)> {
        self.seen.lock().unwrap().proposed.clone()
    }
}

#[async_trait]
impl PersonDirectory for RecordingPeople {
    fn capabilities(&self) -> Capabilities {
        self.inner.capabilities()
    }
    async fn resolve(&self, person: &PersonRef) -> Result<Resolved> {
        self.inner.resolve(person).await
    }
    async fn asker(&self) -> Result<Option<PersonRef>> {
        self.inner.asker().await
    }
    async fn resolve_many(&self, people: &[PersonRef]) -> Result<Vec<Resolved>> {
        self.inner.resolve_many(people).await
    }
    async fn changes(&self, since: Option<&Place>, size: usize) -> Result<Page<DirectoryChange>> {
        self.inner.changes(since, size).await
    }
    async fn views_at_address(&self, address: &ContactAddress) -> Result<Vec<PersonView>> {
        self.inner.views_at_address(address).await
    }
    async fn suggest(&self, query: &Suggest) -> Result<Vec<Candidate>> {
        self.inner.suggest(query).await
    }
    async fn open_batch(&self, origin: &Reference) -> Result<ObjectId> {
        let id = self.inner.open_batch(origin).await?;
        self.seen.lock().unwrap().batches.push((id, origin.clone()));
        Ok(id)
    }
    async fn propose_in(&self, entry: &ProposeEntry, batch: Option<ObjectId>) -> Result<PersonRef> {
        let made = self.inner.propose_in(entry, batch).await?;
        self.seen
            .lock()
            .unwrap()
            .proposed
            .push((entry.clone(), batch));
        Ok(made)
    }
    async fn excerpt(&self, person: &PersonRef, fields: &[ExcerptField]) -> Result<Excerpt> {
        self.inner.excerpt(person, fields).await
    }
}

impl_person_lookup!(RecordingPeople);
