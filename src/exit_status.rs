//! The exit codes of `ff`, decided in one place: every failure of a run is a `RunError`, and
//! `RunError::exit_status` says which kind it is.

/// Why `ff` ended, as the process exit code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExitStatus {
    Success,
    /// `ff check` found errors in the data files.
    DataErrors,
    /// Wrong usage: a bad argument, or a request that matches nothing.
    Usage,
    /// The configuration cannot be used.
    Config,
    /// Any other failure while running: reading or writing files, the editor.
    Runtime,
}

impl ExitStatus {
    pub fn code(self) -> u8 {
        match self {
            ExitStatus::Success => 0,
            ExitStatus::DataErrors => 1,
            ExitStatus::Usage => 2,
            ExitStatus::Config => 3,
            ExitStatus::Runtime => 4,
        }
    }
}
