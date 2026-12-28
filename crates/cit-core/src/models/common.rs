use serde::{Deserialize, Serialize};

/// A generic label/value pair (metrics, profile fields, ...).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Metric {
    pub label: String,
    pub value: String,
}

/// A generic "label: value" pair.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct StrPair {
    pub label: String,
    pub value: String,
}

/// A hyperlink extracted from a page.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Link {
    pub text: String,
    pub href: String,
}

/// A generic page rendered as plain text (used for pages whose full layout is
/// not modelled yet, e.g. the result page when it becomes available).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct GenericPage {
    pub title: String,
    pub excerpt: String,
}
