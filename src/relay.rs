// SPDX-FileCopyrightText: 2026 Philipp Micheel <bbx0+wsl-ssh-agent-relay@bitdevs.de>
// SPDX-License-Identifier: MIT

//! The relay loop: requests from stdin go to the Windows agent, its replies go to stdout.

use std::fs::File;
use std::io::{self, Write};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use crate::{pageant, pipe, protocol};

/// Generous, because the agent may wait for the user to confirm a signature.
const TIMEOUT: Duration = Duration::from_mins(1);

/// Relay to a Pageant-compatible agent until the client hangs up.
pub fn to_pageant() -> io::Result<()> {
    relay(Agent::Pageant)
}

/// Relay to the local named pipe `name` until the client hangs up.
pub fn to_pipe(name: String) -> io::Result<()> {
    relay(Agent::Pipe {
        name,
        connection: None,
    })
}

fn relay(agent: Agent) -> io::Result<()> {
    let mut query = spawn_agent(agent);
    let mut stdout = io::stdout();
    while let Some(request) = protocol::read_message(&mut io::stdin())
        .map_err(|e| io::Error::new(e.kind(), format!("could not read request: {e}")))?
    {
        match query(request) {
            Ok(reply) => {
                stdout
                    .write_all(&reply)
                    .and_then(|()| stdout.flush())
                    .map_err(|e| io::Error::new(e.kind(), format!("could not write reply: {e}")))?;
            }
            Err(e) => {
                // Exactly one reply per request, then hang up: the client fails fast instead of
                // hanging, and never talks to a different agent connection than the one it started with.
                let _ = stdout
                    .write_all(&protocol::FAILURE)
                    .and_then(|()| stdout.flush());
                return Err(io::Error::new(e.kind(), format!("agent query failed: {e}")));
            }
        }
    }
    Ok(())
}

/// Run the agent on its own thread, so that a hung agent can't block the reply to the client.
/// The returned function sends one request and waits up to [`TIMEOUT`] for the reply.
fn spawn_agent(mut agent: Agent) -> impl FnMut(Vec<u8>) -> io::Result<Vec<u8>> {
    let (request_tx, request_rx) = mpsc::channel::<Vec<u8>>();
    let (reply_tx, reply_rx) = mpsc::channel();
    thread::spawn(move || {
        for request in request_rx {
            if reply_tx.send(agent.query(&request)).is_err() {
                break;
            }
        }
    });

    move |request| {
        // With panic = "abort" the agent thread can't die while we run, so the channels stay open.
        request_tx.send(request).expect("agent thread is alive");
        reply_rx.recv_timeout(TIMEOUT).unwrap_or_else(|_| {
            Err(io::Error::new(
                io::ErrorKind::TimedOut,
                format!("agent did not reply within {} s", TIMEOUT.as_secs()),
            ))
        })
    }
}

/// One connection to the Windows agent, kept for the lifetime of the client connection.
enum Agent {
    Pageant,
    /// Connected on the first request, so that an unreachable agent still gets the client a reply.
    Pipe {
        name: String,
        connection: Option<File>,
    },
}

impl Agent {
    fn query(&mut self, request: &[u8]) -> io::Result<Vec<u8>> {
        match self {
            Self::Pageant => pageant::query(request),
            Self::Pipe { name, connection } => {
                let pipe = match connection {
                    Some(pipe) => pipe,
                    None => connection.insert(pipe::connect(name)?),
                };
                protocol::query(pipe, request)
            }
        }
    }
}
