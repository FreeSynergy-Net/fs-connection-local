//! The connect part of the attach client with the REAL node: the entry is looked at before any byte, through the open folder.
//!
//! Pattern: Table of rows. A server of another user id needs a second user id and has no unprivileged row here; the node checks it with
//! `SO_PEERCRED` after the connect (a card of the node's tests for a run with a second id).

#![cfg(any(target_os = "linux", target_os = "android"))]

use std::os::unix::fs::PermissionsExt as _;
use std::os::unix::net::UnixListener;

use fs_connection_local::{ATTACH_NAME, ConnectRefused, Signed, Stamper, connect_attach};
use fs_connection_local_contract::ConnectionId;
use fs_core_os::FolderOwner;

struct NoStamp;

impl Stamper for NoStamp {
    fn stamp(&mut self, _connection: ConnectionId, _body: &[u8]) -> Option<Signed> {
        None
    }
}

fn bench() -> tempfile::TempDir {
    let dir = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR")).expect("bench folder");
    std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o700)).expect("chmod");
    dir
}

fn code(result: Result<impl Sized, ConnectRefused>) -> String {
    match result {
        Err(ConnectRefused::Node(code)) => code.to_owned(),
        Err(other) => format!("{other:?}"),
        Ok(_) => "connected".to_owned(),
    }
}

#[test]
fn nothing_at_the_name_is_gone() {
    let dir = bench();
    let folder = fs_os_unix_peer::this_node()
        .private_folder()
        .open_private(dir.path(), &FolderOwner::ThisUser)
        .expect("private folder");
    assert_eq!(code(connect_attach(&folder, NoStamp)), "gone");
}

#[test]
fn an_entry_replaced_by_a_link_to_a_live_socket_is_refused_and_never_reached() {
    // kills: a connect that follows a link at the name (the swap of A1 row 15112)
    let dir = bench();
    let folder = fs_os_unix_peer::this_node()
        .private_folder()
        .open_private(dir.path(), &FolderOwner::ThisUser)
        .expect("private folder");
    // the bench path can pass the socket address limit in a deep checkout: bind through the open folder, as the node does
    let held = std::fs::File::open(dir.path()).expect("open the bench");
    let held_path = format!(
        "/proc/self/fd/{}/e.sock",
        std::os::fd::AsRawFd::as_raw_fd(&held)
    );
    let live = UnixListener::bind(&held_path).expect("bind");
    let target = dir.path().join("e.sock");
    live.set_nonblocking(true).expect("nonblocking");
    std::os::unix::fs::symlink(&target, dir.path().join(ATTACH_NAME)).expect("link");
    assert_eq!(code(connect_attach(&folder, NoStamp)), "wrong-kind");
    assert!(live.accept().is_err(), "nothing connected to the target");
}

#[test]
fn a_file_at_the_name_is_wrong_kind() {
    let dir = bench();
    let folder = fs_os_unix_peer::this_node()
        .private_folder()
        .open_private(dir.path(), &FolderOwner::ThisUser)
        .expect("private folder");
    std::fs::write(dir.path().join(ATTACH_NAME), b"x").expect("write");
    assert_eq!(code(connect_attach(&folder, NoStamp)), "wrong-kind");
}
