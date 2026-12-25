//! The scalar types and values shared by every stage.

use std::fmt;

/// A KQL scalar type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScalarType {
    /// `true`, `false`, or null.
    Bool,
    /// A signed 64-bit integer.
    Long,
    /// A 64-bit floating-point number.
    Real,
    /// Unicode text.
    String,
    /// An instant in UTC, with microsecond precision.
    DateTime,
    /// A duration. Results carry it as a whole number of microseconds.
    Timespan,
}

impl ScalarType {
    /// The type's name in KQL.
    pub fn as_str(self) -> &'static str {
        match self {
            ScalarType::Bool => "bool",
            ScalarType::Long => "long",
            ScalarType::Real => "real",
            ScalarType::String => "string",
            ScalarType::DateTime => "datetime",
            ScalarType::Timespan => "timespan",
        }
    }

    pub(crate) fn is_numeric(self) -> bool {
        matches!(self, ScalarType::Long | ScalarType::Real)
    }
}

impl fmt::Display for ScalarType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A value that the application binds to a query, or supplies in a row filter.
///
/// Dates are bound as [`Value::String`], and the generated SQL converts them, so
/// that every database driver can bind every value.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    /// A Boolean.
    Bool(bool),
    /// A signed 64-bit integer.
    Long(i64),
    /// A 64-bit floating-point number.
    Real(f64),
    /// Text.
    String(String),
}

impl From<bool> for Value {
    fn from(v: bool) -> Self {
        Value::Bool(v)
    }
}
impl From<i64> for Value {
    fn from(v: i64) -> Self {
        Value::Long(v)
    }
}
impl From<f64> for Value {
    fn from(v: f64) -> Self {
        Value::Real(v)
    }
}
impl From<&str> for Value {
    fn from(v: &str) -> Self {
        Value::String(v.to_owned())
    }
}
impl From<String> for Value {
    fn from(v: String) -> Self {
        Value::String(v)
    }
}
