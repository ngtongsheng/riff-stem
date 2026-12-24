//! The `sstem` CLI as a library: [`run`] parses arguments, runs one command through a [`Backend`] and
//! prints the agent contract (P12) through [`Io`].

pub mod backend;
mod cache_cmd;
pub mod cli;
pub mod contract;
mod doctor_cmd;
pub mod exit;
mod guided_cmd;
mod inputs;
mod interrupt;
mod models_cmd;
pub mod output;
mod progress;
mod progress_bars;
mod run_options;
mod sanitize;
mod separate_cmd;
mod settings;
mod sidecar;
mod table;
mod wizard;

use std::ffi::OsString;

use clap::Parser;
use clap::error::ErrorKind as ClapKind;
use sstem_runtime::Cache;

pub use backend::{Backend, RealBackend};
use cli::{CacheCommand, Cli, Command};
use contract::{Body, DescribeReport, ErrorInfo, ErrorKind, ErrorReport, Report, Status};
pub use output::Io;
use output::Output;

/// Runs one invocation and returns its exit code.
pub fn run(args: impl IntoIterator<Item = OsString>, io: Io<'_>, backend: &dyn Backend) -> u8 {
    let args: Vec<OsString> = args.into_iter().collect();
    let json_flag = args.iter().skip(1).any(|a| a == "--json");
    let cli = match Cli::try_parse_from(&args) {
        Ok(cli) => cli,
        Err(error) => return usage_error(Output::new(io, json_flag), &error),
    };
    let interactive = guided_cmd::interactive(io.stdin_tty, io.stdout_tty, io.stderr_tty, cli.json);
    let mut out = Output::new(io, cli.json);
    let (command_to_run, saving) = match cli.command {
        Some(command) => (command, None),
        None => match guided_cmd::ask(interactive) {
            Ok(args) => {
                let saving = args.save_as.clone();
                (Command::Separate(args), saving)
            }
            // The prompts already printed their cancel line.
            Err(e) if e.kind == ErrorKind::Cancelled => return exit::code(e.kind),
            Err(e) => return finish(&mut out, Report::new(Body::Error(ErrorReport::new(e)))),
        },
    };
    let body = command(command_to_run, backend, &mut out).unwrap_or_else(|e| {
        Body::Error(ErrorReport::new(ErrorInfo::new(
            ErrorKind::Internal,
            format!("{e:#}"),
        )))
    });
    // A separate report means the settings were saved; an error report means the run stopped before that.
    let saved = saving.filter(|_| matches!(body, Body::Separate(_)));
    let code = finish(&mut out, Report::new(body));
    if let Some(name) = saved {
        wizard::reuse_hint(&name);
    }
    code
}

fn command(command: Command, backend: &dyn Backend, out: &mut Output<'_>) -> anyhow::Result<Body> {
    Ok(match command {
        Command::Describe => Body::Describe(DescribeReport {
            status: Status::Ok,
            schema: contract::schema(),
            exit_codes: exit::table(),
        }),
        Command::Cache(action) => match Cache::from_env() {
            Ok(cache) => Body::Cache(match action {
                CacheCommand::Dir => cache_cmd::dir(&cache),
                CacheCommand::Clear => cache_cmd::clear(&cache),
            }),
            Err(e) => Body::Error(ErrorReport::new(exit::runtime_error(&e))),
        },
        Command::Separate(args) => match run_options::prepare(*args) {
            Ok(run) => Body::Separate(separate_cmd::run(run, backend, out)),
            Err(e) => Body::Error(ErrorReport::new(e)),
        },
        Command::Models(action) => match Cache::from_env() {
            Ok(cache) => Body::Models(models_cmd::run(&cache, action, &mut |event| {
                out.emit_event(&event.into());
            })),
            Err(e) => Body::Error(ErrorReport::new(exit::runtime_error(&e))),
        },
        Command::Doctor => match Cache::from_env().and_then(|cache| doctor_cmd::run(&cache)) {
            Ok(report) => Body::Doctor(report),
            Err(e) => Body::Error(ErrorReport::new(exit::runtime_error(&e))),
        },
    })
}

/// Help and version stay clap text on stdout; every other parse failure is an Input error (D4).
fn usage_error(mut out: Output<'_>, error: &clap::Error) -> u8 {
    let text = error.to_string();
    let written = if matches!(
        error.kind(),
        ClapKind::DisplayHelp | ClapKind::DisplayVersion
    ) {
        out.plain(&text).map(|()| exit::OK)
    } else if out.json_stdout() {
        let message = text
            .split("\n\n")
            .next()
            .unwrap_or_default()
            .trim()
            .trim_start_matches("error: ");
        let body = Body::Error(ErrorReport::new(ErrorInfo::new(ErrorKind::Input, message)));
        return finish(&mut out, Report::new(body));
    } else {
        out.human_error(&text)
            .map(|()| exit::code(ErrorKind::Input))
    };
    written.unwrap_or(exit::code(ErrorKind::Internal))
}

fn finish(out: &mut Output<'_>, report: Report) -> u8 {
    match out.finish(&report) {
        Ok(()) => exit::of(&report.body),
        // stdout is gone: nothing left to tell the caller but the code.
        Err(_) => exit::code(ErrorKind::Internal),
    }
}
