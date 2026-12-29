# Checklist

Open cards of this repo (one line each; a done card is deleted).

1. `WindowState` moves to the engine contract and `DoorCode` to the door crate, each with its conversion to the generic form of `fs-core-command` (`AnswerValue`, `CodeWord`); then they leave this crate.
2. Typed accessors for the name fields of the wire (`InvokeOptions.kind`, `activity`, command keys) on top of `names`.
3. The kit rows of the 8 words (the conformance part): one refusal row per refused old option (`narrowToAi`, `invokeBy`, `invokeIf`, `invokeWithBlob`).
4. The problem value (`Problem`, with the coded refusal of a field) is not ported; the plain refusal of a typed text is `fs_core_value::ValueProblem`.
5. Not ported because nobody here uses them: `CommandKey`, `ProviderName`, `ObjectName`, `Utc`, `Clock`, `PageCursor`, `Answer`, `ObjectId::new`; take one over from `fs-core-types` when a real user appears.
3. `attach.capnp` has only the schema and the generated code: the client and the serve side (the host serves `Host`, bounded per attachment: subscriptions, queued changes, attachments; the caller's sight per attachment; an AI seat, another OS user and an agent process are refused and counted) wait for the host serving `watch` and `changes` (owner of the host: the object host) and for the person door sessions bound to an attachment (the door).
