//! Presentation preferences used by the Prowlarr UI.
//!
//! Nullable properties treat missing values and JSON `null` alike.

use crate::models;
use serde::{Deserialize, Serialize};

#[serde_with::skip_serializing_none]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
/// Configures date, time, language, theme, and accessibility preferences.
pub struct UiConfig {
    /// Upstream `id` property.
    #[serde(default, deserialize_with = "super::id::deserialize_optional_id")]
    pub id: Option<models::UiConfigId>,
    /// Upstream `firstDayOfWeek` property.
    pub first_day_of_week: Option<i32>,
    /// Upstream `calendarWeekColumnHeader` property; missing and null both mean absent.
    pub calendar_week_column_header: Option<String>,
    /// Upstream `shortDateFormat` property; missing and null both mean absent.
    pub short_date_format: Option<String>,
    /// Upstream `longDateFormat` property; missing and null both mean absent.
    pub long_date_format: Option<String>,
    /// Upstream `timeFormat` property; missing and null both mean absent.
    pub time_format: Option<String>,
    /// Upstream `showRelativeDates` property.
    pub show_relative_dates: Option<bool>,
    /// Upstream `enableColorImpairedMode` property.
    pub enable_color_impaired_mode: Option<bool>,
    /// Upstream `uiLanguage` property; missing and null both mean absent.
    pub ui_language: Option<String>,
    /// Upstream `theme` property; missing and null both mean absent.
    pub theme: Option<String>,
    #[serde(flatten)]
    /// Keeps top-level properties this client does not model and sends them
    /// back unchanged on save. These properties are not typed API.
    pub extra: models::UnknownFields,
}
