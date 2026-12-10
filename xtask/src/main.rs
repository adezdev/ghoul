//! Repository automation for Ghoul.

#![forbid(unsafe_code)]

use std::path::Path;
use std::process::{Command, Stdio};

use anyhow::{Context, Result, bail};

mod build;
mod ci;
mod commit;
mod release;
mod tags;
mod version;

fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .with_target(false)
        .without_time()
        .init();

    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.split_first() {
        None => {
            help();
            Ok(())
        }
        Some((command, rest)) => match command.as_str() {
            "ci" => ci::run(),
            "build" => build::run(rest),
            "check" => version::check(),
            "setup" => setup(),
            "release" => release::run(rest),
            "hook" => hook(rest),
            "help" | "--help" | "-h" => {
                help();
                Ok(())
            }
            other => bail!("unknown command `{other}`; run `cargo xtask help`"),
        },
    }
}

fn help() {
    tracing::info!("usage: cargo xtask <command>");
    tracing::info!("  ci        run the full gate");
    tracing::info!("  build     build desktop artifacts: --profile debug|release|all");
    tracing::info!("  check     check version locations, lockfile, changelog and release tags");
    tracing::info!("  release   cut a local release; optional --level auto|patch|minor|major");
    tracing::info!("  setup     set core.hooksPath to .githooks");
    tracing::info!("  hook      run a git hook check");
}

fn setup() -> Result<()> {
    let root = version::repo_root()?;
    run_tool(
        &root,
        "git",
        &["config", "core.hooksPath", ".githooks"],
        &[],
    )?;
    tracing::info!("core.hooksPath set to .githooks");
    Ok(())
}

fn hook(args: &[String]) -> Result<()> {
    match args.first().map(String::as_str) {
        Some("commit-msg") => {
            let path = args
                .get(1)
                .context("usage: cargo xtask hook commit-msg <message file>")?;
            let message = std::fs::read_to_string(path)
                .with_context(|| format!("read commit message {path}"))?;
            if let Err(problem) = commit::validate(&message) {
                bail!("commit message rejected: {problem}");
            }
            Ok(())
        }
        _ => bail!("usage: cargo xtask hook commit-msg <message file>"),
    }
}

fn run_tool(root: &Path, program: &str, args: &[&str], envs: &[(&str, &str)]) -> Result<()> {
    tracing::info!("{} {}", program, args.join(" "));
    let mut command = Command::new(program);
    command.args(args).current_dir(root);
    for (key, value) in envs {
        command.env(key, value);
    }
    let status = command.status().with_context(|| format!("run {program}"))?;
    if !status.success() {
        bail!("{program} {} failed", args.join(" "));
    }
    Ok(())
}

fn run_quiet(root: &Path, program: &str, args: &[&str]) -> Result<()> {
    let status = Command::new(program)
        .args(args)
        .current_dir(root)
        .stdout(Stdio::null())
        .status()
        .with_context(|| format!("run {program}"))?;
    if !status.success() {
        bail!("{program} {} failed", args.join(" "));
    }
    Ok(())
}

fn git_succeeds(root: &Path, args: &[&str]) -> Result<bool> {
    let status = Command::new("git")
        .args(args)
        .current_dir(root)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .context("run git")?;
    Ok(status.success())
}

fn git_output(root: &Path, args: &[&str]) -> Result<String> {
    let output = Command::new("git")
        .args(args)
        .current_dir(root)
        .output()
        .context("run git")?;
    if !output.status.success() {
        bail!(
            "git {} failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&output.stderr).trim()
        );
    }
    String::from_utf8(output.stdout).context("git output is not UTF-8")
}
