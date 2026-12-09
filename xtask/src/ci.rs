//! Full gate.

use anyhow::Result;

use crate::version;

pub(crate) fn run() -> Result<()> {
    let root = version::repo_root()?;
    crate::run_tool(&root, "cargo", &["fmt", "--all", "--check"], &[])?;
    crate::run_tool(
        &root,
        "cargo",
        &[
            "clippy",
            "--workspace",
            "--all-targets",
            "--",
            "-D",
            "warnings",
        ],
        &[],
    )?;
    crate::run_tool(&root, "cargo", &["test", "--workspace"], &[])?;
    crate::run_tool(
        &root,
        "cargo",
        &["doc", "--workspace", "--no-deps"],
        &[("RUSTDOCFLAGS", "-D warnings")],
    )?;
    crate::run_tool(&root, "cargo", &["deny", "check"], &[])?;
    crate::run_tool(&root, "typos", &[], &[])?;
    version::check()?;
    frontend(&root)?;
    tracing::info!("gate passed");
    Ok(())
}

fn frontend(root: &std::path::Path) -> Result<()> {
    let app = root.join("apps/desktop");
    if !app.join("package.json").exists() {
        return Ok(());
    }
    let pnpm = if cfg!(windows) { "pnpm.cmd" } else { "pnpm" };
    for script in ["lint", "check", "test", "build"] {
        crate::run_tool(&app, pnpm, &["run", script], &[])?;
    }
    Ok(())
}
