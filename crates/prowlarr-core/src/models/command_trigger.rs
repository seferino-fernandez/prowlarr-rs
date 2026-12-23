//! What triggered a command's execution.

super::wire_enum::wire_enum! {
    open
    #[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
    /// Identifies what started a [`Command`](crate::models::Command).
    ///
    /// The default is [`CommandTrigger::Unspecified`].
    pub enum CommandTrigger {
        #[default]
        /// Leaves the trigger unspecified.
        Unspecified => "unspecified",
        /// Identifies a command started manually by a user.
        Manual => "manual",
        /// Identifies a command started by a scheduled task.
        Scheduled => "scheduled",
    }
}
