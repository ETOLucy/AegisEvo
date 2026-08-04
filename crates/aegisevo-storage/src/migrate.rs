use secrecy::{ExposeSecret, SecretString};
use sqlx::{PgPool, postgres::PgPoolOptions};

use crate::StorageError;

static MIGRATOR: sqlx::migrate::Migrator = sqlx::migrate!("./migrations");

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MigrationStatus {
    pub schema_version: String,
}

#[derive(Clone, Debug)]
pub struct PgStore {
    pool: PgPool,
}

impl PgStore {
    pub async fn connect(database_url: SecretString) -> Result<Self, StorageError> {
        let pool = PgPoolOptions::new()
            .max_connections(20)
            .connect(database_url.expose_secret())
            .await?;
        Ok(Self { pool })
    }

    pub fn from_pool(pool: PgPool) -> Self {
        Self { pool }
    }

    pub fn pool(&self) -> &PgPool {
        &self.pool
    }

    pub async fn migrate(&self) -> Result<MigrationStatus, StorageError> {
        MIGRATOR.run(&self.pool).await?;
        self.migration_status().await
    }

    pub async fn migration_status(&self) -> Result<MigrationStatus, StorageError> {
        let version: Option<String> =
            sqlx::query_scalar("SELECT schema_version FROM schema_metadata WHERE singleton = TRUE")
                .fetch_optional(&self.pool)
                .await?;
        match version.as_deref() {
            Some("phase-1b/v1") => Ok(MigrationStatus {
                schema_version: "phase-1b/v1".to_owned(),
            }),
            _ => Err(StorageError::IncompatibleSchema),
        }
    }
}
