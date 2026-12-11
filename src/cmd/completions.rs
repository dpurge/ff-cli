use std::io::{self, Write};

use crate::cli::Shell;

pub const BASH_SCRIPT: &str = include_str!("scripts/ff.bash");
pub const POWERSHELL_SCRIPT: &str = include_str!("scripts/ff.ps1");

/// Prints the completion script of `shell` and nothing else.
pub fn print_script(shell: Shell, out: &mut impl Write) -> io::Result<()> {
    let script = match shell {
        Shell::Bash => BASH_SCRIPT,
        Shell::Powershell => POWERSHELL_SCRIPT,
    };
    out.write_all(script.as_bytes())
}
