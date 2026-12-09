//! The contextual shortcut guide (R37, D82–D83).
//!
//! One table per surface. The renderer draws exactly this table and a test
//! asserts every entry reaches the screen, so the guide cannot advertise a
//! key the input handler does not own.

/// One keyboard shortcut shown in the guide.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shortcut {
    /// The key or chord, as it appears on the keyboard.
    pub key: &'static str,
    /// What the key does in this surface.
    pub action: &'static str,
}

/// The surface whose keys the guide describes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Surface {
    /// `[1]` repository tree.
    Tree,
    /// `[2]` watched files.
    Watched,
    /// `[3]` tools.
    Tools,
    /// `[4]` git status.
    GitStatus,
    /// `[5]` git log.
    GitLog,
    /// The watched-folder prompt.
    Prompt,
    /// The translator modal.
    Translator,
    /// The language list overlay.
    LanguageList,
    /// The diff overlay.
    Diff,
}

const TREE: &[Shortcut] = &[
    Shortcut {
        key: "↑ ↓",
        action: "move",
    },
    Shortcut {
        key: "j k",
        action: "move",
    },
    Shortcut {
        key: "← →",
        action: "fold",
    },
    Shortcut {
        key: "Enter",
        action: "open",
    },
    Shortcut {
        key: "d",
        action: "diff",
    },
    Shortcut {
        key: "Home End",
        action: "edges",
    },
    Shortcut {
        key: "PgUp PgDn",
        action: "page",
    },
    Shortcut {
        key: "Tab",
        action: "next pane",
    },
    Shortcut {
        key: "1–5",
        action: "pane",
    },
    Shortcut {
        key: "q",
        action: "quit",
    },
];

const WATCHED: &[Shortcut] = &[
    Shortcut {
        key: "↑ ↓",
        action: "move",
    },
    Shortcut {
        key: "j k",
        action: "move",
    },
    Shortcut {
        key: "Enter",
        action: "diff",
    },
    Shortcut {
        key: "d",
        action: "diff",
    },
    Shortcut {
        key: "a",
        action: "folder",
    },
    Shortcut {
        key: "Home End",
        action: "edges",
    },
    Shortcut {
        key: "PgUp PgDn",
        action: "page",
    },
    Shortcut {
        key: "Tab",
        action: "next pane",
    },
    Shortcut {
        key: "q",
        action: "quit",
    },
];

const TOOLS: &[Shortcut] = &[
    Shortcut {
        key: "a",
        action: "translator",
    },
    Shortcut {
        key: "Enter",
        action: "translator",
    },
    Shortcut {
        key: "q",
        action: "quit",
    },
];

const GIT: &[Shortcut] = &[
    Shortcut {
        key: "↑ ↓",
        action: "scroll",
    },
    Shortcut {
        key: "j k",
        action: "scroll",
    },
    Shortcut {
        key: "Home End",
        action: "edges",
    },
    Shortcut {
        key: "PgUp PgDn",
        action: "page",
    },
    Shortcut {
        key: "Tab",
        action: "next pane",
    },
    Shortcut {
        key: "q",
        action: "quit",
    },
];

const PROMPT: &[Shortcut] = &[
    Shortcut {
        key: "Enter",
        action: "confirm",
    },
    Shortcut {
        key: "Esc",
        action: "cancel",
    },
    Shortcut {
        key: "Backspace",
        action: "delete",
    },
];

const TRANSLATOR: &[Shortcut] = &[
    Shortcut {
        key: "Enter",
        action: "translate",
    },
    Shortcut {
        key: "Esc",
        action: "close",
    },
    Shortcut {
        key: "Alt+V",
        action: "paste",
    },
    Shortcut {
        key: "Alt+Y",
        action: "copy",
    },
    Shortcut {
        key: "Alt+S",
        action: "source",
    },
    Shortcut {
        key: "Alt+T",
        action: "target",
    },
    Shortcut {
        key: "Ctrl+U",
        action: "clear",
    },
    Shortcut {
        key: "Ctrl+C",
        action: "quit",
    },
];

const LANGUAGE_LIST: &[Shortcut] = &[
    Shortcut {
        key: "type",
        action: "filter",
    },
    Shortcut {
        key: "↑ ↓",
        action: "move",
    },
    Shortcut {
        key: "PgUp PgDn",
        action: "page",
    },
    Shortcut {
        key: "Enter",
        action: "select",
    },
    Shortcut {
        key: "Esc",
        action: "cancel",
    },
];

const DIFF: &[Shortcut] = &[
    Shortcut {
        key: "j k",
        action: "scroll",
    },
    Shortcut {
        key: "Home End",
        action: "edges",
    },
    Shortcut {
        key: "PgUp PgDn",
        action: "page",
    },
    Shortcut {
        key: "Esc q",
        action: "close",
    },
];

impl Surface {
    /// Returns the guide title and the keys bound in this surface.
    pub fn guide(self) -> (&'static str, &'static [Shortcut]) {
        match self {
            Self::Tree => ("File tree", TREE),
            Self::Watched => ("Watched files", WATCHED),
            Self::Tools => ("Tools", TOOLS),
            Self::GitStatus => ("Git status", GIT),
            Self::GitLog => ("Git log", GIT),
            Self::Prompt => ("Folder prompt", PROMPT),
            Self::Translator => ("Translator", TRANSLATOR),
            Self::LanguageList => ("Language list", LANGUAGE_LIST),
            Self::Diff => ("Diff", DIFF),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_describe_every_surface_with_at_least_one_key() {
        // Arrange
        let surfaces = [
            Surface::Tree,
            Surface::Watched,
            Surface::Tools,
            Surface::GitStatus,
            Surface::GitLog,
            Surface::Prompt,
            Surface::Translator,
            Surface::LanguageList,
            Surface::Diff,
        ];

        // Act and Assert
        for surface in surfaces {
            let (title, shortcuts) = surface.guide();
            assert!(!title.is_empty(), "{surface:?} has no title");
            assert!(!shortcuts.is_empty(), "{surface:?} lists no keys");
        }
    }

    #[test]
    fn should_list_the_copy_key_as_alt_y_when_describing_the_translator() {
        // Act
        let (_, shortcuts) = Surface::Translator.guide();

        // Assert
        assert!(shortcuts.iter().any(|item| item.key == "Alt+Y"));
        assert!(
            !shortcuts
                .iter()
                .any(|item| item.key == "C" || item.key == "Alt+C")
        );
    }
}
