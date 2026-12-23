//! Book search parameters supported by an indexer.

super::wire_enum::wire_enum! {
    open
    #[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
    /// Identifies a query parameter accepted for book searches.
    ///
    /// The default is [`BookSearchParam::Q`].
    pub enum BookSearchParam {
        #[default]
        /// Searches with a free-form query.
        Q => "q",
        /// Searches by book title.
        Title => "title",
        /// Searches by author.
        Author => "author",
        /// Searches by publisher.
        Publisher => "publisher",
        /// Searches by genre.
        Genre => "genre",
        /// Searches by publication year.
        Year => "year",
    }
}
