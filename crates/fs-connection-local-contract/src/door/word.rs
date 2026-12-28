//! The one command a stamp is bound to.
//!
//! Pattern: Value Object. A stamp of an AI seat session names the module and the word of the command it was minted for; a host
//! refuses a command that is another. `None` in a stamp means "bound to no command" (a host, a machine, a person's own call).

use fs_core_value::{CheckedName as _, CommandWord, ModuleName};

/// The module and the word of one command.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct StampedWord {
    module: ModuleName,
    word: CommandWord,
}

impl StampedWord {
    /// The command `word` of `module`.
    #[must_use]
    pub const fn new(module: ModuleName, word: CommandWord) -> Self {
        Self { module, word }
    }

    /// The module.
    #[must_use]
    pub const fn module(&self) -> &ModuleName {
        &self.module
    }

    /// The word.
    #[must_use]
    pub const fn word(&self) -> &CommandWord {
        &self.word
    }

    /// The canonical text `module/word` (the one text form in the canonical stamp bytes).
    #[must_use]
    pub fn canonical(&self) -> String {
        format!("{}/{}", self.module.as_str(), self.word.as_str())
    }

    /// Reads the canonical text back; `None` for anything else.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let (module, word) = text.split_once('/')?;
        Some(Self {
            module: ModuleName::parse(module).ok()?,
            word: CommandWord::parse(word).ok()?,
        })
    }

    /// Whether a command of this module and word is the one the stamp is bound to.
    #[must_use]
    pub fn is(&self, module: &ModuleName, word: &CommandWord) -> bool {
        &self.module == module && &self.word == word
    }
}
