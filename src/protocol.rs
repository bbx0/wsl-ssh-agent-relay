// SPDX-FileCopyrightText: 2026 Philipp Micheel <bbx0+wsl-ssh-agent-relay@bitdevs.de>
// SPDX-License-Identifier: MIT

//! ssh-agent wire format: every message is a big-endian u32 length followed by that many bytes.
//! The protocol is lockstep: the client sends one request and waits for exactly one reply.

// On non-Windows hosts only the unit tests use this module.
#![cfg_attr(all(not(windows), not(test)), expect(dead_code))]

use std::io::{self, Read, Write};

pub const HEADER_LEN: usize = 4;

/// Upper bound for a message body we are willing to buffer (equals Putty `AGENT_MAX_MSGLEN`).
pub const MAX_MSG_LEN: usize = 256 * 1024;

/// `SSH_AGENT_FAILURE`: length 1, message type 5.
pub const FAILURE: [u8; 5] = [0, 0, 0, 1, 5];

/// Read one message including its 4-byte length header or `None` on a clean EOF.
///
/// Fails with `InvalidData` if the announced length exceeds [`MAX_MSG_LEN`] and with
/// `UnexpectedEof` if the stream ends in the middle of a message.
pub fn read_message(r: &mut impl Read) -> io::Result<Option<Vec<u8>>> {
    // A clean EOF can only happen before the first byte; after that the message must be complete.
    let mut header = [0u8; HEADER_LEN];
    loop {
        match r.read(&mut header[..1]) {
            Ok(0) => return Ok(None),
            Ok(_) => break,
            // Retry like `read_exact` does.
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
    r.read_exact(&mut header[1..])?;

    let len = u32::from_be_bytes(header) as usize;
    if len > MAX_MSG_LEN {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("message length {len} exceeds limit of {MAX_MSG_LEN}"),
        ));
    }

    let mut message = vec![0u8; HEADER_LEN + len];
    message[..HEADER_LEN].copy_from_slice(&header);
    r.read_exact(&mut message[HEADER_LEN..])?;
    Ok(Some(message))
}

/// Send one request to an agent stream and read its reply.
pub fn query(agent: &mut (impl Read + Write), request: &[u8]) -> io::Result<Vec<u8>> {
    agent.write_all(request)?;
    agent.flush()?;
    let Some(reply) = read_message(agent)? else {
        return Err(io::Error::new(
            io::ErrorKind::UnexpectedEof,
            "agent closed the connection",
        ));
    };
    Ok(reply)
}

#[cfg(test)]
mod tests {
    use std::assert_matches;

    use super::*;

    fn read(bytes: &[u8]) -> io::Result<Option<Vec<u8>>> {
        read_message(&mut &bytes[..])
    }

    #[test]
    fn reads_message_with_header() {
        let input = [0, 0, 0, 2, 11, 12, 0, 0, 0, 1, 5];
        let mut r = &input[..];
        assert_eq!(read_message(&mut r).unwrap().unwrap(), [0, 0, 0, 2, 11, 12]);
        assert_eq!(read_message(&mut r).unwrap().unwrap(), FAILURE);
        assert_matches!(read_message(&mut r), Ok(None));
    }

    #[test]
    fn clean_eof_is_none() {
        assert_matches!(read(&[]), Ok(None));
    }

    #[test]
    fn truncated_message_is_error() {
        assert_matches!(read(&[0, 0]), Err(e) if e.kind() == io::ErrorKind::UnexpectedEof);
        assert_matches!(read(&[0, 0, 0, 3, 1]), Err(e) if e.kind() == io::ErrorKind::UnexpectedEof);
    }

    #[test]
    fn oversize_length_is_rejected() {
        let len = u32::try_from(MAX_MSG_LEN + 1).unwrap().to_be_bytes();
        assert_matches!(read(&len), Err(e) if e.kind() == io::ErrorKind::InvalidData);
    }

    #[test]
    fn interrupted_read_is_retried() {
        struct Flaky<'a> {
            interrupted: bool,
            bytes: &'a [u8],
        }
        impl Read for Flaky<'_> {
            fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
                if !self.interrupted {
                    self.interrupted = true;
                    return Err(io::ErrorKind::Interrupted.into());
                }
                self.bytes.read(buf)
            }
        }

        let mut r = Flaky {
            interrupted: false,
            bytes: &FAILURE,
        };
        assert_eq!(read_message(&mut r).unwrap().unwrap(), FAILURE);
        let mut empty = Flaky {
            interrupted: false,
            bytes: &[],
        };
        assert_matches!(read_message(&mut empty), Ok(None));
    }

    #[test]
    fn query_writes_request_and_reads_reply() {
        struct Agent {
            written: Vec<u8>,
            reply: &'static [u8],
        }
        impl Read for Agent {
            fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
                self.reply.read(buf)
            }
        }
        impl Write for Agent {
            fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
                self.written.write(buf)
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }

        let mut agent = Agent {
            written: Vec::new(),
            reply: &[0, 0, 0, 1, 6],
        };
        assert_eq!(
            query(&mut agent, &[0, 0, 0, 1, 11]).unwrap(),
            [0, 0, 0, 1, 6]
        );
        assert_eq!(agent.written, [0, 0, 0, 1, 11]);

        let mut closed = Agent {
            written: Vec::new(),
            reply: &[],
        };
        assert_matches!(query(&mut closed, &[0, 0, 0, 1, 11]), Err(e) if e.kind() == io::ErrorKind::UnexpectedEof);
    }
}
