#!/usr/bin/env bash
# Packs the tracked files of the working tree plus vendored crates into a
# tarball that builds with `cargo build --frozen --offline`.
# Usage: packaging/vendor-tarball.sh <top-level directory name> <output .tar.gz>
set -euo pipefail

topdir="${1:?usage: $0 <top-level directory name> <output .tar.gz>}"
out="$(realpath -m "${2:?usage: $0 <top-level directory name> <output .tar.gz>}")"
root="$(git rev-parse --show-toplevel)"

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
mkdir -p "$work/$topdir" "$(dirname "$out")"

git -C "$root" ls-files -z | tar -C "$root" --null -T - -cf - | tar -C "$work/$topdir" -xf -

(
    cd "$work/$topdir"
    mkdir -p .cargo
    cargo vendor --locked --versioned-dirs vendor > .cargo/config.toml
    # Debian source packages drop *.orig files, which would break cargo's
    # checksum verification, so remove them and their checksum entries.
    find vendor -name Cargo.toml.orig -delete
    python3 - <<'EOF'
import json, pathlib
for f in pathlib.Path("vendor").glob("*/.cargo-checksum.json"):
    data = json.loads(f.read_text())
    data["files"].pop("Cargo.toml.orig", None)
    f.write_text(json.dumps(data, separators=(",", ":")))
EOF
)

tar -C "$work" --sort=name --owner=0 --group=0 --numeric-owner \
    -czf "$out" "$topdir"
