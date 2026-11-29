// SPDX-FileCopyrightText: 2026 Philipp Micheel <bbx0+wsl-ssh-agent-relay@bitdevs.de>
// SPDX-License-Identifier: MIT

//! Connects to an ssh-agent on a local named pipe (e.g. from Windows OpenSSH).

use std::fs::{File, OpenOptions};
use std::io;
use std::os::windows::fs::OpenOptionsExt;
use std::thread;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::ERROR_PIPE_BUSY;
use windows_sys::Win32::Storage::FileSystem::SECURITY_IDENTIFICATION;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
const CONNECT_RETRY: Duration = Duration::from_millis(50);

/// Open the local pipe `name`, waiting while all its instances are busy. A missing pipe fails at once.
pub fn connect(name: &str) -> io::Result<File> {
    let path = format!(r"\\.\pipe\{name}");
    let deadline = Instant::now() + CONNECT_TIMEOUT;
    loop {
        // Identification level: the server may learn who we are, but can't impersonate us
        let result = OpenOptions::new()
            .read(true)
            .write(true)
            .security_qos_flags(SECURITY_IDENTIFICATION)
            .open(&path);
        match result {
            Ok(pipe) => return Ok(pipe),
            Err(e) if is_not_ready(&e) && Instant::now() < deadline => thread::sleep(CONNECT_RETRY),
            Err(e) => {
                return Err(io::Error::new(
                    e.kind(),
                    format!("agent pipe {path} not available: {e}"),
                ));
            }
        }
    }
}

/// All instances of the pipe are busy.
fn is_not_ready(e: &io::Error) -> bool {
    let code = e.raw_os_error().map(i32::cast_unsigned);
    code == Some(ERROR_PIPE_BUSY)
}
