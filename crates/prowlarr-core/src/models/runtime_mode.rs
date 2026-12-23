//! How the Prowlarr process is running.

super::wire_enum::wire_enum! {
    open
    #[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
    /// Identifies the environment hosting the Prowlarr process.
    ///
    /// The default is [`RuntimeMode::Console`].
    pub enum RuntimeMode {
        #[default]
        /// Runs as a console application.
        Console => "console",
        /// Runs as a system service.
        Service => "service",
        /// Runs as a system tray application.
        Tray => "tray",
    }
}
