//! The protocol used by Prowlarr's outgoing proxy.

super::wire_enum::wire_enum! {
    open
    #[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
    /// Selects the protocol for Prowlarr's outgoing proxy.
    ///
    /// The default is [`ProxyType::Http`].
    pub enum ProxyType {
        #[default]
        /// Uses an HTTP proxy.
        Http => "http",
        /// Uses a SOCKS4 proxy.
        Socks4 => "socks4",
        /// Uses a SOCKS5 proxy.
        Socks5 => "socks5",
    }
}
