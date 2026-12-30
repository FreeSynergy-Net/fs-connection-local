//! Rows of the attach client against a real serve loop and handler over a socket pair: connect, attach, the words, detach, and every
//! refusal as the one refusal.

#![cfg(all(unix, fs_os_fake))]

mod support;

use std::sync::Arc;

use fs_connection_local::{
    AttachClient, AttachError, AttachHandler, AttachHost, Ceiling, Description, Initiator, Signed,
    Stamper, accept_with_node, serve,
};
use fs_connection_local_contract::{AttachHello, AttachWord, ConnectionId};
use support::{Record, Rule, Seen, fake, peer, stamp_for};

impl Initiator for Seen {
    fn is_person(&self) -> bool {
        true
    }
}

struct Described;

impl AttachHost for Described {
    fn knows_engine(&self, engine: &str) -> bool {
        engine == "blinc"
    }
    fn knows_theme(&self, theme: &str) -> bool {
        theme == "light"
    }
    fn serves_level(&self, level: u32) -> bool {
        level == 3
    }
    fn answer(&self, word: AttachWord, _args: &[u8]) -> Result<Vec<u8>, &'static str> {
        let mut message = capnp::message::Builder::new_default();
        match word {
            AttachWord::Description => {
                let mut root = message
                    .init_root::<fs_connection_local_contract::attach_capnp::described::Builder<'_>>();
                root.set_program("people");
                root.set_version("0.0.20");
            }
            AttachWord::Watch => return Err("watch-over-limit"),
            _ => message
                .init_root::<capnp::any_pointer::Builder<'_>>()
                .clear(),
        }
        Ok(capnp::serialize::write_message_to_words(&message))
    }
}

struct Door;

impl Stamper for Door {
    fn stamp(&mut self, connection: ConnectionId, _body: &[u8]) -> Option<Signed> {
        Some(stamp_for(connection, peer()))
    }
}

struct NoDoor;

impl Stamper for NoDoor {
    fn stamp(&mut self, _connection: ConnectionId, _body: &[u8]) -> Option<Signed> {
        None
    }
}

fn hello(engine: &str) -> AttachHello {
    AttachHello {
        engine: engine.into(),
        theme: "light".into(),
        primitive_set_level: 3,
        table_digest: [1; 32],
    }
}

fn connect<T: Stamper>(stamper: T, ceiling: &Arc<Ceiling>) -> AttachClient<fs_core_os::Link, T> {
    let (mine, theirs) = fs_core_os::fake::link_pair().unwrap();
    let accepted = accept_with_node(&fake(Ok(peer()), true), &mine).unwrap();
    let handler = AttachHandler::new(Arc::new(Described), ceiling.clone());
    let audit = Arc::new(Record::default());
    std::thread::spawn(move || {
        let mut stream = mine;
        serve(&mut stream, &accepted, &Rule, &handler, &*audit)
    });
    AttachClient::connect(theirs, stamper).unwrap()
}

#[test]
fn a_frontend_attaches_reads_the_description_and_detaches() {
    let ceiling = Arc::new(Ceiling::new(2));
    let mut client = connect(Door, &ceiling);
    assert!(matches!(
        client.description(),
        Err(AttachError::NotAttached)
    ));
    client.attach(&hello("blinc")).unwrap();
    assert!(client.attached());
    assert_eq!(
        client.description().unwrap(),
        Description {
            program: "people".into(),
            version: "0.0.20".into(),
            has_document: false
        }
    );
    assert_ne!(client.view_session().unwrap(), Vec::<u8>::new());
    client.detach().unwrap();
    assert!(!client.attached());
    assert!(matches!(
        client.description(),
        Err(AttachError::NotAttached)
    ));
}

#[test]
fn an_unknown_engine_and_a_host_decline_are_the_one_refusal() {
    let ceiling = Arc::new(Ceiling::new(2));
    let mut client = connect(Door, &ceiling);
    assert!(matches!(
        client.attach(&hello("bevy")),
        Err(AttachError::Refused)
    ));
    assert!(!client.attached());
    client.attach(&hello("blinc")).unwrap();
    assert!(matches!(client.watch(b"x"), Err(AttachError::Refused)));
    client.page(b"x").unwrap();
}

#[test]
fn a_door_that_gives_no_stamp_sends_nothing() {
    let ceiling = Arc::new(Ceiling::new(2));
    let mut client = connect(NoDoor, &ceiling);
    assert!(matches!(
        client.attach(&hello("blinc")),
        Err(AttachError::NoStamp)
    ));
    assert_eq!(ceiling.held(), 0);
}

#[test]
fn dropping_the_client_frees_the_place_of_its_attachment() {
    let ceiling = Arc::new(Ceiling::new(1));
    let mut client = connect(Door, &ceiling);
    client.attach(&hello("blinc")).unwrap();
    assert_eq!(ceiling.held(), 1);
    drop(client);
    for _ in 0..200 {
        if ceiling.held() == 0 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert_eq!(ceiling.held(), 0);
}
