// SPDX-FileCopyrightText: 2026 Philipp Micheel <bbx0+wsl-ssh-agent-relay@bitdevs.de>
// SPDX-License-Identifier: MIT

// No console window pops up when launched from WSL.
#![windows_subsystem = "windows"]

mod args;
#[cfg(windows)]
mod pageant;
#[cfg(windows)]
mod pipe;
mod protocol;
#[cfg(windows)]
mod relay;

#[cfg(windows)]
use args::Command;
#[cfg(windows)]
use std::os::windows::io::AsRawHandle;
use std::process::ExitCode;

/// Returning from `main` ends the process, including an agent thread that may still be stuck.
#[cfg(windows)]
fn main() -> ExitCode {
    // Started directly on Windows (double-click, cmd.exe) instead of by WSL or systemd: the program has no console, so anything printed would be lost.
    if std::io::stderr().as_raw_handle().is_null() {
        show_usage_popup();
        return ExitCode::from(2);
    }

    let argv: Vec<String> = std::env::args().skip(1).collect();
    // Errors go to stderr (the journal under systemd) and
    // stdout carries the agent replies (not logged in systemd).
    match args::parse(&argv) {
        Some(Command::Help) => {
            print!("{}", args::USAGE);
            ExitCode::SUCCESS
        }
        Some(Command::Pageant) => match relay::to_pageant() {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("wsl-ssh-agent-relay[{}]: {e}", std::process::id());
                ExitCode::FAILURE
            }
        },
        Some(Command::Pipe(name)) => match relay::to_pipe(name) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("wsl-ssh-agent-relay[{}]: {e}", std::process::id());
                ExitCode::FAILURE
            }
        },
        None => {
            eprint!("{}", args::USAGE);
            ExitCode::from(2)
        }
    }
}

#[cfg(windows)]
fn show_usage_popup() {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONINFORMATION, MB_OK, MessageBoxW};

    let text = format!(
        "Start this program from WSL, see the README.\n\n{}",
        args::USAGE
    );
    let text: Vec<u16> = text.encode_utf16().chain([0]).collect();
    // SAFETY: both strings are NUL-terminated UTF-16; a null owner window is allowed.
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            text.as_ptr(),
            windows_sys::w!("wsl-ssh-agent-relay"),
            MB_OK | MB_ICONINFORMATION,
        );
    }
}

/// Stand-in so the unit tests run on the Linux host.
#[cfg(not(windows))]
fn main() -> ExitCode {
    eprint!(
        "!! This program must be compiled for Windows !!\n\n{}",
        args::USAGE
    );
    ExitCode::FAILURE
}
