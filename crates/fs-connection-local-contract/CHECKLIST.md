# Checklist

Open cards of this repo (one line each; a done card is deleted).

1. `WindowState` moves to the engine contract and `DoorCode` to the door crate, each with its conversion to the generic form of `fs-core-command` (`AnswerValue`, `CodeWord`); then they leave this crate.
2. Typed accessors for the name fields of the wire (`InvokeOptions.kind`, `activity`, command keys) on top of `names`.
3. The kit rows of the 8 words (the conformance part): one refusal row per refused old option (`narrowToAi`, `invokeBy`, `invokeIf`, `invokeWithBlob`).
4. The problem value (`Problem`, with the coded refusal of a field) is not ported; the plain refusal of a typed text is `fs_core_value::ValueProblem`.
5. Not ported because nobody here uses them: `CommandKey`, `ProviderName`, `ObjectName`, `Utc`, `Clock`, `PageCursor`, `Answer`, `ObjectId::new`; take one over from `fs-core-types` when a real user appears.
6. `attach.capnp` has only the schema and the generated code: the client and the serve side wait for the host serving `watch` and `changes` (owner of the host: the object host) and for the person door sessions bound to an attachment (the door). The serve head must have, each with a row:
   1. bounds per attachment (subscriptions, queued changes, attachments) and bounded attach attempts: a refused attach is counted and repeated refusals stop the answer for a while (ceilings in code, settings may only lower them);
   2. at serve time: `tableDigest` exactly 32 bytes, the `engine` and `theme` words bounded and taken from the installed lists, the document size bounded;
   3. the caller's sight is the attachment person's, never the process's; an AI seat, another OS user and an agent process are refused and counted;
   4. in-person proof (the same OS user alone is not enough); the door session is suspended while no frontend is attached; the view session is owner-only; the attachment ends with the login session; the socket is private to the person;
   5. the row that compares `page`, `changes` and `watch` of `Attachment` with `module.capnp`, so the two cannot drift.
7. The `not-built` notice: the wire part is DONE here (`Notice.feature`, `Page.notices @7`, the problem type `not-built` with the extensions `feature-kind` and `feature-name`, the closed `FeatureKind` and the checked `FeatureKey`, rows in `tests/not_built.rs`). Still open, not in this crate: the closed `NoticeKind` and the ONE raising place in the object host and the door, which write the log row and answer the notice instead of `source-unknown`, `scope-word-unknown` and `record-unknown` (those words are replaced in ONE breaking wave with their consumers, no alias); the compositor path (a block an engine cannot draw is a `not-built` of the kind `block`, shown as the existing `partial-notice`); a row that an old reader reads a new page (unknown fields ignored) needs the old generated code as a fixture.
