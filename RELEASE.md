<!-- SPDX-FileCopyrightText: 2026 Philipp Micheel <bbx0+wsl-ssh-agent-relay@bitdevs.de> -->
<!-- SPDX-License-Identifier: MIT -->

# Release

1. Bump `version` in `Cargo.toml`.

1. Update the download URL in `README.md`.

1. In `CHANGELOG.md`, rename `[Unreleased]` to `[X.Y.Z] - YYYY-MM-DD`, add a new empty `[Unreleased]`
   section, and update the compare links at the bottom.

1. If dependencies changed, update `LICENSE-THIRD-PARTY`.

1. Check:

   ```bash
   cargo fmt --check
   cargo clippy --target x86_64-pc-windows-msvc -- --deny warnings
   make test
   reuse lint
   cargo publish --dry-run --allow-dirty --no-verify
   ```

1. Build `target/wsl-ssh-agent-relay-X.Y.Z-{x86_64,aarch64}.tar.gz` and `target/SHA256SUMS` with MSVC
   (needs the Visual Studio Build Tools on the Windows host with "Desktop development with C++" and
   "MSVC Build Tools for ARM64/ARM64EC", and
   `rustup target add x86_64-pc-windows-msvc aarch64-pc-windows-msvc`):

   ```bash
   make clean dist
   ```

1. Check that the exes only link Windows DLLs (no `VCRUNTIME140.dll`):

   ```bash
   objdump -p target/{x86_64,aarch64}-pc-windows-msvc/release/wsl-ssh-agent-relay.exe | grep -e 'file format' -e 'DLL Name'
   ```

1. Install the tarball in WSL and check `ssh-add -L`.

1. Publish:

   ```bash
   git commit --all --message "release vX.Y.Z"
   git tag --annotate vX.Y.Z --message "vX.Y.Z"
   git push origin main vX.Y.Z
   gh release create vX.Y.Z --generate-notes --verify-tag \
     target/wsl-ssh-agent-relay-X.Y.Z-{x86_64,aarch64}.tar.gz target/SHA256SUMS
   cargo publish --no-verify
   ```
