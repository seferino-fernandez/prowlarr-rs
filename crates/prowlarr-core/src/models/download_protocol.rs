//! The protocol used by an indexer release or download client.

super::wire_enum::wire_enum! {
    open
    #[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
    /// Identifies the transfer protocol for a release or download client.
    ///
    /// The default is [`DownloadProtocol::Unknown`].
    pub enum DownloadProtocol {
        #[default]
        /// Indicates that the protocol is unknown.
        Unknown => "unknown",
        /// Uses Usenet.
        Usenet => "usenet",
        /// Uses `BitTorrent`.
        Torrent => "torrent",
    }
}
