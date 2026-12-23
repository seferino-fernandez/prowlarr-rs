//! The authentication method used to access Prowlarr.

super::wire_enum::wire_enum! {
    open
    #[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
    /// Selects the authentication method for Prowlarr's UI and API.
    ///
    /// The default is [`AuthenticationType::None`].
    pub enum AuthenticationType {
        #[default]
        /// Requires no authentication.
        None => "none",
        /// Obsolete upstream in favor of [`AuthenticationType::Forms`]. Prowlarr silently
        /// treats a configured `basic` value as `Forms`. This client keeps the variant
        /// because older configurations and the API spec still carry it.
        Basic => "basic",
        /// Uses a form-based login.
        Forms => "forms",
        /// Delegates authentication to an external service such as a reverse proxy.
        External => "external",
    }
}
