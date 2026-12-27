//! The two engines have separate migration files: they must not drift apart.

use std::collections::BTreeSet;

use pfm_repo::{Engine, MARIADB_MIGRATIONS, SQLITE_MIGRATIONS};
use sqlx::Row;

/// The MariaDB files start with one that covers every SQLite migration so far;
/// from there on each number must exist on both sides.
#[test]
fn every_new_migration_exists_for_both_engines() {
    let versions = |m: &sqlx::migrate::Migrator| m.iter().map(|m| m.version).collect::<Vec<_>>();
    let mariadb = versions(&MARIADB_MIGRATIONS);
    let sqlite: Vec<i64> = versions(&SQLITE_MIGRATIONS)
        .into_iter()
        .filter(|v| *v >= mariadb[0])
        .collect();
    assert_eq!(sqlite, mariadb);
}

/// Same tables and columns on both engines. Needs a MariaDB server: does
/// nothing without `PFM_TEST_MARIADB_URL`.
#[tokio::test]
async fn both_engines_have_the_same_columns() {
    let mariadb = pfm_repo::testing::storage().await;
    if mariadb.engine() != Engine::MariaDb {
        return;
    }
    let sqlite = pfm_repo::Storage::connect(&pfm_repo::DbSettings {
        engine: Engine::Sqlite,
        sqlite_path: Some(":memory:".into()),
        sqlite_apply_pragmas: true,
        sqlite_max_connections: 1,
        mariadb_url: None,
        mariadb_max_connections: 0,
        mariadb_min_connections: 0,
    })
    .await
    .unwrap();
    sqlite.migrate().await.unwrap();

    let mut columns = Vec::new();
    for (storage, sql) in [
        (
            &sqlite,
            "SELECT m.name AS t, c.name AS c FROM sqlite_master m, pragma_table_info(m.name) c \
             WHERE m.type = 'table' AND m.name NOT LIKE 'sqlite%'",
        ),
        (
            &mariadb,
            "SELECT table_name AS t, column_name AS c FROM information_schema.columns \
             WHERE table_schema = DATABASE()",
        ),
    ] {
        let set: BTreeSet<(String, String)> = sqlx::query(sql)
            .fetch_all(storage.pool())
            .await
            .unwrap()
            .iter()
            .map(|r| (r.get(0), r.get(1)))
            .collect();
        columns.push(set);
    }
    assert!(columns[0].len() > 100);
    assert_eq!(columns[0], columns[1]);
}
