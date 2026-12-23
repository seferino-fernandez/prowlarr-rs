//! Validated backup upload.
use crate::Error;
use std::fmt;
/// A validated filename and streaming backup body.
pub struct BackupUpload {
    pub(crate) filename: String,
    pub(crate) body: reqwest::Body,
}

impl BackupUpload {
    /// Creates a streaming backup upload.
    ///
    /// The filename must be a basename with a lowercase `.zip`, `.db`, or
    /// `.xml` extension.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidInput`] before any request is sent when the
    /// filename is not a supported backup basename.
    pub fn new(filename: impl Into<String>, body: reqwest::Body) -> crate::Result<Self> {
        let filename = filename.into();
        validate_filename(&filename)?;
        Ok(Self { filename, body })
    }

    /// Creates an upload from owned buffered bytes.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidInput`] before any request is sent when the
    /// filename is not a supported backup basename.
    pub fn from_bytes(filename: impl Into<String>, bytes: Vec<u8>) -> crate::Result<Self> {
        Self::new(filename, reqwest::Body::from(bytes))
    }
}

impl fmt::Debug for BackupUpload {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("BackupUpload")
            .field("filename", &self.filename)
            .field("body", &"[OMITTED]")
            .finish()
    }
}

fn validate_filename(filename: &str) -> crate::Result<()> {
    let valid_extension = [".zip", ".db", ".xml"]
        .iter()
        .any(|extension| filename.ends_with(extension));
    if filename.is_empty()
        || filename.contains('/')
        || filename.contains('\\')
        || filename.bytes().any(|byte| byte.is_ascii_control())
        || matches!(filename, "." | "..")
        || !valid_extension
    {
        return Err(Error::InvalidInput {
            field: "filename",
            message: "must be a basename ending in .zip, .db, or .xml".to_string(),
        });
    }
    Ok(())
}
