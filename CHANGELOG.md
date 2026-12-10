<!-- SPDX-FileCopyrightText: 2026 Philipp Micheel <bbx0+wsl-ssh-agent-relay@bitdevs.de> -->
<!-- SPDX-License-Identifier: MIT -->

# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.1.0] - YYYY-MM-DD

### Added

- Relay the ssh-agent protocol from stdin/stdout to Pageant (`--pageant`) or a local named pipe (`--pipe [NAME]`).
- systemd socket and service units to expose the relay as `SSH_AUTH_SOCK` inside WSL.
- `Makefile` to build (GNU or MSVC), install from WSL, and create a release tarball with an MSVC-built exe.

[Unreleased]: https://github.com/bbx0/wsl-ssh-agent-relay/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/bbx0/wsl-ssh-agent-relay/releases/tag/v0.1.0
