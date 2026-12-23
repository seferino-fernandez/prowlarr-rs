//! How a Prowlarr backup was created.

super::wire_enum::wire_enum! {
    open
    #[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
    /// Identifies what caused a [`Backup`](crate::models::Backup) to be created.
    ///
    /// The default is [`BackupType::Scheduled`].
    pub enum BackupType {
        #[default]
        /// Marks a backup created by the scheduled backup task.
        Scheduled => "scheduled",
        /// Marks a backup created manually by a user.
        Manual => "manual",
        /// Marks a backup created automatically before an application update.
        Update => "update",
    }
}
