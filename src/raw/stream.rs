//! Standard stream selector.

/// One of the three standard streams, used to ask the platform about a specific
/// handle (e.g. whether it is a terminal).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stream {
    /// Standard input.
    Stdin,
    /// Standard output.
    Stdout,
    /// Standard error.
    Stderr,
}
