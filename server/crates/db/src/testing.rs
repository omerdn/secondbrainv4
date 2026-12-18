//! Database test helper (feature `testing`).
//!
//! ```no_run
//! # async fn example() {
//! let db = db::testing::TestDb::new().await;
//! sqlx::query("SELECT 1").execute(db.pool()).await.unwrap();
//! # }
//! ```
//!
//! # How it works
//! - **One Postgres 17 container per test process**, started lazily on first use and shared by
//!   all tests. It is marked reusable, so later runs pick up the same container instead of
//!   starting (and leaking) new ones. Name: [`CONTAINER_NAME`].
//! - **One database per test** (`test_<uuidv7>`, T8.2.22): the migrations are applied once to a
//!   template database (`test_tpl_<hash of the migrations>`), and every [`TestDb::new`] copies it
//!   with `CREATE DATABASE … TEMPLATE`, which is much faster than migrating again. The template is
//!   built under an advisory lock, so parallel test processes (`cargo nextest`) build it once; a
//!   change to the migrations gives a new hash and so a new template. Tests therefore run in
//!   parallel without seeing each other's data. A test's database is dropped when its [`TestDb`]
//!   is dropped.
//! - [`TestDb::new_unmigrated`] gives an empty **schema** (`test_<uuidv7>`) in the server's own
//!   database instead, with `search_path` `<schema>, public`, for testing the migrations.
//! - Test databases and schemas left by earlier runs (a killed process) are dropped on first use
//!   once they are older than [`STALE_SCHEMA_AGE`].
//! - Set `TEST_DATABASE_URL` to use an existing server (e.g. the compose database) instead of a
//!   container.
//!
//! The helper panics on failure: it is only meant for tests.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::str::FromStr;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use sqlx::postgres::{PgConnectOptions, PgPoolOptions};
use sqlx::{Connection, PgConnection, PgPool};
use testcontainers::core::{IntoContainerPort, WaitFor};
use testcontainers::runners::AsyncRunner;
use testcontainers::{GenericImage, ImageExt, ReuseDirective};
use tokio::sync::OnceCell;
use uuid::Uuid;

/// Name of the shared, reusable test container.
pub const CONTAINER_NAME: &str = "secondbrainv4-test-postgres";
/// Test schemas older than this are removed on startup.
pub const STALE_SCHEMA_AGE: Duration = Duration::from_secs(60 * 60);

const SCHEMA_PREFIX: &str = "test_";
/// Not a valid test name (`tpl` is not hex), so stale cleanup never takes a template for a test's.
const TEMPLATE_PREFIX: &str = "test_tpl_";
/// Advisory lock key under which the template is built (any constant shared by all processes).
const TEMPLATE_LOCK: i64 = 0x7465_7374_5f74_706c;
const STARTUP_TIMEOUT: Duration = Duration::from_secs(60);

/// Base connection string of the shared server, initialised once per process.
static SERVER_URL: OnceCell<String> = OnceCell::const_new();
/// Name of the migrated template database, built or found once per process.
static TEMPLATE: OnceCell<String> = OnceCell::const_new();

/// An isolated database with all migrations applied, or an empty schema
/// ([`TestDb::new_unmigrated`]).
#[derive(Debug)]
pub struct TestDb {
    pool: PgPool,
    schema: String,
    url: String,
    /// The test's own database, dropped with it; `None` for a schema in the server's database.
    database: Option<String>,
}

impl TestDb {
    /// Creates a fresh database with all migrations applied (a copy of the template) and returns
    /// a pool bound to it. Its tables are in `public`.
    pub async fn new() -> Self {
        let server = server_url().await;
        let template = template(server).await;
        let database = format!("{SCHEMA_PREFIX}{}", Uuid::now_v7().simple());

        let mut admin = PgConnection::connect(server)
            .await
            .expect("connect to test postgres");
        sqlx::query(create_from_template(&database, template))
            .execute(&mut admin)
            .await
            .expect("create test database from the template");
        admin.close().await.ok();

        let options = PgConnectOptions::from_str(server)
            .expect("parse test database url")
            .database(&database);
        let pool = PgPoolOptions::new()
            .max_connections(5)
            .connect_with(options)
            .await
            .expect("connect test pool");
        let url = with_database(server, &database);

        Self {
            pool,
            schema: "public".to_owned(),
            url,
            database: Some(database),
        }
    }

    /// Creates a fresh, **empty** schema without applying migrations (for testing the migration
    /// flow itself).
    pub async fn new_unmigrated() -> Self {
        let server = server_url().await;
        let schema = format!("{SCHEMA_PREFIX}{}", Uuid::now_v7().simple());

        let mut admin = PgConnection::connect(server)
            .await
            .expect("connect to test postgres");
        sqlx::query(schema_ddl("CREATE SCHEMA", &schema, ""))
            .execute(&mut admin)
            .await
            .expect("create test schema");
        admin.close().await.ok();

        let options = PgConnectOptions::from_str(server)
            .expect("parse test database url")
            .options([("search_path", format!("{schema},public"))]);
        let pool = PgPoolOptions::new()
            .max_connections(5)
            .connect_with(options)
            .await
            .expect("connect test pool");

        // Same database, same schema, as a URL (for code that takes a `DatabaseUrl`).
        let separator = if server.contains('?') { '&' } else { '?' };
        let url = format!("{server}{separator}options=-c%20search_path%3D{schema}%2Cpublic");

        Self {
            pool,
            schema,
            url,
            database: None,
        }
    }

    /// Pool whose connections use this test's database (or schema).
    pub fn pool(&self) -> &PgPool {
        &self.pool
    }

    /// Name of the schema the tables are in: `public` of the test's own database, or the empty
    /// schema of [`TestDb::new_unmigrated`].
    pub fn schema(&self) -> &str {
        &self.schema
    }

    /// Connection string of this test's database (for [`TestDb::new_unmigrated`]: of the server's
    /// database, selecting the schema via `search_path`).
    pub fn url(&self) -> &str {
        &self.url
    }
}

impl Drop for TestDb {
    /// Drops the test's database, also when the test panicked. Done on a thread of its own: the
    /// test's runtime may be the one being dropped.
    fn drop(&mut self) {
        let (Some(database), Some(server)) = (self.database.take(), SERVER_URL.get().cloned())
        else {
            return;
        };
        std::thread::spawn(move || {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .expect("runtime for dropping the test database");
            runtime.block_on(async {
                if let Ok(mut admin) = PgConnection::connect(&server).await {
                    sqlx::query(drop_database(&database))
                        .execute(&mut admin)
                        .await
                        .ok();
                    admin.close().await.ok();
                }
            });
        })
        .join()
        .ok();
    }
}

/// The migrated template, built once under an advisory lock if no process built it yet.
async fn template(server: &str) -> &'static str {
    TEMPLATE
        .get_or_init(|| async {
            let name = format!("{TEMPLATE_PREFIX}{:016x}", migrations_hash());
            let mut admin = PgConnection::connect(server)
                .await
                .expect("connect to test postgres");
            sqlx::query("SELECT pg_advisory_lock($1)")
                .bind(TEMPLATE_LOCK)
                .execute(&mut admin)
                .await
                .expect("lock for building the template");
            let exists: bool =
                sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM pg_database WHERE datname = $1)")
                    .bind(&name)
                    .fetch_one(&mut admin)
                    .await
                    .expect("look for the template");
            if !exists {
                // Built under another name and renamed when complete, so a test never copies a
                // half-migrated template; a leftover of a killed process is dropped first.
                let building = format!("{name}_building");
                sqlx::query(drop_database(&building))
                    .execute(&mut admin)
                    .await
                    .expect("drop a half-built template");
                sqlx::query(template_ddl("CREATE DATABASE", &building, ""))
                    .execute(&mut admin)
                    .await
                    .expect("create the template");
                let options = PgConnectOptions::from_str(server)
                    .expect("parse test database url")
                    .database(&building);
                let pool = PgPoolOptions::new()
                    .max_connections(1)
                    .connect_with(options)
                    .await
                    .expect("connect to the template");
                crate::migrate(&pool)
                    .await
                    .expect("apply migrations to the template");
                pool.close().await;
                sqlx::query(template_ddl(
                    "ALTER DATABASE",
                    &building,
                    &format!(r#" RENAME TO "{name}""#),
                ))
                .execute(&mut admin)
                .await
                .expect("rename the built template");
            }
            sqlx::query("SELECT pg_advisory_unlock($1)")
                .bind(TEMPLATE_LOCK)
                .execute(&mut admin)
                .await
                .ok();
            admin.close().await.ok();
            name
        })
        .await
}

/// FNV-1a over every migration's version and checksum: a new or changed migration gives a new
/// template.
fn migrations_hash() -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for migration in crate::MIGRATOR.iter() {
        let version = migration.version.to_le_bytes();
        for byte in version.iter().chain(migration.checksum.iter()) {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    hash
}

/// The server URL with its database replaced (the query string is kept).
fn with_database(server: &str, database: &str) -> String {
    let (base, query) = match server.split_once('?') {
        Some((base, query)) => (base, Some(query)),
        None => (server, None),
    };
    let authority_start = base.find("://").map_or(0, |i| i + 3);
    let path_start = base[authority_start..]
        .find('/')
        .map_or(base.len(), |i| authority_start + i);
    let mut url = format!("{}/{database}", &base[..path_start]);
    if let Some(query) = query {
        url.push('?');
        url.push_str(query);
    }
    url
}

async fn server_url() -> &'static str {
    SERVER_URL
        .get_or_init(|| async {
            let url = match std::env::var("TEST_DATABASE_URL") {
                Ok(url) if !url.trim().is_empty() => url,
                _ => start_container().await,
            };
            wait_until_ready(&url).await;
            drop_stale_schemas(&url).await;
            url
        })
        .await
}

async fn start_container() -> String {
    let container = GenericImage::new("postgres", "17")
        .with_exposed_port(5432.tcp())
        // Readiness is checked by connecting over TCP (see `wait_until_ready`); the log line
        // "ready to accept connections" is printed first by the entrypoint's temporary,
        // socket-only init server and would report ready too early.
        .with_wait_for(WaitFor::Nothing)
        .with_env_var("POSTGRES_USER", "postgres")
        .with_env_var("POSTGRES_PASSWORD", "postgres")
        .with_env_var("POSTGRES_DB", "postgres")
        // Durability is irrelevant for throwaway test data; this makes tests much faster.
        .with_cmd([
            "postgres",
            "-c",
            "fsync=off",
            "-c",
            "synchronous_commit=off",
            "-c",
            "full_page_writes=off",
        ])
        .with_container_name(CONTAINER_NAME)
        .with_reuse(ReuseDirective::Always)
        .with_startup_timeout(STARTUP_TIMEOUT)
        .start()
        .await
        .expect("start postgres test container (is Docker running?)");

    let host = container.get_host().await.expect("container host");
    let port = container
        .get_host_port_ipv4(5432)
        .await
        .expect("container port");

    // Reusable containers are not removed on drop; the handle must not outlive the runtime of
    // the test that started it, so release it here.
    drop(container);

    format!("postgres://postgres:postgres@{host}:{port}/postgres")
}

async fn wait_until_ready(url: &str) {
    let deadline = tokio::time::Instant::now() + STARTUP_TIMEOUT;
    loop {
        match PgConnection::connect(url).await {
            Ok(conn) => {
                conn.close().await.ok();
                return;
            }
            Err(err) if tokio::time::Instant::now() < deadline => {
                let _ = err;
                tokio::time::sleep(Duration::from_millis(200)).await;
            }
            Err(err) => panic!("test postgres not ready after {STARTUP_TIMEOUT:?}: {err}"),
        }
    }
}

/// Drops `test_<uuidv7>` schemas and databases whose embedded timestamp is older than
/// [`STALE_SCHEMA_AGE`].
async fn drop_stale_schemas(url: &str) {
    let mut conn = PgConnection::connect(url)
        .await
        .expect("connect for cleanup");
    let schemas: Vec<String> =
        sqlx::query_scalar("SELECT nspname::text FROM pg_namespace WHERE nspname LIKE 'test\\_%'")
            .fetch_all(&mut conn)
            .await
            .expect("list test schemas");

    let now_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let max_age_ms = STALE_SCHEMA_AGE.as_millis();

    for schema in schemas {
        if is_test_schema_name(&schema) && is_stale(&schema, now_ms, max_age_ms) {
            sqlx::query(schema_ddl("DROP SCHEMA IF EXISTS", &schema, " CASCADE"))
                .execute(&mut conn)
                .await
                .ok();
        }
    }

    let databases: Vec<String> =
        sqlx::query_scalar("SELECT datname::text FROM pg_database WHERE datname LIKE 'test\\_%'")
            .fetch_all(&mut conn)
            .await
            .expect("list test databases");
    for database in databases {
        if is_test_schema_name(&database) && is_stale(&database, now_ms, max_age_ms) {
            sqlx::query(drop_database(&database))
                .execute(&mut conn)
                .await
                .ok();
        }
    }
    conn.close().await.ok();
}

/// `CREATE DATABASE "<test>" TEMPLATE "<template>"`; both names are checked.
fn create_from_template(database: &str, template: &str) -> sqlx::AssertSqlSafe<String> {
    assert!(
        is_test_schema_name(database) && is_template_name(template),
        "refusing to build DDL for unexpected database names {database:?}, {template:?}"
    );
    sqlx::AssertSqlSafe(format!(
        r#"CREATE DATABASE "{database}" TEMPLATE "{template}""#
    ))
}

/// `DROP DATABASE IF EXISTS … WITH (FORCE)` for a test database or a template being built.
fn drop_database(database: &str) -> sqlx::AssertSqlSafe<String> {
    assert!(
        is_test_schema_name(database) || is_template_name(database),
        "refusing to drop unexpected database {database:?}"
    );
    sqlx::AssertSqlSafe(format!(
        r#"DROP DATABASE IF EXISTS "{database}" WITH (FORCE)"#
    ))
}

/// DDL on a template database; the name is checked, the suffix is built here, not from input.
fn template_ddl(prefix: &str, template: &str, suffix: &str) -> sqlx::AssertSqlSafe<String> {
    assert!(
        is_template_name(template),
        "refusing to build DDL for unexpected template name {template:?}"
    );
    sqlx::AssertSqlSafe(format!(r#"{prefix} "{template}"{suffix}"#))
}

/// `test_tpl_<16 hex>`, optionally with `_building`.
fn is_template_name(name: &str) -> bool {
    name.strip_prefix(TEMPLATE_PREFIX)
        .map(|rest| rest.strip_suffix("_building").unwrap_or(rest))
        .is_some_and(|hash| hash.len() == 16 && hash.bytes().all(|b| b.is_ascii_hexdigit()))
}

/// Builds a DDL statement for a test schema. Identifiers cannot be bind parameters, so the name
/// is interpolated; it is safe because only `test_<hex uuid>` names are accepted.
fn schema_ddl(prefix: &str, schema: &str, suffix: &str) -> sqlx::AssertSqlSafe<String> {
    assert!(
        is_test_schema_name(schema),
        "refusing to build DDL for unexpected schema name {schema:?}"
    );
    sqlx::AssertSqlSafe(format!(r#"{prefix} "{schema}"{suffix}"#))
}

fn is_test_schema_name(schema: &str) -> bool {
    schema
        .strip_prefix(SCHEMA_PREFIX)
        .is_some_and(|rest| !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_hexdigit()))
}

fn is_stale(schema: &str, now_ms: u128, max_age_ms: u128) -> bool {
    let Some(created_ms) = schema
        .strip_prefix(SCHEMA_PREFIX)
        .and_then(|hex| Uuid::try_parse(hex).ok())
        .and_then(|uuid| uuid.get_timestamp())
        .map(|ts| {
            let (secs, nanos) = ts.to_unix();
            u128::from(secs) * 1000 + u128::from(nanos / 1_000_000)
        })
    else {
        return false; // not one of ours
    };
    now_ms.saturating_sub(created_ms) > max_age_ms
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stale_detection_uses_uuidv7_timestamp() {
        let fresh = format!("{SCHEMA_PREFIX}{}", Uuid::now_v7().simple());
        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_millis();
        let hour = STALE_SCHEMA_AGE.as_millis();

        assert!(!is_stale(&fresh, now_ms, hour));
        assert!(is_stale(&fresh, now_ms + 2 * hour, hour));
        assert!(!is_stale("test_not_a_uuid", now_ms, hour));
        assert!(!is_stale("public", now_ms, hour));
    }

    #[test]
    fn only_generated_names_are_accepted_for_ddl() {
        assert!(is_test_schema_name(&format!(
            "{SCHEMA_PREFIX}{}",
            Uuid::now_v7().simple()
        )));
        assert!(!is_test_schema_name("test_"));
        assert!(!is_test_schema_name("public"));
        assert!(!is_test_schema_name(r#"test_abc"; DROP SCHEMA public; --"#));
    }

    #[test]
    #[should_panic(expected = "refusing to build DDL")]
    fn ddl_rejects_unexpected_names() {
        let _ = schema_ddl("DROP SCHEMA", "public", " CASCADE");
    }

    #[test]
    fn templates_are_never_taken_for_test_databases() {
        let template = format!("{TEMPLATE_PREFIX}{:016x}", migrations_hash());
        assert!(is_template_name(&template));
        assert!(is_template_name(&format!("{template}_building")));
        assert!(!is_test_schema_name(&template));
        assert!(!is_template_name("test_tpl_"));
        assert!(!is_template_name("postgres"));
        assert!(!is_template_name(&format!(
            "{template}\"; DROP DATABASE postgres; --"
        )));
    }

    #[test]
    #[should_panic(expected = "refusing to drop")]
    fn only_test_databases_are_dropped() {
        let _ = drop_database("postgres");
    }

    #[test]
    fn the_hash_changes_with_the_migrations_only() {
        assert_eq!(migrations_hash(), migrations_hash());
        assert_ne!(migrations_hash(), 0xcbf2_9ce4_8422_2325);
    }

    #[test]
    fn the_database_of_a_url_is_replaced() {
        assert_eq!(
            with_database("postgres://u:p@localhost:5432/postgres", "test_1"),
            "postgres://u:p@localhost:5432/test_1"
        );
        assert_eq!(
            with_database("postgres://u:p@h:1/app?sslmode=disable", "test_1"),
            "postgres://u:p@h:1/test_1?sslmode=disable"
        );
        assert_eq!(
            with_database("postgres://u:p@h:1", "test_1"),
            "postgres://u:p@h:1/test_1"
        );
    }
}
