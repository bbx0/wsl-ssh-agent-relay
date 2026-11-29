// SPDX-FileCopyrightText: 2026 Philipp Micheel <bbx0+wsl-ssh-agent-relay@bitdevs.de>
// SPDX-License-Identifier: MIT

//! Command line parsing. Keep `USAGE` and the README's CLI section in sync.

// On non-Windows hosts only the unit tests use this module.
#![cfg_attr(all(not(windows), not(test)), expect(dead_code))]

pub const USAGE: &str = r"usage: wsl-ssh-agent-relay.exe --pageant | --pipe [NAME]

  --pageant      relay stdin/stdout to a Pageant-compatible agent
  --pipe [NAME]  relay stdin/stdout to a local named pipe agent
                 (default: openssh-ssh-agent), e.g. NAME, \\.\pipe\NAME or //./pipe/NAME
  -h, --help     show this help
";

/// Pipe of the Windows OpenSSH agent, also used by 1Password and Bitwarden.
const DEFAULT_PIPE: &str = "openssh-ssh-agent";

#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    Help,
    /// Relay to a Pageant-compatible agent.
    Pageant,
    /// Relay to a local named pipe agent; bare pipe name without the `\\.\pipe\` prefix.
    Pipe(String),
}

/// Parse the arguments after the program name; `None` means invalid usage (including no arguments).
pub fn parse(args: &[String]) -> Option<Command> {
    match args {
        [flag] if flag == "--pageant" => Some(Command::Pageant),
        [flag] if flag == "--pipe" => Some(Command::Pipe(DEFAULT_PIPE.to_owned())),
        // A value that looks like an option is a usage error, e.g. `--pipe --pageant`.
        [flag, path] if flag == "--pipe" && !path.starts_with('-') => {
            parse_pipe_name(path).map(Command::Pipe)
        }
        [flag] if flag == "--help" || flag == "-h" => Some(Command::Help),
        _ => None,
    }
}

/// Accept `\\.\pipe\name`, `//./pipe/name` or a bare `name` (local pipes only).
fn parse_pipe_name(path: &str) -> Option<String> {
    const PREFIX: &str = r"\\.\pipe\";

    let name = path.replace('/', "\\");
    let name = match name.get(..PREFIX.len()) {
        Some(head) if head.eq_ignore_ascii_case(PREFIX) => &name[PREFIX.len()..],
        _ => &name,
    };

    (!name.is_empty() && name != "." && name != ".." && !name.contains('\\'))
        .then(|| name.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_strs(args: &[&str]) -> Option<Command> {
        parse(&args.iter().map(ToString::to_string).collect::<Vec<_>>())
    }

    #[test]
    fn commands() {
        let default_pipe = Some(Command::Pipe(DEFAULT_PIPE.into()));
        assert_eq!(parse_strs(&[]), None);
        assert_eq!(parse_strs(&["--pageant"]), Some(Command::Pageant));
        assert_eq!(parse_strs(&["--pipe"]), default_pipe);
        assert_eq!(parse_strs(&["--pipe", DEFAULT_PIPE]), default_pipe);
        assert_eq!(parse_strs(&["--help"]), Some(Command::Help));
        assert_eq!(parse_strs(&["-h"]), Some(Command::Help));
        assert_eq!(parse_strs(&["--pageant", "foo"]), None);
        assert_eq!(parse_strs(&["--pageant", "--pipe", DEFAULT_PIPE]), None);
        assert_eq!(parse_strs(&["--pipe", "--pageant"]), None);
        assert_eq!(parse_strs(&["--pipe", "one", "two"]), None);
        assert_eq!(parse_strs(&["--pipe", "-h"]), None);
        assert_eq!(parse_strs(&["--bogus"]), None);
    }

    #[test]
    fn pipe_names() {
        let pipe = |p: &str| parse_strs(&["--pipe", p]);
        let ok = Some(Command::Pipe(DEFAULT_PIPE.into()));
        assert_eq!(pipe(r"\\.\pipe\openssh-ssh-agent"), ok);
        assert_eq!(pipe("//./pipe/openssh-ssh-agent"), ok);
        assert_eq!(pipe(r"\\.\PIPE\openssh-ssh-agent"), ok);
        assert_eq!(pipe("openssh-ssh-agent"), ok);
        assert_eq!(pipe(r"\\host\pipe\openssh-ssh-agent"), None);
        assert_eq!(pipe("//host/pipe/openssh-ssh-agent"), None);
        assert_eq!(pipe(r"\\.\pipe\"), None);
        assert_eq!(pipe(""), None);
        assert_eq!(pipe("."), None);
        assert_eq!(pipe(".."), None);
        assert_eq!(pipe(r"\\.\pipe\."), None);
        assert_eq!(pipe(r"\\.\pipe\.."), None);
        assert_eq!(pipe("a..b"), Some(Command::Pipe("a..b".into())));
        assert_eq!(pipe(".hidden"), Some(Command::Pipe(".hidden".into())));
    }
}
