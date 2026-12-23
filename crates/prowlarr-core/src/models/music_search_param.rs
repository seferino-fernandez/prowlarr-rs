//! Music search parameters supported by an indexer.

super::wire_enum::wire_enum! {
    open
    #[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
    /// Identifies a query parameter accepted for music searches.
    ///
    /// The default is [`MusicSearchParam::Q`].
    pub enum MusicSearchParam {
        #[default]
        /// Searches with a free-form query.
        Q => "q",
        /// Searches by album title.
        Album => "album",
        /// Searches by artist.
        Artist => "artist",
        /// Searches by record label.
        Label => "label",
        /// Searches by release year.
        Year => "year",
        /// Searches by genre.
        Genre => "genre",
        /// Searches by track title.
        Track => "track",
    }
}
