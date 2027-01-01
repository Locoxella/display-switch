//
// Copyright © 2020 Haim Gelfenbeyn
// This code is licensed under MIT license (see LICENSE.txt for details)
//
use crate::configuration::{Configuration, SwitchDirection};
use crate::input_source::InputSource;

use anyhow::{anyhow, Error, Result};
#[cfg(target_os = "linux")]
use ddc_hi::Handle;
use ddc_hi::{Ddc, Display};

#[cfg(target_os = "linux")]
use std::collections::HashMap;
use std::collections::HashSet;
use std::process::{Command, Stdio};
use std::{thread, time};

#[cfg(target_os = "linux")]
use std::ffi::OsStr;
#[cfg(target_os = "linux")]
use std::os::unix::fs::MetadataExt;
#[cfg(target_os = "linux")]
use std::sync::{Mutex, OnceLock};
#[cfg(target_os = "linux")]
use udev::DeviceType::CharacterDevice;

/// VCP feature code for input select
const INPUT_SELECT: u8 = 0x60;
const RETRY_DELAY_MS: u64 = 3000;
const GET_CURRENT_INPUT_RETRY_ATTEMPTS: usize = 5;
const GET_CURRENT_INPUT_RETRY_DELAY_MS: u64 = 100;

/// Minimal DDC/CI operations needed by display-switch. Abstracted so that the switching logic
/// can be unit-tested without hardware.
pub trait DdcDisplay {
    /// Human-readable monitor identifier, matched against `monitor_id` in the configuration.
    fn id(&self) -> String;
    /// OS-level bus identifier, if known (e.g. `i2c-17` on Linux).
    fn bus(&self) -> Option<String>;
    fn get_input(&mut self) -> Result<u16>;
    fn set_input(&mut self, value: u16) -> Result<()>;
}

impl DdcDisplay for Display {
    fn id(&self) -> String {
        // Different OSes populate different fields of ddc-hi-rs info structure differently. Create
        // a synthetic "display_name" that makes sense on each OS
        #[cfg(target_os = "linux")]
        let display_id = [
            &self.info.manufacturer_id,
            &self.info.model_name,
            &self.info.serial_number,
        ]
        .into_iter()
        .flatten()
        .map(|s| s.as_str())
        .collect::<Vec<&str>>()
        .join(" ");
        #[cfg(not(target_os = "linux"))]
        let display_id = self.info.id.clone();
        display_id
    }

    fn bus(&self) -> Option<String> {
        if cfg!(target_os = "linux") {
            self.info.id.parse::<u64>().ok().map(i2c_bus_name)
        } else {
            None
        }
    }

    fn get_input(&mut self) -> Result<u16> {
        let retry_delay = time::Duration::from_millis(GET_CURRENT_INPUT_RETRY_DELAY_MS);
        let mut attempt = 1;
        loop {
            match self.handle.get_vcp_feature(INPUT_SELECT) {
                // Some VDUs don't zero the SNC high-byte like input source (0x60).
                Ok(value) => return Ok(value.sl as u16),
                Err(err) if attempt >= GET_CURRENT_INPUT_RETRY_ATTEMPTS => return Err(anyhow!("{:?}", err)),
                Err(err) => {
                    debug!(
                        "Failed to get current input for display '{}' on attempt {}/{}: {:?}",
                        self.id(),
                        attempt,
                        GET_CURRENT_INPUT_RETRY_ATTEMPTS,
                        err
                    );
                    thread::sleep(retry_delay);
                    attempt += 1;
                }
            }
        }
    }

    fn set_input(&mut self, value: u16) -> Result<()> {
        self.handle
            .set_vcp_feature(INPUT_SELECT, value)
            .map_err(|err| anyhow!("{:?}", err))
    }
}

/// On Linux, ddc-hi reports the i2c device number (`st_rdev`) as the display id.
fn i2c_bus_name(rdev: u64) -> String {
    let minor = (rdev & 0xff) | ((rdev >> 12) & 0xfff00);
    format!("i2c-{}", minor)
}

fn display_name(display_id: &str, index: Option<usize>) -> String {
    if let Some(index) = index {
        format!("'{} #{}'", display_id, index)
    } else {
        format!("'{}'", display_id)
    }
}

/// Returns display names, disambiguated with a 1-based index if some of them are not unique.
fn display_names<D: DdcDisplay>(displays: &[D]) -> Vec<String> {
    let mut hash = HashSet::new();
    let unique_names = displays.iter().all(|display| hash.insert(display.id()));
    displays
        .iter()
        .enumerate()
        .map(|(index, display)| display_name(&display.id(), if unique_names { None } else { Some(index + 1) }))
        .collect()
}

#[derive(Debug, PartialEq)]
enum SwitchOutcome {
    AlreadySet,
    Switched,
}

fn try_switch_display<D: DdcDisplay>(
    display: &mut D,
    display_name: &str,
    input: InputSource,
    force_switch: bool,
) -> Result<SwitchOutcome> {
    // Some monitors report a stale input source when queried over a connection that is not
    // currently being displayed, which makes this check skip switches that are in fact needed.
    // "force_switch" writes unconditionally instead.
    if !force_switch {
        match display.get_input() {
            Ok(raw_source) => {
                if raw_source & 0xff == input.value() {
                    info!("Display {} is already set to {}", display_name, input);
                    return Ok(SwitchOutcome::AlreadySet);
                }
            }
            Err(err) => {
                warn!("Failed to get current input for display {}: {:?}", display_name, err);
            }
        }
    }
    debug!("Setting display {} to {}", display_name, input);
    match display.set_input(input.value()) {
        Ok(_) => {
            info!("Display {} set to {}", display_name, input);
            Ok(SwitchOutcome::Switched)
        }
        Err(err) => {
            error!("Failed to set display {} to {} ({:?})", display_name, input, err);
            Err(anyhow!(
                "failed to set display {} to {}: {:?}",
                display_name,
                input,
                err
            ))
        }
    }
}

#[cfg(target_os = "linux")]
fn display_connector_name(display: &Display) -> Option<String> {
    let Handle::I2cDevice(i2c) = &display.handle;
    let file = i2c.inner_ref().inner_ref();
    let devnum = file.metadata().ok()?.rdev();

    let context = udev::Context::new().ok()?;
    let mut device = context.device_from_devnum(CharacterDevice, devnum).ok()?;

    loop {
        if device.subsystem() == Some(OsStr::new("drm")) {
            let name = device.sysname().to_str()?;
            if name.starts_with("card") && name.contains('-') {
                return Some(name.to_owned());
            }
        }

        device = device.parent()?;
    }
}

#[cfg(target_os = "linux")]
fn is_laptop_connector_name(name: &str) -> bool {
    name.contains("-eDP-") || name.contains("-LVDS-")
}

#[cfg(target_os = "linux")]
fn filtered_displays() -> Vec<Display> {
    static SKIPPED_DISPLAYS: OnceLock<Mutex<HashMap<String, bool>>> = OnceLock::new();
    let mut skipped_displays = SKIPPED_DISPLAYS
        .get_or_init(|| Mutex::new(HashMap::new()))
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());

    let mut displays = Vec::new();
    for display in Display::enumerate() {
        let display_id = display.info.id.clone();
        if let Some(was_skipped) = skipped_displays.get(&display_id).copied() {
            if !was_skipped {
                displays.push(display);
            }
            continue;
        }

        let connector = display_connector_name(&display);
        let is_skipped = connector.as_deref().is_some_and(is_laptop_connector_name);
        skipped_displays.insert(display_id, is_skipped);
        if !is_skipped {
            displays.push(display);
            continue;
        }

        info!(
            "Skipping built-in laptop display {} on connector '{}'",
            display_name(&display.id(), None),
            connector.unwrap(),
        );
    }

    displays
}

#[cfg(not(target_os = "linux"))]
fn filtered_displays() -> Vec<Display> {
    Display::enumerate()
}

fn displays() -> Vec<Display> {
    let displays = filtered_displays();
    if !displays.is_empty() {
        return displays;
    }

    // Under some conditions, such as when using a KVM, it's possible for the USB connection/disconnection events to
    // occur before the display(s) become available. We retry once after a bit of a delay in order to be more
    // forgiving with regard to timing.
    let delay_duration = time::Duration::from_millis(RETRY_DELAY_MS);
    warn!(
        "Did not detect any DDC-compatible displays. Retrying after {} second(s)...",
        delay_duration.as_secs()
    );
    thread::sleep(delay_duration);
    filtered_displays()
}

pub fn log_current_source() {
    let mut displays = displays();
    if displays.is_empty() {
        error!("Did not detect any DDC-compatible displays!");
        return;
    }
    let names = display_names(&displays);
    for (display, display_name) in displays.iter_mut().zip(names) {
        match display.get_input() {
            Ok(raw_source) => {
                let source = InputSource::from(raw_source);
                info!("Display {} is currently set to {}", display_name, source);
            }
            Err(err) => {
                error!("Failed to get current input for display {}: {:?}", display_name, err);
            }
        }
    }
}

pub fn switch(config: &Configuration, switch_direction: SwitchDirection) {
    // Sleeping before enumerating (rather than just before writing) is deliberate: it also gives
    // the OS a chance to finish re-enumerating displays after the topology change.
    let switch_delay = config.switch_delay();
    if !switch_delay.is_zero() {
        debug!("Waiting {:?} before switching displays", switch_delay);
        thread::sleep(switch_delay);
    }

    let mut displays = displays();
    if displays.is_empty() {
        error!("Did not detect any DDC-compatible displays!");
        return;
    }
    switch_displays(&mut displays, config, switch_direction, run_command);
}

fn switch_displays<D: DdcDisplay>(
    displays: &mut [D],
    config: &Configuration,
    switch_direction: SwitchDirection,
    run_command: impl Fn(&str),
) {
    let names = display_names(displays);
    for (display, display_name) in displays.iter_mut().zip(names) {
        let input_sources = config.configuration_for_monitor(&display_name);
        debug!("Input sources found for display {}: {:?}", display_name, input_sources);
        if let Some(input) = input_sources.source(switch_direction) {
            // Errors are already logged; the daemon keeps going with the remaining displays.
            let _ = try_switch_display(display, &display_name, input, config.force_switch());
        } else {
            info!(
                "Display {} is not configured to switch on USB {}",
                display_name, switch_direction
            );
        }
        if let Some(execute_command) = input_sources.execute_command(switch_direction) {
            run_command(execute_command)
        }
    }
    if let Some(execute_command) = config.default_input_sources.execute_command(switch_direction) {
        run_command(execute_command)
    }
}

/// Current state of a display, as reported by [`list_displays`].
#[derive(Debug)]
pub struct DisplayStatus {
    pub name: String,
    pub bus: Option<String>,
    pub input: Result<InputSource>,
}

/// One-shot: enumerate displays and read their current input source.
pub fn list_displays() -> Vec<DisplayStatus> {
    display_statuses(&mut displays())
}

fn display_statuses<D: DdcDisplay>(displays: &mut [D]) -> Vec<DisplayStatus> {
    let names = display_names(displays);
    displays
        .iter_mut()
        .zip(names)
        .map(|(display, name)| DisplayStatus {
            name: name.trim_matches('\'').to_string(),
            bus: display.bus(),
            input: display.get_input().map(InputSource::from),
        })
        .collect()
}

/// Whether a display matches a user-provided selector: either a case-insensitive substring of its
/// name (same semantics as `monitor_id` in the configuration), or its exact bus name (e.g. `i2c-17`).
fn matches_selector(display_name: &str, bus: Option<&str>, selector: &str) -> bool {
    let selector = selector.to_lowercase();
    bus.is_some_and(|bus| bus.to_lowercase() == selector) || display_name.to_lowercase().contains(&selector)
}

/// One-shot: switch all displays matching `selector` (or all displays, if `None`) to `input`.
/// Returns the number of displays that matched. Fails if no display matched or any switch failed.
pub fn set_input(selector: Option<&str>, input: InputSource) -> Result<usize> {
    let mut displays = displays();
    if displays.is_empty() {
        return Err(anyhow!("did not detect any DDC-compatible displays"));
    }
    set_input_on(&mut displays, selector, input)
}

fn set_input_on<D: DdcDisplay>(displays: &mut [D], selector: Option<&str>, input: InputSource) -> Result<usize> {
    let names = display_names(displays);
    let mut matched = 0;
    let mut failures = Vec::new();
    for (display, display_name) in displays.iter_mut().zip(names) {
        if let Some(selector) = selector {
            if !matches_selector(&display_name, display.bus().as_deref(), selector) {
                debug!("Display {} does not match '{}', skipping", display_name, selector);
                continue;
            }
        }
        matched += 1;
        if let Err(err) = try_switch_display(display, &display_name, input, false) {
            failures.push(err.to_string());
        }
    }
    if matched == 0 {
        return Err(anyhow!(
            "no display matches '{}' (run the 'list' command to see available displays)",
            selector.unwrap_or_default()
        ));
    }
    if !failures.is_empty() {
        return Err(anyhow!(failures.join("; ")));
    }
    Ok(matched)
}

fn run_command(execute_command: &str) {
    fn try_run_command(execute_command: &str) -> Result<()> {
        let mut arguments = shell_words::split(execute_command)?;
        if arguments.is_empty() {
            return Ok(());
        }

        let executable = arguments.remove(0);
        let output = Command::new(executable).args(arguments).stdin(Stdio::null()).output()?;
        let stdout = if !output.stdout.is_empty() {
            if let Ok(s) = String::from_utf8(output.stdout) {
                format!("Stdout = [{}]\n", s)
            } else {
                "Stdout was not UTF-8".to_string()
            }
        } else {
            "No stdout\n".to_string()
        };
        let stderr = if !output.stderr.is_empty() {
            if let Ok(s) = String::from_utf8(output.stderr) {
                format!("Stderr = [{}]\n", s)
            } else {
                "Stderr was not UTF-8".to_string()
            }
        } else {
            "No stderr\n".to_string()
        };

        if output.status.success() {
            debug!("External command output: {} {}", stdout, stderr);
            info!("External command '{}' executed successfully", execute_command);
            Ok(())
        } else {
            let msg = if let Some(code) = output.status.code() {
                format!("Exited with status {}\n", code)
            } else {
                "Exited because of a signal\n".to_string()
            };
            Err(Error::msg(format!("{} {} {}", msg, stdout, stderr)))
        }
    }

    try_run_command(execute_command)
        .unwrap_or_else(|err| error!("Error executing external command '{}': {}", execute_command, err))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    struct MockDisplay {
        id: &'static str,
        bus: Option<&'static str>,
        input: Option<u16>,
        fail_set: bool,
        writes: Vec<u16>,
    }

    impl MockDisplay {
        fn new(id: &'static str, bus: Option<&'static str>, input: u16) -> Self {
            Self {
                id,
                bus,
                input: Some(input),
                fail_set: false,
                writes: Vec::new(),
            }
        }
    }

    impl DdcDisplay for MockDisplay {
        fn id(&self) -> String {
            self.id.to_string()
        }
        fn bus(&self) -> Option<String> {
            self.bus.map(str::to_string)
        }
        fn get_input(&mut self) -> Result<u16> {
            self.input.ok_or_else(|| anyhow!("read failed"))
        }
        fn set_input(&mut self, value: u16) -> Result<()> {
            if self.fail_set {
                return Err(anyhow!("write failed"));
            }
            self.writes.push(value);
            self.input = Some(value);
            Ok(())
        }
    }

    const HDMI1: InputSource = InputSource::Raw(0x11);

    #[test]
    fn test_duplicate_names_get_index() {
        let displays = [
            MockDisplay::new("AUS PG32UCDMR 123", Some("i2c-17"), 0x0f),
            MockDisplay::new("AUS PG32UCDMR 123", Some("i2c-19"), 0x0f),
            MockDisplay::new("DEL U2719D", None, 0x0f),
        ];
        assert_eq!(
            display_names(&displays),
            ["'AUS PG32UCDMR 123 #1'", "'AUS PG32UCDMR 123 #2'", "'DEL U2719D #3'"]
        );
        assert_eq!(display_names(&displays[1..]), ["'AUS PG32UCDMR 123'", "'DEL U2719D'"]);
    }

    #[test]
    fn test_switch_skips_write_when_already_set() {
        let mut display = MockDisplay::new("A", None, 0x11);
        // Some monitors set the high byte; only the low byte is compared.
        display.input = Some(0x0111);
        assert_eq!(
            try_switch_display(&mut display, "A", HDMI1, false).unwrap(),
            SwitchOutcome::AlreadySet
        );
        assert!(display.writes.is_empty());
    }

    #[test]
    fn test_force_switch_writes_even_when_already_set() {
        let mut display = MockDisplay::new("A", None, 0x11);
        assert_eq!(
            try_switch_display(&mut display, "A", HDMI1, true).unwrap(),
            SwitchOutcome::Switched
        );
        assert_eq!(display.writes, [0x11]);
    }

    #[test]
    fn test_switch_writes_when_read_fails() {
        let mut display = MockDisplay::new("A", None, 0);
        display.input = None;
        assert_eq!(
            try_switch_display(&mut display, "A", HDMI1, false).unwrap(),
            SwitchOutcome::Switched
        );
        assert_eq!(display.writes, [0x11]);
    }

    #[test]
    fn test_set_input_by_bus_only_touches_that_display() {
        let mut displays = [
            MockDisplay::new("AUS PG32UCDMR 123", Some("i2c-17"), 0x0f),
            MockDisplay::new("AUS PG32UCDMR 123", Some("i2c-19"), 0x0f),
        ];
        assert_eq!(set_input_on(&mut displays, Some("I2C-19"), HDMI1).unwrap(), 1);
        assert!(displays[0].writes.is_empty());
        assert_eq!(displays[1].writes, [0x11]);
    }

    #[test]
    fn test_set_input_by_name_substring_and_all() {
        let mut displays = [
            MockDisplay::new("AUS PG32UCDMR 123", None, 0x0f),
            MockDisplay::new("DEL U2719D", None, 0x0f),
        ];
        assert_eq!(set_input_on(&mut displays, Some("pg32"), HDMI1).unwrap(), 1);
        assert!(displays[1].writes.is_empty());
        assert_eq!(set_input_on(&mut displays, None, HDMI1).unwrap(), 2);
        assert_eq!(displays[1].writes, [0x11]);
    }

    #[test]
    fn test_set_input_errors() {
        let mut displays = [MockDisplay::new("DEL U2719D", Some("i2c-3"), 0x0f)];
        assert!(set_input_on(&mut displays, Some("asus"), HDMI1).is_err());
        // i2c-3 must not match i2c-30 by substring on the bus.
        assert!(set_input_on(&mut displays, Some("i2c-30"), HDMI1).is_err());
        displays[0].fail_set = true;
        assert!(set_input_on(&mut displays, None, HDMI1).is_err());
    }

    #[test]
    fn test_daemon_switch_uses_config_and_runs_commands() {
        let config: Configuration = config::Config::builder()
            .add_source(config::File::from_str(
                r#"
                usb_device = "dead:beef"
                on_usb_connect = "DisplayPort1"
                on_usb_connect_execute = "global"
                [monitor1]
                monitor_id = "pg32"
                on_usb_connect = "Hdmi2"
                on_usb_connect_execute = "per-monitor"
                "#,
                config::FileFormat::Ini,
            ))
            .build()
            .unwrap()
            .try_deserialize()
            .unwrap();
        let mut displays = [
            MockDisplay::new("AUS PG32UCDMR 123", None, 0x11),
            MockDisplay::new("DEL U2719D", None, 0x0f),
        ];
        let commands = RefCell::new(Vec::new());
        switch_displays(&mut displays, &config, SwitchDirection::Connect, |cmd| {
            commands.borrow_mut().push(cmd.to_string())
        });
        assert_eq!(displays[0].writes, [0x12]);
        assert!(displays[1].writes.is_empty());
        assert_eq!(commands.into_inner(), ["per-monitor", "global"]);
    }

    #[test]
    fn test_display_statuses() {
        let mut displays = [MockDisplay::new("DEL U2719D", Some("i2c-3"), 0x11)];
        displays[0].input = Some(0x11);
        let statuses = display_statuses(&mut displays);
        assert_eq!(statuses[0].name, "DEL U2719D");
        assert_eq!(statuses[0].bus.as_deref(), Some("i2c-3"));
        assert_eq!(statuses[0].input.as_ref().unwrap().to_string(), "Hdmi1(0x11)");
    }

    #[test]
    fn test_i2c_bus_name_from_rdev() {
        // makedev(89, 17) and a minor number above 255 (makedev(89, 300)).
        assert_eq!(i2c_bus_name((89 << 8) | 17), "i2c-17");
        assert_eq!(
            i2c_bus_name((89 << 8) | (300 & 0xff) | ((300 & !0xff) << 12)),
            "i2c-300"
        );
    }
}
