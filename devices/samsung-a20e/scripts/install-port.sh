#!/bin/sh
# Copy the local samsung-a20e packages into pmbootstrap's pmaports checkout,
# then compute their checksums. Run inside WSL after "pmbootstrap init".
set -e
here="$(cd "$(dirname "$0")" && pwd)"
aports="$(pmbootstrap --as-root config aports)"
mkdir -p "$aports/device/testing"
for pkg in device-samsung-a20e linux-samsung-a20e; do
	rm -rf "$aports/device/testing/$pkg"
	cp -r "$here/../pmaports/$pkg" "$aports/device/testing/$pkg"
done
pmbootstrap --as-root checksum device-samsung-a20e linux-samsung-a20e
echo "Port installed in $aports/device/testing"
