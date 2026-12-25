//! Reads system state and invokes process lifecycle operations.

use super::ProwlarrClient;
use super::request::RequestBody;
use super::route::Route;
use crate::Method;
use crate::models::{
    Backup, BackupId, BackupUpload, Health, Ping, RestartResult, RestoreResult, ShutdownResult,
    SystemStatus, Task, TaskId, Update,
};

/// Provides system status, health, host client, scheduled tasks,
/// updates, ping, backups, restart, and shutdown operations.
#[derive(Clone, Copy, Debug)]
pub struct System<'a> {
    client: &'a ProwlarrClient,
}

impl<'a> System<'a> {
    pub(crate) const fn new(client: &'a ProwlarrClient) -> Self {
        Self { client }
    }

    /// Fetches the current Prowlarr system status.
    ///
    /// `GET /api/v1/system/status`
    ///
    /// # Errors
    ///
    /// Returns [`crate::Error::Http`] for transport failures,
    /// [`crate::Error::Timeout`] when Prowlarr does not answer within the
    /// connect or request limit, [`crate::Error::Redirected`] for HTTP 3xx,
    /// [`crate::Error::Authentication`] for HTTP 401,
    /// [`crate::Error::Forbidden`] for HTTP 403, [`crate::Error::RateLimited`]
    /// for HTTP 429, [`crate::Error::Api`] for other non-success statuses, and
    /// [`crate::Error::Deserialization`] when a successful response does not
    /// match its documented JSON shape.
    ///
    /// # Cancel safety
    ///
    /// This method is cancel safe. Dropping its future discards any partial
    /// response without changing client state.
    pub async fn status(&self) -> crate::Result<SystemStatus> {
        self.client
            .call(
                Method::GET,
                Route::fixed("/api/v1/system/status"),
                &[],
                RequestBody::None,
            )
            .await?
            .json()
    }

    /// Lists current Prowlarr health checks.
    ///
    /// `GET /api/v1/health`
    ///
    /// # Errors
    ///
    /// Returns [`crate::Error::Http`] for transport failures,
    /// [`crate::Error::Timeout`] when Prowlarr does not answer within the
    /// connect or request limit, [`crate::Error::Redirected`] for HTTP 3xx,
    /// [`crate::Error::Authentication`] for HTTP 401,
    /// [`crate::Error::Forbidden`] for HTTP 403, [`crate::Error::RateLimited`]
    /// for HTTP 429, [`crate::Error::Api`] for other non-success statuses, and
    /// [`crate::Error::Deserialization`] when a successful response does not
    /// match its documented JSON shape.
    ///
    /// # Cancel safety
    ///
    /// This method is cancel safe. Dropping its future discards any partial
    /// response without changing client state.
    pub async fn health(&self) -> crate::Result<Vec<Health>> {
        self.client
            .call(
                Method::GET,
                Route::fixed("/api/v1/health"),
                &[],
                RequestBody::None,
            )
            .await?
            .json()
    }

    /// Lists Prowlarr's scheduled tasks with their last and next execution.
    ///
    /// `GET /api/v1/system/task`
    ///
    /// # Errors
    ///
    /// Returns [`crate::Error::Http`] for transport failures,
    /// [`crate::Error::Timeout`] when Prowlarr does not answer within the
    /// connect or request limit, [`crate::Error::Redirected`] for HTTP 3xx,
    /// [`crate::Error::Authentication`] for HTTP 401,
    /// [`crate::Error::Forbidden`] for HTTP 403, [`crate::Error::RateLimited`]
    /// for HTTP 429, [`crate::Error::Api`] for other non-success statuses, and
    /// [`crate::Error::Deserialization`] when a successful response does not
    /// match its documented JSON shape.
    ///
    /// # Cancel safety
    ///
    /// This method is cancel safe. Dropping its future discards any partial
    /// response without changing client state.
    pub async fn tasks(&self) -> crate::Result<Vec<Task>> {
        self.client
            .call(
                Method::GET,
                Route::fixed("/api/v1/system/task"),
                &[],
                RequestBody::None,
            )
            .await?
            .json()
    }

    /// Fetches one scheduled task by its persisted identifier.
    ///
    /// `GET /api/v1/system/task/{id}`
    ///
    /// # Errors
    ///
    /// Returns [`crate::Error::Http`] for transport failures,
    /// [`crate::Error::Timeout`] when Prowlarr does not answer within the
    /// connect or request limit, [`crate::Error::Redirected`] for HTTP 3xx,
    /// [`crate::Error::Authentication`] for HTTP 401,
    /// [`crate::Error::Forbidden`] for HTTP 403, [`crate::Error::NotFound`] for
    /// HTTP 404, [`crate::Error::RateLimited`] for HTTP 429,
    /// [`crate::Error::Api`] for other non-success statuses, and
    /// [`crate::Error::Deserialization`] when a successful response does not
    /// match its documented JSON shape.
    ///
    /// # Cancel safety
    ///
    /// This method is cancel safe. Dropping its future discards any partial
    /// response without changing client state.
    pub async fn task(&self, id: TaskId) -> crate::Result<Task> {
        self.client
            .call(
                Method::GET,
                Route::new("/api/v1/system/task/{id}", [id.to_string()]),
                &[],
                RequestBody::None,
            )
            .await?
            .targeting("task", &id)
            .json()
    }

    /// Lists installed and available Prowlarr updates.
    ///
    /// `GET /api/v1/update`
    ///
    /// Each update reports whether it is installed, installable, and the
    /// latest release on its branch.
    ///
    /// # Errors
    ///
    /// Returns [`crate::Error::Http`] for transport failures,
    /// [`crate::Error::Timeout`] when Prowlarr does not answer within the
    /// connect or request limit, [`crate::Error::Redirected`] for HTTP 3xx,
    /// [`crate::Error::Authentication`] for HTTP 401,
    /// [`crate::Error::Forbidden`] for HTTP 403, [`crate::Error::RateLimited`]
    /// for HTTP 429, [`crate::Error::Api`] for other non-success statuses, and
    /// [`crate::Error::Deserialization`] when a successful response does not
    /// match its documented JSON shape.
    ///
    /// # Cancel safety
    ///
    /// This method is cancel safe. Dropping its future discards any partial
    /// response without changing client state.
    pub async fn updates(&self) -> crate::Result<Vec<Update>> {
        self.client
            .call(
                Method::GET,
                Route::fixed("/api/v1/update"),
                &[],
                RequestBody::None,
            )
            .await?
            .json()
    }

    /// Checks that Prowlarr and its database are available.
    ///
    /// `GET /ping`
    ///
    /// Prowlarr answers HTTP 500 when its database check fails, so an
    /// unhealthy instance returns [`crate::Error::Api`] rather than a
    /// [`Ping`].
    ///
    /// # Errors
    ///
    /// Returns [`crate::Error::Http`] for transport failures,
    /// [`crate::Error::Timeout`] when Prowlarr does not answer within the
    /// connect or request limit, [`crate::Error::Redirected`] for HTTP 3xx,
    /// [`crate::Error::Authentication`] for HTTP 401,
    /// [`crate::Error::Forbidden`] for HTTP 403, [`crate::Error::RateLimited`]
    /// for HTTP 429, [`crate::Error::Api`] for other non-success statuses, and
    /// [`crate::Error::Deserialization`] when a successful response does not
    /// match its documented JSON shape.
    ///
    /// # Cancel safety
    ///
    /// This method is cancel safe. Dropping its future discards any partial
    /// response without changing client state.
    pub async fn ping(&self) -> crate::Result<Ping> {
        self.client
            .call(Method::GET, Route::fixed("/ping"), &[], RequestBody::None)
            .await?
            .json()
    }

    /// Lists the backup archives stored by Prowlarr.
    ///
    /// `GET /api/v1/system/backup`
    ///
    /// Backup records include filesystem paths, so treat them as sensitive
    /// data.
    ///
    /// # Errors
    ///
    /// Returns [`crate::Error::Http`] for transport failures,
    /// [`crate::Error::Timeout`] when Prowlarr does not answer within the
    /// connect or request limit, [`crate::Error::Redirected`] for HTTP 3xx,
    /// [`crate::Error::Authentication`] for HTTP 401,
    /// [`crate::Error::Forbidden`] for HTTP 403, [`crate::Error::RateLimited`]
    /// for HTTP 429, [`crate::Error::Api`] for other non-success statuses, and
    /// [`crate::Error::Deserialization`] when a successful response does not
    /// match its documented JSON shape.
    ///
    /// # Cancel safety
    ///
    /// This method is cancel safe. Dropping its future discards any partial
    /// response without changing client state.
    pub async fn backups(&self) -> crate::Result<Vec<Backup>> {
        self.client
            .call(
                Method::GET,
                Route::fixed("/api/v1/system/backup"),
                &[],
                RequestBody::None,
            )
            .await?
            .json()
    }

    /// Immediately restarts the Prowlarr process.
    ///
    /// `POST /api/v1/system/restart`
    ///
    /// The SDK does not confirm or retry this process-affecting action.
    ///
    /// # Errors
    ///
    /// Returns [`crate::Error::Http`] for transport failures,
    /// [`crate::Error::Timeout`] when Prowlarr does not answer within the
    /// connect or request limit, [`crate::Error::Redirected`] for HTTP 3xx,
    /// [`crate::Error::Authentication`] for HTTP 401,
    /// [`crate::Error::Forbidden`] for HTTP 403, [`crate::Error::RateLimited`]
    /// for HTTP 429, [`crate::Error::Api`] for other non-success statuses, and
    /// [`crate::Error::Deserialization`] when a successful response does not
    /// match its documented JSON shape.
    ///
    /// # Cancel safety
    ///
    /// This method is not cancel safe. Once the request is sent, Prowlarr may
    /// restart even if the future is dropped before returning.
    pub async fn restart(&self) -> crate::Result<RestartResult> {
        self.client
            .call(
                Method::POST,
                Route::fixed("/api/v1/system/restart"),
                &[],
                RequestBody::None,
            )
            .await?
            .json()
    }

    /// Immediately shuts down the Prowlarr process.
    ///
    /// `POST /api/v1/system/shutdown`
    ///
    /// The SDK does not confirm or retry this process-affecting action.
    ///
    /// # Errors
    ///
    /// Returns [`crate::Error::Http`] for transport failures,
    /// [`crate::Error::Timeout`] when Prowlarr does not answer within the
    /// connect or request limit, [`crate::Error::Redirected`] for HTTP 3xx,
    /// [`crate::Error::Authentication`] for HTTP 401,
    /// [`crate::Error::Forbidden`] for HTTP 403, [`crate::Error::RateLimited`]
    /// for HTTP 429, [`crate::Error::Api`] for other non-success statuses, and
    /// [`crate::Error::Deserialization`] when a successful response does not
    /// match its documented JSON shape.
    ///
    /// # Cancel safety
    ///
    /// This method is not cancel safe. Once the request is sent, Prowlarr may
    /// shut down even if the future is dropped before returning.
    pub async fn shutdown(&self) -> crate::Result<ShutdownResult> {
        self.client
            .call(
                Method::POST,
                Route::fixed("/api/v1/system/shutdown"),
                &[],
                RequestBody::None,
            )
            .await?
            .json()
    }
    /// Permanently deletes one saved backup.
    ///
    /// `DELETE /api/v1/system/backup/{id}`
    ///
    /// # Errors
    ///
    /// Returns [`crate::Error::Http`] for transport failures,
    /// [`crate::Error::Timeout`] when Prowlarr does not answer within the
    /// connect or request limit, [`crate::Error::Redirected`] for HTTP 3xx,
    /// [`crate::Error::Authentication`] for HTTP 401,
    /// [`crate::Error::Forbidden`] for HTTP 403, [`crate::Error::NotFound`]
    /// for HTTP 404, [`crate::Error::RateLimited`] for HTTP 429, and
    /// [`crate::Error::Api`] for other non-success statuses.
    ///
    /// # Cancel safety
    ///
    /// This method is **not** cancel safe. Once the request is sent, Prowlarr
    /// may delete the backup even if the future is dropped before returning.
    pub async fn delete_backup(&self, id: BackupId) -> crate::Result<()> {
        self.client
            .call(
                Method::DELETE,
                Route::new("/api/v1/system/backup/{id}", [id.to_string()]),
                &[],
                RequestBody::None,
            )
            .await?
            .targeting("backup", &id)
            .empty()
    }

    /// Restores a saved backup and returns the server acknowledgement.
    ///
    /// `POST /api/v1/system/backup/restore/{id}`
    ///
    /// # Errors
    ///
    /// Returns [`crate::Error::Http`] for transport failures,
    /// [`crate::Error::Timeout`] when Prowlarr does not answer within the
    /// connect or transfer limit, [`crate::Error::Redirected`] for HTTP 3xx,
    /// [`crate::Error::Authentication`] for HTTP 401,
    /// [`crate::Error::Forbidden`] for HTTP 403, [`crate::Error::NotFound`]
    /// for HTTP 404, [`crate::Error::RateLimited`] for HTTP 429,
    /// [`crate::Error::Api`] for other non-success statuses, and
    /// [`crate::Error::Deserialization`] when a successful response does not
    /// match its documented JSON shape.
    ///
    /// # Cancel safety
    ///
    /// This method is **not** cancel safe. Once the request is sent, Prowlarr
    /// may restore the backup even if the future is dropped before returning.
    pub async fn restore_backup(&self, id: BackupId) -> crate::Result<RestoreResult> {
        self.client
            .call(
                Method::POST,
                Route::new("/api/v1/system/backup/restore/{id}", [id.to_string()]).transfer(),
                &[],
                RequestBody::None,
            )
            .await?
            .targeting("backup", &id)
            .json()
    }

    /// Streams a validated backup upload for restoration.
    ///
    /// `POST /api/v1/system/backup/restore/upload`
    ///
    /// # Errors
    ///
    /// Returns [`crate::Error::Http`] for transport failures,
    /// [`crate::Error::Timeout`] when Prowlarr does not answer within the
    /// connect or transfer limit, [`crate::Error::Redirected`] for HTTP 3xx,
    /// [`crate::Error::Authentication`] for HTTP 401,
    /// [`crate::Error::Forbidden`] for HTTP 403,
    /// [`crate::Error::RateLimited`] for HTTP 429, [`crate::Error::Api`] for
    /// other non-success statuses, and [`crate::Error::Deserialization`] when
    /// a successful response does not match its documented JSON shape.
    ///
    /// # Cancel safety
    ///
    /// This method is **not** cancel safe. Once the upload reaches Prowlarr,
    /// restoration may proceed even if the future is dropped before returning.
    pub async fn upload_backup(&self, upload: BackupUpload) -> crate::Result<RestoreResult> {
        self.client
            .call(
                Method::POST,
                Route::fixed("/api/v1/system/backup/restore/upload").transfer(),
                &[],
                RequestBody::BackupUpload(upload),
            )
            .await?
            .json()
    }
}
