use thiserror::Error;

/// Domain errors returned by `supra-core` calculations and validators.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum CoreError {
    #[error("arithmetic overflow during monetary calculation: {context}")]
    Overflow { context: &'static str },

    #[error("division by zero during calculation: {context}")]
    DivisionByZero { context: &'static str },

    #[error("invalid cash rounding unit {unit}; expected a positive value")]
    InvalidRoundingUnit { unit: i64 },

    #[error("formula syntax error: {0}")]
    FormulaSyntax(String),

    #[error("formula evaluation error: {0}")]
    FormulaEval(String),

    #[error("validation error on field '{field}': {message}")]
    Validation {
        field: &'static str,
        message: String,
    },

    #[error("invalid state transition from '{from}' to '{to}'")]
    InvalidStateTransition { from: String, to: String },
}
