//! The attach schema: a hello and a description are plain data that survive the wire; the words of the attachment are the read words of
//! `Module` and the end of the attachment, and nothing that writes.

use fs_connection_local_contract::attach_capnp::{described, hello};

#[test]
fn a_hello_survives_the_wire_with_its_digest() {
    let mut message = capnp::message::Builder::new_default();
    {
        let mut hello = message.init_root::<hello::Builder<'_>>();
        hello.set_engine("blinc");
        hello.set_theme("light");
        hello.set_primitive_set_level(3);
        hello.set_table_digest(&[7; 32]);
    }
    let bytes = capnp::serialize::write_message_to_words(&message);
    let read =
        capnp::serialize::read_message(&mut bytes.as_slice(), capnp::message::ReaderOptions::new())
            .unwrap();
    let hello = read.get_root::<hello::Reader<'_>>().unwrap();
    assert_eq!(hello.get_engine().unwrap().to_str().unwrap(), "blinc");
    assert_eq!(hello.get_theme().unwrap().to_str().unwrap(), "light");
    assert_eq!(hello.get_primitive_set_level(), 3);
    assert_eq!(hello.get_table_digest().unwrap(), &[7; 32]);
}

#[test]
fn a_description_names_the_program_and_the_version_the_host_runs() {
    let mut message = capnp::message::Builder::new_default();
    {
        let mut described = message.init_root::<described::Builder<'_>>();
        described.set_program("people");
        described.set_version("0.0.20");
    }
    let read = message
        .get_root_as_reader::<described::Reader<'_>>()
        .unwrap();
    assert_eq!(read.get_program().unwrap().to_str().unwrap(), "people");
    assert_eq!(read.get_version().unwrap().to_str().unwrap(), "0.0.20");
    assert!(!read.has_document());
}

/// The schema gives an attachment no word that writes: its words are listed here, and a new word must be added to this row on purpose.
#[test]
fn the_attachment_has_no_write_word() {
    let schema = include_str!("../schema/attach.capnp");
    // a word of an interface reads `name @N (` ; a field of a struct reads `name @N :Type`
    let words: Vec<&str> = schema
        .lines()
        .map(str::split_whitespace)
        .filter_map(|mut parts| {
            let (name, number, open) = (parts.next()?, parts.next()?, parts.next()?);
            (number.starts_with('@') && open.starts_with('(')).then_some(name)
        })
        .collect();
    assert_eq!(
        words,
        [
            "description",
            "viewSession",
            "page",
            "changes",
            "watch",
            "detach",
            "attach"
        ]
    );
    for word in &words {
        assert!(
            !["invoke", "revert", "introduce", "write", "set", "send"].contains(word),
            "{word}"
        );
    }
}
