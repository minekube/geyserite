//! Runs Geyser on its own.
//!
//! Ported from: `GeyserStandaloneBootstrap.main` and `onGeyserEnable`, without the GUI.

mod allocator;
mod arguments;
mod bootstrap;
mod console;
mod geyser_standalone_logger;
mod log_file;
mod oom_score;
mod printing;
mod profiling;

use std::panic::AssertUnwindSafe;
use std::path::Path;
use std::process::ExitCode;
use std::sync::Arc;

use geyserite_core::text::GeyserLocale;
use geyserite_core::util::build_data::{self, BuildData};
use geyserite_core::{Geyser, GeyserBootstrap};
use tokio::sync::Notify;
use tracing::error;

use arguments::{Arguments, Exit};
use bootstrap::GeyserStandaloneBootstrap;
use console::TerminalState;
use geyser_standalone_logger::GeyserStandaloneLogger;

fn main() -> ExitCode {
    build_data::set(BuildData {
        branch: env!("GEYSERITE_BRANCH"),
        commit: env!("GEYSERITE_COMMIT"),
        build_number: env!("GEYSERITE_BUILD_NUMBER"),
    });
    // Without a folder for files, as this may only answer a question
    GeyserLocale::init(Path::new("languages"), None);
    let arguments = match Arguments::parse(std::env::args_os().skip(1)) {
        Ok(arguments) => arguments,
        Err(Exit::Asked(answer)) => {
            println!("{answer}");
            return ExitCode::SUCCESS;
        }
        Err(Exit::Wrong(reason)) => {
            eprintln!("{reason}");
            return ExitCode::from(2);
        }
    };
    if arguments.health {
        return check_health(&arguments);
    }
    let folder = bootstrap::folder(&arguments.config);
    let logger = match GeyserStandaloneLogger::install(&folder) {
        Ok(logger) => logger,
        Err(error) => {
            eprintln!("Could not start: {error}");
            return ExitCode::FAILURE;
        }
    };
    GeyserLocale::init(&folder.join("languages"), Some(&folder));
    oom_score::apply();

    let terminal = TerminalState::save();
    let runtime = match tokio::runtime::Runtime::new() {
        Ok(runtime) => runtime,
        Err(error) => {
            error!("Could not start: {error}");
            logger.finish();
            return ExitCode::FAILURE;
        }
    };
    // After a panic, the runtime would wait for tasks that never end
    let result = std::panic::catch_unwind(AssertUnwindSafe(|| runtime.block_on(run(&arguments, logger.clone()))))
        .unwrap_or_else(|_| Err(anyhow::anyhow!("Geyserite ended, as it panicked.")));
    if let Err(error) = &result {
        error!("{error:#}");
    }
    logger.finish();
    terminal.restore();
    // Without waiting for tasks, such as one that still downloads something
    std::process::exit(result.is_err().into())
}

/// Nothing of it is logged, as the log belongs to the one that runs.
fn check_health(arguments: &Arguments) -> ExitCode {
    let checked = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(anyhow::Error::from).and_then(
        |runtime| {
            let config = bootstrap::config_loader(arguments).load_without_saving()?;
            runtime.block_on(geyserite_core::network::health::check(&config))
        },
    );
    match checked {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error:#}");
            ExitCode::FAILURE
        }
    }
}

/// Returns once Geyser has stopped.
async fn run(arguments: &Arguments, logger: GeyserStandaloneLogger) -> anyhow::Result<()> {
    if let Some(file) = &arguments.downstream_lifecycle_diagnostic {
        geyserite_core::configure_downstream_lifecycle_diagnostic(file)?;
    }
    let stop = Arc::new(Notify::new());
    let bootstrap = GeyserStandaloneBootstrap::new(arguments, logger.clone(), stop.clone());
    let config = bootstrap.load_config()?;
    bootstrap.set_debug(config.debug_mode, config.advanced.bedrock.nethernet_debug);
    let profiles = bootstrap.config_folder().join("profiles");
    let geyser = Geyser::load(Box::new(bootstrap), config);

    let (signals, log) = (stop.clone(), logger.clone());
    tokio::spawn(async move {
        // The first one stops Geyser, another one doesn't wait for that
        let mut stopping = false;
        while signal().await.is_ok() {
            if stopping {
                log.finish();
                std::process::exit(1);
            }
            stopping = true;
            signals.notify_one();
        }
    });

    let started = tokio::select! {
        started = geyser.start() => started,
        () = stop.notified() => {
            stop.notify_one();
            Ok(())
        }
    };
    if started.is_ok() {
        let stopped = stop.clone();
        console::start(geyser, logger, move || stopped.notify_one());
        profiling::serve_if_wanted(profiles).await;
        allocator::release_freed_memory();
        stop.notified().await;
    }
    geyser.shutdown().await;
    started?;
    anyhow::ensure!(!geyser.has_lost_a_listener(), "Geyserite ended, as nobody could join anymore. Please start it again.");
    Ok(())
}

/// Waits until somebody asks the program to stop.
async fn signal() -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{signal, SignalKind};
        let mut terminate = signal(SignalKind::terminate())?;
        tokio::select! {
            interrupted = tokio::signal::ctrl_c() => interrupted,
            _ = terminate.recv() => Ok(()),
        }
    }
    #[cfg(not(unix))]
    tokio::signal::ctrl_c().await
}
