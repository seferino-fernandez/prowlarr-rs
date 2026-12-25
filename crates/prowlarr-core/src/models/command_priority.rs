//! The priority assigned to a queued command.

super::wire_enum::wire_enum! {
    open
    #[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
    /// Determines how Prowlarr prioritizes a queued [`Command`](crate::models::Command).
    ///
    /// Variants are in ascending order, so `Low < Normal < High`. The default is
    /// [`CommandPriority::Normal`].
    pub enum CommandPriority {
        /// Uses low priority.
        Low => "low",
        #[default]
        /// Uses normal priority.
        Normal => "normal",
        /// Uses high priority.
        High => "high",
    }
}
