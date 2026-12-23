//! How Prowlarr synchronizes indexers with an application.

super::wire_enum::wire_enum! {
    open
    #[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
    /// Controls how indexer changes propagate to a configured [`Application`](crate::models::Application).
    ///
    /// The default is [`ApplicationSyncLevel::Disabled`].
    pub enum ApplicationSyncLevel {
        #[default]
        /// Disables synchronization with the application.
        Disabled => "disabled",
        /// Adds new indexers without updating or removing existing entries.
        AddOnly => "addOnly",
        /// Keeps the application's indexers synchronized with Prowlarr.
        FullSync => "fullSync",
    }
}
