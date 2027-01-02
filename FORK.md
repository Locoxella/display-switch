# Locoxella/display-switch fork

This fork carries features that are proposed upstream but not yet merged, so
they can be used today. Upstream:
[haimgel/display-switch](https://github.com/haimgel/display-switch).

## Branches

- `main`: exact mirror of upstream `main`. Never commit here.
- `integration`: default branch. Upstream `main` plus a linear stack of pending
  features. Build and use this one.
- `ci/lint-and-summaries`: upstream PR candidate. fmt/clippy CI job and lint
  fixes.
- `feat/oneshot-cli`: upstream PR candidate
  ([proposal #210](https://github.com/haimgel/display-switch/issues/210)).
  `list` and `set` commands. Stacked on `ci/lint-and-summaries`.
- `chore/devx`: upstream PR candidate. Generated `.gitignore`,
  `.editorconfig`, `CONTRIBUTING.md`, `make fmt/lint/check`, rust-analyzer
  toolchain component. Stacked on `ci/lint-and-summaries`.
- `ci/linux-packages`: upstream PR candidate. `.deb`/`.rpm` packages with a
  systemd user unit, attached to releases.
- `ci/winget`: upstream PR candidate. Opt-in winget submission of stable
  releases (no-op without `WINGET_TOKEN`).
- `chore/remove-unused-ddc`: upstream PR candidate. Drops the unused direct
  `ddc` dependency (supersedes upstream #177).
- `fix/ddc-hi-mccs-0.2`: upstream PR candidate. Pins `ddc-hi` to
  [Locoxella/ddc-hi-rs](https://github.com/Locoxella/ddc-hi-rs), which only
  moves ddc-hi master to `mccs-db` 0.2, to drop serde_yaml 0.7
  (GHSA-39vw-qp34-rmwf). Return to crates.io once a ddc-hi release does the
  same.
- `ci/dependabot-rust-toolchain`: upstream PR candidate. Dependabot updates for
  `rust-toolchain.toml`.
- `ci/macos-runner`: upstream PR candidate. macOS runner label from the
  `MACOS_RUNNER` repository variable (this fork uses `macos-15-intel`, because
  arm64 runners often time out in the queue).
- `upstream-pr/<n>`: snapshot of an open upstream pull request by another
  contributor, included in `integration`.

Feature branches stay small and based on upstream `main` so each can become its
own upstream PR.

## Integration stack

`integration` is linear (no merge commits), so it can always be rebased onto
upstream:

1. `ci/lint-and-summaries` and `feat/oneshot-cli` commits.
2. Cherry-picked commits from upstream PRs #206 (`force_switch`,
   `switch_delay_ms`) and #193 (reliability fixes), with original authorship,
   plus one commit porting their `display_control.rs` changes to the
   `DdcDisplay` trait.
3. `chore/devx`, `ci/linux-packages` and `ci/winget` commits.
4. `chore/remove-unused-ddc`, `fix/ddc-hi-mccs-0.2`,
   `ci/dependabot-rust-toolchain` and `ci/macos-runner`.
5. Fork-only commits (this file, the sync and release workflows, CI triggers
   for `integration`).

## Automatic sync

[`fork-sync.yml`](.github/workflows/fork-sync.yml) runs daily and on demand. It
fast-forwards `main` to upstream, then rebases `integration` onto it. Commits
that landed upstream with identical patches are dropped automatically. The
result is verified with fmt, clippy and tests before it is force-pushed. On a
conflict, the run fails and the branch is left untouched; rebase it locally:

```bash
git fetch upstream
git switch integration
git rebase upstream/main   # resolve conflicts, then cargo test
git push --force-with-lease origin integration
```

The workflow needs a `FORK_SYNC_SSH_KEY` secret: the private key of a
read/write deploy key of this fork. Unlike `GITHUB_TOKEN`, a deploy key can
push commits that touch workflow files, and its pushes trigger the build
workflow. To rotate it:

```bash
ssh-keygen -t ed25519 -N "" -f /tmp/fork-sync
gh repo deploy-key add /tmp/fork-sync.pub --allow-write --title "fork-sync (Actions)"
gh secret set FORK_SYNC_SSH_KEY < /tmp/fork-sync
shred -u /tmp/fork-sync /tmp/fork-sync.pub
```

## Fork releases

[`fork-release.yml`](.github/workflows/fork-release.yml) publishes an unofficial
build of `integration`. Start it from the Actions tab or with:

```bash
gh workflow run fork-release.yml -R Locoxella/display-switch --ref integration
```

Versions are `<cargo version>-fork.<N>`, a SemVer pre-release of the upstream
version in development (for example `1.5.0-fork.1`). Packages use `~fork.N`, so
fork builds sort after the last upstream release and before the next one.

Channels:

- GitHub Release: zips for Linux, macOS and Windows, `.deb`, `.rpm` and
  `SHA256SUMS`. No secret needed.
- [Homebrew tap](https://github.com/Locoxella/homebrew-display-switch):
  `brew install locoxella/display-switch/display-switch`. Needs
  `TAP_DEPLOY_KEY`.
- [Scoop bucket](https://github.com/Locoxella/display-switch-scoop):
  `scoop install display-switch/display-switch`. Needs `SCOOP_DEPLOY_KEY`.
- winget: `winget install Locoxella.DisplaySwitch`, once Microsoft merges the
  first manifest pull request. Each release then dispatches `winget.yml`,
  which submits the new version with Komac. Needs `WINGET_TOKEN` (a classic
  token with the `public_repo` scope) and the `WINGET_IDENTIFIER` variable set
  to `Locoxella.DisplaySwitch`.
- [COPR](https://copr.fedorainfracloud.org/coprs/locoxella/display-switch/):
  `sudo dnf copr enable locoxella/display-switch`, then
  `sudo dnf install display-switch`. Built from source for Fedora x86_64 and
  aarch64 from the SRPM made by `packaging/rpm/build-srpm.sh`, with vendored
  crates. Needs `COPR_CONFIG`, the contents of `~/.config/copr` from
  <https://copr.fedorainfracloud.org/api/>. The COPR token expires after 180
  days; renew it there and run
  `gh secret set COPR_CONFIG < ~/.config/copr`.
- [OBS](https://build.opensuse.org/package/show/home:Locoxella/display-switch):
  openSUSE Tumbleweed, Leap 16.0, Debian 13, Debian testing and Ubuntu 26.04.
  The [download page](https://software.opensuse.org/download.html?project=home%3ALocoxella&package=display-switch)
  shows the repository setup for each distribution. Older Ubuntu releases ship
  a Rust older than 1.89 and cannot build it. The release attaches
  `display-switch.spec`, `display-switch-vendored.tar.gz`,
  `display-switch.dsc` and `debian.tar.xz` (from
  `packaging/obs/build-obs-sources.sh`); the OBS
  [`_service`](packaging/obs/_service) downloads them from the latest release.
  Needs `OBS_TOKEN`, a token that can only run that service. `osc token`
  fails with 403 when the configured user name's case differs from the
  account's, so call the API directly:

  ```bash
  osc api -X POST "/person/Locoxella/token?cmd=create&operation=runservice&project=home:Locoxella&package=display-switch"
  ```

  Store its `token` value with `gh secret set OBS_TOKEN`. Build targets and
  publishing live in the project metadata (`osc meta prj -e home:Locoxella`).

The secrets are private keys of write-enabled deploy keys on the tap and bucket
repositories. A channel whose secret is missing is skipped. Rotate them like the
sync key, adding the public key to the target repository:

```bash
ssh-keygen -t ed25519 -N "" -f /tmp/tap
gh repo deploy-key add /tmp/tap.pub -R Locoxella/homebrew-display-switch \
  --allow-write --title "fork-release"
gh secret set TAP_DEPLOY_KEY < /tmp/tap && shred -u /tmp/tap /tmp/tap.pub
```

Publishing rules, so fork builds never pass as upstream releases:

- Label every fork build as unofficial and link to upstream releases.
- Publish only under fork namespaces: this repository's releases, the tap and
  bucket above, and fork-owned COPR/OBS projects. Never under upstream
  identifiers, such as the `haimgel.DisplaySwitch` winget ID.
- Declare conflicts with the upstream package where the channel supports it,
  because both install `display_switch`.
- Keep the MIT `LICENSE` in every artifact.
- Stop publishing a channel from the fork once upstream publishes it.

## Adding or removing a feature

- New upstream PR candidate: branch from `upstream/main`, push to the fork, then
  cherry-pick its commits onto `integration` below the fork-only commits
  (`git rebase -i upstream/main` to reorder).
- Feature merged upstream with changes: drop its commits from `integration` with
  `git rebase -i upstream/main`.
