//! Transaction creation at the service level.

use pfm_service::{TransactionCreateCmd, TransactionService};

/// The same request sent several times at once creates one row, and every call
/// gets it back instead of an error.
#[tokio::test]
async fn simultaneous_retries_return_the_same_transaction() {
    let storage = pfm_repo::testing::storage().await;
    for sql in [
        "INSERT INTO users (id, username, email, password_hash, created_at)
         VALUES ('u1', 'alice', 'a@example.com', 'x', '2024-01-01T00:00:00Z')",
        "INSERT INTO accounts (id, owner_id, name, kind, start_date, created_at)
         VALUES ('acc1', 'u1', 'Main', 'current', '2024-01-01', '2024-01-01T00:00:00Z')",
    ] {
        sqlx::query(sql).execute(storage.pool()).await.unwrap();
    }
    let svc = TransactionService::new(&storage);
    let cmd = TransactionCreateCmd {
        client_id: Some("retry-1".into()),
        account_id: "acc1".into(),
        date: chrono::NaiveDate::from_ymd_opt(2024, 6, 15).unwrap(),
        cents: -100,
        description: None,
        category_id: None,
        note: None,
    };
    let (a, b, c) = tokio::join!(
        svc.create("u1", &cmd),
        svc.create("u1", &cmd),
        svc.create("u1", &cmd)
    );
    let id = a.unwrap().id;
    assert_eq!(b.unwrap().id, id);
    assert_eq!(c.unwrap().id, id);
}
