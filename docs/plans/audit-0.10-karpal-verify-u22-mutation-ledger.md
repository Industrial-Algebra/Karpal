# Mutation ledger — karpal-verify crate 10, corrected after R4 #32

Orchestrator's record (U22). The R4 reviewer replayed the per-unit mutation scripts at the merged revisions and found that the harnesses used for U1b, U9, U10 and U5b counted compile failures (and, once, an unrelated flaky test) as kills. Corrected totals below come from the reviewer's serial replay (`/tmp/verify-r4-astra-evidence/isolated.log`, `u5b-serial.log`) and from re-deriving every flagged mutant as a **type-correct** edit at the current HEAD with the harness used for U13/U14 (`/tmp/verify-wave2/mutations-u22.py`, results `mutations-u22.json`; a kill requires a failing test name and `test result: FAILED`, with no compile error).

## Corrected W13 (as reviewed at `98abe9b`)

| Unit | Reviewed SHA | Earlier claim | Corrected (reviewer's replay) |
|---|---|---|---|
| U1b | `aa779a7` | 18/18 test-kills | 17 test-kills + 1 compile (`label_overclaim`, E0425) |
| U9 | `e54fc03` | 5/5 test-kills | 4 test-kills + 1 compile (`bridge_generic`, E0405) |
| U10 | `4a400cb` | 16/16 test-kills | 14 test-kills + 1 compile (`bridge_unchecked`) + 1 absent anchor (`artifact_digest_unchecked`) |
| U5b | `c35bbf2` | 15 killed + 3 equivalent (1 upheld) | 12 test-kills + 4 survivors (`stderr_ignored`, `stored_status_trusted`, `kani_exit_trusted`, `smt_consistency`) + 1 compile (`two_tokens_one_line`) |
| U11–U14 | merged | 8/8, 8/8, 11/11, 13/13 | reproduced exactly |

## Re-derivation at `98abe9b` (`mutations-u22.py`, 2026-12-16)

Every flagged concept was rewritten against the current code so that it compiles, then run against the test groups that should kill it (controls green).

| Concept | Type-correct edit at HEAD | Result | Killing test / reason |
|---|---|---|---|
| `label_overclaim` | identity builder labelled `IsAssociative` | **test-kill** | `builder_labels::labels_name_the_law_stated` |
| `bridge_generic` | proof bridge certifies with `SmtCertificate` | **test-kill** | `trust_boundary::proof_bridge_mints_only_test_provenance` |
| `bridge_unchecked` | bridge returns a fallback certificate when `from_obligation` fails | **test-kill** | `identity_binding::certificates_require_a_validated_obligation` |
| `artifact_digest_unchecked` | `certificate_for` ignores the observed artifact digest | **test-kill** | `identity_binding::an_observed_digest_mismatch_refuses_the_certificate` |
| `two_tokens_one_line` | scanner records only the first status token of a line | **test-kill** | `transcript_authority::two_statuses_on_one_line_are_untrusted` |
| `stderr_ignored` | `parse_smt_output` ignores stderr | **test-kill** | `transcript_authority::stderr_output_makes_an_smt_run_untrusted` (U11 made this guard non-redundant: the earlier "equivalent" claim no longer applies) |
| `smt_consistency` | `is_trusted_success` drops `statuses.len() != 1` | **equivalent** | `SmtOutput::verdict()` independently returns `Untrusted` when `statuses.len() != 1` and the match maps `Untrusted` to `false`; no input distinguishes the two |
| `stored_status_trusted` | `is_trusted_success` drops the stored-status-vs-classification check | **survivor — test gap** | a result with stored `status: Sat` over an `unsat` transcript is trusted; nothing pins it → **U17** adds `a_stored_status_that_contradicts_the_transcript_is_untrusted` |
| `kani_exit_trusted` | `is_trusted_success` ignores a non-zero exit for Kani | **survivor — test gap** | a Kani result with exit 1 and a success record is trusted; nothing pins it → **U17** adds `a_kani_nonzero_exit_is_untrusted` |

Totals at HEAD: 6 test-kills / 0 compile-kills / 1 equivalent / 2 survivors (both test gaps assigned to U17).

## Standing rule (from here on)

A harness counts a kill only from a failing test name with `test result: FAILED` and no compile error, against a green matched control; per-edit logs are kept; absent anchors are reported, never silently skipped.
