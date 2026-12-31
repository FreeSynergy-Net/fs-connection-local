//! One call, three ways: (a) a plain call of the handler trait inside one item, (b) `in_process()` with `Client::call` and the serve loop,
//! (c) a second process over the socket path. 64 B and 64 KiB bodies, 10 000 calls each; the test prints p50 and p99 and asserts only that
//! every call was answered with its own body. There is no timing threshold: the numbers are read by a person (the lead card of the module placement in fs-core-module).
//!
//! Pattern: Table of measurements. The test checker lives here (a stamp is the connection id then the pid of the peer, as the real door
//! binds one); it is not part of the connector.

#![cfg(any(target_os = "linux", target_os = "android"))]

use std::os::unix::net::{UnixListener, UnixStream};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use fs_connection_local::frame::FrameError;
use fs_connection_local::{
    Answer, Audit, Checker, Client, ConnectionFacts, Handler, Signed, accept, in_process, serve,
};
use fs_connection_local_contract::ConnectionId;
use fs_core_os::Link;

const CALLS: usize = 10_000;
const SIZES: [usize; 2] = [64, 64 * 1024];
const CHILD_ENV: &str = "FS_BENCH_SERVE_SOCKET";

struct Seen;

struct Rule;

impl Checker for Rule {
    type Verified = Seen;
    type Reason = &'static str;

    fn check(
        &self,
        facts: &ConnectionFacts,
        signed: Option<&Signed>,
    ) -> Result<Seen, &'static str> {
        let signed = signed.ok_or("missing")?;
        if signed.bytes.get(..16) != Some(&facts.connection.as_bytes()[..]) {
            return Err("connection");
        }
        if signed.bytes.get(16..) != Some(&facts.peer.pid.to_be_bytes()[..]) {
            return Err("peer");
        }
        Ok(Seen)
    }
}

struct Echo;

impl Handler<Seen> for Echo {
    fn handle(&self, _call: &Seen, body: &[u8]) -> Answer {
        Answer::Body(body.to_vec())
    }
}

struct Quiet;

impl Audit for Quiet {
    fn refused(&self, _: &ConnectionFacts, _: &dyn std::fmt::Debug) {}
    fn declined(&self, _: &ConnectionFacts, _: &str) {}
    fn dropped(&self, _: &ConnectionFacts, _: &FrameError) {}
}

fn stamp(connection: ConnectionId, pid: u32) -> Signed {
    let mut bytes = connection.as_bytes().to_vec();
    bytes.extend_from_slice(&pid.to_be_bytes());
    Signed {
        bytes,
        signature: [0; 64],
    }
}

/// p50 and p99 of the sorted samples.
fn percentiles(mut samples: Vec<Duration>) -> (Duration, Duration) {
    samples.sort();
    (
        samples[samples.len() / 2],
        samples[samples.len() * 99 / 100],
    )
}

fn report(way: &str, size: usize, samples: Vec<Duration>) {
    let (p50, p99) = percentiles(samples);
    println!("call-cost {way:<24} {size:>6} B  p50 {p50:>10?}  p99 {p99:>10?}");
}

/// (a) the handler trait called inside one item, the same work the serve loop gives the handler.
fn plain(size: usize) -> Vec<Duration> {
    let handler: &dyn Handler<Seen> = &Echo;
    let body = vec![7_u8; size];
    (0..CALLS)
        .map(|_| {
            let start = Instant::now();
            let Answer::Body(back) = handler.handle(&Seen, &body) else {
                panic!("refused");
            };
            assert_eq!(back.len(), size);
            start.elapsed()
        })
        .collect()
}

/// The calls of one client over any link, timed one by one.
fn calls(client: &mut Client<Link>, peer_pid: u32, size: usize) -> Vec<Duration> {
    let id = client.connection();
    let body = vec![7_u8; size];
    (0..CALLS)
        .map(|_| {
            let start = Instant::now();
            let back = client
                .call(Some(stamp(id, peer_pid)), body.clone())
                .expect("answered");
            let spent = start.elapsed();
            assert_eq!(back, body);
            spent
        })
        .collect()
}

/// (b) the pair of this process.
fn pair(size: usize) -> Vec<Duration> {
    let (host, client) = in_process().expect("pair");
    let pid = host.accepted().facts().peer.pid;
    let served = std::thread::spawn(move || host.serve(&Rule, &Echo, &Quiet));
    let mut client = Client::connect(client).expect("hello");
    let samples = calls(&mut client, pid, size);
    drop(client);
    served.join().expect("serve thread").expect("clean end");
    samples
}

/// (c) a second process: this test binary again, serving on a socket path; this process is the client.
fn second_process(size: usize) -> Vec<Duration> {
    // a relative path: a socket path is limited to about 100 bytes and the target folder of a runner is deeper than that
    let path = format!("bench-{}-{size}.sock", std::process::id());
    let _ = std::fs::remove_file(&path);
    let mut child = Command::new(std::env::current_exe().expect("this binary"))
        .args(["--exact", "child_serves", "--nocapture"])
        .env(CHILD_ENV, &path)
        .stdout(Stdio::null())
        .spawn()
        .expect("second process");
    let stream = (0..500)
        .find_map(|_| {
            UnixStream::connect(&path).ok().or_else(|| {
                std::thread::sleep(Duration::from_millis(10));
                None
            })
        })
        .expect("the second process listens");
    let mut client = Client::connect(fs_os_unix_peer::local_link(stream)).expect("hello");
    let samples = calls(&mut client, std::process::id(), size);
    drop(client);
    assert!(child.wait().expect("child ends").success());
    let _ = std::fs::remove_file(&path);
    samples
}

/// The second process: runs only when `FS_BENCH_SERVE_SOCKET` names a path; serves one connection and ends when it closes.
#[test]
fn child_serves() {
    let Ok(path) = std::env::var(CHILD_ENV) else {
        return;
    };
    let listener = UnixListener::bind(&path).expect("bind");
    let (host, _) = listener.accept().expect("accept");
    let mut link = fs_os_unix_peer::local_link(host);
    let accepted = accept(&link).expect("measured");
    serve(&mut link, &accepted, &Rule, &Echo, &Quiet).expect("clean end");
}

#[test]
fn the_cost_of_one_call_three_ways() {
    for size in SIZES {
        report("a plain trait call", size, plain(size));
        report("b in_process + Client", size, pair(size));
        report("c second process, socket", size, second_process(size));
    }
}
