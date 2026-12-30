//! The served attach: one frontend attaches to the program host over a connection of this connector.
//!
//! * [`FrontendPeers`]: the host says whether the peer's program is the program of an installed frontend package; [`accept_frontend`]
//!   asks it BEFORE the hello of the connection is written, so a peer that is no frontend gets nothing and reads nothing.
//! * [`AttachHandler`]: one per connection. It holds the lifecycle (no word before `attach`, one `attach` per connection, no word after
//!   `detach`), reads the hello and checks the engine, the theme and the level against the host's own lists (no default, no fallback),
//!   counts the attachment against the ceiling of the host, and hands every other word to the [`AttachHost`] with the params bytes. The
//!   attachment lives only on its connection: when the handler is dropped (the connection ended) the ceiling slot is free again.
//! * [`AttachHost`]: what the program host gives an attachment, as bytes of the results message (the data side lives in the host).
//!
//! The attachment adds no write path: no word of it writes; `viewSession` is read here, and a change of the view-session record goes
//! through the door as a command like every other change.
//!
//! Pattern: State (the attachment of a connection is `Free`, `Attached` or `Ended`) over Template Method (the serve loop calls the
//! handler; the host plugs in the data). Deviation: none.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use fs_connection_local_contract::{
    AttachRefusal, AttachWord, empty_ok_answer, encode_answer, read_attach_hello, split_attach_call,
};
use fs_core_os::PeerFacts;

use crate::{Answer, Handler};

/// The host's own list of frontend programs: is the peer of this connection the program of an installed frontend package?
pub trait FrontendPeers {
    /// The peer's program (by its process, looked at by handle, never by a path the peer names) is a trusted program path of an
    /// installed frontend package. Fail closed: a program that cannot be looked at is not a frontend.
    fn is_frontend(&self, peer: &PeerFacts) -> bool;
}

/// What the host knows of the initiator of a verified call. Only a person attaches: an AI seat, a run or a bot does not.
pub trait Initiator {
    /// The initiator is a person's own session.
    fn is_person(&self) -> bool;
}

/// What the program host gives an attachment. The host knows the person from the stamp it checked; every answer is the bytes of the results
/// message of the word (the framing of an Ok answer is made here).
pub trait AttachHost: Send + Sync {
    /// The engine word is one the host knows.
    fn knows_engine(&self, engine: &str) -> bool;
    /// The theme word is one the host knows.
    fn knows_theme(&self, theme: &str) -> bool;
    /// The host serves this primitive set level.
    fn serves_level(&self, level: u32) -> bool;
    /// The SHA-256 of the capability table of the frontend's renderer is one the host knows (it compares the digest with its own table of
    /// the level, never trusts it).
    fn knows_table(&self, digest: &[u8; 32]) -> bool;
    /// The results message of `description`, `viewSession`, `page`, `changes` or `watch`, for the params message `args`. A decline is a
    /// stable code of the host (for its audit); the frontend gets the one refusal.
    ///
    /// # Errors
    /// The code of the decline.
    fn answer(&self, word: AttachWord, args: &[u8]) -> Result<Vec<u8>, &'static str>;
}

/// How many attachments the host holds at once; every handler counts against it. A new attachment over the ceiling is refused.
#[derive(Debug)]
pub struct Ceiling {
    most: usize,
    held: AtomicUsize,
}

impl Ceiling {
    /// A ceiling of `most` attachments.
    #[must_use]
    pub const fn new(most: usize) -> Self {
        Self {
            most,
            held: AtomicUsize::new(0),
        }
    }

    /// How many attachments are held now.
    #[must_use]
    pub fn held(&self) -> usize {
        self.held.load(Ordering::SeqCst)
    }

    fn take(&self) -> bool {
        self.held
            .try_update(Ordering::SeqCst, Ordering::SeqCst, |held| {
                (held < self.most).then_some(held + 1)
            })
            .is_ok()
    }

    fn free(&self) {
        self.held.fetch_sub(1, Ordering::SeqCst);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    Free,
    Attached,
    Ended,
}

/// The handler of ONE connection. Make one per accepted connection; drop it with the connection.
pub struct AttachHandler {
    host: Arc<dyn AttachHost>,
    ceiling: Arc<Ceiling>,
    state: Mutex<State>,
}

impl AttachHandler {
    /// A handler for a new connection.
    #[must_use]
    pub fn new(host: Arc<dyn AttachHost>, ceiling: Arc<Ceiling>) -> Self {
        Self {
            host,
            ceiling,
            state: Mutex::new(State::Free),
        }
    }

    /// Does this connection hold an attachment now?
    #[must_use]
    pub fn attached(&self) -> bool {
        *self.state.lock().unwrap_or_else(PoisonError::into_inner) == State::Attached
    }

    fn attach(&self, state: &mut State, args: &[u8]) -> Result<Vec<u8>, AttachRefusal> {
        if *state != State::Free {
            return Err(AttachRefusal::AlreadyAttached);
        }
        let hello = read_attach_hello(args)?;
        if !self.host.knows_engine(&hello.engine) {
            return Err(AttachRefusal::UnknownEngine);
        }
        if !self.host.knows_theme(&hello.theme) {
            return Err(AttachRefusal::UnknownTheme);
        }
        if !self.host.serves_level(hello.primitive_set_level) {
            return Err(AttachRefusal::UnknownLevel);
        }
        if !self.host.knows_table(&hello.table_digest) {
            return Err(AttachRefusal::UnknownTable);
        }
        if !self.ceiling.take() {
            return Err(AttachRefusal::OverCeiling);
        }
        *state = State::Attached;
        Ok(empty_ok_answer())
    }
}

impl Drop for AttachHandler {
    fn drop(&mut self) {
        let state = self.state.get_mut().unwrap_or_else(PoisonError::into_inner);
        if *state == State::Attached {
            self.ceiling.free();
        }
    }
}

impl<V: Initiator> Handler<V> for AttachHandler {
    fn handle(&self, call: &V, body: &[u8]) -> Answer {
        if !call.is_person() {
            return Answer::Refused(AttachRefusal::NotAPerson.code());
        }
        let Ok((word, args)) = split_attach_call(body) else {
            return Answer::Refused(AttachRefusal::UnknownWord.code());
        };
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let reply = match word {
            AttachWord::Attach => {
                let reply = self.attach(&mut state, args);
                // ONE attempt per connection: a refused attach ends the attachment of this connection for good, so a frontend cannot try
                // engine, theme and level words one after the other to read the lists of the host
                if reply.is_err() && *state == State::Free {
                    *state = State::Ended;
                }
                reply
            }
            AttachWord::Detach => {
                if *state == State::Attached {
                    *state = State::Ended;
                    self.ceiling.free();
                    Ok(empty_ok_answer())
                } else {
                    Err(AttachRefusal::NotAttached)
                }
            }
            other => {
                if *state != State::Attached {
                    return Answer::Refused(AttachRefusal::NotAttached.code());
                }
                drop(state);
                return match self.host.answer(other, args) {
                    Ok(results) => Answer::Body(encode_answer(
                        fs_connection_local_contract::Answer::Ok(&results),
                    )),
                    Err(code) => Answer::Refused(code),
                };
            }
        };
        match reply {
            Ok(body) => Answer::Body(body),
            Err(refusal) => Answer::Refused(refusal.code()),
        }
    }
}
