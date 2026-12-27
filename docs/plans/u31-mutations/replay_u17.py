#!/usr/bin/env python3
import sys
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parent))
from mutation_support import HISTORICAL_REV, run_suite

T = lambda *n: ['-p', 'karpal-verify', '--test', *n]
MUTANTS = [
 ("truncated_still_trusted", [("replace", "karpal-verify/src/runner.rs", '        if self.output_truncated {\n            return false;\n        }\n', '')], [T('transcript_authority')]),
 ("reason_value_unchecked", [("replace", "karpal-verify/src/runner.rs", '    SMT_REASON_UNKNOWN_VALUES\n        .contains(&value.as_str())\n        .then_some(value)\n}', '    let _ = SMT_REASON_UNKNOWN_VALUES;\n    Some(value)\n}')], [T('transcript_authority')]),
 ("reason_nested_allowed", [("replace", "karpal-verify/src/runner.rs", "        || inner.contains('(')\n        || inner.contains(')')\n", '')], [T('transcript_authority')]),
 ("lean_json_substring_fields", [("replace", "karpal-verify/src/runner.rs",
   '            let severity = decode_top_level_string_field(trimmed, "severity");\n            let message = decode_top_level_string_field(trimmed, "message");',
   '            let severity = Ok::<_, ()>(crate::json::decode_json_string_value(trimmed, "severity"));\n            let message = Ok::<_, ()>(crate::json::decode_json_string_value(trimmed, "message"));')],
   [T('transcript_authority'), T('json_validity')]),
 ("lean_json_trailing_allowed", [("replace", "karpal-verify/src/json.rs", '    cursor.skip_whitespace();\n    if !cursor.at_end() {\n        return Err(JsonRecordError::Incomplete);\n    }\n    Ok(found)', '    let _ = cursor.at_end();\n    Ok(found)')], [T('transcript_authority'), T('json_validity')]),
 ("lean_malformed_trusted", [("replace", "karpal-verify/src/runner.rs", '            .count()\n            + self.malformed_lines.len()\n    }', '            .count()\n    }')], [T('transcript_authority')]),
 ("cache_equality_dropped", [("replace", "karpal-verify/src/runner.rs",
   '        match self.plan.kind {\n'
   '            CommandKind::Smt => {\n'
   '                if let Some(cache) = &self.smt_output\n'
   '                    && *cache != parse_smt_output(&self.stdout, &self.stderr)\n'
   '                {\n'
   '                    return false;\n'
   '                }\n'
   '            }\n'
   '            CommandKind::Lean => {\n'
   '                if let Some(cache) = &self.lean_output\n'
   '                    && *cache != parse_lean_output(&self.stdout, &self.stderr)\n'
   '                {\n'
   '                    return false;\n'
   '                }\n'
   '            }\n'
   '            CommandKind::Kani => {}\n'
   '        }\n', '')], [T('transcript_authority')]),
 ("stored_status_check_dropped", [("replace", "karpal-verify/src/runner.rs", '        if classify_status(self.plan.kind, true, &self.stdout, &self.stderr) != self.status {\n            return false;\n        }\n', '')], [T('transcript_authority')]),
 ("kani_exit_check_dropped", [("replace", "karpal-verify/src/runner.rs", '        if self.exit_code != Some(0) {\n            return false;\n        }\n', '        if self.exit_code.is_none() {\n            return false;\n        }\n')], [T('transcript_authority')]),
 ("diagnostics_from_cache", [("replace", "karpal-verify/src/report.rs", '.and_then(|result| result.parsed_lean_output())', '.and_then(|result| result.lean_output.as_ref())')], [T('transcript_authority'), T('report_summaries')]),
]
MUTANTS = [{"name": n, "edits": e, "groups": g} for n, e, g in MUTANTS]
EXPECTED = {
 "truncated_still_trusted": {"verdict":"KILL", "failed_tests":["a_truncated_transcript_is_never_trusted"]},
 "reason_value_unchecked": {"verdict":"KILL", "failed_tests":["a_reason_block_holds_exactly_one_allowed_value"]},
 "reason_nested_allowed": {"verdict":"SURVIVOR"},
 "lean_json_substring_fields": {"verdict":"KILL", "failed_tests":["lean_json_lines_are_complete_top_level_records"]},
 "lean_json_trailing_allowed": {"verdict":"KILL", "failed_tests":["lean_json_lines_are_complete_top_level_records"]},
 "lean_malformed_trusted": {"verdict":"KILL", "failed_tests":["an_undecodable_json_line_is_untrusted", "lean_json_lines_are_complete_top_level_records"]},
 "cache_equality_dropped": {"verdict":"KILL", "failed_tests":["a_stale_parse_cache_makes_the_run_untrusted", "diagnostics_are_regenerated_from_the_transcript", "stored_status_and_cache_must_agree_with_the_transcript"]},
 "stored_status_check_dropped": {"verdict":"KILL", "failed_tests":["a_stored_status_that_contradicts_the_transcript_is_untrusted", "a_stored_status_that_the_transcript_does_not_reproduce_is_untrusted", "stored_status_and_cache_must_agree_with_the_transcript"]},
 "kani_exit_check_dropped": {"verdict":"KILL", "failed_tests":["a_kani_nonzero_exit_is_untrusted"]},
 "diagnostics_from_cache": {"verdict":"KILL", "failed_tests":["diagnostics_are_regenerated_from_the_transcript"]},
}
if __name__ == "__main__":
    only = set(sys.argv[1:]) or None
    run_suite("u31-u17", HISTORICAL_REV, MUTANTS, EXPECTED, only=only)
