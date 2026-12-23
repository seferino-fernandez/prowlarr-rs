//! Movie search parameters supported by an indexer.

super::wire_enum::wire_enum! {
    open
    #[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
    /// Identifies a query parameter accepted for movie searches.
    ///
    /// The default is [`MovieSearchParam::Q`].
    pub enum MovieSearchParam {
        #[default]
        /// Searches with a free-form query.
        Q => "q",
        /// Searches by `IMDb` identifier.
        ImdbId => "imdbId",
        /// Searches by TMDB identifier.
        TmdbId => "tmdbId",
        /// Searches by `IMDb` title.
        ImdbTitle => "imdbTitle",
        /// Searches by `IMDb` release year.
        ImdbYear => "imdbYear",
        /// Searches by Trakt identifier.
        TraktId => "traktId",
        /// Searches by genre.
        Genre => "genre",
        /// Searches by Douban identifier.
        DoubanId => "doubanId",
        /// Searches by release year.
        Year => "year",
    }
}
