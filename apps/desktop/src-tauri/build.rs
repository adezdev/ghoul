//! Build script for the Tauri application.

use std::io::{self, Write as _};

fn main() -> io::Result<()> {
    tauri_build::build();
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        // The mock Tauri app imports Common Controls v6 in the library test binary.
        // Tauri embeds its own manifest in the application binary.
        let mut cargo = io::stdout().lock();
        writeln!(cargo, "cargo::rustc-link-arg=/MANIFEST:EMBED")?;
        writeln!(
            cargo,
            "cargo::rustc-link-arg=/MANIFESTDEPENDENCY:type='win32' name='Microsoft.Windows.Common-Controls' version='6.0.0.0' processorArchitecture='*' publicKeyToken='6595b64144ccf1df' language='*'"
        )?;
        writeln!(cargo, "cargo::rustc-link-arg-bin=ghoul=/MANIFEST:NO")?;
    }
    Ok(())
}
