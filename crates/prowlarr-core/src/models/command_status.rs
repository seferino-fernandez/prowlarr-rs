//! The lifecycle status of a command.

super::wire_enum::wire_enum! {
    open
    #[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
    /// Describes the lifecycle state of a [`Command`](crate::models::Command).
    ///
    /// The default is [`CommandStatus::Queued`].
    pub enum CommandStatus {
        #[default]
        /// Indicates that the command is waiting to run.
        Queued => "queued",
        /// Indicates that the command is running.
        Started => "started",
        /// Indicates that the command finished successfully.
        Completed => "completed",
        /// Indicates that the command failed.
        Failed => "failed",
        /// Indicates that the command was aborted.
        Aborted => "aborted",
        /// Indicates that the command was cancelled.
        Cancelled => "cancelled",
        /// Indicates that the command was left without an owning execution.
        Orphaned => "orphaned",
    }
}

/// Classifies how a command run ended, or that it has not ended.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum CommandOutcome {
    /// The command finished successfully.
    Succeeded,
    /// The command finished without succeeding.
    Failed,
    /// The command has not finished, or its status is not recognized.
    Pending,
}

impl CommandStatus {
    /// Every status that means the command has stopped running, in the
    /// order Prowlarr documents them.
    pub const FINISHED: &'static [Self] = &[
        Self::Completed,
        Self::Failed,
        Self::Aborted,
        Self::Cancelled,
        Self::Orphaned,
    ];

    /// Classifies the status as succeeded, failed, or still pending.
    ///
    /// [`Completed`](Self::Completed) succeeded.
    /// [`Failed`](Self::Failed), [`Aborted`](Self::Aborted),
    /// [`Cancelled`](Self::Cancelled), and [`Orphaned`](Self::Orphaned)
    /// failed. [`Queued`](Self::Queued), [`Started`](Self::Started), and an
    /// unrecognized [`Other`](Self::Other) status are pending.
    #[must_use]
    pub const fn outcome(&self) -> CommandOutcome {
        match self {
            Self::Completed => CommandOutcome::Succeeded,
            Self::Failed | Self::Aborted | Self::Cancelled | Self::Orphaned => {
                CommandOutcome::Failed
            }
            Self::Queued | Self::Started | Self::Other(_) => CommandOutcome::Pending,
        }
    }

    /// Returns whether the command has stopped running: its
    /// [`outcome`](Self::outcome) is not [`CommandOutcome::Pending`].
    #[must_use]
    pub const fn is_finished(&self) -> bool {
        !matches!(self.outcome(), CommandOutcome::Pending)
    }
}

#[cfg(test)]
mod tests {
    use super::CommandStatus;

    #[test]
    fn only_terminal_statuses_are_finished() {
        for (status, finished) in [
            (CommandStatus::Queued, false),
            (CommandStatus::Started, false),
            (CommandStatus::Completed, true),
            (CommandStatus::Failed, true),
            (CommandStatus::Aborted, true),
            (CommandStatus::Cancelled, true),
            (CommandStatus::Orphaned, true),
            (CommandStatus::Other("paused".to_string()), false),
        ] {
            assert_eq!(status.is_finished(), finished, "{status}");
            assert_eq!(
                CommandStatus::FINISHED.contains(&status),
                finished,
                "{status}"
            );
        }
    }

    #[test]
    fn outcomes_split_finished_statuses_into_success_and_failure() {
        use super::CommandOutcome;

        for (status, outcome) in [
            (CommandStatus::Queued, CommandOutcome::Pending),
            (CommandStatus::Started, CommandOutcome::Pending),
            (CommandStatus::Completed, CommandOutcome::Succeeded),
            (CommandStatus::Failed, CommandOutcome::Failed),
            (CommandStatus::Aborted, CommandOutcome::Failed),
            (CommandStatus::Cancelled, CommandOutcome::Failed),
            (CommandStatus::Orphaned, CommandOutcome::Failed),
            (
                CommandStatus::Other("paused".to_string()),
                CommandOutcome::Pending,
            ),
        ] {
            assert_eq!(status.outcome(), outcome, "{status}");
        }
    }
}
