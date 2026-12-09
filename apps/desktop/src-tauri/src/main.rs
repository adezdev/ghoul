//! Ghoul desktop entry point.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![forbid(unsafe_code)]

use std::process::ExitCode;

fn main() -> ExitCode {
    let _logging = ghoul_desktop_lib::init_logging();
    match ghoul_desktop_lib::start() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            tracing::error!(error = ?error, "Ghoul could not start");
            ExitCode::FAILURE
        }
    }
}
