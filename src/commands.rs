//! The `/music` client command.

use crate::music::profiles::Profile;

/// The usages the chat box completes.
pub const USAGES: &[&str] = &[
    "music",
    "music now",
    "music skip",
    "music c418",
    "music xbox360",
    "music custom",
    "music off",
    "music import",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Open,
    Now,
    Skip,
    Profile(Profile),
    Import,
    Help,
}

/// Reads a command typed without its slash; `None` when it is not ours.
pub fn parse(line: &str) -> Option<Command> {
    let mut words = line.split_whitespace();
    if words.next()? != "music" {
        return None;
    }
    let command = match words.next() {
        None => Command::Open,
        Some("now") => Command::Now,
        Some("skip") => Command::Skip,
        Some("c418") => Command::Profile(Profile::C418Only),
        Some("xbox360") => Command::Profile(Profile::C418Xbox),
        Some("custom") => Command::Profile(Profile::Custom),
        Some("off") => Command::Profile(Profile::Vanilla),
        Some("import") => Command::Import,
        Some(_) => Command::Help,
    };
    Some(if words.next().is_some() {
        Command::Help
    } else {
        command
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands_parse() {
        assert_eq!(parse("music"), Some(Command::Open));
        assert_eq!(parse("music now"), Some(Command::Now));
        assert_eq!(parse("music off"), Some(Command::Profile(Profile::Vanilla)));
        assert_eq!(parse("music nope"), Some(Command::Help));
        assert_eq!(parse("music now please"), Some(Command::Help));
        assert_eq!(parse("musical"), None);
        assert_eq!(parse("gamemode creative"), None);
        for usage in USAGES {
            assert_ne!(parse(usage), Some(Command::Help), "{usage}");
        }
    }
}
