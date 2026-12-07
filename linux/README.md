# AI Unlocker — Linux (port beta)

Unlock Antigravity 2.0 / IDE / CLI on Linux. The app provides two features:

1. **Client binary and JavaScript patching** — removes the eligibility check.
2. **Local proxy routing** — uses direct and VPN routes where they are reachable, or an HTTP proxy that you configure yourself. AI Unlocker does not provide a remote exit, so availability depends on your network or your own proxy.

AI Unlocker itself runs as a **regular user** and installs under your home directory; do not run it with `sudo`. If Antigravity is installed in a root-owned directory such as `/opt`, `pkexec` may ask for authorization only to write or restore the client patch.

## Quick start

1. Extract the archive and run **`bash install.sh`** as your regular user.
2. Open **AI Unlocker** from the applications menu. The installed copy receives updates through the **Update AI Unlocker** button.
3. Click **Enable all**.
4. **Quit Antigravity completely and reopen it** so the language server picks up the proxy and the 400 error goes away.

Without a graphical session (for example, on an SSH server), the unlocker opens directly in the terminal. Or install it with one command, without downloading the archive:

    curl -fsSL https://raw.githubusercontent.com/mobjakdebug/bruh/main/tui.sh | sh

## Disable the features

Turn off the same switches. **Unlock sign-in** restores the original files; **Bypass error 400** removes the local proxy and `AG_LS_PROXY`. To disable them manually, remove `~/.config/environment.d/ag-unlocker.conf` and run `systemctl --user disable --now ag-unlocker-proxy`.

## If the installation is not detected

Click the **✏** icon beside the installation and enter its path. Common locations are `/opt/antigravity`, `~/.local/share/antigravity`, and `~/.local/bin` (CLI).

The Snap version cannot be patched because it is read-only. Use a non-Snap installation instead.

## Features not yet available on Linux

The system DNS layer (Windows NRPT rules and the local forwarder on `:53`) is Windows-only. On Linux, client patching and local/custom-proxy routing are available; the DNS switches in the window do not install anything. No bundled exit is included.

## Files

| File | Description |
|---|---|
| `ag_unlocker` | Patcher, proxy, graphical window, and terminal interface (x86-64 ELF, glibc 2.17+) |
| `launch.sh` | Launcher that checks execution permissions; opens the terminal interface when no graphical session is available |
| `install.sh` | Installs the program and adds it to the applications menu |
