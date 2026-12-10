<!-- SPDX-FileCopyrightText: 2026 Philipp Micheel <bbx0+wsl-ssh-agent-relay@bitdevs.de> -->
<!-- SPDX-License-Identifier: MIT -->

# wsl-ssh-agent-relay

[![GitHub](https://img.shields.io/badge/GitHub-black?logo=github&logoColor=white)](https://github.com/bbx0/wsl-ssh-agent-relay)
[![standard-readme compliant](https://img.shields.io/badge/readme%20style-standard-brightgreen.svg)](https://github.com/RichardLitt/standard-readme)
[![REUSE status](https://img.shields.io/reuse/compliance/github.com%2Fbbx0%2Fwsl-ssh-agent-relay?label=REUSE&color=brightgreen)](https://api.reuse.software/info/github.com/bbx0/wsl-ssh-agent-relay)

Use the keys of a Windows ssh-agent (Pageant or an OpenSSH named pipe) from inside WSL.

`wsl-ssh-agent-relay.exe` is a small Windows program that speaks the ssh-agent protocol on stdin/stdout and forwards each request to an agent running on Windows. On the WSL side, systemd socket activation exposes it as a regular `SSH_AUTH_SOCK`, so `ssh`, `ssh-add`, `git` and friends inside WSL can use keys that never leave Windows.

## Table of Contents

- [Security](#security)
- [Background](#background)
- [Install](#install)
- [Usage](#usage)
- [Thanks](#thanks)
- [Contributing](#contributing)
- [License](#license)

## Security

- Private keys stay in the Windows agent. The relay only passes requests through and never logs messages.
- The systemd socket is created with mode `0600` inside `$XDG_RUNTIME_DIR`, so only your user can use it.
- `--pipe` only connects to named pipes on the local Windows machine (`\\.\pipe\`).

## Background

Windows has two common ways to expose an ssh-agent:

| Mode | Windows side | Typical agents |
| --- | --- | --- |
| `--pageant` | Pageant window + shared memory (`WM_COPYDATA`) | PuTTY Pageant, KeePassXC/KeeAgent in Pageant mode |
| `--pipe [NAME]` | named pipe, by default `\\.\pipe\openssh-ssh-agent` | Windows OpenSSH `ssh-agent` service, 1Password, Bitwarden |

The relay forwards the client's socket communication over stdin/stdout to the Windows agent.

This is not ssh agent forwarding (`ssh -A`), which passes an agent on to a remote host. It connects WSL to the
local Windows agent, and you can still use `ssh -A` on top of it.

## Install

Run `make install` from Linux inside WSL:

```bash
# download the release archive
curl -sSLO ...
tar xvfz ..
cd ..

# install the binary and the systemd units
make install

# enable the socket
systemctl --user daemon-reload
systemctl --user enable --now wsl-ssh-agent-relay.socket
```

Then point ssh at the socket in your shell configuration:

```bash
export SSH_AUTH_SOCK="$XDG_RUNTIME_DIR/wsl-ssh-agent-relay.sock"        # bash/zsh
set -x SSH_AUTH_SOCK "$XDG_RUNTIME_DIR/wsl-ssh-agent-relay.sock"        # fish
```

Then check that your keys are visible:

```bash
ssh-add -L
```

By default, the installed files go to:

- the exe: `%LOCALAPPDATA%\Programs\wsl-ssh-agent-relay\wsl-ssh-agent-relay.exe` on Windows, symlinked into `~/.local/bin` on Linux
- the units: `~/.local/share/systemd/user` on Linux

### Build from source (x64 and ARM64)

The build uses MSVC. Install the [Visual Studio Build Tools](https://visualstudio.microsoft.com/downloads/) with "Desktop development with C++" (and "MSVC Build Tools for ARM64/ARM64EC" on ARM64) on Windows. To skip the automatic detection, set LIB to `;`-separated folders (using WSL paths).

Run make from Linux inside WSL:

```bash
# aarch64-pc-windows-msvc on ARM64
rustup target add x86_64-pc-windows-msvc
make build
make install
```

To build with mingw-w64 instead, add `TARGET=x86_64-pc-windows-gnu` to both make commands.

### Dependencies

- In WSL: systemd 250 or newer, enabled (`/etc/wsl.conf`: `[boot]` `systemd=true`).
- To build: Rust 1.96 or newer via [rustup](https://rustup.rs) with the Windows target and GNU `make`.

## Usage

### Pageant

By default, the relay talks to Pageant (`--pageant`), so no extra configuration is needed.

```ini
[Service]
Environment=RELAY_ARGS="--pageant"
```

### OpenSSH (via named pipe)

To pick a different agent, run
`systemctl --user edit wsl-ssh-agent-relay@.service` and set its [CLI](#cli) arguments, e.g. for the Windows
OpenSSH agent:

```ini
[Service]
Environment=RELAY_ARGS="--pipe openssh-ssh-agent"
```

### CLI

```text
usage: wsl-ssh-agent-relay.exe --pageant | --pipe [NAME]

  --pageant      relay stdin/stdout to a Pageant-compatible agent
  --pipe [NAME]  relay stdin/stdout to a local named pipe agent
                 (default: openssh-ssh-agent), e.g. NAME, \\.\pipe\NAME or //./pipe/NAME
  -h, --help     show this help
```

Exit codes: `0` when the client disconnects, `1` on errors, `2` on missing or invalid arguments.

You can use it without systemd, e.g. with `socat`:

```bash
socat UNIX-LISTEN:"$SSH_AUTH_SOCK",fork,umask=077,unlink-early EXEC:"wsl-ssh-agent-relay.exe --pageant"
```

## Thanks

- [wsl2-ssh-pageant](https://github.com/BlackReloaded/wsl2-ssh-pageant) and [wsl-ssh-pageant](https://github.com/benpye/wsl-ssh-pageant), which this project is based on.

## Contributing

Please feel free to open an [issue](https://github.com/bbx0/wsl-ssh-agent-relay/issues) on GitHub.

## License

[MIT](LICENSE) © 2026 Philipp Micheel

The release binaries include third-party code; see [LICENSE-THIRD-PARTY](LICENSE-THIRD-PARTY).

_This project is not affiliated with or endorsed by Microsoft Corporation._
