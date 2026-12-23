//! Defines validation controls shared by provider workflows.

/// Whether a provider save may bypass failed validation or connection tests.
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
    /// Reject invalid or unreachable provider configuration.
    No,
    /// Ask Prowlarr to persist despite failed validation or connection tests.
    Yes,
}

impl From<ForceSave> for bool {
    fn from(value: ForceSave) -> Self {
        matches!(value, ForceSave::Yes)
    }
}

/// Whether a provider test may bypass failed built-in validation.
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
    /// Stop when built-in validation fails.
    No,
    /// Ask Prowlarr to run the external test despite built-in validation failure.
    Yes,
}

impl From<ForceTest> for bool {
    fn from(value: ForceTest) -> Self {
        matches!(value, ForceTest::Yes)
    }
}
