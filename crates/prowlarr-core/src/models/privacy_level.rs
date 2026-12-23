//! How sensitive a provider field's value is for display purposes.

super::wire_enum::wire_enum! {
    open
    #[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
    /// Controls how Prowlarr treats a [`ProviderField`](crate::models::ProviderField) value.
    ///
    /// The default is [`PrivacyLevel::Normal`].
    pub enum PrivacyLevel {
        #[default]
        /// Displays a non-sensitive value without masking it.
        Normal => "normal",
        /// Masks a password value.
        Password => "password",
        /// Masks an API key value.
        ApiKey => "apiKey",
        /// Treats a user name as sensitive.
        UserName => "userName",
    }
}
