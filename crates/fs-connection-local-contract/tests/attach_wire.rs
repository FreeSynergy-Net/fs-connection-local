//! Rows of the attach words: the ordinals follow the schema order, a call round-trips, a bad body is refused, and every refusal code is
//! distinct and stable.

use std::collections::HashSet;

use fs_connection_local_contract::{
    AttachRefusal, AttachWord, WireError, encode_attach_call, split_attach_call,
};

#[test]
fn the_seven_words_have_ordinals_in_schema_order_and_distinct_names() {
    let names: Vec<&str> = AttachWord::ALL.iter().map(|w| w.name()).collect();
    assert_eq!(
        names,
        [
            "attach",
            "description",
            "viewSession",
            "page",
            "changes",
            "watch",
            "detach"
        ]
    );
    for (at, word) in AttachWord::ALL.iter().enumerate() {
        assert_eq!(usize::from(word.ordinal()), at);
        assert_eq!(AttachWord::from_ordinal(word.ordinal()), Some(*word));
    }
    assert_eq!(AttachWord::from_ordinal(7), None);
}

#[test]
fn a_call_round_trips_and_a_bad_body_is_refused() {
    let body = encode_attach_call(AttachWord::Page, b"msg");
    assert_eq!(
        split_attach_call(&body).expect("a call"),
        (AttachWord::Page, &b"msg"[..])
    );
    assert_eq!(split_attach_call(&[0]), Err(WireError::CallTooShort));
    assert_eq!(
        split_attach_call(&[0, 99, 1]),
        Err(WireError::UnknownWord(99))
    );
    assert_eq!(split_attach_call(&[0, 0]), Err(WireError::EmptyMessage));
}

#[test]
fn every_refusal_code_is_distinct_stable_words_with_no_free_text() {
    let codes: HashSet<&str> = AttachRefusal::ALL.iter().map(|r| r.code()).collect();
    assert_eq!(codes.len(), AttachRefusal::ALL.len());
    for code in &codes {
        assert!(code.starts_with("attach-"));
        assert!(code.bytes().all(|b| b.is_ascii_lowercase() || b == b'-'));
    }
    assert_eq!(AttachRefusal::NotAFrontend.code(), "attach-not-a-frontend");
}

fn hello(engine: &str, theme: &str) -> fs_connection_local_contract::AttachHello {
    fs_connection_local_contract::AttachHello {
        engine: engine.into(),
        theme: theme.into(),
        primitive_set_level: 3,
        table_digest: [7; 32],
    }
}

#[test]
fn a_hello_round_trips_and_a_bad_hello_is_refused_never_defaulted() {
    use fs_connection_local_contract::{attach_hello_args, read_attach_hello};
    let good = hello("blinc", "light");
    assert_eq!(read_attach_hello(&attach_hello_args(&good)), Ok(good));
    for bad in [
        hello("", "light"),
        hello("Blinc", "light"),
        hello("blinc", "li ght"),
        hello(&"x".repeat(65), "light"),
    ] {
        assert_eq!(
            read_attach_hello(&attach_hello_args(&bad)),
            Err(AttachRefusal::BadHello)
        );
    }
    assert_eq!(
        read_attach_hello(b"not a message"),
        Err(AttachRefusal::BadHello)
    );
    let mut trailing = attach_hello_args(&hello("blinc", "light"));
    trailing.push(0);
    assert_eq!(read_attach_hello(&trailing), Err(AttachRefusal::BadHello));
}

#[test]
fn an_empty_ok_answer_is_an_ok_status_and_a_message() {
    use fs_connection_local_contract::{Answer, empty_ok_answer, split_answer};
    let body = empty_ok_answer();
    assert!(matches!(split_answer(&body), Ok(Answer::Ok(_))));
}

#[test]
fn a_hello_inside_a_call_body_is_read_though_it_sits_two_bytes_in() {
    use fs_connection_local_contract::{attach_hello_args, read_attach_hello};
    let good = hello("blinc", "light");
    let body = encode_attach_call(AttachWord::Attach, &attach_hello_args(&good));
    let (_, args) = split_attach_call(&body).expect("a call");
    assert_eq!(read_attach_hello(args), Ok(good));
}

#[test]
fn a_description_carries_its_bytes_and_a_too_large_one_is_refused_not_cut() {
    use fs_connection_local_contract::{DESCRIBED_TEXT_MAX, MAX_DOCUMENT_BYTES, described_results};
    assert!(described_results("people", "0.0.20", b"forms").is_some());
    assert!(described_results("people", "0.0.20", &vec![0; MAX_DOCUMENT_BYTES]).is_some());
    assert!(described_results("people", "0.0.20", &vec![0; MAX_DOCUMENT_BYTES + 1]).is_none());
    assert!(described_results("", "0.0.20", b"").is_none());
    assert!(described_results("people", &"v".repeat(DESCRIBED_TEXT_MAX + 1), b"").is_none());
    let one_frame = 1 << 20;
    assert!(MAX_DOCUMENT_BYTES + 2 * DESCRIBED_TEXT_MAX + 4096 < one_frame);
}
