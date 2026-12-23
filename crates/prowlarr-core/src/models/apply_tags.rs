//! How tags are merged during a bulk edit.

super::wire_enum::wire_enum! {
    closed
    #[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
    #[derive(
        Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash, Default,
    )]
    /// Controls how a bulk edit applies tags to an existing tag set.
    ///
    /// The default is [`ApplyTags::Add`].
    pub enum ApplyTags {
        #[default]
        /// Adds the supplied tags to the existing set.
        Add => "add",
        /// Removes the supplied tags from the existing set.
        Remove => "remove",
        /// Replaces the existing set with the supplied tags.
        Replace => "replace",
    }
}
