# Locoxella/display-switch fork

This fork carries features that are proposed upstream but not yet merged, so they can be used today.
Upstream: [haimgel/display-switch](https://github.com/haimgel/display-switch).

## Branches

| Branch | Purpose |
| --- | --- |
| `main` | Exact mirror of upstream `main`. Never commit here. |
| `integration` | Default branch. Upstream `main` plus a linear stack of pending features. Build and use this one. |
| `ci/lint-and-summaries` | Upstream PR candidate: fmt/clippy CI job and lint fixes. |
| `feat/oneshot-cli` | Upstream PR candidate ([proposal #210](https://github.com/haimgel/display-switch/issues/210)): `list` and `set` commands. Stacked on `ci/lint-and-summaries`. |
| `chore/devx` | Upstream PR candidate: generated `.gitignore`, `.editorconfig`, `CONTRIBUTING.md`, `make fmt/lint/check`, rust-analyzer toolchain component. Stacked on `ci/lint-and-summaries`. |
| `ci/linux-packages` | Upstream PR candidate: `.deb`/`.rpm` packages with a systemd user unit, attached to releases. |
| `ci/winget` | Upstream PR candidate: opt-in winget submission of stable releases (no-op without `WINGET_TOKEN`). |
| `chore/remove-unused-ddc` | Upstream PR candidate: drops the unused direct `ddc` dependency (supersedes upstream #177). |
| `ci/dependabot-rust-toolchain` | Upstream PR candidate: Dependabot updates for `rust-toolchain.toml`. |
| `upstream-pr/<n>` | Snapshot of an open upstream pull request by another contributor, included in `integration`. |

Feature branches stay small and based on upstream `main` so each can become its own upstream PR.

## Integration stack

`integration` is linear (no merge commits), so it can always be rebased onto upstream:

1. `ci/lint-and-summaries` and `feat/oneshot-cli` commits.
2. Cherry-picked commits from upstream PRs #206 (`force_switch`, `switch_delay_ms`) and #193 (reliability fixes),
   with original authorship, plus one commit porting their `display_control.rs` changes to the `DdcDisplay` trait.
3. `chore/devx`, `ci/linux-packages` and `ci/winget` commits.
4. Pending upstream Dependabot PRs (#207, #201 to #204), cherry-picked with `-x`, then `chore/remove-unused-ddc` and
   `ci/dependabot-rust-toolchain`.
5. Fork-only commits (this file, the sync workflow, CI triggers for `integration`).

## Automatic sync

[`fork-sync.yml`](.github/workflows/fork-sync.yml) runs daily and on demand. It fast-forwards `main` to upstream, then
rebases `integration` onto it. Commits that landed upstream with identical patches are dropped automatically. The
result is verified with fmt, clippy and tests before it is force-pushed. On a conflict, the run fails and the branch is
left untouched; rebase it locally:

```bash
git fetch upstream
git switch integration
git rebase upstream/main   # resolve conflicts, then cargo test
git push --force-with-lease origin integration
```

The workflow needs a `FORK_SYNC_SSH_KEY` secret: the private key of a read/write deploy key of this fork. Unlike
`GITHUB_TOKEN`, a deploy key can push commits that touch workflow files, and its pushes trigger the build workflow. To
rotate it:

```bash
ssh-keygen -t ed25519 -N "" -f /tmp/fork-sync
gh repo deploy-key add /tmp/fork-sync.pub --allow-write --title "fork-sync (Actions)"
gh secret set FORK_SYNC_SSH_KEY < /tmp/fork-sync && shred -u /tmp/fork-sync /tmp/fork-sync.pub
```

## Adding or removing a feature

- New upstream PR candidate: branch from `upstream/main`, push to the fork, then cherry-pick its commits onto
  `integration` below the fork-only commits (`git rebase -i upstream/main` to reorder).
- Feature merged upstream with changes: drop its commits from `integration` with `git rebase -i upstream/main`.
