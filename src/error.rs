//! Typed errors for the temporal core.

use core::fmt;

/// Failure modes of the clock, bus, commitment engine, and registry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// A required field is missing or a numeric argument is out of range.
    InvalidParams(String),
    /// The acting agent does not own the commitment.
    Unauthorized,
    /// The named commitment or agent is absent.
    NotFound,
    /// The commitment is already terminal, or the requested status is not a
    /// legal successor of the current status.
    IllegalTransition {
        /// Status before the refused call.
        from: &'static str,
        /// Status the caller asked for.
        to: &'static str,
    },
    /// The process clock could not be read.
    Clock(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::InvalidParams(msg) => write!(f, "invalid params: {msg}"),
            Error::Unauthorized => f.write_str("unauthorized"),
            Error::NotFound => f.write_str("not found"),
            Error::IllegalTransition { from, to } => {
                write!(f, "illegal transition from {from} to {to}")
            }
            Error::Clock(msg) => write!(f, "clock: {msg}"),
        }
    }
}

impl std::error::Error for Error {}
