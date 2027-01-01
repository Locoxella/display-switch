//
// Copyright © 2020 Haim Gelfenbeyn
// This code is licensed under MIT license (see LICENSE.txt for details)
//

//! One-shot commands: perform a single action and exit, for use from scripts and automation tools.

use anyhow::{anyhow, Context, Result};

use crate::{display_control, logging, OneShotCommand};

pub fn run(command: OneShotCommand, debug: bool) -> Result<()> {
    logging::init_stderr_logging(debug).context("failed to initialize logging")?;
    match command {
        OneShotCommand::List => list(),
        OneShotCommand::Set { input, monitor } => {
            let count = display_control::set_input(monitor.as_deref(), input)?;
            debug!("{} display(s) processed", count);
            Ok(())
        }
    }
}

fn list() -> Result<()> {
    let displays = display_control::list_displays();
    if displays.is_empty() {
        return Err(anyhow!("did not detect any DDC-compatible displays"));
    }
    for display in displays {
        let input = match display.input {
            Ok(input) => input.to_string(),
            Err(err) => {
                debug!("Failed to get current input for display '{}': {:?}", display.name, err);
                "unknown".to_string()
            }
        };
        println!("{}\t{}\t{}", display.name, display.bus.as_deref().unwrap_or("-"), input);
    }
    Ok(())
}
