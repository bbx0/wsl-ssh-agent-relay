<!-- SPDX-FileCopyrightText: 2026 Philipp Micheel <bbx0+wsl-ssh-agent-relay@bitdevs.de> -->
<!-- SPDX-License-Identifier: MIT -->

# wsl-ssh-agent-relay

[![GitHub](https://img.shields.io/badge/GitHub-black?logo=github&logoColor=white)](https://github.com/bbx0/wsl-ssh-agent-relay)
[![standard-readme compliant](https://img.shields.io/badge/readme%20style-standard-brightgreen.svg)](https://github.com/RichardLitt/standard-readme)
[![REUSE status](https://img.shields.io/reuse/compliance/github.com%2Fbbx0%2Fwsl-ssh-agent-relay?label=REUSE&color=brightgreen)](https://api.reuse.software/info/github.com/bbx0/wsl-ssh-agent-relay)

Use the keys of a Windows ssh-agent like Pageant or OpenSSH from inside WSL.

`wsl-ssh-agent-relay.exe` is a small Windows program that speaks the ssh-agent protocol on stdin/stdout and forwards each request to an agent running on Windows. On the WSL side, systemd socket activation creates a regular `SSH_AUTH_SOCK`, so `ssh`, `ssh-add`, `git` and friends inside WSL can use keys that never leave Windows.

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
| `--pageant` | Pageant window + shared memory (`WM_COPYDATA`) | PuTTY Pageant |
| `--pipe [NAME]` | named pipe, by default `\\.\pipe\openssh-ssh-agent` | Windows OpenSSH `ssh-agent` service, 1Password, Bitwarden |

The relay forwards the client's socket communication over stdin/stdout to the Windows agent.

This is not ssh agent forwarding (`ssh -A`), which passes an agent on to a remote host. It connects WSL to the local Windows agent, and you can still use `ssh -A` on top of it.

## Install

Prerequisite: [WSL2 with `systemd`](https://learn.microsoft.com/en-us/windows/wsl/systemd) 250 or newer enabled. This is the default for most distros.

Run the following from Linux inside WSL:

```bash
# Download and extract the release archive (use aarch64 instead of x86_64 on ARM64)
curl -fsSLO https://github.com/bbx0/wsl-ssh-agent-relay/releases/download/v0.1.0/wsl-ssh-agent-relay-0.1.0-x86_64.tar.gz
tar -xzf wsl-ssh-agent-relay-0.1.0-x86_64.tar.gz
cd wsl-ssh-agent-relay-0.1.0

# Install the binary and systemd units
make install

# Enable and start the socket
systemctl --user daemon-reload
systemctl --user enable --now wsl-ssh-agent-relay.socket

# Point ssh at the socket in your shell configuration ~/.bashrc or ~/.zshrc
export SSH_AUTH_SOCK="$XDG_RUNTIME_DIR/wsl-ssh-agent-relay.sock"
# or for fish ~/.config/fish/config.fish
set -x SSH_AUTH_SOCK "$XDG_RUNTIME_DIR/wsl-ssh-agent-relay.sock"
```

Restart your shell (or `source` your config file), then verify that your keys are visible.

The relay defaults to Pageant. If you use Windows OpenSSH, 1Password, or Bitwarden, switch to OpenSSH mode first, see [Usage](#usage).

```bash
ssh-add -L
```

By default, `make install` places files in:

- Windows executable: `%LOCALAPPDATA%\Programs\wsl-ssh-agent-relay\wsl-ssh-agent-relay.exe` (symlinked into `~/.local/bin` in WSL)
- Systemd units: `~/.local/share/systemd/user`

### Uninstall

```bash
systemctl --user disable --now wsl-ssh-agent-relay.socket
make uninstall
```

## Usage

### Pageant

The relay targets Pageant (`--pageant`) by default, so no extra configuration is needed.

### OpenSSH (via named pipe)

To use the Windows OpenSSH agent, 1Password, Bitwarden, or another named-pipe agent, edit the service unit.

```bash
systemctl --user edit wsl-ssh-agent-relay@.service
```

Add an override to the `\\.\pipe\openssh-ssh-agent` named pipe used by all the agents:

```ini
[Service]
Environment=RELAY_ARGS="--pipe openssh-ssh-agent"
```

### Without systemd

You can run the relay directly with `socat`:

```bash
socat UNIX-LISTEN:"$SSH_AUTH_SOCK",fork,umask=077,unlink-early EXEC:"wsl-ssh-agent-relay.exe --pageant"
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

## Thanks

- [wsl2-ssh-pageant](https://github.com/BlackReloaded/wsl2-ssh-pageant) and [wsl-ssh-pageant](https://github.com/benpye/wsl-ssh-pageant), which this project is based on.

## Contributing

Please feel free to open an [issue](https://github.com/bbx0/wsl-ssh-agent-relay/issues) on GitHub.

## License

[MIT](LICENSE) © 2026 Philipp Micheel

The release binaries include third-party code, see [LICENSE-THIRD-PARTY](LICENSE-THIRD-PARTY).

_This project is not affiliated with or endorsed by Microsoft Corporation._
