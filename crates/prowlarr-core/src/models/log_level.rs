//! Log severity filters.
super::wire_enum::wire_enum! {
    closed
    /// Severity used to filter log entries.
    #[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    pub enum LogLevel {
        /// Fatal events only.
        Fatal => "fatal",
        /// Error and fatal events.
        Error => "error",
        /// Warning, error, and fatal events.
        Warn => "warn",
        /// Informational and more severe events.
        Info => "info",
        /// Debug and more severe events.
        Debug => "debug",
        /// All trace and more severe events.
        Trace => "trace",
    }
}
