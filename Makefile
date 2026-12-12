#!/usr/bin/env -S make -f
# SPDX-FileCopyrightText: 2026 Philipp Micheel <bbx0+wsl-ssh-agent-relay@bitdevs.de>
# SPDX-License-Identifier: MIT

#
# Makefile to build or install from within the WSL
#
# Usage:
#	Install (a prebuilt binary):
#		make install
#
#	Build and Install (with Visual Studio Build Tools installed on the Windows Host):
#		make build
#		make install
#
#	Uninstall:
#		make uninstall
#
#	Make the release tarballs in target/:
#		make dist
#
# Build dependencies:
# WSL:
#  - [rustup](https://rustup.rs) with the Windows MSVC target `rustup target add x86_64-pc-windows-msvc aarch64-pc-windows-msvc`
#  - To skip automatic LIB detection, set `LIB` to `;`-separated folders using WSL paths. This requires a single TARGET.
#    - make build TARGET=x86_64-pc-windows-msvc LIB=/mnt/c/..;/mnt/c/..
#    - make dist TARGET=x86_64-pc-windows-msvc DIST_ARCHS=x86_64 LIB=/mnt/c/..;/mnt/c/..
# Windows:
#  - [Visual Studio Build Tools](https://visualstudio.microsoft.com/downloads/) with "Desktop development with C++" and the "MSVC Build Tools for ARM64/ARM64EC".
#

.DEFAULT_GOAL	:= build
.DELETE_ON_ERROR:
MAKEFLAGS		+= --no-builtin-rules --warn-undefined-variables
SHELL			= /bin/sh

# Per-user install by default
DESTDIR ?=
PREFIX ?= $(HOME)/.local
bindir ?= $(PREFIX)/bin
systemduserunitdir ?= $(PREFIX)/share/systemd/user
# The exe must live on the Windows file system (exes on the WSL file system start slowly).
# Default: %LOCALAPPDATA%/Programs/wsl-ssh-agent-relay
WINDOWS_BINDIR ?= $(eval WINDOWS_BINDIR := $(windows_localappdata)/Programs/wsl-ssh-agent-relay)$(WINDOWS_BINDIR)
windows_localappdata = $(or $(call wsl_paths,$(call win_cmd,echo %LOCALAPPDATA%)),$(error Could not determine %LOCALAPPDATA% (not inside WSL?), set WINDOWS_BINDIR))

CARGO		?= cargo
GREP		?= grep
GZIP_BIN	?= gzip
SHA256SUM	?= sha256sum
TAR			?= tar

# Visual Studio Build Tools required for: x86_64-pc-windows-msvc or aarch64-pc-windows-msvc
host_arch = $(eval host_arch := $(shell uname --machine))$(host_arch)
TARGET ?= $(if $(filter aarch64 arm64,$(host_arch)),aarch64,x86_64)-pc-windows-msvc
MSVC_LINKER ?= rust-lld

# Visual Studio C++ Build Tools: setup LIB to point to the Windows Host from within WSL
# (a LIB set by hand is used for every target, so leave it unset for make dist)
LIB ?=
msvc_lib_env = $(or $(LIB),$(msvc_lib),$(error Could not get the MSVC libraries from vcvarsall.bat: install the Visual Studio Build Tools with "Desktop development with C++" (in Windows), or set LIB))
VSWHERE ?= /mnt/c/Program Files (x86)/Microsoft Visual Studio/Installer/vswhere.exe
msvc_lib = $(call wsl_paths,$(call win_cmd,call "$(msvc_vcvarsall)" $(if $(findstring aarch64,$*),arm64,x64) '>nul' '&&' if defined LIB echo '!LIB!'))
msvc_vcvarsall = $(eval msvc_vcvarsall := $(shell "$(VSWHERE)" -utf8 -latest -products '*' -requires 'Microsoft.VisualStudio.Component.VC.Tools.*' -find 'VC\Auxiliary\Build\vcvarsall.bat' | tr --delete '\r'))$(msvc_vcvarsall)

# $(call shell_quote,TEXT): TEXT as one single-quoted shell word (Windows paths may contain ').
shell_quote = '$(subst ','\'',$(1))'
# $(call win_cmd,WORDS): output of a cmd.exe command line, run from WSL. Each word is a separate argument.
win_cmd = $(shell cd /mnt/c/Windows/System32 2>/dev/null; cmd.exe /d /v:on /c $(1) | tr --delete '\r')
# $(call wsl_paths,PATHS): ';'-separated Windows paths as WSL paths.
wsl_paths = $(shell set -f; IFS=';'; paths=$(call shell_quote,$(1)); for path in $$paths; do [ -n "$$path" ] && wslpath -u "$$path"; done | paste --serial --delimiters=';')

# All builds: build paths stripped from the binary. Cargo joins the rustflags arrays of all --config.
target/%/release/wsl-ssh-agent-relay.exe:		build_args	 = --config 'target.$*.rustflags = ["--remap-path-prefix", "$(HOME)=/build"]'
target/%/release/wsl-ssh-agent-relay.exe:		build_args	+= --config 'target.$*.rustflags = ["--remap-path-prefix", "$(CURDIR)=/build"]'
target/%/release/wsl-ssh-agent-relay.exe:		build_env	 =
# MSVC: Hybrid CRT https://github.com/rust-lang/rust/issues/153568
target/%-msvc/release/wsl-ssh-agent-relay.exe:	build_args	+= --config 'target.$*.linker = "$(MSVC_LINKER)"'
target/%-msvc/release/wsl-ssh-agent-relay.exe:	build_args	+= --config 'target.$*.rustflags = ["-C", "target-feature=+crt-static", "-C", "link-arg=/NODEFAULTLIB:libucrt.lib", "-C", "link-arg=ucrt.lib"]'
target/%-msvc/release/wsl-ssh-agent-relay.exe:	build_env	+= LIB=$(call shell_quote,$(msvc_lib_env))

# Always run cargo, it knows when the exe is up to date.
# RUSTFLAGS would replace the --config rustflags above (even when empty), so cargo doesn't get it.
target/%/release/wsl-ssh-agent-relay.exe: FORCE
	env --unset=RUSTFLAGS --unset=CARGO_ENCODED_RUSTFLAGS $(build_env) $(CARGO) build --release --locked --target $* $(build_args)

build: target/$(TARGET)/release/wsl-ssh-agent-relay.exe

test:
	$(CARGO) test

# Installs the units, copies the exe to $(WINDOWS_BINDIR) and symlinks it into $(bindir)
install:
	@install --verbose -D --mode=644 --target-directory="$(DESTDIR)$(systemduserunitdir)" contrib/systemd/wsl-ssh-agent-relay.socket
	@install --verbose -D --mode=644 --target-directory="$(DESTDIR)$(systemduserunitdir)" contrib/systemd/wsl-ssh-agent-relay@.service
	@install --verbose -D --mode=755 --target-directory="$(DESTDIR)$(WINDOWS_BINDIR)"	target/$(TARGET)/release/wsl-ssh-agent-relay.exe
	@install --verbose --directory "$(DESTDIR)$(bindir)"
	@ln --verbose --symbolic --force "$(WINDOWS_BINDIR)/wsl-ssh-agent-relay.exe" "$(DESTDIR)$(bindir)/wsl-ssh-agent-relay.exe"

uninstall:
	@rm --verbose --force "$(DESTDIR)$(systemduserunitdir)/wsl-ssh-agent-relay.socket"
	@rm --verbose --force "$(DESTDIR)$(systemduserunitdir)/wsl-ssh-agent-relay@.service"
	@rm --verbose --force "$(DESTDIR)$(bindir)/wsl-ssh-agent-relay.exe"
	@rm --verbose --force "$(DESTDIR)$(WINDOWS_BINDIR)/wsl-ssh-agent-relay.exe"
	@rmdir --verbose --ignore-fail-on-non-empty "$(DESTDIR)$(WINDOWS_BINDIR)"

# Release tarballs
DIST_ARCHS ?= x86_64 aarch64
version = $(eval version := $(or $(shell $(CARGO) pkgid | $(GREP) --only-matching --extended-regexp '[-+.[:alnum:]]+$$'),$(error Could not determine the version with $(CARGO) pkgid)))$(version)
# https://www.gnu.org/software/tar/manual/html_node/Reproducibility.html
tar_create := $(TAR) --create --use-compress-program='$(GZIP_BIN) --best --no-name' --sort=name --format=posix --pax-option='exthdr.name=%d/PaxHeaders/%f' --pax-option='delete=atime,delete=ctime' --mtime=@0 --numeric-owner --owner=0 --group=0 --mode='go+u,go-w'

$(addprefix dist-,$(DIST_ARCHS)): dist-%: target/%-pc-windows-msvc/release/wsl-ssh-agent-relay.exe Makefile README.md CHANGELOG.md LICENSE LICENSE-THIRD-PARTY contrib/systemd/wsl-ssh-agent-relay.socket contrib/systemd/wsl-ssh-agent-relay@.service
	$(tar_create) --file=target/wsl-ssh-agent-relay-$(version)-$*.tar.gz --transform 's|^|wsl-ssh-agent-relay-$(version)/|' $^

dist: $(addprefix dist-,$(DIST_ARCHS))
	env --chdir=target $(SHA256SUM) --binary $(patsubst %,wsl-ssh-agent-relay-$(version)-%.tar.gz,$(DIST_ARCHS)) > target/SHA256SUMS

clean:
	$(CARGO) clean

FORCE:
.PHONY: build test install uninstall dist $(addprefix dist-,$(DIST_ARCHS)) clean FORCE
