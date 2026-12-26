//! Pure domain logic for Supra HR: exact IQD money, a sandboxed formula
//! evaluator, payroll, attendance, leave and end-of-service calculations.
//! No GUI, no database, no floating point in any financial path.

pub mod attendance;
pub mod eos;
pub mod formula;
pub mod leave;
pub mod models;
pub mod money;
pub mod payroll;

pub use money::{Iqd, MoneyError, RoundingMode};
