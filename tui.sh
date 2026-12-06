#!/bin/sh
# AI Unlocker terminal interface in one command (Linux x86-64):
#
#   curl -fsSL https://raw.githubusercontent.com/mobjakdebug/bruh/main/tui.sh | sh
#
# Installs the latest release for the current user and opens the TUI.
set -eu

REPO="mobjakdebug/bruh"
DIR="${XDG_DATA_HOME:-$HOME/.local/share}/ag-unlocker"
BIN="$DIR/ag_unlocker"
UPDATED=

case "$(uname -m)" in
    x86_64 | amd64) ;;
    *)
        echo "AI Unlocker is built for x86-64 only; this system is $(uname -m)." >&2
        exit 1
        ;;
esac

# Resolve the latest tag from the redirect target, avoiding an API request and
# rate limits on servers sharing an address.
TAG=""
if URL=$(curl -fsSILo /dev/null -w '%{url_effective}' "https://github.com/$REPO/releases/latest"); then
    TAG="${URL##*/}"
fi
VER="${TAG#[vV]}"

case "$VER" in
    "" | *[!0-9._]*)
        if [ -x "$BIN" ]; then
            echo "GitHub did not respond; starting the already-downloaded version." >&2
        else
            echo "Could not determine the latest version from github.com/$REPO." >&2
            exit 1
        fi
        ;;
    *)
        CURRENT=
        if [ -x "$BIN" ]; then
            CURRENT=$("$BIN" --version | sed -n 's/^version: //p')
        fi
        if awk -v current="$CURRENT" -v latest="$VER" 'BEGIN {
            split(current, a, /[._]/); split(latest, b, /[._]/)
            for (i=1; i<=4; i++) {
                if (a[i]+0 != b[i]+0) exit (a[i]+0 > b[i]+0)
            }
            exit 1
        }'; then
            echo "Installing AI Unlocker $VER…" >&2
            TMP=$(mktemp -d)
            trap 'rm -rf "$TMP"' EXIT
            # Tags use a dotted fourth component (v2.24.0.1), while assets may
            # use an underscore (AG_2.24.0_1_linux.tar.gz): try both formats.
            ALT=$(printf '%s\n' "$VER" | sed -E 's/^([0-9]+\.[0-9]+\.[0-9]+)\.([0-9]+)$/\1_\2/; t; s/_/./')
            NAME=""
            for cand in "$VER" "$ALT"; do
                if curl -fsIL "https://github.com/$REPO/releases/download/$TAG/AG_${cand}_linux.tar.gz" >/dev/null 2>&1; then
                    NAME="$cand"
                    break
                fi
            done
            if [ -z "$NAME" ]; then
                echo "Release $TAG does not include a Linux build." >&2
                exit 1
            fi
            curl -fsSL "https://github.com/$REPO/releases/download/$TAG/AG_${NAME}_linux.tar.gz" -o "$TMP/setup.tar.gz"
            tar -xzf "$TMP/setup.tar.gz" -C "$TMP"
            bash "$TMP/AG_${NAME}_linux/install.sh" --update </dev/null
            UPDATED=--updated
            rm -rf "$TMP"
            trap - EXIT
        fi
        ;;
esac

# When piped through `sh`, this script is read from stdin. The program reads
# keyboard input directly from the terminal.
if [ -n "$UPDATED" ]; then
    exec "$BIN" --tui "$UPDATED" </dev/tty
fi
exec "$BIN" --tui </dev/tty
