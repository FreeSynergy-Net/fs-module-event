//! The start of the service over its store: a store that does not open is NO start, and nothing is set aside or made new in its
//! place; a store that opens is the same file the old service wrote (`objects.db` in the private data folder), read as it is.
//!
//! Pattern: Scenario test over `ServiceStart::open` (the hook the shell calls once "me" is known). The layout of the tables did not
//! change with the conversion, so there is no old layout to set aside (person's `set_aside_if_old` has no case here).

mod common;

use fs_kernel_service_shell::ServiceStart as _;
use fs_module_event_natives::{EventService, STORE_FILE};
use fs_rpc::PrivateDataDir;

fn service() -> EventService {
    EventService::with_zone(|| Box::new(common::berlin()))
}

#[tokio::test(flavor = "current_thread")]
async fn a_damaged_store_is_no_start_and_stays_as_it_was() {
    let dir = tempfile::Builder::new().prefix("fs").tempdir().unwrap();
    let data = PrivateDataDir::prepare(&dir.path().join("event")).unwrap();
    let file = data.path().join(STORE_FILE);
    let damaged = b"this is no database file, it is damaged".repeat(200);
    std::fs::write(&file, &damaged).unwrap();
    let opened = service().open(&data, &common::me()).await;
    assert!(opened.is_err(), "a damaged store must not start");
    assert_eq!(
        std::fs::read(&file).unwrap(),
        damaged,
        "the file is untouched"
    );
    let names: Vec<_> = std::fs::read_dir(data.path())
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|n| n.starts_with(STORE_FILE) && n != STORE_FILE)
        .filter(|n| !n.ends_with("-wal") && !n.ends_with("-shm") && !n.ends_with("-log"))
        .collect();
    assert!(names.is_empty(), "nothing is set aside: {names:?}");
}

#[tokio::test(flavor = "current_thread")]
async fn a_second_start_reads_the_same_store_and_the_same_own_calendar() {
    let dir = tempfile::Builder::new().prefix("fs").tempdir().unwrap();
    let data = PrivateDataDir::prepare(&dir.path().join("event")).unwrap();
    let first = service().open(&data, &common::me()).await.unwrap();
    let own = first.core().calendar_id();
    drop(first);
    let again = service().open(&data, &common::me()).await.unwrap();
    assert_eq!(
        again.core().calendar_id(),
        own,
        "the own calendar is found, not made again"
    );
}
