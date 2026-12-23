//! The sort direction applied to a list query.

super::wire_enum::wire_enum! {
    open
    #[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
    /// Controls how Prowlarr orders a paginated result.
    ///
    /// The default is [`SortDirection::Default`].
    pub enum SortDirection {
        #[default]
        /// Uses the endpoint's default direction.
        Default => "default",
        /// Sorts values in ascending order.
        Ascending => "ascending",
        /// Sorts values in descending order.
        Descending => "descending",
    }
}
