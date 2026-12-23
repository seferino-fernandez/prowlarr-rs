//! The severity of a Prowlarr health check result.

super::wire_enum::wire_enum! {
    open
    #[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
    /// Classifies the severity of a [`Health`](crate::models::Health) result.
    ///
    /// The default is [`HealthCheckResult::Ok`].
    pub enum HealthCheckResult {
        #[default]
        /// Indicates that the check passed.
        Ok => "ok",
        /// Reports information worth noting that is not urgent.
        Notice => "notice",
        /// Reports a problem that should be addressed.
        Warning => "warning",
        /// Reports a serious problem.
        Error => "error",
    }
}
