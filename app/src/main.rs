use crate::commands::EtchCommand;
use crate::config::{Commands, GlobalArgs};

use etch_lib::contexts::Contexts;
use etch_lib::contexts::build_contexts;
use etch_lib::manifests;

use clap::Parser;
use tracing::error;
use tracing_subscriber::{Layer, Registry, filter::LevelFilter, layer::SubscriberExt};

mod commands;
mod config;
use config::Config;

#[derive(Debug)]
pub struct Runtime {
    pub(crate) args: GlobalArgs,
    pub(crate) config: Config,
    pub(crate) contexts: Contexts,
}

pub(crate) fn execute(runtime: Runtime) -> anyhow::Result<()> {
    match &runtime.args.command {
        Commands::Apply(apply) => apply.execute(&runtime),
        Commands::Status(apply) => apply.status(&runtime),
        Commands::Version(version) => version.execute(&runtime),
        Commands::Contexts(contexts) => contexts.execute(&runtime),
        Commands::GenCompletions(gen_completions) => gen_completions.execute(&runtime),
        Commands::Update(update) => update.execute(&runtime),
        Commands::Plugin(plugin) => plugin.execute(&runtime),
        Commands::HelpAll(h) => h.execute(&runtime),
        Commands::Doctor(d) => d.execute(&runtime),
        Commands::History(h) => h.execute(&runtime),
        Commands::Rollback(r) => r.execute(&runtime),
    }
}

fn configure_tracing(args: &GlobalArgs) {
    let stdout_level = match args.verbose {
        0 => LevelFilter::INFO,
        1 => LevelFilter::DEBUG,
        _ => LevelFilter::TRACE,
    };

    // Per-layer filter on fmt keeps stdout at the requested verbosity without
    // propagating that filter globally. journald receives all levels (TRACE+)
    // independently via PLF (per-layer filtering) in tracing-subscriber 0.3.
    let fmt_layer = tracing_subscriber::fmt::layer()
        .with_ansi(!args.no_color)
        .with_target(false)
        .without_time()
        .with_filter(stdout_level);

    #[cfg(target_os = "linux")]
    if let Ok(journald_layer) = tracing_journald::layer() {
        tracing::subscriber::set_global_default(
            Registry::default().with(fmt_layer).with(journald_layer),
        )
        .expect("Unable to set a global subscriber");
        return;
    }

    tracing::subscriber::set_global_default(Registry::default().with(fmt_layer))
        .expect("Unable to set a global subscriber");
}

fn main() -> anyhow::Result<()> {
    let args = GlobalArgs::parse();
    configure_tracing(&args);

    let config = match config::load_config(&args) {
        Ok(config) => config,
        Err(error) => {
            error!("{}", error.to_string());
            panic!();
        }
    };

    if !config.disable_update_check {
        check_for_updates(args.no_color);
    }

    // Run Context Providers
    let contexts = build_contexts(&config);
    let runtime = Runtime {
        args,
        config,
        contexts,
    };

    execute(runtime)?;

    Ok(())
}

/// The GitHub repository that publishes releases.
const RELEASE_REPO: &str = "brujack/etch-cli";

fn check_for_updates(no_color: bool) {
    use colored::control;
    use update_informer::{Check, registry};

    if no_color {
        control::set_override(false);
    }

    let current = env!("CARGO_PKG_VERSION");
    let informer = update_informer::new(registry::GitHub, RELEASE_REPO, current);

    // stderr, so the notice never lands in redirected or parsed stdout:
    // `gen-completions` scripts and `--json` output.
    if let Some(latest) = informer.check_version().ok().flatten() {
        eprintln!("\n{}", update_notice(current, &latest.to_string()));
    }
}

/// Text shown when a newer release exists. `latest` is the release tag, `v` included.
///
/// It links to the release and its verification steps, and gives no command to run.
fn update_notice(current: &str, latest: &str) -> String {
    use colored::*;

    format!(
        "A new version of {name} is available: v{current} -> {latest}\nRelease: {release}\nVerify the download: {verify}",
        name = env!("CARGO_PKG_NAME").italic().cyan(),
        latest = latest.green(),
        release = format!("https://github.com/{RELEASE_REPO}/releases/tag/{latest}").blue(),
        verify = format!("https://github.com/{RELEASE_REPO}#verifying-releases").blue(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn update_notice_links_to_the_release_and_gives_no_command() {
        let notice = strip_ansi_escapes::strip_str(update_notice("0.14.0", "v0.15.0"));

        assert_eq!(
            notice,
            "A new version of etch-cli is available: v0.14.0 -> v0.15.0\n\
             Release: https://github.com/brujack/etch-cli/releases/tag/v0.15.0\n\
             Verify the download: https://github.com/brujack/etch-cli#verifying-releases"
        );
    }
}
