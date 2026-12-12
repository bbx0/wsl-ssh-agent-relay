// SPDX-FileCopyrightText: 2026 Philipp Micheel <bbx0+wsl-ssh-agent-relay@bitdevs.de>
// SPDX-License-Identifier: MIT

//! Link the Windows resources: the application manifest and the version info.
//! (MSVC targets only)
//!
//! If you change this, change `tests/wsl-ssh-agent-relay.rc` the same way and run `tests/check-resources.sh`:
//! it compares the `.res` file with the one llvm-rc (like rc.exe) makes from the `.rc` file.

use std::env;
use std::path::PathBuf;

/// Common Controls v6, DPI awareness, `asInvoker` and UTF-8, see the file.
const MANIFEST: &[u8] = include_bytes!("wsl-ssh-agent-relay.exe.manifest");

/// The version info strings.
const VERSION_STRINGS: &[(&str, &str)] = &[
    ("CompanyName", "Philipp Micheel"),
    // Shown as the process name in the Task Manager
    ("FileDescription", env!("CARGO_PKG_NAME")),
    ("FileVersion", env!("CARGO_PKG_VERSION")),
    ("InternalName", env!("CARGO_PKG_NAME")),
    (
        "LegalCopyright",
        "Copyright (c) 2026 Philipp Micheel, MIT License",
    ),
    ("OriginalFilename", concat!(env!("CARGO_PKG_NAME"), ".exe")),
    ("ProductName", env!("CARGO_PKG_NAME")),
    ("ProductVersion", env!("CARGO_PKG_VERSION")),
];

/// The language of all resources: en-US, 0x0409 (`MAKELANGID(LANG_ENGLISH 0x09, SUBLANG_ENGLISH_US 0x01)` in the SDK).
const LANG_EN_US: u16 = (0x01 << 10) | 0x09;

fn main() {
    // A new package version also reruns this: the `env!("CARGO_PKG_VERSION…")` values are compiled in,
    // so rustc tracks them and Cargo rebuilds (and so reruns) the build script when they change.
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-changed=wsl-ssh-agent-relay.exe.manifest");
    if env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc") {
        return;
    }

    let file = resource::file(&version_info::encode(), MANIFEST);
    let path = PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR is set by Cargo"))
        .join("wsl-ssh-agent-relay.res");
    std::fs::write(&path, file).expect("writing the resource file");
    println!("cargo::rustc-link-arg-bins={}", path.display());
    // link.exe writes its own manifest by default (/MANIFEST, a side-by-side .manifest file), rust-lld does not.
    println!("cargo::rustc-link-arg-bins=/MANIFEST:NO");
}

/// The [`.res` file](https://learn.microsoft.com/en-us/windows/win32/menurc/resource-file-formats) format.
/// ```text
/// wsl-ssh-agent-relay.res
/// |- RESOURCEHEADER: empty entry (marks a 32-bit .res file)
/// |- RESOURCEHEADER: RT_VERSION, VS_VERSION_INFO, en-US
/// |  `- VS_VERSIONINFO
/// `- RESOURCEHEADER: RT_MANIFEST, CREATEPROCESS_MANIFEST_RESOURCE_ID, en-US
///    `- wsl-ssh-agent-relay.exe.manifest
/// ```
mod resource {
    use super::{LANG_EN_US, VecExt};

    /// The `.res` file: with the `version_info` and the `manifest` resource.
    pub fn file(version_info: &[u8], manifest: &[u8]) -> Vec<u8> {
        let mut buf = EMPTY_ENTRY.to_vec();
        write(&mut buf, &VERSION_HEADER, version_info);
        write(&mut buf, &MANIFEST_HEADER, manifest);
        buf
    }

    /// A `RESOURCEHEADER` without `DataSize`, from `HeaderSize` on, as bytes
    /// (little-endian: the low byte first).
    type Header = [u8; 28];

    /// The header of the version info: `RT_VERSION` (16, winuser.h), `VS_VERSION_INFO` (1, verrsrc.h).
    const VERSION_HEADER: Header = header(16, 1);

    /// The header of the manifest: `RT_MANIFEST` (24), `CREATEPROCESS_MANIFEST_RESOURCE_ID` (1) (winuser.h).
    const MANIFEST_HEADER: Header = header(24, 1);

    /// The empty entry at the start, which marks a 32-bit `.res` file.
    #[rustfmt::skip]
    const EMPTY_ENTRY: [u8; 32] = [
        0x00, 0x00, 0x00, 0x00,     // DataSize: 0
        0x20, 0x00, 0x00, 0x00,     // HeaderSize: 32
        0xff, 0xff, 0x00, 0x00,     // Type: the ordinal 0
        0xff, 0xff, 0x00, 0x00,     // Name: the ordinal 0
        0x00, 0x00, 0x00, 0x00,     // DataVersion
        0x00, 0x00,                 // MemoryFlags
        0x00, 0x00,                 // LanguageId
        0x00, 0x00, 0x00, 0x00,     // Version
        0x00, 0x00, 0x00, 0x00,     // Characteristics
    ];

    /// A [`RESOURCEHEADER`](https://learn.microsoft.com/en-us/windows/win32/menurc/resourceheader)
    /// with the ordinals `type_id` and `name_id`, in en-US.
    /// `0xffff` marks that a number (ordinal) follows as type or name, instead of a string.
    #[rustfmt::skip]
    const fn header(type_id: u8, name_id: u8) -> Header {
        let [lang_lo, lang_hi] = LANG_EN_US.to_le_bytes();
        [
            0x20, 0x00, 0x00, 0x00,         // HeaderSize: 32
            0xff, 0xff, type_id, 0x00,      // Type: the ordinal type_id
            0xff, 0xff, name_id, 0x00,      // Name: the ordinal name_id
            0x00, 0x00, 0x00, 0x00,         // DataVersion
            0x30, 0x00,                     // MemoryFlags: MOVEABLE | PURE (0x0030), as rc.exe writes
            lang_lo, lang_hi,               // LanguageId: en-US (0x0409)
            0x00, 0x00, 0x00, 0x00,         // Version
            0x00, 0x00, 0x00, 0x00,         // Characteristics
        ]
    }

    /// Write a resource: `DataSize`, the `header` and the `data` (DWORD aligned).
    fn write(buf: &mut Vec<u8>, header: &Header, data: &[u8]) {
        buf.put_u32(u32::try_from(data.len()).expect("a resource below 4 GiB")); // DataSize
        buf.extend_from_slice(header);
        buf.extend_from_slice(data);
        buf.align4();
    }
}

/// The [`VS_VERSIONINFO`](https://learn.microsoft.com/en-us/windows/win32/menurc/vs-versioninfo) resource.
/// ```text
/// |  `- VS_VERSIONINFO
/// |     |- VS_FIXEDFILEINFO: the version numbers
/// |     |- StringFileInfo
/// |     |  `- StringTable "040904B0" (en-US, UTF-16LE)
/// |     |     `- String: one per entry of VERSION_STRINGS
/// |     `- VarFileInfo
/// |        `- Var "Translation": en-US, UTF-16LE
/// ```
mod version_info {
    use super::{LANG_EN_US, VERSION_STRINGS, VecExt};

    /// The code page of the strings: UTF-16LE, 1200
    const CP_UTF16LE: u16 = 1200;

    /// The version info `VERSION_STRINGS` as bytes, laid out as `tests/wsl-ssh-agent-relay.rc`.
    pub fn encode() -> Vec<u8> {
        let mut buf = Vec::new();
        // VS_VERSIONINFO with the VS_FIXEDFILEINFO
        write_block_binary(&mut buf, "VS_VERSION_INFO", &FIXED_FILE_INFO, |buf| {
            write_block_no_value(buf, "StringFileInfo", |buf| {
                write_block_no_value(buf, LANG_CODEPAGE, |buf| {
                    for &(key, value) in VERSION_STRINGS {
                        write_block_text(buf, key, value);
                    }
                });
            });
            write_block_no_value(buf, "VarFileInfo", |buf| {
                write_block_binary(buf, "Translation", &TRANSLATION, |_| {});
            });
        });
        buf
    }

    /// [`VS_FIXEDFILEINFO`](https://learn.microsoft.com/en-us/windows/win32/api/verrsrc/ns-verrsrc-vs_fixedfileinfo)
    /// with version taken from cargo
    #[rustfmt::skip] // aligned comments: rustfmt has no option for them
    const FIXED_FILE_INFO: [u8; 52] = {
        let (Ok(major), Ok(minor), Ok(patch)) = (
            u8::from_str_radix(env!("CARGO_PKG_VERSION_MAJOR"), 10),
            u8::from_str_radix(env!("CARGO_PKG_VERSION_MINOR"), 10),
            u8::from_str_radix(env!("CARGO_PKG_VERSION_PATCH"), 10),
        ) else {
            panic!("version numbers up to 255");
        };
        // VS_FF_PRERELEASE (0x02) for a pre-release version
        let flags = if env!("CARGO_PKG_VERSION_PRE").is_empty() { 0x00 } else { 0x02 };
        [
            0xbd, 0x04, 0xef, 0xfe,    // dwSignature: VS_FFI_SIGNATURE (0xfeef04bd)
            0x00, 0x00, 0x01, 0x00,    // dwStrucVersion: VS_FFI_STRUCVERSION (0x00010000)
            minor, 0x00, major, 0x00,  // dwFileVersionMS: major.minor
            0x00, 0x00, patch, 0x00,   // dwFileVersionLS: patch.0
            minor, 0x00, major, 0x00,  // dwProductVersionMS: major.minor
            0x00, 0x00, patch, 0x00,   // dwProductVersionLS: patch.0
            0x3f, 0x00, 0x00, 0x00,    // dwFileFlagsMask: VS_FFI_FILEFLAGSMASK (0x3f)
            flags, 0x00, 0x00, 0x00,   // dwFileFlags: 0 or VS_FF_PRERELEASE
            0x04, 0x00, 0x04, 0x00,    // dwFileOS: VOS_NT_WINDOWS32 (0x00040004)
            0x01, 0x00, 0x00, 0x00,    // dwFileType: VFT_APP (1)
            0x00, 0x00, 0x00, 0x00,    // dwFileSubtype: VFT2_UNKNOWN (0)
            0x00, 0x00, 0x00, 0x00,    // dwFileDateMS
            0x00, 0x00, 0x00, 0x00,    // dwFileDateLS
        ]
    };

    /// The `Translation` value: the same lang-codepage as the `StringTable` key, as bytes.
    #[rustfmt::skip] // aligned comments: rustfmt has no option for them
    const TRANSLATION: [u8; 4] = {
        let [lang_lo, lang_hi] = LANG_EN_US.to_le_bytes();
        let [cp_lo, cp_hi] = CP_UTF16LE.to_le_bytes();
        [
            lang_lo, lang_hi,   // language: en-US (0x0409)
            cp_lo, cp_hi,       // code page: UTF-16LE (1200, 0x04B0)
        ]
    };

    /// The `StringTable` key: the lang-codepage of `TRANSLATION` as hex.
    const LANG_CODEPAGE: &str = match TRANSLATION {
        [0x09, 0x04, 0xb0, 0x04] => "040904B0", // en-US (0x0409), UTF-16LE (1200, 0x04B0)
        _ => panic!("add the StringTable key for this TRANSLATION"),
    };

    /// `wType`: the kind of the `Value`.
    enum WType {
        Binary = 0,
        Text = 1,
    }

    /// A block without a value, only `children`. `wType` is `Text`, as rc.exe writes.
    fn write_block_no_value(buf: &mut Vec<u8>, key: &str, children: impl FnOnce(&mut Vec<u8>)) {
        write_block(buf, key, 0, WType::Text, &[], children);
    }

    /// A block with a binary `value`: `wValueLength` in bytes.
    fn write_block_binary(
        buf: &mut Vec<u8>,
        key: &str,
        value: &[u8],
        children: impl FnOnce(&mut Vec<u8>),
    ) {
        write_block(buf, key, value.len(), WType::Binary, value, children);
    }

    /// A block with a `text` value: `wValueLength` in UTF-16 code units with the NUL.
    fn write_block_text(buf: &mut Vec<u8>, key: &str, text: &str) {
        let mut value = Vec::new();
        value.put_utf16z(text);
        write_block(buf, key, value.len() / 2, WType::Text, &value, |_| {});
    }

    /// A version info block: `wLength`, `wValueLength`, `wType`, `szKey`, padding, `Value`, padding,
    /// `Children` (written by `children`).
    #[rustfmt::skip] // aligned comments: rustfmt has no option for them
    fn write_block(
        buf: &mut Vec<u8>,
        key: &str,
        value_length: usize,
        kind: WType,
        value: &[u8],
        children: impl FnOnce(&mut Vec<u8>),
    ) {
        let value_length = u16::try_from(value_length).expect("a value below 64 KiB");

        buf.align4();
        let start = buf.len();
        buf.put_u16(0);               // wLength, set below
        buf.put_u16(value_length);    // wValueLength
        buf.put_u16(kind as u16);     // wType
        buf.put_utf16z(key);          // szKey
        buf.align4();                 // Padding1
        buf.extend_from_slice(value); // Value
        children(buf);                // Children (each starts with its own padding)

        // Overwrite the wLength with the real length. It counts the padding before each child, but not the padding after the last one.
        let length = u16::try_from(buf.len() - start).expect("a version info below 64 KiB");
        buf[start..start + 2].copy_from_slice(&length.to_le_bytes());
    }
}

/// Writes little-endian, like the Windows structures.
trait VecExt {
    fn put_u16(&mut self, value: u16);
    fn put_u32(&mut self, value: u32);
    /// `text` as NUL-terminated UTF-16.
    fn put_utf16z(&mut self, text: &str);
    /// Pads to a DWORD boundary.
    fn align4(&mut self);
}

impl VecExt for Vec<u8> {
    fn put_u16(&mut self, value: u16) {
        self.extend(value.to_le_bytes());
    }

    fn put_u32(&mut self, value: u32) {
        self.extend(value.to_le_bytes());
    }

    fn put_utf16z(&mut self, text: &str) {
        self.extend(text.encode_utf16().chain([0]).flat_map(u16::to_le_bytes));
    }

    fn align4(&mut self) {
        self.resize(self.len().next_multiple_of(4), 0);
    }
}
