//! The fixed values that an issue's fields can have, with the same words everywhere: in the API,
//! in the database, in exports and on the page.

use serde::{Deserialize, Serialize};
use std::fmt;

use crate::error::{ApiError, ApiResult};

/// Defines an enum that is written as fixed words.
macro_rules! words {
    ($(#[$doc:meta])* $name:ident, $what:literal, { $($(#[$variant_doc:meta])* $variant:ident = $word:literal,)+ }) => {
        $(#[$doc])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
        pub enum $name {
            $($(#[$variant_doc])* #[serde(rename = $word)] $variant,)+
        }

        impl $name {
            /// Every value, in the order to show them in.
            pub const ALL: &'static [Self] = &[$(Self::$variant,)+];

            /// Returns the word for the value.
            pub fn as_str(self) -> &'static str {
                match self { $(Self::$variant => $word,)+ }
            }

            /// Finds the value for a word, or explains which ones there are.
            pub fn parse(word: &str) -> ApiResult<Self> {
                let word = word.trim();
                Self::ALL
                    .iter()
                    .find(|value| value.as_str().eq_ignore_ascii_case(word))
                    .copied()
                    .ok_or_else(|| {
                        let all: Vec<_> = Self::ALL.iter().map(|value| value.as_str()).collect();
                        ApiError::invalid(format!(
                            "Unknown {} '{word}'. Use one of: {}",
                            $what,
                            all.join(", ")
                        ))
                    })
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(self.as_str())
            }
        }
    };
}

words!(
    /// What kind of work an issue is.
    Kind, "type", {
        /// Not thought through yet.
        Idea = "idea",
        /// Something new.
        Feature = "feature",
        /// Something that doesn't work.
        Bug = "bug",
        /// Work that nobody notices from the outside.
        Chore = "chore",
        /// A question to answer before anything can be built.
        Investigation = "investigation",
    }
);

words!(
    /// How far an issue is.
    Status, "status", {
        /// Not decided yet.
        Idea = "idea",
        /// Decided, and can be picked up.
        Ready = "ready to start",
        /// Someone is working on it.
        InProgress = "in progress",
        /// The owner has to look at it.
        Review = "waiting for my review",
        /// The owner has to try it.
        Test = "waiting for me to test",
        /// Finished, but not part of a release yet.
        Done = "done",
        /// Part of a release in every project.
        Released = "released",
        /// Not going to happen.
        Dropped = "dropped",
    }
);

impl Status {
    /// Whether nothing is left to do.
    pub fn is_closed(self) -> bool {
        matches!(self, Self::Done | Self::Released | Self::Dropped)
    }

    /// Whether the work was done, rather than dropped.
    pub fn is_finished(self) -> bool {
        matches!(self, Self::Done | Self::Released)
    }
}

words!(
    /// How important an issue is.
    Priority, "priority", {
        /// Before the rest.
        High = "high",
        /// In its turn.
        Normal = "normal",
        /// Some day.
        Low = "low",
    }
);

words!(
    /// Who asked for an issue.
    AskedBy, "value for asked_by", {
        /// The owner.
        Me = "me",
        /// Someone who uses the project.
        Player = "player",
        /// An AI assistant, whose ideas the owner has to approve.
        Assistant = "assistant",
    }
);

words!(
    /// Who or what an issue waits for.
    WaitsOn, "value for waits_on", {
        /// The owner.
        Me = "me",
        /// An AI assistant.
        Assistant = "assistant",
        /// Someone who uses the project.
        Player = "player",
        /// Anything else, such as another project's release.
        Outside = "outside",
    }
);

impl WaitsOn {
    /// Guesses who a text such as "my go-ahead" or "the player who reported it" is about.
    pub fn guess(waits_for: &str) -> Self {
        let text = waits_for.to_lowercase();
        let has = |words: &[&str]| {
            text.split(|c: char| !c.is_alphanumeric())
                .any(|word| words.contains(&word))
        };
        if has(&["me", "my"]) {
            Self::Me
        } else if has(&["player", "players"]) {
            Self::Player
        } else if has(&["assistant", "claude"]) {
            Self::Assistant
        } else {
            Self::Outside
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Words are found whatever their case, and an unknown one lists the choices.
    #[test]
    fn words_are_parsed() {
        assert_eq!(Status::parse(" In Progress ").unwrap(), Status::InProgress);
        let error = Priority::parse("urgent").unwrap_err();
        assert_eq!(
            error.message,
            "Unknown priority 'urgent'. Use one of: high, normal, low"
        );
    }

    /// The text says who an issue waits for.
    #[test]
    fn waits_on_is_guessed() {
        for (text, expected) in [
            ("my go-ahead", WaitsOn::Me),
            ("me, I'm holding it back", WaitsOn::Me),
            ("the player who reported it", WaitsOn::Player),
            ("Claude to check the logs", WaitsOn::Assistant),
            ("someone with a gamepad", WaitsOn::Outside),
        ] {
            assert_eq!(WaitsOn::guess(text), expected, "{text}");
        }
    }
}
