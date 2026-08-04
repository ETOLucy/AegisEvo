use thiserror::Error;

#[derive(Debug, Error)]
pub enum StorageError {
    #[error("database operation failed")]
    Database(#[from] sqlx::Error),
    #[error("database migration failed")]
    Migration(#[from] sqlx::migrate::MigrateError),
    #[error("database schema is incompatible")]
    IncompatibleSchema,
}

impl From<StorageError> for aegisevo_control::ControlError {
    fn from(error: StorageError) -> Self {
        match error {
            StorageError::Database(sqlx::Error::RowNotFound) => {
                aegisevo_control::ControlError::NotFound
            }
            StorageError::Database(_)
            | StorageError::Migration(_)
            | StorageError::IncompatibleSchema => aegisevo_control::ControlError::Internal,
        }
    }
}
