//! Runs allowlisted background commands and waits for them to finish.

use std::collections::BTreeMap;

use serde_json::Value;

use super::ProwlarrClient;
use super::command_wait::{CommandWaitOptions, poll_until_finished};
use super::request::RequestBody;
use super::route::Route;
use crate::Method;
use crate::models::CommandRequest;
use crate::models::{Command, CommandId};

/// Names one background command that the curated client may queue.
///
/// The set is closed on purpose. `POST /api/v1/command` accepts every command
/// Prowlarr knows, including ones that cannot be undone, and Prowlarr resolves
/// an unknown name with `.Single()`, so a typo becomes an HTTP 500. This type
/// has no variant or constructor that takes a string, so only the commands
/// below can be sent through [`Commands::run`]. Excluded on purpose:
///
/// - `ApplicationUpdateCheck`: when posted through the API as a manual
///   trigger, Prowlarr skips the "update automatically" setting and queues
///   `ApplicationUpdate`, which installs the available update, major versions
///   included, and restarts Prowlarr. Use `GET /api/v1/update` to ask whether
///   an update is available.
/// - `ResetApiKey`: replaces the API key, which locks out every client.
/// - `ClearHistory`: purges all history.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum AllowedCommand {
    /// Syncs indexers to every configured application.
    ///
    /// Prowlarr runs the sync with `removeRemote: true`, so applications using
    /// full sync drop indexers that no longer match.
    ApplicationIndexerSync {
        /// Value sent as the command's `forceSync` argument.
        force_sync: bool,
    },
    /// Re-runs every health check.
    CheckHealth,
    /// Writes a manual backup. A manual backup does not prune old backups.
    Backup,
    /// Fetches the latest indexer definitions.
    IndexerDefinitionUpdate,
    /// Deletes history rows older than the configured retention. Does nothing
    /// when retention is 0.
    CleanUpHistory,
}

impl AllowedCommand {
    /// Returns the upstream command name sent as `name`.
    ///
    /// # Examples
    ///
    /// ```
    /// use prowlarr_core::client::AllowedCommand;
    ///
    /// let sync = AllowedCommand::ApplicationIndexerSync { force_sync: true };
    /// assert_eq!(sync.name(), "ApplicationIndexerSync");
    /// assert_eq!(AllowedCommand::Backup.name(), "Backup");
    /// ```
    #[must_use]
    pub const fn name(&self) -> &'static str {
        match self {
            Self::ApplicationIndexerSync { .. } => "ApplicationIndexerSync",
            Self::CheckHealth => "CheckHealth",
            Self::Backup => "Backup",
            Self::IndexerDefinitionUpdate => "IndexerDefinitionUpdate",
            Self::CleanUpHistory => "CleanUpHistory",
        }
    }

    fn request(self) -> crate::Result<CommandRequest> {
        let arguments = match self {
            Self::ApplicationIndexerSync { force_sync } => {
                BTreeMap::from([("forceSync".to_string(), Value::Bool(force_sync))])
            }
            Self::CheckHealth
            | Self::Backup
            | Self::IndexerDefinitionUpdate
            | Self::CleanUpHistory => BTreeMap::new(),
        };
        CommandRequest::new(self.name(), arguments)
    }
}

/// Each command once, by a kebab-case name such as `check-health`.
///
/// `force_sync` is not part of the name, so `application-indexer-sync`
/// parses with it unset; a caller sets it from a separate flag.
#[cfg(feature = "clap")]
impl clap::ValueEnum for AllowedCommand {
    fn value_variants<'a>() -> &'a [Self] {
        &[
            Self::ApplicationIndexerSync { force_sync: false },
            Self::CheckHealth,
            Self::Backup,
            Self::IndexerDefinitionUpdate,
            Self::CleanUpHistory,
        ]
    }

    fn to_possible_value(&self) -> Option<clap::builder::PossibleValue> {
        let (name, help) = match self {
            Self::ApplicationIndexerSync { .. } => (
                "application-indexer-sync",
                "Sync indexers to every configured application; full-sync apps drop indexers that no longer match",
            ),
            Self::CheckHealth => ("check-health", "Re-run every health check"),
            Self::Backup => (
                "backup",
                "Write a manual backup; old backups are not pruned",
            ),
            Self::IndexerDefinitionUpdate => (
                "indexer-definition-update",
                "Fetch the latest indexer definitions",
            ),
            Self::CleanUpHistory => (
                "clean-up-history",
                "Delete history older than the configured retention",
            ),
        };
        Some(clap::builder::PossibleValue::new(name).help(help))
    }
}

/// Queues allowlisted background commands and reads their progress.
#[derive(Clone, Copy, Debug)]
pub struct Commands<'a> {
    client: &'a ProwlarrClient,
}

impl<'a> Commands<'a> {
    pub(crate) const fn new(client: &'a ProwlarrClient) -> Self {
        Self { client }
    }

    /// Queues one allowlisted command and returns its queued record.
    ///
    /// `POST /api/v1/command`
    ///
    /// The command runs in the background. Read `status` on the returned
    /// record, or pass its `id` to [`Self::get`] or [`Self::wait`].
    ///
    /// # Errors
    ///
    /// Returns [`crate::Error::Http`] for transport failures,
    /// [`crate::Error::Timeout`] when Prowlarr does not answer within the
    /// connect or request limit, [`crate::Error::Redirected`] for HTTP 3xx,
    /// [`crate::Error::Authentication`] for HTTP 401,
    /// [`crate::Error::Forbidden`] for HTTP 403,
    /// [`crate::Error::RateLimited`] for HTTP 429, [`crate::Error::Api`] for
    /// other non-success statuses, and [`crate::Error::Deserialization`] when a
    /// successful response does not match its documented JSON shape.
    ///
    /// # Cancel safety
    ///
    /// This method is not cancel safe. Dropping its future after the request
    /// is sent can leave the command queued without returning its record.
    pub async fn run(&self, command: AllowedCommand) -> crate::Result<Command> {
        let command = command.request()?;

        self.client
            .call(
                Method::POST,
                Route::fixed("/api/v1/command"),
                &[],
                RequestBody::json(&command),
            )
            .await?
            .json()
    }

    /// Queues a command and waits, as [`Self::wait`] does, until it finishes
    /// or the wait's timeout elapses.
    ///
    /// Returns the last record read, including when the timeout elapses.
    ///
    /// # Errors
    ///
    /// Returns queue failures unchanged from [`Self::run`],
    /// [`crate::Error::Api`] with a success status when the queued record has
    /// no positive id, and [`crate::Error::CommandQueued`] with that id when a status read fails.
    ///
    /// # Cancel safety
    ///
    /// This method is not cancel safe. The command may remain queued or running
    /// if the future is dropped after the queue request is sent.
    pub async fn run_and_wait(
        &self,
        command: AllowedCommand,
        options: CommandWaitOptions,
    ) -> crate::Result<Command> {
        let queued = self.run(command).await?;
        let id = queued.id.ok_or_else(|| {
            crate::Error::unusable_answer("Prowlarr queued the command without an id")
        })?;
        self.wait(id, options)
            .await
            .map_err(|source| crate::Error::CommandQueued {
                id,
                source: Box::new(source),
            })
    }

    /// Reads one tracked command.
    ///
    /// `GET /api/v1/command/{id}`
    ///
    /// # Errors
    ///
    /// Returns [`crate::Error::Http`] for transport failures,
    /// [`crate::Error::Timeout`] when Prowlarr does not answer within the
    /// connect or request limit, [`crate::Error::Redirected`] for HTTP 3xx,
    /// [`crate::Error::Authentication`] for HTTP 401,
    /// [`crate::Error::Forbidden`] for HTTP 403, [`crate::Error::NotFound`]
    /// for HTTP 404, [`crate::Error::RateLimited`] for HTTP 429,
    /// [`crate::Error::Api`] for other non-success statuses, and
    /// [`crate::Error::Deserialization`] when a successful response does not
    /// match its documented JSON shape.
    ///
    /// # Cancel safety
    ///
    /// This method is cancel safe. Dropping its future discards any partial
    /// response without changing client state.
    pub async fn get(&self, id: CommandId) -> crate::Result<Command> {
        self.client
            .call(
                Method::GET,
                Route::new("/api/v1/command/{id}", [id.to_string()]),
                &[],
                RequestBody::None,
            )
            .await?
            .targeting("command", &id)
            .json()
    }

    /// Reads one tracked command every `options.poll_interval()` until it
    /// finishes or `options.timeout()` elapses, and returns the last record
    /// read.
    ///
    /// `GET /api/v1/command/{id}`
    ///
    /// Reaching the timeout is not an error: read `status` on the returned
    /// record and check
    /// [`CommandStatus::is_finished`](crate::models::CommandStatus::is_finished).
    /// The first read always completes, even when it alone outlasts the
    /// timeout.
    ///
    /// # Errors
    ///
    /// Returns the first error from any read, as [`Self::get`] does:
    /// [`crate::Error::Http`] for transport failures, [`crate::Error::Timeout`]
    /// when Prowlarr does not answer within the connect or request limit,
    /// [`crate::Error::Redirected`] for HTTP 3xx,
    /// [`crate::Error::Authentication`] for HTTP 401,
    /// [`crate::Error::Forbidden`] for HTTP 403, [`crate::Error::NotFound`]
    /// for HTTP 404, [`crate::Error::RateLimited`] for HTTP 429,
    /// [`crate::Error::Api`] for other non-success statuses, and
    /// [`crate::Error::Deserialization`] when a successful response does not
    /// match its documented JSON shape.
    ///
    /// # Cancel safety
    ///
    /// This method is cancel safe. Dropping its future stops polling without
    /// changing client state or the command.
    pub async fn wait(&self, id: CommandId, options: CommandWaitOptions) -> crate::Result<Command> {
        poll_until_finished(options, || self.get(id)).await
    }

    /// Lists tracked background commands.
    ///
    /// `GET /api/v1/command`
    ///
    /// # Errors
    ///
    /// Returns [`crate::Error::Http`] for transport failures,
    /// [`crate::Error::Timeout`] when Prowlarr does not answer within the
    /// connect or request limit, [`crate::Error::Redirected`] for HTTP 3xx,
    /// [`crate::Error::Authentication`] for HTTP 401,
    /// [`crate::Error::Forbidden`] for HTTP 403,
    /// [`crate::Error::RateLimited`] for HTTP 429, [`crate::Error::Api`] for
    /// other non-success statuses, and [`crate::Error::Deserialization`] when
    /// a successful response does not match its documented JSON shape.
    ///
    /// # Cancel safety
    ///
    /// This method is cancel safe. Dropping its future discards any partial
    /// response without changing client state.
    pub async fn list(&self) -> crate::Result<Vec<Command>> {
        self.client
            .call(
                Method::GET,
                Route::fixed("/api/v1/command"),
                &[],
                RequestBody::None,
            )
            .await?
            .json()
    }

    /// Requests cancellation of one tracked command.
    ///
    /// `DELETE /api/v1/command/{id}`
    ///
    /// # Errors
    ///
    /// Returns [`crate::Error::Http`] for transport failures,
    /// [`crate::Error::Timeout`] when Prowlarr does not answer within the
    /// connect or request limit, [`crate::Error::Redirected`] for HTTP 3xx,
    /// [`crate::Error::Authentication`] for HTTP 401,
    /// [`crate::Error::Forbidden`] for HTTP 403,
    /// [`crate::Error::NotFound`] for HTTP 404,
    /// [`crate::Error::RateLimited`] for HTTP 429, and [`crate::Error::Api`]
    /// for other non-success statuses.
    ///
    /// # Cancel safety
    ///
    /// This method is **not** cancel safe. Once the request is sent, Prowlarr
    /// may cancel the command even if the future is dropped before returning.
    pub async fn cancel(&self, id: CommandId) -> crate::Result<()> {
        self.client
            .call(
                Method::DELETE,
                Route::new("/api/v1/command/{id}", [id.to_string()]),
                &[],
                RequestBody::None,
            )
            .await?
            .targeting("command", &id)
            .empty()
    }
}
