//! The words of the attach contract as data, and the one byte form of a call of them.
//!
//! Pattern: Value Object - a word is a name and an ordinal; the call body is the same as the one of the module words (2 bytes ordinal,
//! big-endian, then the params message), and the answer is the same (a status byte, then the results or a problem message), so the
//! connector, the stamp check and the refusal bytes are the same for both. An attachment has its OWN closed set of words: a word is added
//! only with a new level.
//!
//! The wire of one connection holds ONE attachment at most (its handle lives only on this connection): `attach` makes it, `detach` or the
//! end of the connection ends it. The methods of the schema `Host` and `Attachment` are folded into one list of ordinals, in schema order.

use crate::wire::WireError;

/// One word of the attach contract, closed. The ordinal is the position in [`AttachWord::ALL`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AttachWord {
    /// `Host.attach`: the hello of a frontend; answers that the attachment exists.
    Attach,
    /// `Attachment.description`: the program description the host runs.
    Description,
    /// `Attachment.viewSession`: the view-session record of this person and program.
    ViewSession,
    /// `Attachment.page`: read only, as `Module.page`.
    Page,
    /// `Attachment.changes`: as `Module.changes`.
    Changes,
    /// `Attachment.watch`: as `Module.watch`.
    Watch,
    /// `Attachment.detach`: ends the attachment.
    Detach,
}

impl AttachWord {
    /// The seven words in wire order.
    pub const ALL: [AttachWord; 7] = [
        AttachWord::Attach,
        AttachWord::Description,
        AttachWord::ViewSession,
        AttachWord::Page,
        AttachWord::Changes,
        AttachWord::Watch,
        AttachWord::Detach,
    ];

    /// The ordinal on the wire.
    #[must_use]
    pub const fn ordinal(self) -> u16 {
        self as u16
    }

    /// The word of an ordinal, or `None` for an ordinal that is no word.
    #[must_use]
    pub fn from_ordinal(ordinal: u16) -> Option<AttachWord> {
        AttachWord::ALL.get(usize::from(ordinal)).copied()
    }

    /// The method name on the wire.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            AttachWord::Attach => "attach",
            AttachWord::Description => "description",
            AttachWord::ViewSession => "viewSession",
            AttachWord::Page => "page",
            AttachWord::Changes => "changes",
            AttachWord::Watch => "watch",
            AttachWord::Detach => "detach",
        }
    }
}

/// Why the host declined an attach word: a stable code for the host's audit and for the problem a frontend may read. The wire refusal
/// itself is the one equal refusal of the connector; a code never carries free text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum AttachRefusal {
    /// The peer is not the program of an installed frontend package (checked before the hello is read).
    NotAFrontend,
    /// The initiator of the connection is an AI seat, a run or a bot: no attachment.
    NotAPerson,
    /// The hello names an engine the host does not know; there is no default engine.
    UnknownEngine,
    /// The hello names a theme the host does not know; there is no default theme.
    UnknownTheme,
    /// The primitive set level of the hello is a level the host does not serve.
    UnknownLevel,
    /// The digest of the capability table of the frontend's renderer is none the host knows: the host compares it, never trusts it.
    UnknownTable,
    /// The hello is not the layout of a hello.
    BadHello,
    /// This connection has an attachment already.
    AlreadyAttached,
    /// A word of the attachment came before `attach` or after `detach`.
    NotAttached,
    /// The host holds as many attachments as its ceiling allows.
    OverCeiling,
    /// The word is not a word of the attach contract.
    UnknownWord,
}

impl AttachRefusal {
    /// Every code, for the rows that every code is stable and distinct.
    pub const ALL: [AttachRefusal; 11] = [
        AttachRefusal::NotAFrontend,
        AttachRefusal::NotAPerson,
        AttachRefusal::UnknownEngine,
        AttachRefusal::UnknownTheme,
        AttachRefusal::UnknownLevel,
        AttachRefusal::UnknownTable,
        AttachRefusal::BadHello,
        AttachRefusal::AlreadyAttached,
        AttachRefusal::NotAttached,
        AttachRefusal::OverCeiling,
        AttachRefusal::UnknownWord,
    ];

    /// The stable code (lowercase words with dashes).
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            AttachRefusal::NotAFrontend => "attach-not-a-frontend",
            AttachRefusal::NotAPerson => "attach-not-a-person",
            AttachRefusal::UnknownEngine => "attach-unknown-engine",
            AttachRefusal::UnknownTheme => "attach-unknown-theme",
            AttachRefusal::UnknownLevel => "attach-unknown-level",
            AttachRefusal::UnknownTable => "attach-unknown-table",
            AttachRefusal::BadHello => "attach-bad-hello",
            AttachRefusal::AlreadyAttached => "attach-already-attached",
            AttachRefusal::NotAttached => "attach-not-attached",
            AttachRefusal::OverCeiling => "attach-over-ceiling",
            AttachRefusal::UnknownWord => "attach-unknown-word",
        }
    }
}

/// Frame a call of the attach contract: the ordinal (2 bytes, big-endian), then the params message the caller wrote.
#[must_use]
pub fn encode_attach_call(word: AttachWord, args: &[u8]) -> Vec<u8> {
    let mut body = Vec::with_capacity(2 + args.len());
    body.extend_from_slice(&word.ordinal().to_be_bytes());
    body.extend_from_slice(args);
    body
}

/// Split a call body into the attach word and the params message bytes. The message is not parsed here.
///
/// # Errors
/// [`WireError::CallTooShort`], [`WireError::UnknownWord`] or [`WireError::EmptyMessage`].
pub fn split_attach_call(body: &[u8]) -> Result<(AttachWord, &[u8]), WireError> {
    let [high, low, args @ ..] = body else {
        return Err(WireError::CallTooShort);
    };
    let ordinal = u16::from_be_bytes([*high, *low]);
    let word = AttachWord::from_ordinal(ordinal).ok_or(WireError::UnknownWord(ordinal))?;
    if args.is_empty() {
        return Err(WireError::EmptyMessage);
    }
    Ok((word, args))
}

/// What a frontend said about itself in its `attach`, read and bounded. Foreign data: no right depends on it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttachHello {
    /// The engine word.
    pub engine: String,
    /// The theme word.
    pub theme: String,
    /// The level of the primitive set the frontend can draw.
    pub primitive_set_level: u32,
    /// The SHA-256 of the capability table of its renderer.
    pub table_digest: [u8; 32],
}

/// The longest engine or theme word, in bytes.
pub const HELLO_WORD_MAX: usize = 64;

fn hello_word(text: &str) -> bool {
    (1..=HELLO_WORD_MAX).contains(&text.len())
        && text
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
}

/// Reads the params message of `attach` (a `Hello`): exactly one message, words of lowercase letters, digits and dashes, a digest of 32
/// bytes. Nothing is defaulted.
///
/// # Errors
/// [`AttachRefusal::BadHello`] for anything else.
pub fn read_attach_hello(args: &[u8]) -> Result<AttachHello, AttachRefusal> {
    // `read_message` copies the segments, so the bytes need no alignment (they sit two bytes into a call body).
    let mut slice = args;
    let message = capnp::serialize::read_message(&mut slice, capnp::message::ReaderOptions::new())
        .map_err(|_| AttachRefusal::BadHello)?;
    if !slice.is_empty() {
        return Err(AttachRefusal::BadHello);
    }
    let hello = message
        .get_root::<crate::attach_capnp::hello::Reader<'_>>()
        .map_err(|_| AttachRefusal::BadHello)?;
    let text = |read: capnp::Result<capnp::text::Reader<'_>>| {
        read.ok()
            .and_then(|t| t.to_str().ok())
            .filter(|t| hello_word(t))
            .map(str::to_owned)
            .ok_or(AttachRefusal::BadHello)
    };
    let engine = text(hello.get_engine())?;
    let theme = text(hello.get_theme())?;
    let table_digest: [u8; 32] = hello
        .get_table_digest()
        .map_err(|_| AttachRefusal::BadHello)?
        .try_into()
        .map_err(|_| AttachRefusal::BadHello)?;
    Ok(AttachHello {
        engine,
        theme,
        primitive_set_level: hello.get_primitive_set_level(),
        table_digest,
    })
}

/// The encoded params message of `attach`, written by a frontend (one writer for every frontend and every row).
#[must_use]
pub fn attach_hello_args(hello: &AttachHello) -> Vec<u8> {
    let mut message = capnp::message::Builder::new_default();
    {
        let mut root = message.init_root::<crate::attach_capnp::hello::Builder<'_>>();
        root.set_engine(&hello.engine);
        root.set_theme(&hello.theme);
        root.set_primitive_set_level(hello.primitive_set_level);
        root.set_table_digest(&hello.table_digest);
    }
    capnp::serialize::write_message_to_words(&message)
}

/// The encoded Ok answer of a word whose results are empty (`attach`, `detach`): the status byte, then an empty results message.
#[must_use]
pub fn empty_ok_answer() -> Vec<u8> {
    let message = capnp::message::Builder::new_default();
    let mut root = message;
    root.init_root::<capnp::any_pointer::Builder<'_>>().clear();
    crate::encode_answer(crate::Answer::Ok(
        &capnp::serialize::write_message_to_words(&root),
    ))
}

/// The most bytes of a program description (forms and texts) one `Described` carries: it must fit the answer frame of the connector (1 MiB)
/// with room for the names; a larger description is refused by the writer and by the reader, never cut.
pub const MAX_DOCUMENT_BYTES: usize = 768 * 1024;

/// The longest program name or version in a `Described`, in bytes.
pub const DESCRIBED_TEXT_MAX: usize = 128;

/// The encoded results message of `description`: the program, the version the host runs and the description bytes.
///
/// `None` for a description over [`MAX_DOCUMENT_BYTES`] or a name or version that is empty or
/// over [`DESCRIBED_TEXT_MAX`].
#[must_use]
pub fn described_results(program: &str, version: &str, document: &[u8]) -> Option<Vec<u8>> {
    let fits = |text: &str| (1..=DESCRIBED_TEXT_MAX).contains(&text.len());
    if !fits(program) || !fits(version) || document.len() > MAX_DOCUMENT_BYTES {
        return None;
    }
    let mut message = capnp::message::Builder::new_default();
    {
        let mut root = message.init_root::<crate::attach_capnp::described::Builder<'_>>();
        root.set_program(program);
        root.set_version(version);
        root.set_document_bytes(document);
    }
    Some(capnp::serialize::write_message_to_words(&message))
}
