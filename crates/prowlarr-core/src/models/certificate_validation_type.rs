//! How strictly Prowlarr validates TLS certificates.

super::wire_enum::wire_enum! {
    open
    #[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
    /// Controls certificate validation for Prowlarr's outgoing connections.
    ///
    /// The default is [`CertificateValidationType::Enabled`].
    pub enum CertificateValidationType {
        #[default]
        /// Validates certificates on every connection.
        Enabled => "enabled",
        /// Skips validation only for connections to local addresses.
        DisabledForLocalAddresses => "disabledForLocalAddresses",
        /// Skips certificate validation on every connection.
        Disabled => "disabled",
    }
}
