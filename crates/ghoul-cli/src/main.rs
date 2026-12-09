//! Development command line driver for the Ghoul pipeline.

#![forbid(unsafe_code)]

use std::collections::HashMap;
use std::env;
use std::io::{self, Write as _};
use std::path::PathBuf;

use anyhow::{Context, Result, bail};
use ghoul_core::launch::LaunchUri;
use ghoul_core::types::Channel;
use ghoul_deploy::install::{
    InstallOptions, InstallProgress, InstallStage, Installer, Layout, ProgressSink,
};
use ghoul_deploy::source::DeploymentSource;
use ghoul_deploy::{RobloxSource, http::Endpoints};

fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .with_target(false)
        .without_time()
        .init();

    let args: Vec<String> = env::args().skip(1).collect();
    let mut iter = args.iter();
    let Some(command) = iter.next() else {
        usage()?;
        return Ok(());
    };
    let rest: Vec<String> = iter.cloned().collect();
    match command.as_str() {
        "version" => version(&rest),
        "install" => install(&rest),
        "parse-uri" => parse_uri(&rest),
        "help" | "-h" | "--help" => usage(),
        other => bail!("unknown command `{other}`"),
    }
}

fn usage() -> Result<()> {
    let mut out = io::stdout();
    writeln!(out, "ghoul-cli <command> [options]")?;
    writeln!(out, "  version [--channel LIVE]")?;
    writeln!(
        out,
        "  install [--root DIR] [--channel LIVE] [--concurrency N] [--retries N]"
    )?;
    writeln!(out, "  parse-uri <roblox-player:...>")?;
    Ok(())
}

#[derive(Debug, Default)]
struct Flags {
    values: HashMap<String, String>,
    positional: Vec<String>,
}

impl Flags {
    fn parse(args: &[String]) -> Result<Self> {
        let mut values = HashMap::new();
        let mut positional = Vec::new();
        let mut iter = args.iter();
        while let Some(arg) = iter.next() {
            if let Some(flag) = arg.strip_prefix("--") {
                let (name, inline) = match flag.split_once('=') {
                    Some((name, value)) => (name, Some(value.to_string())),
                    None => (flag, None),
                };
                let value = match inline {
                    Some(value) => value,
                    None => iter
                        .next()
                        .with_context(|| format!("--{name} needs a value"))?
                        .clone(),
                };
                if values.insert(name.to_string(), value).is_some() {
                    bail!("--{name} is given more than once");
                }
            } else {
                positional.push(arg.clone());
            }
        }
        Ok(Self { values, positional })
    }

    fn get(&self, name: &str) -> Option<&str> {
        self.values.get(name).map(String::as_str)
    }

    fn number<T: std::str::FromStr>(&self, name: &str) -> Result<Option<T>>
    where
        T::Err: std::error::Error + Send + Sync + 'static,
    {
        self.get(name)
            .map(|value| {
                value
                    .parse::<T>()
                    .with_context(|| format!("--{name} is not a number"))
            })
            .transpose()
    }
}

fn channel(flags: &Flags) -> Result<Channel> {
    match flags.get("channel") {
        Some(name) => Ok(Channel::new(name)?),
        None => Ok(Channel::live()),
    }
}

fn source(flags: &Flags) -> Result<RobloxSource> {
    let endpoints = match (flags.get("settings-base"), flags.get("cdn-base")) {
        (None, None) => None,
        (settings, cdn) => {
            let live = Endpoints::live();
            let settings =
                settings.map_or_else(|| live.settings().to_vec(), |base| vec![base.to_string()]);
            let cdn = cdn.map_or_else(|| live.cdn().to_vec(), |base| vec![base.to_string()]);
            Some(Endpoints::custom(settings, cdn)?)
        }
    };
    match endpoints {
        Some(endpoints) => Ok(RobloxSource::with_endpoints(endpoints)?),
        None => Ok(RobloxSource::new()?),
    }
}

fn version(args: &[String]) -> Result<()> {
    let flags = Flags::parse(args)?;
    if !flags.positional.is_empty() {
        bail!("version takes no positional arguments");
    }
    let source = source(&flags)?;
    let client =
        tokio::runtime::Runtime::new()?.block_on(source.client_version(&channel(&flags)?))?;
    let mut out = io::stdout();
    writeln!(out, "{}\t{}", client.version(), client.upload())?;
    Ok(())
}

fn install(args: &[String]) -> Result<()> {
    let flags = Flags::parse(args)?;
    if !flags.positional.is_empty() {
        bail!("install takes no positional arguments");
    }
    let root = match flags.get("root") {
        Some(root) => PathBuf::from(root),
        None => default_root()?,
    };
    let options = InstallOptions {
        concurrency: flags.number::<usize>("concurrency")?.unwrap_or(4),
        retries: flags.number::<u32>("retries")?.unwrap_or(2),
        ..InstallOptions::default()
    };
    let client_channel = channel(&flags)?;
    let installer = Installer::with_options(source(&flags)?, Layout::new(&root), options);
    let reporter = CliProgress::default();
    let runtime = tokio::runtime::Runtime::new()?;
    let installation = runtime.block_on(installer.install(&client_channel, &reporter))?;
    let mut out = io::stdout();
    writeln!(
        out,
        "installed {} at {} ({} bytes)",
        installation.client().version(),
        installation.path().display(),
        installation.bytes()
    )?;
    Ok(())
}

fn parse_uri(args: &[String]) -> Result<()> {
    let flags = Flags::parse(args)?;
    let Some(text) = flags.positional.first() else {
        bail!("usage: ghoul-cli parse-uri <roblox-player:...>");
    };
    if flags.positional.len() > 1 {
        bail!("parse-uri takes one URI");
    }
    let uri = LaunchUri::parse(text)?;
    let mut out = io::stdout();
    writeln!(out, "protocol {}", uri.protocol())?;
    writeln!(out, "fields {}", uri.fields().count())?;
    writeln!(out, "launch mode {}", uri.launch_mode().unwrap_or("-"))?;
    writeln!(out, "{uri:?}")?;
    Ok(())
}

fn default_root() -> Result<PathBuf> {
    if let Some(local) = env::var_os("LOCALAPPDATA") {
        return Ok(PathBuf::from(local).join("Ghoul"));
    }
    if let Some(data) = env::var_os("XDG_DATA_HOME") {
        return Ok(PathBuf::from(data).join("ghoul"));
    }
    if let Some(home) = env::var_os("HOME") {
        return Ok(PathBuf::from(home).join(".local/share/ghoul"));
    }
    bail!("set --root because no data directory is known")
}

#[derive(Default)]
struct CliProgress {
    last_percent: std::sync::Mutex<u8>,
    last_stage: std::sync::Mutex<Option<InstallStage>>,
}

impl ProgressSink for CliProgress {
    fn update(&self, progress: &InstallProgress) {
        let stage = progress.stage();
        let changed = match self.last_stage.lock() {
            Ok(mut current) => {
                let changed = *current != Some(stage);
                *current = Some(stage);
                changed
            }
            Err(_) => false,
        };
        let percent = progress.percent();
        let step = match self.last_percent.lock() {
            Ok(mut last) => {
                if percent >= last.saturating_add(10) || stage != InstallStage::Downloading {
                    *last = percent;
                    true
                } else {
                    false
                }
            }
            Err(_) => false,
        };
        if changed || step {
            tracing::info!(
                stage = ?stage,
                percent,
                packages = format!("{}/{}", progress.packages_done(), progress.packages_total()),
                "install progress"
            );
        }
    }
}
