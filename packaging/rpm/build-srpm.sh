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
name="display-switch-${version}"

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
mkdir -p "$outdir"

"$root/packaging/vendor-tarball.sh" "$name" "$work/$name.tar.gz"
TARBALL="$name.tar.gz" "$root/packaging/rpm/render-spec.sh" "$version" > "$work/display-switch.spec"

rpmbuild -bs "$work/display-switch.spec" \
    --define "_sourcedir $work" \
    --define "_srcrpmdir $outdir"
