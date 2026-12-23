//! Validated log file names.
use crate::Error;
use std::fmt;
/// Validated basename accepted by Prowlarr log-file routes.
#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct LogFileName(String);

impl LogFileName {
    /// Validates one ASCII `.txt` basename.
    ///
    /// # Examples
    ///
    /// ```
    /// use prowlarr_core::models::LogFileName;
    ///
    /// let name = LogFileName::new("prowlarr.0.txt")?;
    /// assert_eq!(name.as_str(), "prowlarr.0.txt");
    /// # Ok::<(), prowlarr_core::Error>(())
    /// ```
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidInput`] when the value is not an ASCII `.txt`
    /// basename or contains traversal syntax.
    pub fn new(value: impl Into<String>) -> crate::Result<Self> {
        let value = value.into();
        let valid_chars = value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.'));
        #[expect(
            clippy::case_sensitive_file_extension_comparisons,
            reason = "Prowlarr names its log files with a lowercase `.txt`; any other case names no Prowlarr log file"
        )]
        let is_txt = value.ends_with(".txt");
        if value.is_empty() || !is_txt || !valid_chars || value.contains("..") {
            return Err(Error::InvalidInput {
                field: "filename",
                message: "must be one ASCII .txt basename without traversal".to_string(),
            });
        }
        Ok(Self(value))
    }

    /// Returns the validated basename.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for LogFileName {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(formatter)
    }
}
