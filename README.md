# AI Unlocker

A local network-routing, DNS/proxy configuration, and environment-compatibility utility for Windows, Linux, and macOS. It supports Antigravity 2.0, Antigravity IDE, Antigravity CLI, and the Antigravity VS Code extension. Configuration is applied locally once per computer and is automatically restored after client updates.

Video guide: https://youtu.be/aybWT_7wtqA

## Installation

1. Download the `AI_Unlocker_setup-<version>.exe` installer from [Releases](https://github.com/mobjakdebug/bruh/releases), run it, and open **AI Unlocker** from the Start menu. Install Antigravity from the [official website](https://antigravity.google/download).
2. Run AI Unlocker **as an administrator** (right-click the file). Administrator privileges are required to install the local network service and DNS rules. Without them, only the client-local configuration is applied.
3. Click **Enable all** (Antigravity will close for a few seconds).
4. Start Antigravity, sign in, and send a message in the chat. The card at the top of the window will turn green and show **Working. The model replied …**.

Any switch can be turned off to undo that part of the configuration.

AI Unlocker checks GitHub Releases whenever the window opens and then every eight hours. **Update AI Unlocker** downloads and verifies the installer for your system, then restarts AI Unlocker with the same permissions. Your settings are preserved, and you can leave the IDE open. On Windows, **Launch AI Unlocker at sign-in** opens the window when you sign in.

To use a custom DNS server, enter its IPv4 address under **Advanced settings**. It joins the resolver pool, and each response is checked against a reference resolver, so a server that does not alter answers will not break anything.

## With or without a VPN

No special setup is needed, whether you use a VPN or a third-party DNS service. Traffic for configured hosts passes through the local service on your computer without being intercepted by the system VPN. The route is selected automatically based on **which route actually receives a server response**, not on latency; routes that fail are temporarily deprioritized.

## Terminal interface (TUI)

Use this on an SSH server or if the window does not open. The command downloads the latest version automatically.

```bash
curl -fsSL https://raw.githubusercontent.com/mobjakdebug/bruh/main/tui.sh | sh
```

In PowerShell, run as administrator:

```powershell
irm https://raw.githubusercontent.com/mobjakdebug/bruh/main/tui.ps1 | iex
```

Arrow keys: move; Space: turn a switch on or off; `q`: quit.

## Linux

Extract `AG_<version>_linux.tar.gz` (x86-64) and run `bash install.sh`. Open **AI Unlocker** from the applications menu. If Antigravity is installed in a root-owned directory such as `/opt`, `pkexec` may request authorization only to write or restore the patch.

## macOS

Requires an Apple Silicon Mac running macOS 13 or later. Extract `AG_<version>_macos.tar.gz` and open `Install.command`. The installer adds **AI Unlocker** to `~/Applications`. If macOS blocks the installer the first time, approve it under **System Settings → Privacy & Security**.

## Builds and releases

GitHub Actions runs formatting checks and tests on Windows, Linux, and macOS for pushes and pull requests. Pushing a version tag such as `v2.37.0.5` (or `v2.37.0_5`) builds the Windows installer, Linux x86-64 archive, and Apple Silicon macOS archive, then publishes them as a GitHub Release. The tag's three-part base version must match `Cargo.toml`; the release workflow also needs permission to create releases.

## Troubleshooting

Check the card at the top of the window. It explains what is interfering (for example, antivirus software, a firewall, or another program) and what to do. If that does not help, report the issue in the [Telegram group](https://t.me/nova_txt).

## What changes on your system

Changes are narrowly scoped and can be reverted with the switches in the window.

1. **Client-local configuration** (`language_server.exe`, `agy.exe`): applies targeted, reversible changes, including isolating the local proxy with a separate `AG_LS_PROXY` variable that does not affect the system-wide `HTTPS_PROXY`. File sizes do not change, and disabling the feature fully reverts the changes.
2. **Local proxy and service** (`%ProgramData%\AGUnlocker`, port `127.0.0.1:53129`): only `AG_LS_PROXY` points to it. The system-wide `HTTPS_PROXY` is untouched, so `git` and browsers work as usual. TLS is not decrypted, and no certificates are installed.
3. **DNS rules (NRPT)** apply only to `cloudcode-pa.googleapis.com`, `daily-cloudcode-pa.googleapis.com`, and `aicode.googleapis.com` (voice requests). All other DNS, including sign-in traffic, follows the usual path.
4. **IPv4 preference** over IPv6 is applied only when you do not have global IPv6 connectivity and is removed when the changes are reverted.

Gemini CLI is not supported because of authentication restrictions on the service side.

The public source does not include the built-in exit list or the server-side portion of the **Group proxy** route (to avoid overloading third-party servers). The program still builds and works with the other routes without them.

## VirusTotal

Antivirus products may flag unsigned programs with complex contents. The source code is available; if you do not trust the program, run it in a virtual machine.

## Disclaimer

AI Unlocker is an independent third-party utility. It is not affiliated with or endorsed by Google LLC or other rights holders, and all trademarks belong to their respective owners. The project does not contain or distribute third-party proprietary code, files, or keys. All changes are made locally on the user's device, at the user's request, and are fully reversible. Users are responsible for complying with applicable laws and the terms of service (ToS/EULA) of third-party services.

---

# Made with ❤️

🙋 **[Telegram group](https://t.me/nova_txt)** — questions, news, and support.

❤ **[Thanks](https://nova.gratis/donate/)** — if AI Unlocker has been useful. This is an optional way to say “thank you.”
