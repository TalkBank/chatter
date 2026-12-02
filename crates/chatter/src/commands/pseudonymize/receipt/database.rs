//! Create-new, owner-private receipt database; no existing database is opened.

use super::ReceiptError;
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqliteSynchronous};
use sqlx::{Connection, SqliteConnection};
use std::path::Path;

pub(super) struct Database {
    pub(super) connection: SqliteConnection,
    file: std::fs::File,
}

impl Database {
    pub(super) async fn create(path: &Path) -> Result<Self, ReceiptError> {
        // `tempfile` creates the file owner-private where the platform has
        // such a mode, and linking it into place without clobbering keeps
        // "no existing database is opened" on every platform.
        let parent = path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        let file = tempfile::NamedTempFile::new_in(parent)
            .and_then(|staged| staged.persist_noclobber(path).map_err(|error| error.error))
            .map_err(|_| ReceiptError::Destination)?;
        let options = SqliteConnectOptions::new()
            .filename(path)
            .create_if_missing(false)
            .journal_mode(SqliteJournalMode::Delete)
            .synchronous(SqliteSynchronous::Full)
            .foreign_keys(true);
        let mut connection = SqliteConnection::connect_with(&options)
            .await
            .map_err(|_| ReceiptError::Storage)?;
        sqlx::raw_sql(include_str!("schema.sql"))
            .execute(&mut connection)
            .await
            .map_err(|_| ReceiptError::Storage)?;
        Ok(Self { connection, file })
    }

    pub(super) fn sync(&self) -> Result<(), ReceiptError> {
        self.file.sync_all().map_err(|_| ReceiptError::Storage)
    }

    pub(super) async fn close(self) -> Result<(), ReceiptError> {
        self.connection
            .close()
            .await
            .map_err(|_| ReceiptError::Storage)
    }
}
