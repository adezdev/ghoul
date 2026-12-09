//! Ghoul desktop entry point.
#![cfg_attr(windows, windows_subsystem = "windows")]
#![forbid(unsafe_code)]

use std::process::ExitCode;

fn main() -> ExitCode {
    match ghoul_desktop_lib::start() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            tracing::error!(error = ?error, "Ghoul could not start");
            ghoul_platform::error_dialog("Ghoul", &format!("{error:#}"));
            ExitCode::FAILURE
        }
    }
}
