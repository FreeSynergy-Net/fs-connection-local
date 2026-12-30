//! Rows of the served attach: the lifecycle (no word before `attach`, one `attach`, none after `detach`), the hello checked against the host's
//! own lists with no default, only a person attaches, the ceiling counts and is freed when the connection ends, and a peer that is no frontend
//! gets nothing before the hello.

#![cfg(all(unix, fs_os_fake))]

mod support;

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use fs_connection_local::{
    AcceptRefused, Answer, AttachHandler, AttachHost, Ceiling, FrontendPeers, Handler, Initiator,
    accept_frontend_with_node,
};
use fs_connection_local_contract::{
    AttachHello, AttachRefusal, AttachWord, attach_hello_args, empty_ok_answer, encode_attach_call,
};
use fs_core_os::PeerFacts;
use support::{fake, peer};

struct Who(bool);

impl Initiator for Who {
    fn is_person(&self) -> bool {
        self.0
    }
}

const PERSON: Who = Who(true);

#[derive(Default)]
struct Host {
    asked: AtomicU32,
    words: Mutex<Vec<AttachWord>>,
}

impl AttachHost for Host {
    fn knows_engine(&self, engine: &str) -> bool {
        engine == "blinc"
    }
    fn knows_theme(&self, theme: &str) -> bool {
        theme == "light"
    }
    fn serves_level(&self, level: u32) -> bool {
        level == 3
    }
    fn knows_table(&self, digest: &[u8; 32]) -> bool {
        digest == &[1; 32]
    }
    fn answer(&self, word: AttachWord, _args: &[u8]) -> Result<Vec<u8>, &'static str> {
        self.asked.fetch_add(1, Ordering::SeqCst);
        self.words.lock().unwrap().push(word);
        if word == AttachWord::Watch {
            return Err("watch-over-limit");
        }
        Ok(b"results".to_vec())
    }
}

fn hello(engine: &str, theme: &str, level: u32) -> Vec<u8> {
    encode_attach_call(
        AttachWord::Attach,
        &attach_hello_args(&AttachHello {
            engine: engine.into(),
            theme: theme.into(),
            primitive_set_level: level,
            table_digest: [1; 32],
        }),
    )
}

fn call(word: AttachWord) -> Vec<u8> {
    encode_attach_call(word, b"x")
}

fn handler(host: &Arc<Host>, ceiling: &Arc<Ceiling>) -> AttachHandler {
    AttachHandler::new(host.clone(), ceiling.clone())
}

fn refused(answer: &Answer, why: AttachRefusal) {
    assert_eq!(*answer, Answer::Refused(why.code()));
}

#[test]
fn no_word_works_before_attach_and_the_host_is_not_asked() {
    let (host, ceiling) = (Arc::new(Host::default()), Arc::new(Ceiling::new(2)));
    let handler = handler(&host, &ceiling);
    for word in [
        AttachWord::Description,
        AttachWord::ViewSession,
        AttachWord::Page,
        AttachWord::Changes,
        AttachWord::Watch,
        AttachWord::Detach,
    ] {
        refused(
            &handler.handle(&PERSON, &call(word)),
            AttachRefusal::NotAttached,
        );
    }
    assert_eq!(host.asked.load(Ordering::SeqCst), 0);
}

#[test]
fn an_attach_then_the_words_then_detach_then_nothing() {
    let (host, ceiling) = (Arc::new(Host::default()), Arc::new(Ceiling::new(2)));
    let handler = handler(&host, &ceiling);
    assert_eq!(
        handler.handle(&PERSON, &hello("blinc", "light", 3)),
        Answer::Body(empty_ok_answer())
    );
    assert!(handler.attached());
    assert_eq!(ceiling.held(), 1);
    let Answer::Body(body) = handler.handle(&PERSON, &call(AttachWord::Description)) else {
        panic!("a body");
    };
    assert_eq!(&body[..1], &[0]);
    assert_eq!(&body[1..], b"results");
    assert_eq!(
        handler.handle(&PERSON, &call(AttachWord::Watch)),
        Answer::Refused("watch-over-limit")
    );
    assert_eq!(
        handler.handle(&PERSON, &call(AttachWord::Detach)),
        Answer::Body(empty_ok_answer())
    );
    assert!(!handler.attached());
    assert_eq!(ceiling.held(), 0);
    refused(
        &handler.handle(&PERSON, &call(AttachWord::Page)),
        AttachRefusal::NotAttached,
    );
    refused(
        &handler.handle(&PERSON, &hello("blinc", "light", 3)),
        AttachRefusal::AlreadyAttached,
    );
}

#[test]
fn a_second_attach_on_one_connection_is_refused() {
    let (host, ceiling) = (Arc::new(Host::default()), Arc::new(Ceiling::new(2)));
    let handler = handler(&host, &ceiling);
    handler.handle(&PERSON, &hello("blinc", "light", 3));
    refused(
        &handler.handle(&PERSON, &hello("blinc", "light", 3)),
        AttachRefusal::AlreadyAttached,
    );
    assert_eq!(ceiling.held(), 1);
}

#[test]
fn an_unknown_engine_theme_or_level_and_a_bad_hello_are_refused_with_no_fallback() {
    let (host, ceiling) = (Arc::new(Host::default()), Arc::new(Ceiling::new(2)));
    // one attempt per connection: every refusal here is the first word of its own connection
    let first = |call: &[u8], why: AttachRefusal| {
        let handler = handler(&host, &ceiling);
        refused(&handler.handle(&PERSON, call), why);
        assert!(!handler.attached());
    };
    first(&hello("bevy", "light", 3), AttachRefusal::UnknownEngine);
    first(&hello("blinc", "dark", 3), AttachRefusal::UnknownTheme);
    first(&hello("blinc", "light", 9), AttachRefusal::UnknownLevel);
    // a digest of another table: the host compares it and refuses (the hello of the rows carries [1; 32])
    let other_table = encode_attach_call(
        AttachWord::Attach,
        &attach_hello_args(&AttachHello {
            engine: "blinc".into(),
            theme: "light".into(),
            primitive_set_level: 3,
            table_digest: [2; 32],
        }),
    );
    first(&other_table, AttachRefusal::UnknownTable);
    first(
        &encode_attach_call(AttachWord::Attach, b"junk"),
        AttachRefusal::BadHello,
    );
    assert_eq!(ceiling.held(), 0);
}

#[test]
fn only_a_person_attaches_and_a_body_that_is_no_word_is_refused() {
    let (host, ceiling) = (Arc::new(Host::default()), Arc::new(Ceiling::new(2)));
    let handler = handler(&host, &ceiling);
    refused(
        &handler.handle(&Who(false), &hello("blinc", "light", 3)),
        AttachRefusal::NotAPerson,
    );
    refused(
        &handler.handle(&PERSON, &[0, 99, 1]),
        AttachRefusal::UnknownWord,
    );
    refused(&handler.handle(&PERSON, &[]), AttachRefusal::UnknownWord);
    assert_eq!(ceiling.held(), 0);
}

#[test]
fn the_ceiling_counts_and_the_end_of_a_connection_frees_its_place() {
    let (host, ceiling) = (Arc::new(Host::default()), Arc::new(Ceiling::new(2)));
    let (a, b, c) = (
        handler(&host, &ceiling),
        handler(&host, &ceiling),
        handler(&host, &ceiling),
    );
    a.handle(&PERSON, &hello("blinc", "light", 3));
    b.handle(&PERSON, &hello("blinc", "light", 3));
    assert_eq!(ceiling.held(), 2);
    refused(
        &c.handle(&PERSON, &hello("blinc", "light", 3)),
        AttachRefusal::OverCeiling,
    );
    drop(a);
    assert_eq!(ceiling.held(), 1);
    // the refused connection stays ended; a NEW connection takes the free place
    refused(
        &c.handle(&PERSON, &hello("blinc", "light", 3)),
        AttachRefusal::AlreadyAttached,
    );
    let d = handler(&host, &ceiling);
    assert_eq!(
        d.handle(&PERSON, &hello("blinc", "light", 3)),
        Answer::Body(empty_ok_answer())
    );
    assert_eq!(ceiling.held(), 2);
    drop((b, c, d));
    assert_eq!(ceiling.held(), 0);
}

struct Peers(bool);

impl FrontendPeers for Peers {
    fn is_frontend(&self, _peer: &PeerFacts) -> bool {
        self.0
    }
}

#[test]
fn a_peer_that_is_no_frontend_is_refused_at_accept_before_any_hello() {
    let (mine, _theirs) = fs_core_os::fake::link_pair().unwrap();
    assert_eq!(
        accept_frontend_with_node(&fake(Ok(peer()), true), &mine, &Peers(false)).unwrap_err(),
        AcceptRefused::NotAFrontend
    );
    assert!(accept_frontend_with_node(&fake(Ok(peer()), true), &mine, &Peers(true)).is_ok());
    // another user is refused as before, whatever the list says
    assert_eq!(
        accept_frontend_with_node(&fake(Ok(peer()), false), &mine, &Peers(true)).unwrap_err(),
        AcceptRefused::OtherUser
    );
}

#[test]
fn a_refused_attach_ends_the_connection_for_attaching_no_second_try() {
    let (host, ceiling) = (Arc::new(Host::default()), Arc::new(Ceiling::new(2)));
    let handler = handler(&host, &ceiling);
    refused(
        &handler.handle(&PERSON, &hello("bevy", "light", 3)),
        AttachRefusal::UnknownEngine,
    );
    // even a hello that would hold is refused now: the lists of the host cannot be probed word by word
    refused(
        &handler.handle(&PERSON, &hello("blinc", "light", 3)),
        AttachRefusal::AlreadyAttached,
    );
    assert!(!handler.attached());
    assert_eq!(ceiling.held(), 0);
    refused(
        &handler.handle(&PERSON, &call(AttachWord::Page)),
        AttachRefusal::NotAttached,
    );
}
