//! Structured backend & runtime diagnostics in `E0301`–`E0399` (CONTRIBUTING §4).

use crate::ir::Span;
use std::fmt;

pub const E_UNKNOWN_REQUIRED_ANNOTATION: &str = "E0301";
pub const E_OPEN_SYMBOL_IN_CLOSED_EXEC: &str = "E0302";
pub const E_APPROX_TO_EXACT_COERCION: &str = "E0303";
pub const E_UNKNOWN_LOWER_INTRINSIC: &str = "E0304";
pub const E_CONFLICTING_NUMERIC_ANNOTATIONS: &str = "E0305";
pub const E_NON_UNIQUE_INPLACE_MUTATION: &str = "E0306";
pub const E_UNVERIFIED_ASSUMPTION_IN_CLOSED_EXEC: &str = "E0307";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackendDiagnostic { pub code: &'static str, pub span: Span, pub message: String }

impl BackendDiagnostic {
    pub fn new(code: &'static str, span: Span, message: impl Into<String>) -> Self {
        Self { code, span, message: message.into() }
    }
}

impl fmt::Display for BackendDiagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}[file {}:{}..{}]: {}", self.code, self.span.file_id, self.span.start, self.span.end, self.message)
    }
}
