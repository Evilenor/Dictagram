#!/bin/sh
# Dictagram's installer: one file for every distribution. It installs for this user, without root.
#   sh Dictagram-Linux-x86_64-Setup.run              install
#   sh Dictagram-Linux-x86_64-Setup.run --autostart  install, and start it at login
#   sh Dictagram-Linux-x86_64-Setup.run --uninstall  remove it; settings and models are kept
# The program travels packed behind the last line of this script.
set -eu
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
start=$(awk '/^__PACKED__$/ { print NR + 1; exit }' "$0")
tail -n +"$start" "$0" | tar -xzf - -C "$work"
sh "$work/install.sh" "$@"
exit 0
__PACKED__
