//! Databases for the test suites (feature `testing`, never in the app).
//!
//! By default every call opens a private in-memory SQLite database. With
//! `PFM_TEST_MARIADB_URL` set to a **disposable** MariaDB server, without a
//! database name (e.g. `mysql://root@127.0.0.1:3307`), it creates a new
//! `pfm_test_…` database there instead, so the same tests cover both engines.
//! Those databases are left behind for inspection.

use sqlx::{AssertSqlSafe, Connection};

use crate::{DbSettings, Engine, Storage};

/// Environment variable selecting the MariaDB server to test against.
pub const MARIADB_URL_VAR: &str = "PFM_TEST_MARIADB_URL";

/// An empty, fully migrated database.
pub async fn storage() -> Storage {
    sqlx::any::install_default_drivers();
    let mut settings = DbSettings {
        engine: Engine::Sqlite,
        sqlite_path: Some(":memory:".into()),
        sqlite_apply_pragmas: true,
        sqlite_max_connections: 1,
        mariadb_url: None,
        mariadb_max_connections: 4,
        mariadb_min_connections: 0,
    };
    if let Ok(server) = std::env::var(MARIADB_URL_VAR) {
        let server = server.trim_end_matches('/');
        let name = format!("pfm_test_{}", uuid::Uuid::new_v4().simple());
        let mut conn = sqlx::AnyConnection::connect(server)
            .await
            .expect("connect to the MariaDB test server");
        sqlx::raw_sql(AssertSqlSafe(format!("CREATE DATABASE {name}")))
            .execute(&mut conn)
            .await
            .expect("create the MariaDB test database");
        conn.close().await.expect("close");
        settings.engine = Engine::MariaDb;
        settings.mariadb_url = Some(format!("{server}/{name}"));
    }
    let storage = Storage::connect(&settings).await.expect("connect");
    storage.migrate().await.expect("migrations");
    storage
}
