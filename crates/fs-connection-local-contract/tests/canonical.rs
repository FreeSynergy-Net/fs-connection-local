//! The canonical stamp bytes: round trip, every refusal, and one golden vector.

use std::time::Duration;

use fs_connection_local_contract::canonical::{DOMAIN_TAG, StampError, VERSION, decode, encode};
use fs_connection_local_contract::names::{HostName, ParticipantName};
use fs_connection_local_contract::{Acting, ConnectionId, Stamp, StampParts};
use fs_core_os::PeerFacts;
use fs_core_time::{BootId, Ticks};
use fs_core_value::{CheckedName, Reference};

fn ticks(millis: u64) -> Ticks {
    Ticks::since_boot(Duration::from_millis(millis))
}

fn parts() -> StampParts {
    StampParts {
        caller: Reference::parse("person:kal").unwrap(),
        acting: Acting::Ai,
        seat: Some(ParticipantName::parse("ai-seat").unwrap()),
        delegated: Some(Reference::parse("person:ori").unwrap()),
        principal: Reference::parse("person:ori").unwrap(),
        origin_acting: Acting::Ai,
        origin_seat: Some(ParticipantName::parse("ai-seat").unwrap()),
        audience: HostName::parse("objects").unwrap(),
        home: Some(Reference::parse("file:///home/kal").unwrap()),
        peer: PeerFacts {
            user: fs_core_os::UserId::from_unix_uid(1000),
            pid: 4242,
            started: fs_core_os::ProcessStart::from_raw(99),
        },
        connection: ConnectionId::from_bytes([0xAB; 16]),
        boot: BootId::parse("boot-5").unwrap(),
        issued: ticks(1_000),
        expiry: ticks(301_000),
        rights_epoch: 12,
        word: None,
        program: None,
        nonce: (1..=16).collect(),
        protected: Vec::new(),
    }
}

fn sample() -> Stamp {
    Stamp::from_parts(parts())
}

/// The bytes of `sample()`, field by field behind a four-byte length (see the module doc of `canonical`). The layout is the
/// one of `fs-door-stamp/3`: the peer user is the text `unix:1000`, the start of the process is its 8 bytes.
const GOLDEN: &str = "030000000a706572736f6e3a6b616c00000001010000000761692d736561740000000a706572736f6e3a6f72690000000a706572736f6e3a6f726900000001010000000761692d73656174000000076f626a656374730000001066696c653a2f2f2f686f6d652f6b616c00000010abababababababababababababababab00000009756e69783a31303030000000040000109200000008000000000000006300000006626f6f742d350000000800000000000003e80000000800000000000497c800000008000000000000000c00000000000000100102030405060708090a0b0c0d0e0f100000000000000000";

/// The same stamp bound to the command `workflow/list` (a field of 13 bytes where `GOLDEN` has an empty one).
const GOLDEN_WORD: &str = "030000000a706572736f6e3a6b616c00000001010000000761692d736561740000000a706572736f6e3a6f72690000000a706572736f6e3a6f726900000001010000000761692d73656174000000076f626a656374730000001066696c653a2f2f2f686f6d652f6b616c00000010abababababababababababababababab00000009756e69783a31303030000000040000109200000008000000000000006300000006626f6f742d350000000800000000000003e80000000800000000000497c800000008000000000000000c0000000d776f726b666c6f772f6c697374000000100102030405060708090a0b0c0d0e0f100000000000000000";

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    bytes.iter().fold(String::new(), |mut out, b| {
        let _ = write!(out, "{b:02x}");
        out
    })
}

#[test]
fn it_round_trips() {
    let bytes = encode(&sample()).unwrap();
    assert_eq!(bytes[0], VERSION);
    assert_eq!(decode(&bytes).unwrap(), sample());
}

#[test]
fn absent_seat_delegate_and_home_are_empty_fields_and_read_back_absent() {
    let stamp = Stamp::from_parts(StampParts {
        seat: None,
        delegated: None,
        home: None,
        ..parts()
    });
    let back = decode(&encode(&stamp).unwrap()).unwrap();
    assert_eq!(back, stamp);
    assert!(back.seat().is_none() && back.delegated().is_none() && back.home().is_none());
}

#[test]
fn every_acting_round_trips_and_an_unknown_one_is_refused() {
    for acting in [Acting::Person, Acting::Ai, Acting::Machine, Acting::Run] {
        let stamp = Stamp::from_parts(StampParts { acting, ..parts() });
        assert_eq!(decode(&encode(&stamp).unwrap()).unwrap().acting(), acting);
    }
    let mut bytes = encode(&sample()).unwrap();
    let at = 1 + 4 + "person:kal".len() + 4;
    bytes[at] = 4;
    assert_eq!(decode(&bytes), Err(StampError::UnknownActing));
}

#[test]
fn the_bytes_are_deterministic_and_stable() {
    let bytes = encode(&sample()).unwrap();
    assert_eq!(bytes, encode(&sample()).unwrap());
    assert_eq!(
        hex(&bytes),
        GOLDEN,
        "the canonical form changed: that is a new version"
    );
    assert_eq!(DOMAIN_TAG, "fs-door-stamp/3");
}

#[test]
fn the_signature_is_not_part_of_the_bytes() {
    let signed = Stamp::from_parts(StampParts {
        protected: vec![9; 64],
        ..parts()
    });
    assert_eq!(encode(&signed).unwrap(), encode(&sample()).unwrap());
    let back = decode(&encode(&signed).unwrap()).unwrap();
    assert_eq!(back.protected(), &[] as &[u8]);
}

#[test]
fn the_golden_vector_with_a_bound_word_is_pinned() {
    use fs_connection_local_contract::StampedWord;
    use fs_core_value::{CommandWord, ModuleName};
    let bound = StampedWord::new(
        ModuleName::parse("workflow").unwrap(),
        CommandWord::parse("list").unwrap(),
    );
    let stamp = Stamp::from_parts(StampParts {
        word: Some(bound),
        program: None,
        ..parts()
    });
    assert_eq!(hex(&encode(&stamp).unwrap()), GOLDEN_WORD);
    assert_eq!(decode(&encode(&stamp).unwrap()).unwrap(), stamp);
}

#[test]
fn the_golden_vector_with_a_program_is_pinned() {
    use fs_connection_local_contract::StampProgram;
    use fs_core_value::{PackageName, Version};
    let program = StampProgram::new(
        PackageName::parse("tasks").unwrap(),
        Version::parse("1.2.3").unwrap(),
    );
    let stamp = Stamp::from_parts(StampParts {
        program: Some(program),
        ..parts()
    });
    // the two program fields replace the two empty fields at the end of GOLDEN
    let tail = format!("00000005{}00000005{}", hex(b"tasks"), hex(b"1.2.3"));
    let expected = format!("{}{tail}", &GOLDEN[..GOLDEN.len() - 16]);
    assert_eq!(hex(&encode(&stamp).unwrap()), expected);
    assert_eq!(decode(&encode(&stamp).unwrap()).unwrap(), stamp);
}

#[test]
fn a_windows_user_and_a_process_start_round_trip_as_their_own_bytes() {
    let sid = fs_core_os::UserId::from_sid(&[1, 1, 0, 0, 0, 0, 0, 5, 18, 0, 0, 0]).unwrap();
    let stamp = Stamp::from_parts(StampParts {
        peer: PeerFacts {
            user: sid.clone(),
            pid: 7,
            started: fs_core_os::ProcessStart::from_raw(0x0102_0304_0506_0708),
        },
        ..parts()
    });
    let bytes = encode(&stamp).unwrap();
    let back = decode(&bytes).unwrap();
    assert_eq!(back.peer().user, sid);
    assert_eq!(
        back.peer().started,
        fs_core_os::ProcessStart::from_raw(0x0102_0304_0506_0708)
    );
    // a unix user and a security identifier are two different stamps
    assert_ne!(bytes, encode(&sample()).unwrap());
}

#[test]
fn a_user_text_that_is_not_what_the_user_wrote_is_refused_on_reading() {
    let mut bytes = encode(&sample()).unwrap();
    let at = bytes
        .windows(9)
        .position(|window| window == b"unix:1000")
        .expect("the user text");
    bytes[at..at + 9].copy_from_slice(b"unix:0100");
    assert_eq!(decode(&bytes), Err(StampError::BadValue));
    bytes[at..at + 9].copy_from_slice(b"root:1000");
    assert_eq!(decode(&bytes), Err(StampError::BadValue));
}
