//! Names each request path once, as a template plus the values it is filled
//! with.

use std::borrow::Cow;

use crate::{Error, Result};

/// A request path: a `&'static str` template such as `/api/v1/indexer/{id}`
/// whose `{...}` placeholders are filled, in order, with `values`.
///
/// Only the template reaches tracing and [`Error::Deserialization`], so
/// identifiers and caller-supplied names never appear there. A raw route has
/// no template: its values are the whole path, and it is named `(raw)`.
pub(super) struct Route<'a> {
    pub(super) template: &'static str,
    values: Vec<Cow<'a, str>>,
    raw: bool,
    pub(super) transfer: bool,
    pub(super) result_on_400: bool,
}

impl<'a> Route<'a> {
    /// A route whose template has no placeholders.
    pub(super) const fn fixed(template: &'static str) -> Self {
        Self {
            template,
            values: Vec::new(),
            raw: false,
            transfer: false,
            result_on_400: false,
        }
    }

    /// A route whose placeholders are filled, in order, with `values`.
    pub(super) fn new<V>(template: &'static str, values: impl IntoIterator<Item = V>) -> Self
    where
        V: Into<Cow<'a, str>>,
    {
        Self {
            template,
            values: values.into_iter().map(Into::into).collect(),
            raw: false,
            transfer: false,
            result_on_400: false,
        }
    }

    /// A route whose path is exactly `segments`, as a raw request sends it.
    pub(super) const fn raw(segments: Vec<Cow<'a, str>>) -> Self {
        Self {
            template: "(raw)",
            values: segments,
            raw: true,
            transfer: false,
            result_on_400: false,
        }
    }

    /// Runs the request under the transfer timeout instead of the request
    /// timeout, for routes that move a whole backup or log file.
    pub(super) const fn transfer(mut self) -> Self {
        self.transfer = true;
        self
    }

    /// Reads an HTTP 400 body whole, for provider tests, which answer failed
    /// tests that way. The body of any other failure is cut at the error cap.
    pub(super) const fn result_on_400(mut self) -> Self {
        self.result_on_400 = true;
        self
    }

    /// Returns the path segments, placeholders filled.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidInput`] for the field `path` when a segment is
    /// empty, `.` or `..`, or holds a tab or line break, which would otherwise
    /// address another route, or when the values do not match the template's
    /// placeholders.
    pub(super) fn segments(&self) -> Result<Vec<&str>> {
        if self.raw {
            return self.values.iter().map(|value| checked(value)).collect();
        }
        let mut values = self.values.iter();
        let mut segments = Vec::new();
        for part in self.template.trim_start_matches('/').split('/') {
            let segment = if part.starts_with('{') && part.ends_with('}') {
                values.next().ok_or_else(|| self.mismatch())?.as_ref()
            } else {
                part
            };
            segments.push(checked(segment)?);
        }
        if values.next().is_some() {
            return Err(self.mismatch());
        }
        Ok(segments)
    }

    fn mismatch(&self) -> Error {
        Error::InvalidInput {
            field: "path",
            message: format!(
                "{} was given the wrong number of path values",
                self.template
            ),
        }
    }
}

/// Rejects a segment that is empty, `.` or `..`, or that holds a tab or line
/// break, which would otherwise address another route.
///
/// The URL parser drops tabs and line breaks, so `"..\n"` would become `..`.
fn checked(segment: &str) -> Result<&str> {
    if matches!(segment, "" | "." | "..") || segment.contains(['\t', '\n', '\r']) {
        return Err(Error::InvalidInput {
            field: "path",
            message: "a path segment must not be empty, `.` or `..`, or hold a tab or line break"
                .to_string(),
        });
    }
    Ok(segment)
}

#[cfg(test)]
mod tests {
    use super::Route;
    use crate::Error;

    #[test]
    fn placeholders_are_filled_in_order() {
        let route = Route::new("/api/v1/{kind}/action/{name}", ["indexer", "check"]);

        assert_eq!(
            route.segments().ok(),
            Some(vec!["api", "v1", "indexer", "action", "check"])
        );
    }

    #[test]
    fn empty_and_dot_values_are_rejected() {
        for value in ["", ".", "..", "..\n", "\t..", ".\r.", "\n", "a\nb"] {
            let route = Route::new("/api/v1/indexer/{id}", [value]);
            let error = route.segments();

            assert!(
                matches!(error, Err(Error::InvalidInput { field: "path", .. })),
                "{value:?}: {error:?}"
            );
        }
    }

    #[test]
    fn values_that_do_not_match_the_placeholders_are_rejected() {
        for route in [
            Route::fixed("/api/v1/indexer/{id}"),
            Route::new("/api/v1/indexer", ["7"]),
        ] {
            assert!(
                matches!(
                    route.segments(),
                    Err(Error::InvalidInput { field: "path", .. })
                ),
                "{}",
                route.template
            );
        }
    }
}
