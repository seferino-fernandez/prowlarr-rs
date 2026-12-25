//! Defines validation controls shared by provider workflows.

/// Whether a provider save ignores validation warnings.
///
/// Prowlarr checks the settings of an enabled provider and tests its
/// connection before it saves. A forced save skips the warnings of both, and a
/// forced update also skips the connection test. An error still refuses the
/// save: a setting that is not valid, or, for a new enabled provider, a
/// service that cannot be reached.
///
/// # Examples
///
/// ```
/// use prowlarr_core::ForceSave;
///
/// assert!(!bool::from(ForceSave::No));
/// assert!(bool::from(ForceSave::Yes));
/// ```
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ForceSave {
    /// Refuse the save on a warning or an error.
    No,
    /// Refuse the save only on an error.
    Yes,
}

impl From<ForceSave> for bool {
    fn from(value: ForceSave) -> Self {
        matches!(value, ForceSave::Yes)
    }
}

/// Whether a provider test ignores the warnings of the settings check that
/// runs before it. An invalid setting still stops the test.
///
/// # Examples
///
/// ```
/// use prowlarr_core::ForceTest;
///
/// assert!(!bool::from(ForceTest::No));
/// assert!(bool::from(ForceTest::Yes));
/// ```
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ForceTest {
    /// Stop on a warning or an error in the settings.
    No,
    /// Stop only on an error in the settings.
    Yes,
}

impl From<ForceTest> for bool {
    fn from(value: ForceTest) -> Self {
        matches!(value, ForceTest::Yes)
    }
}
