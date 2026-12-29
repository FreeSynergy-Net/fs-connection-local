//! The command word a stamp is bound to: canonical text, round trip, and every refusal of a bad text.

use std::time::Duration;

use fs_connection_local_contract::canonical::{decode, encode};
use fs_connection_local_contract::names::{HostName, ParticipantName};
use fs_connection_local_contract::{Acting, ConnectionId, Stamp, StampParts, StampedWord};
use fs_core_os::PeerFacts;
use fs_core_time::{BootId, Ticks};
use fs_core_value::{CheckedName, CommandWord, ModuleName, Reference};

fn ticks(millis: u64) -> Ticks {
    Ticks::since_boot(Duration::from_millis(millis))
}

fn word(module: &str, word: &str) -> StampedWord {
    StampedWord::new(
        ModuleName::parse(module).unwrap(),
        CommandWord::parse(word).unwrap(),
    )
}

fn stamp(bound: Option<StampedWord>) -> Stamp {
    Stamp::from_parts(StampParts {
        caller: Reference::parse("person:kal").unwrap(),
        acting: Acting::Ai,
        seat: Some(ParticipantName::parse("ai-seat").unwrap()),
        delegated: None,
        principal: Reference::parse("person:kal").unwrap(),
        origin_acting: Acting::Ai,
        origin_seat: Some(ParticipantName::parse("ai-seat").unwrap()),
        audience: HostName::parse("objects").unwrap(),
        home: None,
        peer: PeerFacts {
            user: fs_core_os::UserId::from_unix_uid(1000),
            pid: 4242,
            started: fs_core_os::ProcessStart::from_raw(99),
        },
        connection: ConnectionId::from_bytes([0xAB; 16]),
        boot: BootId::parse("boot-5").unwrap(),
        issued: ticks(1_000),
        expiry: ticks(301_000),
        rights_epoch: 1,
        word: bound,
        program: None,
        nonce: (1..=16).collect(),
        protected: Vec::new(),
    })
}

#[test]
fn a_bound_word_round_trips_and_is_read_back() {
    let bound = word("workflow", "list");
    let read = decode(&encode(&stamp(Some(bound.clone()))).unwrap()).unwrap();
    assert_eq!(read.word(), Some(&bound));
    assert!(bound.is(
        &ModuleName::parse("workflow").unwrap(),
        &CommandWord::parse("list").unwrap()
    ));
    assert_eq!(bound.canonical(), "workflow/list");
}

#[test]
fn the_word_is_part_of_the_signed_bytes() {
    let a = encode(&stamp(Some(word("workflow", "list")))).unwrap();
    let b = encode(&stamp(Some(word("workflow", "run")))).unwrap();
    let none = encode(&stamp(None)).unwrap();
    assert_ne!(a, b, "another word gives other bytes, so another signature");
    assert_ne!(a, none);
    assert_eq!(decode(&none).unwrap().word(), None);
}

#[test]
fn a_text_that_is_not_module_slash_word_is_not_a_word() {
    for bad in [
        "",
        "workflow",
        "workflow/",
        "/list",
        "workflow/List",
        "a/b/c",
        "workflow.list",
    ] {
        assert_eq!(StampedWord::parse(bad), None, "{bad:?}");
    }
}
