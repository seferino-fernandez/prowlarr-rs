//! General search parameters supported by an indexer.

super::wire_enum::wire_enum! {
    open
    #[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
    /// Identifies a query parameter accepted for a general search.
    ///
    /// The default is [`SearchParam::Q`].
    pub enum SearchParam {
        #[default]
        /// Searches with a free-form query.
        Q => "q",
    }
}
