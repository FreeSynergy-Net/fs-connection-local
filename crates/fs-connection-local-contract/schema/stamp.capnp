# The door stamp as a schema: what the door says about the caller of one connection. The door signs and checks it.
# The signed bytes are NOT this struct serialised: they are the canonical form `fs-door-stamp/3` (see `canonical` in the
# Rust crate). `protected` carries the Ed25519 signature over those bytes. An unknown `acting` is refused when read.
@0xad236b0ad9cf1c8f;

using Common = import "common.capnp";

enum Acting { person @0; ai @1; machine @2; run @3; }

struct Peer { user @0 :Text; pid @1 :UInt32; processStart @2 :UInt64; }   # kernel peer facts; user = `UserId::to_text` (`unix:<id>` or `sid:<hex>`); processStart = the family count of the process start, equality only

struct Stamp {
  version      @0 :UInt32;            # 3 = `fs-door-stamp/3`
  caller       @1 :Text;              # the actor (person ref, host or run id)
  acting       @2 :Acting;            # an AI seat is `ai`: there is no separate flag
  seat         @3 :Text;
  delegated    @4 :Text;              # the subject acted for; empty = none (rights are the intersection of both)
  audience     @5 :Text;              # the one host the stamp is for
  home         @6 :Text;
  connection   @7 :Common.Uuid;       # random 128-bit id of the accepted connection
  peer         @8 :Peer;
  bootId       @9 :Text;              # 1-64 characters [0-9a-zA-Z-]: a stamp dies at a reboot
  issued       @10 :UInt64;           # boot ticks
  expiry       @11 :UInt64;           # boot ticks
  rightsEpoch  @12 :UInt64;
  nonce        @13 :Data;
  protected    @14 :Data;             # Ed25519 signature bytes over the canonical form
  principal    @15 :Text;             # who gave the order or is accountable; a person acting alone: the caller; delegated set: equal to it
  originActing @16 :Acting;           # the kind of the actor that started the chain: the own `acting` of a stamp that is not a run; a run copies it from its parent; never `run`
  originSeat   @17 :Text;             # the seat of that actor, empty = none; the own `seat` of a stamp that is not a run; a run copies it from its parent
  word           @18 :Text;           # the one `module/word` the stamp is bound to; empty = none
  programPackage @19 :Text;           # the program the stamp is bound to: its package name; empty = none (both or none with programVersion)
  programVersion @20 :Text;
}
