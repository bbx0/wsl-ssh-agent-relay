// SPDX-FileCopyrightText: 2026 Philipp Micheel <bbx0+wsl-ssh-agent-relay@bitdevs.de>
// SPDX-License-Identifier: MIT

//! Talks to a Pageant-compatible agent via the `WM_COPYDATA` + named shared memory protocol.

use std::ffi::{CStr, CString};
use std::io;
use std::os::windows::io::{AsRawHandle, HandleOrNull, OwnedHandle};
use std::ptr::{self, NonNull};
use std::slice;

use windows_sys::Win32::Foundation::{INVALID_HANDLE_VALUE, LPARAM};
use windows_sys::Win32::System::DataExchange::COPYDATASTRUCT;
use windows_sys::Win32::System::Memory::{
    CreateFileMappingA, FILE_MAP_WRITE, MEMORY_MAPPED_VIEW_ADDRESS, MapViewOfFile, PAGE_READWRITE,
    UnmapViewOfFile,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{FindWindowW, SendMessageW, WM_COPYDATA};
use windows_sys::w;

use crate::protocol::{self, HEADER_LEN, MAX_MSG_LEN};

/// Pageant fails any reply larger than the map, so size it for the largest message we accept.
const MAP_SIZE: usize = HEADER_LEN + MAX_MSG_LEN;
/// Putty `AGENT_COPYDATA_ID`: magic `dwData` that marks a `WM_COPYDATA` as an agent request.
const AGENT_COPYDATA_ID: usize = 0x804e_50ba;

/// Send one request and read the reply. Blocks until Pageant answers; the caller enforces a timeout.
pub fn query(request: &[u8]) -> io::Result<Vec<u8>> {
    debug_assert!(
        request.len() <= MAP_SIZE,
        "read_message caps requests at MAP_SIZE"
    );

    // SAFETY: both arguments are valid NUL-terminated UTF-16 string literals.
    let hwnd = unsafe { FindWindowW(w!("Pageant"), w!("Pageant")) };
    if hwnd.is_null() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            "Pageant window not found! Is the agent running?",
        ));
    }

    // One process per connection, requests are sequential and a failed request ends the process,
    // so the PID makes the name unique. Pageant expects it as a NUL-terminated ANSI string.
    let map_name = CString::new(format!("WSLPageantRequest{}", std::process::id()))
        .expect("no NUL in map name");
    let mut shm = SharedMemory::new(&map_name)?;
    shm.write(request);

    let data = COPYDATASTRUCT {
        dwData: AGENT_COPYDATA_ID,
        cbData: u32::try_from(map_name.as_bytes_with_nul().len()).expect("short map name"),
        lpData: map_name.as_ptr().cast_mut().cast(),
    };
    // WM_COPYDATA handlers return TRUE (non-zero) once the request is processed.
    // SAFETY: `data` and the map name it points to outlive the synchronous call; Pageant only
    // reads them.
    if unsafe { SendMessageW(hwnd, WM_COPYDATA, 0, ptr::from_ref(&data) as LPARAM) } == 0 {
        return Err(io::Error::other(
            "Pageant rejected the request (WM_COPYDATA failed)",
        ));
    }

    // Pageant wrote the reply in place, framed like any other agent message.
    let Some(reply) = protocol::read_message(&mut shm.as_slice())? else {
        return Err(io::Error::new(
            io::ErrorKind::UnexpectedEof,
            "empty reply from Pageant",
        ));
    };
    Ok(reply)
}

/// A named, pagefile-backed file mapping of `MAP_SIZE` bytes, mapped writable into this process.
struct SharedMemory {
    view: NonNull<u8>,
    /// Closed after `Drop::drop` has unmapped the view (fields drop after the struct's own `drop`).
    _mapping: OwnedHandle,
}

impl SharedMemory {
    fn new(name: &CStr) -> io::Result<Self> {
        let size = u32::try_from(MAP_SIZE).expect("MAP_SIZE fits in u32");
        // SAFETY: `name` is NUL-terminated. Null security attributes give the default DACL with the
        // current user as owner, which is what Pageant checks. The result is null on failure and
        // otherwise a handle we own.
        let mapping = unsafe {
            HandleOrNull::from_raw_handle(CreateFileMappingA(
                INVALID_HANDLE_VALUE,
                ptr::null(),
                PAGE_READWRITE,
                0,
                size,
                name.as_ptr().cast(),
            ))
        };
        let mapping = OwnedHandle::try_from(mapping).map_err(|_| io::Error::last_os_error())?;

        // SAFETY: `mapping` is a valid mapping of `MAP_SIZE` bytes.
        let view =
            unsafe { MapViewOfFile(mapping.as_raw_handle(), FILE_MAP_WRITE, 0, 0, MAP_SIZE) };
        let Some(view) = NonNull::new(view.Value.cast()) else {
            return Err(io::Error::last_os_error());
        };
        Ok(Self {
            view,
            _mapping: mapping,
        })
    }

    fn write(&mut self, data: &[u8]) {
        // SAFETY: the view is `MAP_SIZE` writable bytes; `&mut self` makes this the only borrow.
        let buf = unsafe { slice::from_raw_parts_mut(self.view.as_ptr(), MAP_SIZE) };
        buf[..data.len()].copy_from_slice(data);
    }

    const fn as_slice(&self) -> &[u8] {
        // SAFETY: the view is `MAP_SIZE` readable bytes. Pageant only writes to it while
        // `SendMessageW` runs; we read it only after that returned successfully.
        unsafe { slice::from_raw_parts(self.view.as_ptr(), MAP_SIZE) }
    }
}

impl Drop for SharedMemory {
    fn drop(&mut self) {
        let addr = MEMORY_MAPPED_VIEW_ADDRESS {
            Value: self.view.as_ptr().cast(),
        };
        // SAFETY: `addr` came from `MapViewOfFile` and is unmapped exactly once.
        unsafe { UnmapViewOfFile(addr) };
    }
}
