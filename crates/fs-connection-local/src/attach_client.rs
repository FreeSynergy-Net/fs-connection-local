//! The client of the served attach: what a frontend uses to attach to a program host.
//!
//! Pattern: Proxy over [`Client`] (the words of the attach contract look like methods) with a Port for the stamp (the door client of the
//! frontend implements [`Stamper`]; this crate knows no door). The host refuses with ONE equal reply whatever the reason, so a refusal here
//! is [`AttachError::Refused`] and nothing more: the code is in the host's audit, never on the wire. Dropping the client ends the
//! connection, and the host ends the attachment with it.

use std::io::{Read, Write};

use fs_connection_local_contract::{
    Answer as WireAnswer, AttachHello, AttachWord, ConnectionId, MAX_DOCUMENT_BYTES,
    attach_hello_args, encode_attach_call, split_answer,
};

use crate::{CallError, Client, Signed};

/// Gets the stamp of ONE call from the door: bound to this connection (the host checks the stamp against the facts of the connection only; it
/// reads no body bytes for the check, so `body` may be unused by a stamper).
pub trait Stamper {
    /// The stamp for `connection` (and, if the stamper wishes, `body`), or `None` when the door gives none.
    fn stamp(&mut self, connection: ConnectionId, body: &[u8]) -> Option<Signed>;
}

/// Why an attach call gave no results.
#[derive(Debug)]
#[non_exhaustive]
pub enum AttachError {
    /// The connection broke or the host's reply is not a reply.
    Call(CallError),
    /// The door gave no stamp.
    NoStamp,
    /// The host refused (the one refusal).
    Refused,
    /// The host answered with a problem message instead of results.
    Problem(Vec<u8>),
    /// The answer is not an Ok or Problem answer of the framing.
    BadAnswer,
    /// A word was asked before `attach` or after `detach`.
    NotAttached,
}

/// The program description the host runs: what `description` answers, read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Description {
    /// The program name.
    pub program: String,
    /// The version the host runs.
    pub version: String,
    /// The bytes of the description (forms and texts), at most `MAX_DOCUMENT_BYTES`; empty when the host has none.
    pub document: Vec<u8>,
}

/// A connection of a frontend to a program host.
pub struct AttachClient<S: Read + Write, T: Stamper> {
    client: Client<S>,
    stamper: T,
    attached: bool,
}

impl<S: Read + Write, T: Stamper> AttachClient<S, T> {
    /// Reads the hello of the host (the id of the connection); nothing is attached yet.
    ///
    /// # Errors
    /// [`AttachError::Call`] when there is no hello.
    pub fn connect(stream: S, stamper: T) -> Result<Self, AttachError> {
        Ok(Self {
            client: Client::connect(stream).map_err(AttachError::Call)?,
            stamper,
            attached: false,
        })
    }

    /// Does this connection hold an attachment?
    #[must_use]
    pub const fn attached(&self) -> bool {
        self.attached
    }

    /// Attaches with the hello: the engine, the theme and the level of the frontend. The host knows no default, so a word it does not
    /// know is a refusal.
    ///
    /// # Errors
    /// [`AttachError`].
    pub fn attach(&mut self, hello: &AttachHello) -> Result<(), AttachError> {
        self.call(AttachWord::Attach, &attach_hello_args(hello))?;
        self.attached = true;
        Ok(())
    }

    /// The program description the host runs.
    ///
    /// # Errors
    /// [`AttachError`]; [`AttachError::BadAnswer`] when the results are not a `Described`.
    pub fn description(&mut self) -> Result<Description, AttachError> {
        let results = self.word(AttachWord::Description, &empty_params())?;
        let message = capnp::serialize::read_message(
            &mut results.as_slice(),
            capnp::message::ReaderOptions::new(),
        )
        .map_err(|_| AttachError::BadAnswer)?;
        let read = message
            .get_root::<fs_connection_local_contract::attach_capnp::described::Reader<'_>>()
            .map_err(|_| AttachError::BadAnswer)?;
        let text = |value: capnp::Result<capnp::text::Reader<'_>>| {
            value
                .ok()
                .and_then(|t| t.to_str().ok())
                .map(str::to_owned)
                .ok_or(AttachError::BadAnswer)
        };
        let bytes = read
            .get_document_bytes()
            .map_err(|_| AttachError::BadAnswer)?;
        if bytes.len() > MAX_DOCUMENT_BYTES {
            return Err(AttachError::BadAnswer);
        }
        let bytes = bytes.to_vec();
        Ok(Description {
            program: text(read.get_program())?,
            version: text(read.get_version())?,
            document: bytes,
        })
    }

    /// The view-session record of this person and program: the results message bytes (a `RecordView`), read with the generated reader.
    /// It is read only; a change goes through the door as a command.
    ///
    /// # Errors
    /// [`AttachError`].
    pub fn view_session(&mut self) -> Result<Vec<u8>, AttachError> {
        self.word(AttachWord::ViewSession, &empty_params())
    }

    /// `page`: the params message the caller wrote with the generated builder; the results message bytes come back.
    ///
    /// # Errors
    /// [`AttachError`].
    pub fn page(&mut self, params: &[u8]) -> Result<Vec<u8>, AttachError> {
        self.word(AttachWord::Page, params)
    }

    /// `changes`: the params message; the results message bytes come back.
    ///
    /// # Errors
    /// [`AttachError`].
    pub fn changes(&mut self, params: &[u8]) -> Result<Vec<u8>, AttachError> {
        self.word(AttachWord::Changes, params)
    }

    /// `watch`: the params message; the results message bytes come back.
    ///
    /// # Errors
    /// [`AttachError`].
    pub fn watch(&mut self, params: &[u8]) -> Result<Vec<u8>, AttachError> {
        self.word(AttachWord::Watch, params)
    }

    /// Ends the attachment; the program host keeps running. Dropping the client does the same by ending the connection.
    ///
    /// # Errors
    /// [`AttachError`].
    pub fn detach(&mut self) -> Result<(), AttachError> {
        self.word(AttachWord::Detach, &empty_params())?;
        self.attached = false;
        Ok(())
    }

    fn word(&mut self, word: AttachWord, params: &[u8]) -> Result<Vec<u8>, AttachError> {
        if !self.attached {
            return Err(AttachError::NotAttached);
        }
        self.call(word, params)
    }

    fn call(&mut self, word: AttachWord, params: &[u8]) -> Result<Vec<u8>, AttachError> {
        let body = encode_attach_call(word, params);
        let stamp = self
            .stamper
            .stamp(self.client.connection(), &body)
            .ok_or(AttachError::NoStamp)?;
        let reply = match self.client.call(Some(stamp), body) {
            Ok(reply) => reply,
            Err(CallError::Refused) => return Err(AttachError::Refused),
            Err(other) => return Err(AttachError::Call(other)),
        };
        match split_answer(&reply).map_err(|_| AttachError::BadAnswer)? {
            WireAnswer::Ok(results) => Ok(results.to_vec()),
            WireAnswer::Problem(problem) => Err(AttachError::Problem(problem.to_vec())),
        }
    }
}

/// The params message of a word without params: one empty struct message (the framing refuses an empty message part).
fn empty_params() -> Vec<u8> {
    let mut message = capnp::message::Builder::new_default();
    message
        .init_root::<capnp::any_pointer::Builder<'_>>()
        .clear();
    capnp::serialize::write_message_to_words(&message)
}
