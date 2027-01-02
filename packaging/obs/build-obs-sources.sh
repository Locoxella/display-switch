#!/usr/bin/env bash
# Builds the sources for the openSUSE Build Service (OBS) package
# home:Locoxella/display-switch. The fork-release workflow attaches them to the
# GitHub release under fixed names; the OBS _service in this directory downloads
# them from the latest release.
# Usage: packaging/obs/build-obs-sources.sh <package version> [output dir]
#   <package version>  RPM/Debian-style version, for example 1.5.0~fork.3
# Environment: DESCRIBE (default: git describe of the working tree).
set -euo pipefail

version="${1:?usage: $0 <package version> [output dir]}"
root="$(git rev-parse --show-toplevel)"
outdir="$(realpath -m "${2:-$root/target/obs}")"
describe="${DESCRIBE:-$(git -C "$root" describe --tags --always --dirty)}"
tarball="display-switch-vendored.tar.gz"
debversion="${version}-1"

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
mkdir -p "$outdir" "$work/debian"

"$root/packaging/vendor-tarball.sh" "display-switch-${version}" "$outdir/$tarball"

TARBALL="$tarball" DESCRIBE="$describe" \
    "$root/packaging/rpm/render-spec.sh" "$version" > "$outdir/display-switch.spec"

cp -a "$root/packaging/debian/." "$work/debian/"
sed -i "s|@DESCRIBE@|${describe}|g" "$work/debian/rules"
cat > "$work/debian/changelog" <<EOF
display-switch (${debversion}) unstable; urgency=medium

  * Build ${describe} from https://github.com/Locoxella/display-switch

 -- Locoxella <Locoxella@users.noreply.github.com>  $(LC_ALL=C date -u -R)
EOF
tar -C "$work" --sort=name --owner=0 --group=0 --numeric-owner \
    -cJf "$outdir/debian.tar.xz" debian

control="$root/packaging/debian/control"
field() { sed -n "s/^$1: //p" "$control" | head -1; }
cat > "$outdir/display-switch.dsc" <<EOF
Format: 3.0 (quilt)
Source: display-switch
Binary: display-switch
Architecture: $(sed -n 's/^Architecture: //p' "$control" | tail -1)
Version: ${debversion}
Maintainer: $(field Maintainer)
Homepage: $(field Homepage)
Standards-Version: $(field Standards-Version)
Build-Depends: $(field Build-Depends)
DEBTRANSFORM-TAR: ${tarball}
DEBTRANSFORM-FILES-TAR: debian.tar.xz
EOF

ls -l "$outdir"
