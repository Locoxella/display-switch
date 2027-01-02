#!/usr/bin/env bash
# Renders display-switch.spec.in to stdout.
# Usage: packaging/rpm/render-spec.sh <rpm version>
# Environment: TARBALL (default display-switch-<version>.tar.gz) and DESCRIBE
# (default: git describe of the working tree).
set -euo pipefail

version="${1:?usage: $0 <rpm version>}"
root="$(git rev-parse --show-toplevel)"
tarball="${TARBALL:-display-switch-${version}.tar.gz}"
describe="${DESCRIBE:-$(git -C "$root" describe --tags --always --dirty)}"

sed -e "s|@VERSION@|${version}|g" \
    -e "s|@TARBALL@|${tarball}|g" \
    -e "s|@DESCRIBE@|${describe}|g" \
    -e "s|@CHANGELOG_DATE@|$(LC_ALL=C date -u '+%a %b %d %Y')|g" \
    "$root/packaging/rpm/display-switch.spec.in"
