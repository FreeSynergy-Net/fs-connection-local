# Attach a frontend to a running program host (plan: close the window, keep the program). The program host owns ALL state and has no
# window; a frontend (one process: the compositor and ONE engine with one theme) attaches, draws what the host describes and may
# detach at any time. What travels is descriptions and records, never a scene and never pixels, so any engine and any theme can
# attach. The attachment adds NO write path: the commands of the person go through the door exactly as today.
# Who attaches (person, AI seat) is read from the door STAMP of the connection, never from an argument; an AI seat has no attachment
# and an attach from an agent process is refused. Errors: `attach` and the words of the attachment fail with an RPC exception that
# carries a `Common.Problem`. Dropping the attachment is `detach` (as dropping a subscription ends it).
# Evolution (Cap'n Proto): only append, never renumber or remove.
@0xbbd61f77d8921509;

using Common = import "common.capnp";
using Records = import "records.capnp";
using Change = import "change.capnp";

# What a frontend says about itself when it attaches. Every field is data of the caller, foreign for the host: no right depends on it.
struct Hello {
  engine             @0 :Text;       # the engine word (`blinc`, `bevy`, a web frontend later); chosen by the person's settings
  theme              @1 :Text;       # the theme word, as the person's settings name it
  primitiveSetLevel  @2 :UInt32;     # the level of the primitive set the frontend can draw
  tableDigest        @3 :Data;       # SHA-256 of the capability table of its renderer (32 bytes); the host compares, never trusts
}

# The program description comes FROM THE HOST (the version the host runs), never from files the frontend reads itself.
struct Described {
  program  @0 :Text;                 # the program name
  version  @1 :Text;                 # the version the host runs
  document @2 :Common.Blob;          # a byte CAPABILITY: the local wire cannot carry one, so it is never set there (kept: append-only)
  documentBytes @3 :Data;            # the bytes of the description (forms and texts), by name and version; at most `MAX_DOCUMENT_BYTES`
}

interface Attachment {
  description @0 () -> (described :Described);

  viewSession @1 () -> (session :Records.RecordView);
  # The view-session record of this person and program (open windows, page per window, selection, scroll, pane sizes); unset
  # when there is none yet. View state only: theme and engine are settings of the person, not part of it.

  page @2 (form :Text, scope :Text, cursor :Common.Cursor, limit :UInt32, where :Common.ConditionSpec, type :Text)
       -> (page :Records.Page, type :Text);
  # Same as `Module.page`, read only, under the sight of the person this attachment is bound to.

  changes @3 (scope :Text, cursor :Common.Cursor, run :Text, limit :UInt32) -> (items :List(Change.ChangeRef), next :Common.Cursor);
  # Same as `Module.changes`. A frontend that fell behind (the host dropped queued changes) reads again from its cursor.

  watch @4 (form :Text, scope :Text, sink :Change.ChangeSink) -> (subscription :Common.Subscription);
  # Same as `Module.watch`, under the sight of this attachment, bounded per attachment by the host.

  detach @5 () -> ();
  # Ends the attachment; the program host keeps running. Dropping the capability does the same.
}

interface Host {
  attach @0 (hello :Hello) -> (attachment :Attachment);
  # One attachment = one person door session. Refused (RPC exception with a `Common.Problem`): another OS user, an AI seat, a
  # run or a bot as initiator, over the attachment ceiling, or a hello the host does not know (the refusals are counted).
}
