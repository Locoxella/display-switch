#!/usr/bin/env bash
# Builds a source RPM with vendored crates from the current working tree.
# Usage: packaging/rpm/build-srpm.sh <rpm version> [output dir]
#   <rpm version>  RPM-style version, for example 1.5.0 or 1.5.0~fork.1
#   [output dir]   where the .src.rpm is written (default: target/srpm)
# Tracked files are taken from the working tree, so a version stamped into
# Cargo.toml before calling this script is included.
set -euo pipefail

version="${1:?usage: $0 <rpm version> [output dir]}"
root="$(git rev-parse --show-toplevel)"
outdir="$(realpath -m "${2:-$root/target/srpm}")"
describe="${DESCRIBE:-$(git -C "$root" describe --tags --always --dirty)}"
name="display-switch-${version}"

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
mkdir -p "$work/$name" "$outdir"

git -C "$root" ls-files -z | tar -C "$root" --null -T - -cf - | tar -C "$work/$name" -xf -

(
    cd "$work/$name"
    mkdir -p .cargo
    cargo vendor --locked --versioned-dirs vendor > .cargo/config.toml
)

tar -C "$work" --sort=name --owner=0 --group=0 --numeric-owner \
    -czf "$work/$name.tar.gz" "$name"

sed -e "s|@VERSION@|${version}|g" \
    -e "s|@TARBALL@|${name}.tar.gz|g" \
    -e "s|@DESCRIBE@|${describe}|g" \
    -e "s|@CHANGELOG_DATE@|$(LC_ALL=C date -u '+%a %b %d %Y')|g" \
    "$root/packaging/rpm/display-switch.spec.in" > "$work/display-switch.spec"

rpmbuild -bs "$work/display-switch.spec" \
    --define "_sourcedir $work" \
    --define "_srcrpmdir $outdir"
