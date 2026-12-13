// SPDX-FileCopyrightText: 2026 Philipp Micheel <bbx0+wsl-ssh-agent-relay@bitdevs.de>
// SPDX-License-Identifier: MIT

//! Link the Windows resources: the application manifest and the version info (MSVC targets only).
//!
//! This is a simple Hex-Template and not an actual resource generator.
//! If you change anything, change `tests/wsl-ssh-agent-relay.rc` the same way and run `tests/check-resources.sh`:
//! it compares the `.res` file with the one llvm-rc (like rc.exe) makes from the `.rc` file.

use std::{env, fs, path::PathBuf};

/// Common Controls v6, DPI awareness, `asInvoker` and UTF-8, see the file.
/// (`include_bytes!` makes Cargo rebuild and rerun this script when it changes.)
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

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    if env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc") {
        return;
    }

    let res = resource::encode(&version_info::encode(), MANIFEST);
    let res_path = PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR is set by Cargo"))
        .join(concat!(env!("CARGO_PKG_NAME"), ".res"));
    fs::write(&res_path, res).expect("writing the resource file");
    println!("cargo::rustc-link-arg-bins={}", res_path.display());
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
    use super::align4;

    /// The resources as bytes with the `version_info` and the `manifest`
    pub fn encode(version_info: &[u8], manifest: &[u8]) -> Vec<u8> {
        // Add an empty entry at the start, which marks a 32-bit `.res` file.
        #[rustfmt::skip] // aligned comments: rustfmt has no option for them
        let mut buf = vec![
            0x00, 0x00, 0x00, 0x00, // DataSize: 0
            0x20, 0x00, 0x00, 0x00, // HeaderSize: 32
            0xff, 0xff, 0x00, 0x00, // Type: the ordinal 0
            0xff, 0xff, 0x00, 0x00, // Name: the ordinal 0
            0x00, 0x00, 0x00, 0x00, // DataVersion
            0x00, 0x00,             // MemoryFlags
            0x00, 0x00,             // LanguageId
            0x00, 0x00, 0x00, 0x00, // Version
            0x00, 0x00, 0x00, 0x00, // Characteristics
        ];
        write_entry(&mut buf, 16, 1, version_info); // RT_VERSION (winuser.h), VS_VERSION_INFO (verrsrc.h)
        write_entry(&mut buf, 24, 1, manifest); // RT_MANIFEST, CREATEPROCESS_MANIFEST_RESOURCE_ID (winuser.h)
        buf
    }

    /// Write a resource: a [`RESOURCEHEADER`](https://learn.microsoft.com/en-us/windows/win32/menurc/resourceheader)
    /// with the ordinals `type_id` and `name_id`, in en-US, then the `data` (DWORD aligned).
    /// `0xffff` marks that a number (ordinal) follows as type or name, instead of a string.
    #[rustfmt::skip] // aligned comments: rustfmt has no option for them
    fn write_entry(buf: &mut Vec<u8>, type_id: u8, name_id: u8, data: &[u8]) {
        buf.extend(&u32::try_from(data.len()).expect("a resource below 4 GiB").to_le_bytes()); // DataSize
        buf.extend([
            0x20, 0x00, 0x00, 0x00,     // HeaderSize: 32
            0xff, 0xff, type_id, 0x00,  // Type: the ordinal type_id
            0xff, 0xff, name_id, 0x00,  // Name: the ordinal name_id
            0x00, 0x00, 0x00, 0x00,     // DataVersion
            0x30, 0x00,                 // MemoryFlags: MOVEABLE | PURE (0x0030), as rc.exe writes
            0x09, 0x04,                 // LanguageId: en-US (0x0409)
            0x00, 0x00, 0x00, 0x00,     // Version
            0x00, 0x00, 0x00, 0x00,     // Characteristics
        ]);
        buf.extend(data);
        align4(buf);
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
    use super::{VERSION_STRINGS, align4, utf16z};
    use Value::{Binary, Empty, Text};

    /// The version info `VERSION_STRINGS` as bytes.
    pub fn encode() -> Vec<u8> {
        let strings: Vec<_> = VERSION_STRINGS
            .iter()
            .map(|&(key, text)| block(key, Text(text), &[]))
            .collect();
        block(
            "VS_VERSION_INFO",
            Binary(&FIXED_FILE_INFO),
            &[
                block(
                    "StringFileInfo",
                    Empty,
                    // lang-codepage as hex: en-US (0x0409), UTF-16LE (1200, 0x04B0)
                    &[block("040904B0", Empty, &strings)],
                ),
                block(
                    "VarFileInfo",
                    Empty,
                    // the same lang-codepage as the StringTable key, as bytes
                    &[block("Translation", Binary(&[0x09, 0x04, 0xb0, 0x04]), &[])],
                ),
            ],
        )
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
            0xbd, 0x04, 0xef, 0xfe,        // dwSignature: VS_FFI_SIGNATURE (0xfeef04bd)
            0x00, 0x00, 0x01, 0x00,        // dwStrucVersion: VS_FFI_STRUCVERSION (0x00010000)
            minor, 0x00, major, 0x00,      // dwFileVersionMS: major.minor
            0x00, 0x00, patch, 0x00,       // dwFileVersionLS: patch.0
            minor, 0x00, major, 0x00,      // dwProductVersionMS: major.minor
            0x00, 0x00, patch, 0x00,       // dwProductVersionLS: patch.0
            0x3f, 0x00, 0x00, 0x00,        // dwFileFlagsMask: VS_FFI_FILEFLAGSMASK (0x3f)
            flags, 0x00, 0x00, 0x00,       // dwFileFlags: 0 or VS_FF_PRERELEASE
            0x04, 0x00, 0x04, 0x00,        // dwFileOS: VOS_NT_WINDOWS32 (0x00040004)
            0x01, 0x00, 0x00, 0x00,        // dwFileType: VFT_APP (1)
            0x00, 0x00, 0x00, 0x00,        // dwFileSubtype: VFT2_UNKNOWN (0)
            0x00, 0x00, 0x00, 0x00,        // dwFileDateMS
            0x00, 0x00, 0x00, 0x00,        // dwFileDateLS
        ]
    };

    /// The `Value` of a block.
    #[derive(Clone, Copy)]
    enum Value<'a> {
        Empty,
        Binary(&'a [u8]),
        Text(&'a str),
    }

    /// A version info block: `wLength`, `wValueLength`, `wType`, `szKey`, padding, `Value`
    /// and the `children` (each after padding).
    fn block(key: &str, value: Value, children: &[Vec<u8>]) -> Vec<u8> {
        // wType: 0 binary, 1 text (Empty is text, as rc.exe writes)
        // wValueLength: binary in bytes, text in UTF-16 code units (with the NUL terminator)
        let (w_type, value_len, value): (u8, usize, Vec<u8>) = match value {
            Empty => (1, 0, Vec::new()),
            Binary(bytes) => (0, bytes.len(), bytes.to_vec()),
            Text(text) => (1, text.encode_utf16().count() + 1, utf16z(text).collect()),
        };
        let [value_len_lo, value_len_hi] = u16::try_from(value_len)
            .expect("a value below 64 KiB")
            .to_le_bytes();

        // wLength placeholder (set below), wValueLength, wType
        let mut buf = vec![0x00, 0x00, value_len_lo, value_len_hi, w_type, 0x00];
        buf.extend(utf16z(key)); // szKey
        align4(&mut buf); // Padding
        buf.extend(value); // Value
        for child in children {
            align4(&mut buf); // Padding
            buf.extend(child);
        }

        // wLength counts the padding before each child, but not the padding after the last one.
        let w_length = u16::try_from(buf.len()).expect("a version info below 64 KiB");
        buf[..2].copy_from_slice(&w_length.to_le_bytes());
        buf
    }
}

/// `text` as NUL-terminated UTF-16LE.
fn utf16z(text: &str) -> impl Iterator<Item = u8> {
    text.encode_utf16().chain([0]).flat_map(u16::to_le_bytes)
}

/// Pads to a DWORD boundary.
fn align4(buf: &mut Vec<u8>) {
    buf.resize(buf.len().next_multiple_of(4), 0);
}
