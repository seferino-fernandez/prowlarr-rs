//! Whether authentication applies to every request or only remote ones.

super::wire_enum::wire_enum! {
    open
    #[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
    /// Controls whether Prowlarr exempts requests from local addresses.
    ///
    /// The default is [`AuthenticationRequiredType::Enabled`].
    pub enum AuthenticationRequiredType {
        #[default]
        /// Requires authentication for every request.
        Enabled => "enabled",
        /// Exempts requests from local addresses from authentication.
        DisabledForLocalAddresses => "disabledForLocalAddresses",
    }
}
