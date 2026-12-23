//! Access restrictions applied by an indexer.

super::wire_enum::wire_enum! {
    open
    #[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
    /// Classifies the membership requirements of an [`Indexer`](crate::models::Indexer).
    ///
    /// The default is [`IndexerPrivacy::Public`].
    pub enum IndexerPrivacy {
        #[default]
        /// Allows access without membership.
        Public => "public",
        /// Restricts some functionality to members.
        SemiPrivate => "semiPrivate",
        /// Requires membership for access.
        Private => "private",
    }
}
