# Test port: fs-event-service -> fs-module-event-natives (conversion to sheet plus natives, 24.12.2026)

Old tests ran over a Unix socket against `Guarded<EventCore>`. New tests run (a) on the host path (the handler the host registered for
the key, on the unit the host makes for the caller; pages through `EventHost::page` with the caller's context), or (b) through the
real door `Guarded<Handled<EventHost>>` connected in process (`tests/door.rs`, `tests/conformance.rs`, `tests/waits_for_me.rs`).
No test uses a socket any more; the transport rows belong to the shell and fs-rpc.

## Old file -> new file

| # | Old test file (crates/fs-event-service/tests) | New test file (crates/fs-event-natives/tests) | Notes |
|---|---|---|---|
| 1 | common/mod.rs | common/mod.rs | New harness: `world()`, `invoke`/`invoke_as`, `page_with`/`page_as`, the seven callers, `door()` with `wire_invoke`/`wire_page`, the `connected!` macro kept so the bodies port unchanged. |
| 2 | calendar_cmds.rs | calendar_cmds.rs | All 7 tests, unchanged in what they assert (an unknown scope word of the rows stays `unknown-scope`). |
| 3 | catalog.rs | catalog.rs | All tests; plus: embedded copies equal the installed files, the rights rule and no kind; the words now include the help texts; types.bin golden compares BOTH copies. |
| 4 | catalog_version.rs | catalog_version.rs | Unchanged. |
| 5 | commands_shape.rs | commands_shape.rs | `read_commands` (gone from fs-kernel-module 0.9) replaced by `ModuleCatalog::parse` + `declared_commands`; the golden text is unchanged. |
| 6 | conformance.rs | conformance.rs | The suite of fs-kernel-module 0.9 against the real door in process, `strict_scope` ON (rule 6 is checked, never switched off). |
| 7 | crud.rs | crud.rs | All 7 tests; the direct refusal reads through the accessors of the 0.9 `Refusal`. |
| 8 | crud_change.rs | crud_change.rs | All 7 tests. `event.nope` is not a native: proved as "no handler for an undeclared key" (host path) and as `unknown-command` through the door (`door.rs`). An unknown scope word stays `unknown-scope` (rule 6); added: a valid record id that names nothing is an empty page; an unknown form is still refused. |
| 9 | crud_people.rs | crud_people.rs | All 4 tests (participants, answers kept, keys, status and cancel sequence) unchanged. |
| 10 | drag_move.rs | drag_move.rs | All 4 tests unchanged. |
| 11 | maker.rs | maker.rs | All 4 tests; `build` is gone, the rows call `EventMaker.make`; without an owner no store file is made (the data folder itself is made by `PrivateDataDir::prepare` in 0.17, so "the folder does not exist" became "no store file"). |
| 12 | own_calendar.rs | own_calendar.rs | All 3 tests; plus `the_own_calendar_is_made_once_and_found_after` from rights.rs. |
| 13 | packed_texts.rs | NOT PORTED | Needs the packer `fs-texts-pack` as a git dev-dependency (fs-tool-release rev d4eb70c6); the frozen guard takes a registry-only manifest and lock in the landing head. Card in CHECKLIST.md. The packed files in data/texts/ are therefore stale against texts/*.mf2 (the ten help texts are new there). |
| 14 | reads.rs | reads.rs | All 5 tests; `an_unknown_scope_of_the_bars_is_refused` now also checks the kind `unknown-scope`. |
| 15 | rights.rs | door.rs, golden_callers.rs, own_calendar.rs | Bot refused at the door and writes nothing, the sample read only and offering nothing: door.rs. Another person refused and seeing nothing: golden_callers.rs. The counter-proof with the mutant `AllowAll` rules is NOT PORTED: the natives have no pluggable rules object; the counter-proof is now `rights_module.rs::counter_proof_the_rule_over_another_owner_lets_that_person_in`. |
| 16 | rights_module.rs | rights_module.rs, golden_callers.rs | Second lock per caller: rights_module.rs and the golden table. `a_bot_whose_run_permits_the_command_is_refused_by_the_module` (a run started through `Ports::start_run` with a permit fake) is covered on the host path by the rows "person run" and "ai run" of golden_callers.rs; the run through the door is NOT PORTED (the run API of fs-rpc 0.17 changed; card). `no_change_has_a_command_to_take_back` ported. |
| 17 | waits_for_me.rs | waits_for_me.rs | Rows NS1-NS11 of the shell kit 0.16.2 against the real `EventService`. |

New rows without an old file: `start_refusals.rs` (kit rows of the start: undeclared native, declared word without native for all ten
words, participants and status declared), `start_store.rs` (a damaged store is no start, nothing set aside; restart finds the own
calendar), `golden_callers.rs` (the golden table per caller), `door.rs`.

## The seven landed commits 804742b..a17eaa2 -> their tests now

| Commit | What | Old test | New test |
|---|---|---|---|
| 804742b | participants argument of event.create/update, read back | crud_people.rs `the_people_of_a_meeting_are_stored_read_back_changed_and_removed`; commands_shape.rs golden | same names in crud_people.rs, commands_shape.rs |
| 18b29a6 | answers kept on a second send, keys from the whole reference (K1, K2) | src/args_people.rs unit tests `a_person_in_both_lists_keeps_the_answer_and_takes_only_the_roles`, `a_person_who_is_new_starts_unanswered_and_one_who_is_gone_is_gone`, `keys_never_collide_and_one_person_has_one_key`; crud_people.rs `sending_the_list_again_keeps_the_answers_and_two_references_with_one_tail_are_two_people` | the same unit tests in crates/fs-event-natives/src/args_people.rs; the same crud_people.rs test |
| a36db0a | matched by reference, imported participant keeps key and answer (K3) | unit `an_imported_person_keeps_its_own_key_and_its_answer` | same unit test |
| bc310eb | status argument, cancelling raises the schedule sequence | crud_people.rs `a_meeting_can_be_cancelled_by_its_status_and_a_bad_status_is_refused`; commands_shape.rs golden | same |
| 0bf10b6 | rooms and resources kept, limit of people is data, K4 card | units `rooms_and_resources_survive_a_people_update_and_an_empty_text`, `the_limit_is_data_and_more_people_are_refused` | same unit tests |
| 5c68e3b | checklist only (K6-K8) | - | - |
| a17eaa2 | status_of moved to args_parts.rs, no behaviour change | covered by the status test above | same |

No test of the seven commits was dropped.

## Scopes (A1 ruling, 24.12.)
Rule 6 of the contract stays on. An UNKNOWN scope word (a grammar error that reads no data: `zz-no-such`, `all?color=red`, a record scope that is no id, a rows scope other than `calendars[?trash=]`) is `unknown-scope` 404 for every reader in a person seat. A FOREIGN but valid scope (valid, but the reader does not see the appointments, or a valid id that names nothing) is an empty page. Rows: golden_callers.rs (columns 4 to 6), crud_change.rs, reads.rs, calendar_cmds.rs, conformance.rs.
