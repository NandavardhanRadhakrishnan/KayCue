//! Source positions and the errors reported against them.

use std::fmt;

/// A half-open range of UTF-8 byte offsets into the query text.
///
/// Languages that index strings by UTF-16 unit, such as Java and JavaScript,
/// can convert with [`crate::utf16_offset`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Span {
    /// Offset of the first byte.
    pub start: usize,
    /// Offset just past the last byte.
    pub end: usize,
}

impl Span {
    pub(crate) fn new(start: usize, end: usize) -> Self {
        Span { start, end }
    }

    pub(crate) fn to(self, other: Span) -> Span {
        Span::new(self.start, other.end.max(self.end))
    }
}

/// The category of a [`Diagnostic`], for applications that react to errors in code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum DiagnosticCode {
    /// The text is not well-formed KQL.
    Syntax,
    /// The table does not exist, or the policy does not allow it.
    UnknownTable,
    /// The column does not exist at this point in the query, or it is hidden.
    UnknownColumn,
    /// No KQL function has this name.
    UnknownFunction,
    /// No KQL tabular operator has this name.
    UnknownOperator,
    /// This is valid KQL that KayCue does not support.
    Unsupported,
    /// An expression has the wrong type.
    TypeMismatch,
    /// An output column name is duplicated or not allowed.
    InvalidName,
    /// A literal or argument is out of range.
    InvalidValue,
    /// The query exceeds one of KayCue's size limits.
    LimitExceeded,
}

impl DiagnosticCode {
    /// A stable identifier, suitable for sending to a frontend.
    pub fn as_str(self) -> &'static str {
        match self {
            DiagnosticCode::Syntax => "syntax",
            DiagnosticCode::UnknownTable => "unknown_table",
            DiagnosticCode::UnknownColumn => "unknown_column",
            DiagnosticCode::UnknownFunction => "unknown_function",
            DiagnosticCode::UnknownOperator => "unknown_operator",
            DiagnosticCode::Unsupported => "unsupported",
            DiagnosticCode::TypeMismatch => "type_mismatch",
            DiagnosticCode::InvalidName => "invalid_name",
            DiagnosticCode::InvalidValue => "invalid_value",
            DiagnosticCode::LimitExceeded => "limit_exceeded",
        }
    }
}

/// One error in a query.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    /// The category of the error.
    pub code: DiagnosticCode,
    /// An explanation written for the person who wrote the query.
    pub message: String,
    /// The part of the query that is wrong.
    pub span: Span,
}

impl Diagnostic {
    pub(crate) fn new(code: DiagnosticCode, span: Span, message: impl Into<String>) -> Self {
        Diagnostic { code, message: message.into(), span }
    }
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}..{} {}: {}", self.span.start, self.span.end, self.code.as_str(), self.message)
    }
}
