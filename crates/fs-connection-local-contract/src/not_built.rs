//! The words of the `not-built` notice: a thing a person met that is not built yet.
//!
//! Pattern: Value Object (closed set + checked name) - the wire carries only text (`FeatureKey` of `records.capnp`, the extensions of a
//! `Common.Problem`); this module gives the one spelling of the words and the one check, so the host that raises the notice and a frontend
//! that shows it agree. The notice is shown in place and the program goes on; it never ends a flow or a window. The text shown is the shared
//! text `notice.not-built` with the arguments `kind` and `name`, never free text.

/// The `type` of the `Common.Problem` a word answers when it is not built.
pub const NOT_BUILT: &str = "not-built";

/// The key of the extension that carries the feature kind.
pub const FEATURE_KIND_KEY: &str = "feature-kind";

/// The key of the extension that carries the feature name.
pub const FEATURE_NAME_KEY: &str = "feature-name";

/// The shared text a frontend shows for the notice (arguments `kind` and `name`).
pub const NOTICE_TEXT: &str = "notice.not-built";

/// The longest feature name in bytes.
pub const FEATURE_NAME_MAX: usize = 256;

/// What kind of thing is not built: a closed set; an unknown word is refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum FeatureKind {
    /// A command key (`files.content.get`).
    Word,
    /// A form (`content@1.0.0`).
    Form,
    /// A scope word (`messages:{selected-run}`).
    Scope,
    /// An object kind.
    Kind,
    /// A block name an engine lacks.
    Block,
    /// A setting.
    Setting,
    /// A format.
    Format,
}

impl FeatureKind {
    /// The word on the wire.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Word => "word",
            Self::Form => "form",
            Self::Scope => "scope",
            Self::Kind => "kind",
            Self::Block => "block",
            Self::Setting => "setting",
            Self::Format => "format",
        }
    }

    /// The kind of a wire word; an unknown word is `None`.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        [
            Self::Word,
            Self::Form,
            Self::Scope,
            Self::Kind,
            Self::Block,
            Self::Setting,
            Self::Format,
        ]
        .into_iter()
        .find(|kind| kind.as_str() == text)
    }
}

/// Pattern: Value Object - what is not built: the kind and the EXISTING name of the thing, taken from the description or sheet that asked
/// for it (never made up by a module).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FeatureKey {
    kind: FeatureKind,
    name: String,
}

impl FeatureKey {
    /// The key; `None` when the name is empty, longer than [`FEATURE_NAME_MAX`] bytes or holds a control character.
    #[must_use]
    pub fn new(kind: FeatureKind, name: &str) -> Option<Self> {
        let plain =
            (1..=FEATURE_NAME_MAX).contains(&name.len()) && !name.chars().any(char::is_control);
        plain.then(|| Self {
            kind,
            name: name.to_owned(),
        })
    }

    /// The key of the wire words; `None` for an unknown kind or a name that is not plain.
    #[must_use]
    pub fn from_wire(kind: &str, name: &str) -> Option<Self> {
        Self::new(FeatureKind::parse(kind)?, name)
    }

    /// The kind.
    #[must_use]
    pub const fn kind(&self) -> FeatureKind {
        self.kind
    }

    /// The name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }
}
