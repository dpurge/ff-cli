use std::io::{self, ErrorKind};
use std::process::ExitCode;

use clap::Parser;
use ff_cli::cli::Cli;
use ff_cli::{Outcome, RunError};

fn main() -> ExitCode {
    let cli = Cli::parse();
    match ff_cli::run(&cli, &mut io::stdout().lock(), &mut io::stderr().lock()) {
        Ok(Outcome::Clean) => ExitCode::SUCCESS,
        Ok(Outcome::ErrorsFound) => ExitCode::from(1),
        Ok(Outcome::EditorExited(code)) => ExitCode::from(code),
        // A reader that closed the pipe (`ff list ... | head`) is a normal way to end the output.
        Err(RunError::Io(error)) if error.kind() == ErrorKind::BrokenPipe => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("ff: error: {error}");
            ExitCode::from(2)
        }
    }
}
