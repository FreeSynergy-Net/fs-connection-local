//! The not-built notice on the wire: a notice names the feature, a page carries notices with its data, a word that is not built answers a
//! problem of the type `not-built` with the feature in its extensions; the words of the notice are checked.

use fs_connection_local_contract::common_capnp::problem;
use fs_connection_local_contract::records_capnp::{notice, page};
use fs_connection_local_contract::{
    FEATURE_KIND_KEY, FEATURE_NAME_KEY, FEATURE_NAME_MAX, FeatureKey, FeatureKind, NOT_BUILT,
    NOTICE_TEXT,
};

fn round_trip(
    message: &capnp::message::Builder<capnp::message::HeapAllocator>,
) -> capnp::message::Reader<capnp::serialize::OwnedSegments> {
    let bytes = capnp::serialize::write_message_to_words(message);
    capnp::serialize::read_message(&mut bytes.as_slice(), capnp::message::ReaderOptions::new())
        .unwrap()
}

#[test]
fn a_page_carries_notices_with_its_data_and_each_names_its_feature() {
    let mut message = capnp::message::Builder::new_default();
    {
        let mut page = message.init_root::<page::Builder<'_>>();
        let mut notices = page.reborrow().init_notices(2);
        {
            let mut first = notices.reborrow().get(0);
            first.set_kind(NOT_BUILT);
            first.set_text(NOTICE_TEXT);
            let mut feature = first.init_feature();
            feature.set_kind(FeatureKind::Form.as_str());
            feature.set_name("content@1.0.0");
        }
        notices.reborrow().get(1).set_kind("empty");
    }
    let read = round_trip(&message);
    let page = read.get_root::<page::Reader<'_>>().unwrap();
    let notices = page.get_notices().unwrap();
    assert_eq!(notices.len(), 2);
    let first = notices.get(0);
    assert_eq!(first.get_kind().unwrap().to_str().unwrap(), NOT_BUILT);
    assert_eq!(first.get_text().unwrap().to_str().unwrap(), NOTICE_TEXT);
    let feature = first.get_feature().unwrap();
    let key = FeatureKey::from_wire(
        feature.get_kind().unwrap().to_str().unwrap(),
        feature.get_name().unwrap().to_str().unwrap(),
    )
    .unwrap();
    assert_eq!(
        (key.kind(), key.name()),
        (FeatureKind::Form, "content@1.0.0")
    );
    assert!(
        !notices.get(1).has_feature(),
        "a notice of another kind has no feature"
    );
}

#[test]
fn an_ordinary_page_has_no_notice_and_the_old_notice_stays_the_one_empty_on_purpose() {
    let mut message = capnp::message::Builder::new_default();
    message.init_root::<page::Builder<'_>>();
    let read = round_trip(&message);
    let page = read.get_root::<page::Reader<'_>>().unwrap();
    assert_eq!(page.get_notices().unwrap().len(), 0);
    assert!(!page.has_notice());
}

#[test]
fn a_word_that_is_not_built_answers_a_problem_with_the_feature_in_its_extensions() {
    let mut message = capnp::message::Builder::new_default();
    {
        let mut problem = message.init_root::<problem::Builder<'_>>();
        problem.set_type(NOT_BUILT);
        let mut extensions = problem.init_extensions(2);
        extensions.reborrow().get(0).set_key(FEATURE_KIND_KEY);
        extensions
            .reborrow()
            .get(0)
            .set_value(FeatureKind::Word.as_str());
        extensions.reborrow().get(1).set_key(FEATURE_NAME_KEY);
        extensions.reborrow().get(1).set_value("files.content.get");
    }
    let read = round_trip(&message);
    let problem = read.get_root::<problem::Reader<'_>>().unwrap();
    assert_eq!(problem.get_type().unwrap().to_str().unwrap(), NOT_BUILT);
    let extensions = problem.get_extensions().unwrap();
    let find = |key: &str| {
        extensions
            .iter()
            .find(|extension| extension.get_key().unwrap().to_str().unwrap() == key)
            .map(|extension| extension.get_value().unwrap().to_str().unwrap().to_owned())
    };
    let key = FeatureKey::from_wire(
        &find(FEATURE_KIND_KEY).unwrap(),
        &find(FEATURE_NAME_KEY).unwrap(),
    )
    .unwrap();
    assert_eq!(
        (key.kind(), key.name()),
        (FeatureKind::Word, "files.content.get")
    );
}

#[test]
fn the_words_of_the_notice_are_closed_and_the_name_is_plain() {
    for kind in [
        FeatureKind::Word,
        FeatureKind::Form,
        FeatureKind::Scope,
        FeatureKind::Kind,
        FeatureKind::Block,
        FeatureKind::Setting,
        FeatureKind::Format,
    ] {
        assert_eq!(FeatureKind::parse(kind.as_str()), Some(kind));
    }
    for unknown in ["", "Word", "feature", "words"] {
        assert_eq!(FeatureKind::parse(unknown), None, "{unknown:?}");
    }
    for bad in ["", "a\nb", &"x".repeat(FEATURE_NAME_MAX + 1)] {
        assert!(FeatureKey::new(FeatureKind::Word, bad).is_none(), "{bad:?}");
    }
    assert!(FeatureKey::from_wire("nonsense", "x").is_none());
}

#[test]
fn a_not_installed_notice_carries_the_same_feature_key() {
    let mut message = capnp::message::Builder::new_default();
    {
        let mut notice = message.init_root::<notice::Builder<'_>>();
        notice.set_kind("not-installed");
        let mut feature = notice.init_feature();
        feature.set_kind(FeatureKind::Kind.as_str());
        feature.set_name("task");
    }
    let read = round_trip(&message);
    let notice = read.get_root::<notice::Reader<'_>>().unwrap();
    assert_eq!(
        notice.get_kind().unwrap().to_str().unwrap(),
        "not-installed"
    );
    let feature = notice.get_feature().unwrap();
    let key = FeatureKey::from_wire(
        feature.get_kind().unwrap().to_str().unwrap(),
        feature.get_name().unwrap().to_str().unwrap(),
    )
    .unwrap();
    assert_eq!((key.kind(), key.name()), (FeatureKind::Kind, "task"));
}
