# Contributing

Thanks for helping improve display-switch. Small, focused pull requests are
the easiest to review.

## Development setup

The toolchain version and components are pinned in `rust-toolchain.toml`, so
`rustup` installs them automatically. On Linux, install the udev development
headers first (`libudev-dev` on Debian/Ubuntu, `systemd-devel` on Fedora).

```bash
make build-debug   # universal binary on macOS, plain cargo build elsewhere
make check         # formatting, clippy and tests, the same checks CI runs
make fmt           # format the code
```

Run the daemon in the foreground with verbose logging:

```bash
cargo run -- --debug
```

## Pull requests

- Keep each pull request to one change, and do not mix refactoring with
  behavior changes.
- Keep the existing configuration file format backward compatible.
- Add unit tests for new behavior. Tests must not require a monitor, a USB
  device, or elevated permissions.
- Update `README.md` when user-visible behavior or configuration changes.
- Editor settings are in `.editorconfig`; code formatting is enforced by
  `rustfmt.toml`.
