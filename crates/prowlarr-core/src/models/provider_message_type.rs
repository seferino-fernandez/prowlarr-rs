//! The severity of a provider status message.

super::wire_enum::wire_enum! {
    open
    #[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
    /// Classifies the severity of a [`ProviderMessage`](crate::models::ProviderMessage).
    ///
    /// The default is [`ProviderMessageType::Info`].
    pub enum ProviderMessageType {
        #[default]
        /// Reports informational status.
        Info => "info",
        /// Reports a warning.
        Warning => "warning",
        /// Reports an error.
        Error => "error",
    }
}
