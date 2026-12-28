//! CLI entry point. S1-C implements `serve` and `version`; file-oriented
//! commands (`build`, `verify`, `inspect`) land with the S1-B/S4 work.

use std::path::PathBuf;

use clap::{Args, Parser, Subcommand};
use tantivy_search::server::{self, config::Config};

#[derive(Debug, Parser)]
#[command(
    name = "tantivy-search",
    version,
    about = "Tantivy-based substring search engine"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Start the HTTP service.
    Serve(ServeArgs),
    /// Print build and contract versions.
    Version,
}

#[derive(Debug, Args)]
struct ServeArgs {
    /// Optional TOML config file. CLI/env values override it.
    #[arg(long, env = "TANTIVY_SEARCH_CONFIG")]
    config: Option<PathBuf>,
    #[arg(long, env = "TANTIVY_SEARCH_BIND")]
    bind: Option<String>,
    #[arg(long, env = "TANTIVY_SEARCH_DATA_DIR")]
    data_dir: Option<PathBuf>,
    #[arg(long, env = "TANTIVY_SEARCH_LOG")]
    log_filter: Option<String>,
    /// Tokio worker threads. Keep at 1 on the 1 vCPU target unless measured.
    #[arg(long, env = "TANTIVY_SEARCH_WORKER_THREADS")]
    worker_threads: Option<usize>,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let cli = Cli::parse();
    match cli.command {
        Command::Version => {
            let build = server::BuildInfo::current();
            println!(
                "engine={} api={} profile={} normalizer={} tantivy={}",
                build.engine_version,
                build.api_version,
                build.profile_id,
                build.normalizer_version,
                build.tantivy_version,
            );
            Ok(())
        }
        Command::Serve(args) => {
            let config = Config::resolve(
                args.config.as_deref(),
                args.bind,
                args.data_dir,
                args.log_filter,
                args.worker_threads,
            )?;
            init_tracing(&config.log_filter);
            let runtime = tokio::runtime::Builder::new_multi_thread()
                .worker_threads(config.worker_threads)
                .enable_all()
                .build()?;
            runtime.block_on(server::serve(config))
        }
    }
}

fn init_tracing(filter: &str) {
    let filter = tracing_subscriber::EnvFilter::try_new(filter)
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info"));
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(false)
        .init();
}
