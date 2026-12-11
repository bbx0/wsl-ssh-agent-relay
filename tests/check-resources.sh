#!/bin/sh
# SPDX-FileCopyrightText: 2026 Philipp Micheel <bbx0+wsl-ssh-agent-relay@bitdevs.de>
# SPDX-License-Identifier: MIT
#
# Checks the .res file of build.rs: compiles tests/wsl-ssh-agent-relay.rc with llvm-rc
# and compares both files byte by byte. Run from the repository root.
set -eu

LLVM_RC=${LLVM_RC:-llvm-rc}
TARGET=${TARGET:-x86_64-pc-windows-msvc}

version=$(cargo pkgid | grep --only-matching --extended-regexp '[-+.[:alnum:]]+$')
numbers=$(printf '%s' "${version%%[-+]*}" | tr . ,),0
# VS_FF_DEBUG: cargo check below is a dev build (debug assertions)
flags=1
# VS_FF_PRERELEASE: a "-pre" suffix
case ${version%%+*} in *-*) flags=3 ;; esac

mkdir -p target
"$LLVM_RC" /I . "/DVERSION_NUM=$numbers" "/DVERSION_STR=\"$version\"" "/DFILE_FLAGS=$flags" \
	/FO target/llvm-rc.res tests/wsl-ssh-agent-relay.rc

cargo check --quiet --target "$TARGET"
# the newest one (old ones of other build script versions may still be around)
built=$(find "target/$TARGET/debug/build" -path '*wsl-ssh-agent-relay*' -name wsl-ssh-agent-relay.res -printf '%T@ %p\n' |
	sort --numeric-sort | tail -n 1 | cut -d ' ' -f 2-)

if cmp "target/llvm-rc.res" "$built"; then
	echo "OK: $built is the same as llvm-rc makes"
else
	echo "DIFFERENT: $built and target/llvm-rc.res" >&2
	exit 1
fi
