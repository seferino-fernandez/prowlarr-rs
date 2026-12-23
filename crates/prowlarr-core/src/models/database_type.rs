//! The database backend used by Prowlarr.

super::wire_enum::wire_enum! {
    open
    #[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
    /// Identifies Prowlarr's configured database backend.
    ///
    /// The default is [`DatabaseType::SqLite`].
    pub enum DatabaseType {
        #[default]
        /// Uses `SQLite`.
        SqLite => "sqLite",
        /// Uses `PostgreSQL`.
        PostgreSql => "postgreSQL",
    }
}
