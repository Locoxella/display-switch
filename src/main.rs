//
// Copyright © 2020 Haim Gelfenbeyn
// This code is licensed under MIT license (see LICENSE.txt for details)
//
#![windows_subsystem = "windows"]

#[macro_use]
extern crate log;

use anyhow::Result;
use clap::{Parser, Subcommand};

#[cfg(target_os = "windows")]
use winapi::um::wincon::{AttachConsole, ATTACH_PARENT_PROCESS};

mod app;
mod configuration;
mod display_control;
mod input_source;
mod logging;
mod oneshot;
mod platform;
mod usb;

#[derive(Parser, Debug)]
#[command(version)]
struct Args {
    /// Print debug information
    #[arg(short, long, default_value_t = false, global = true)]
    debug: bool,

    /// Path to an alternative configuration file
    #[arg(short = 'c', long = "config")]
    config_file_path: Option<std::path::PathBuf>,

    /// Run a one-shot command and exit. Without a command, runs as a daemon watching USB events.
    #[command(subcommand)]
    command: Option<OneShotCommand>,
}

#[derive(Subcommand, Debug)]
enum OneShotCommand {
    /// List DDC/CI displays and their current input (tab-separated: name, bus, input), then exit
    List,
    /// Switch displays to the given input, then exit
    Set {
        /// Input source: a symbolic name (e.g. Hdmi1, DisplayPort1), a decimal or a 0x-prefixed hex value
        input: input_source::InputSource,

        /// Only switch displays whose name contains this text (case-insensitive), or whose bus equals it
        /// (e.g. i2c-17 on Linux). Defaults to all displays.
        #[arg(short, long)]
        monitor: Option<String>,
    },
}

/// On Windows, re-attach the console, if parent process has the console. This allows
/// to see the log output when run from the command line.
fn attach_console() {
    #[cfg(target_os = "windows")]
    unsafe {
        AttachConsole(ATTACH_PARENT_PROCESS);
    }
}

fn main() -> Result<()> {
    attach_console();
    let args = Args::parse();

    if let Some(command) = args.command {
        return oneshot::run(command, args.debug);
    }
    let app = app::App::new(args)?;
    app.run()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_no_subcommand_runs_daemon() {
        let args = Args::try_parse_from(["display_switch", "--debug", "-c", "/tmp/x.ini"]).unwrap();
        assert!(args.command.is_none());
        assert!(args.debug);
    }

    #[test]
    fn test_set_subcommand() {
        let args = Args::try_parse_from(["display_switch", "set", "hdmi2", "--monitor", "i2c-17", "-d"]).unwrap();
        match args.command {
            Some(OneShotCommand::Set { input, monitor }) => {
                assert_eq!(input.value(), 0x12);
                assert_eq!(monitor.as_deref(), Some("i2c-17"));
            }
            other => panic!("unexpected command: {:?}", other),
        }
        assert!(args.debug);
    }

    #[test]
    fn test_set_rejects_invalid_input() {
        assert!(Args::try_parse_from(["display_switch", "set", "hdmi9"]).is_err());
    }
}
