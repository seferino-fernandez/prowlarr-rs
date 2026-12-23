//! TV search parameters supported by an indexer.

super::wire_enum::wire_enum! {
    open
    #[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
    /// Identifies a query parameter accepted for TV searches.
    ///
    /// The default is [`TvSearchParam::Q`].
    pub enum TvSearchParam {
        #[default]
        /// Searches with a free-form query.
        Q => "q",
        /// Searches by season number.
        Season => "season",
        /// Searches by episode number.
        Ep => "ep",
        /// Searches by `IMDb` identifier.
        ImdbId => "imdbId",
        /// Searches by TVDB identifier.
        TvdbId => "tvdbId",
        /// Searches by TV Rage identifier.
        RId => "rId",
        /// Searches by `TVmaze` identifier.
        TvMazeId => "tvMazeId",
        /// Searches by Trakt identifier.
        TraktId => "traktId",
        /// Searches by TMDB identifier.
        TmdbId => "tmdbId",
        /// Searches by Douban identifier.
        DoubanId => "doubanId",
        /// Searches by genre.
        Genre => "genre",
        /// Searches by release year.
        Year => "year",
    }
}
