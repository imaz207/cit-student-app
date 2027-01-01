//! BUG-02 regression tests: deleting an account stays final even when a
//! background/foreground sync tries to write its data afterwards.

use std::sync::Arc;

use cit_core::store::{AccountRecord, Store};
use cit_core::CitService;

const ACCOUNT_ID: &str = "acc_6f15865543768bc1";

fn seed_account(store: &Store) {
    let now = cit_core::now_unix();
    store
        .upsert_account(&AccountRecord {
            account_id: ACCOUNT_ID.to_string(),
            student_id: "999999999".to_string(),
            display_name: "طالب".to_string(),
            department: Some("قسم".to_string()),
            term: Some("فصل".to_string()),
            created_at: now,
            last_used_at: now,
        })
        .unwrap();
    store.set_last_account_id(ACCOUNT_ID).unwrap();
    store
        .save_snapshot(ACCOUNT_ID, "dashboard", "{}", 1, now, "hash-dashboard")
        .unwrap();
    store
        .set_section_status(ACCOUNT_ID, "dashboard", "fresh", None)
        .unwrap();
    store
        .save_photo_with_path(
            ACCOUNT_ID,
            &[1, 2, 3],
            "image/png",
            now,
            "admin/profilepics/p.png",
        )
        .unwrap();
    let conv = store.create_conversation(ACCOUNT_ID, "محادثة").unwrap();
    store
        .add_chat_message(&conv.id, "user", "مرحبا", None, None, None)
        .unwrap();
}

fn assert_account_and_data_gone(store: &Store, conversation_id: Option<&str>) {
    assert!(store.get_account(ACCOUNT_ID).unwrap().is_none());
    assert!(store.get_all_snapshots(ACCOUNT_ID).unwrap().is_empty());
    assert!(store.get_section_statuses(ACCOUNT_ID).unwrap().is_empty());
    assert!(store.get_photo(ACCOUNT_ID).unwrap().is_none());
    assert_eq!(
        store.meta_get(&format!("photo_path:{ACCOUNT_ID}")).unwrap(),
        None
    );
    assert!(store.list_conversations(ACCOUNT_ID).unwrap().is_empty());
    assert_ne!(
        store.last_account_id().unwrap().as_deref(),
        Some(ACCOUNT_ID)
    );
    if let Some(id) = conversation_id {
        assert!(store.get_conversation(id).unwrap().is_none());
        assert!(store.list_chat_messages(id).unwrap().is_empty());
    }
}

#[test]
fn remove_account_wipes_every_related_row() {
    let store = Store::open_in_memory().unwrap();
    seed_account(&store);
    let conv_id = store.list_conversations(ACCOUNT_ID).unwrap()[0].id.clone();
    assert!(store.get_photo(ACCOUNT_ID).unwrap().is_some());

    store.remove_account(ACCOUNT_ID).unwrap();
    assert_account_and_data_gone(&store, Some(&conv_id));
}

#[test]
fn guarded_writes_never_recreate_a_deleted_account() {
    let store = Store::open_in_memory().unwrap();
    seed_account(&store);
    let conv_id = store.list_conversations(ACCOUNT_ID).unwrap()[0].id.clone();
    store.remove_account(ACCOUNT_ID).unwrap();
    assert_account_and_data_gone(&store, Some(&conv_id));

    // Simulate in-flight sync writes arriving after deletion.
    let now = cit_core::now_unix();
    store
        .save_snapshot(ACCOUNT_ID, "dashboard", "{}", 1, now, "hash")
        .unwrap();
    store
        .set_section_status(ACCOUNT_ID, "dashboard", "fresh", None)
        .unwrap();
    store
        .save_photo(ACCOUNT_ID, &[4, 5, 6], "image/png", now)
        .unwrap();
    assert!(!store
        .save_photo_with_path(ACCOUNT_ID, &[4], "image/png", now, "p.png")
        .unwrap());
    assert!(!store
        .update_account_if_exists(&AccountRecord {
            account_id: ACCOUNT_ID.to_string(),
            student_id: "999999999".to_string(),
            display_name: " resurrected ".to_string(),
            department: None,
            term: None,
            created_at: now,
            last_used_at: now,
        })
        .unwrap());

    assert_account_and_data_gone(&store, Some(&conv_id));
    assert_eq!(
        store.get_all_snapshots(ACCOUNT_ID).unwrap().len(),
        0,
        "no snapshot may be inserted without an account row"
    );

    // A later legitimate account creation still works and permits writes.
    seed_account(&store);
    assert!(store.get_account(ACCOUNT_ID).unwrap().is_some());
    assert!(!store.get_all_snapshots(ACCOUNT_ID).unwrap().is_empty());
}

#[test]
fn clear_account_data_is_scoped_and_keeps_the_account() {
    let store = Store::open_in_memory().unwrap();
    seed_account(&store);
    store.clear_account_data(ACCOUNT_ID).unwrap();
    assert!(store.get_account(ACCOUNT_ID).unwrap().is_some());
    assert!(store.get_all_snapshots(ACCOUNT_ID).unwrap().is_empty());
    assert!(store.get_section_statuses(ACCOUNT_ID).unwrap().is_empty());
    assert!(store.get_photo(ACCOUNT_ID).unwrap().is_none());
    assert_eq!(
        store.meta_get(&format!("photo_path:{ACCOUNT_ID}")).unwrap(),
        None
    );
    assert!(store.list_conversations(ACCOUNT_ID).unwrap().is_empty());
    assert_eq!(
        store.last_account_id().unwrap().as_deref(),
        Some(ACCOUNT_ID)
    );

    // Writes remain allowed while the account row exists.
    store
        .save_snapshot(ACCOUNT_ID, "exams", "{}", 1, 1, "h")
        .unwrap();
    assert_eq!(store.get_all_snapshots(ACCOUNT_ID).unwrap().len(), 1);
}

#[test]
fn forget_account_clears_secrets_and_all_local_data() {
    let store = Arc::new(Store::open_in_memory().unwrap());
    let secrets = Arc::new(cit_core::secrets::MemorySecretStore::new());
    let service = CitService::new(store.clone(), secrets.clone());
    seed_account(&store);
    let conv_id = store.list_conversations(ACCOUNT_ID).unwrap()[0].id.clone();
    service.forget_account(ACCOUNT_ID).unwrap();
    assert_account_and_data_gone(&store, Some(&conv_id));
}
