#!/bin/sh
# Point pmbootstrap at the local samsung-a20e port: no UI, OpenRC, French locale.
# Run as root inside WSL (pmbootstrap --as-root), after install-port.sh.
set -e
# pmbootstrap is installed per user (pip --user); add every user's ~/.local/bin.
for d in /home/*/.local/bin; do PATH="$d:$PATH"; done
export PATH
pmb() { pmbootstrap --as-root -q "$@"; }
pmb config device samsung-a20e
pmb config ui none
pmb config service_manager openrc
pmb config hostname a20e
pmb config locale fr_FR.UTF-8
pmb config timezone Europe/Paris
pmb config build_pkgs_on_install True
pmb config
