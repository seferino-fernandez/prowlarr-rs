//! How Prowlarr installs application updates.

super::wire_enum::wire_enum! {
    open
    #[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
    /// Selects how Prowlarr installs updates to itself.
    ///
    /// The default is [`UpdateMechanism::BuiltIn`].
    pub enum UpdateMechanism {
        #[default]
        /// Uses Prowlarr's built-in updater.
        BuiltIn => "builtIn",
        /// Uses a user-provided script.
        Script => "script",
        /// Delegates installation to an external process.
        External => "external",
        /// Delegates installation to the APT package manager.
        Apt => "apt",
        /// Updates the Docker image externally.
        Docker => "docker",
    }
}
