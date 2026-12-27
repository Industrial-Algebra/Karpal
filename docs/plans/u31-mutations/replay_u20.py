#!/usr/bin/env python3
import sys
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parent))
from mutation_support import HISTORICAL_REV, run_suite

T = lambda *n: ['-p', 'karpal-verify', '--test', *n]
MUTANTS = [
 ("ring_right", [("replace", "karpal-verify/src/bundle.rs", "            add,\n            neg,\n            zero,", '            add,\n            "other",\n            zero,')], [T('law_semantics')]),
 ("ring_right_in", [("replace_last", "karpal-verify/src/bundle.rs", '            signature.try_binary("add")?,\n            signature.try_unary("neg")?,', '            signature.try_binary("add")?,\n            "other",', 2)], [T('law_semantics')]),
 ("derive_group", [("replace", "karpal-verify-derive/src/lib.rs", "                    #identity,\n                    #inverse,", "                    #inverse,\n                    #identity,")], [['-p','karpal-verify-derive','--test','export_obligations']]),
 ("backend_variant", [("replace", "karpal-verify/src/trust.rs", "_phantom: PhantomData<fn(B) -> B>,", "_phantom: PhantomData<fn() -> B>,")], [['-p','karpal-verify','--doc','trust::Certified']]),
 ("assume_checked_overclaims", [("replace", "karpal-verify/src/trust.rs", "    /// cannot check that the supplied obligation is the canonical statement\n", "    /// checks that the supplied obligation is the canonical statement\n")], [T('trust_boundary')]),
 ("oracle_builtin_overrides_declaration", [("replace", "karpal-verify/tests/common/mod.rs", "                )?;\n                return Ok(Some(value));\n            }\n            if is_comparison_name(function) {", "                )?;\n                if !is_comparison_name(function) {\n                    return Ok(Some(value));\n                }\n            }\n            if is_comparison_name(function) {")], [T('law_semantics')]),
 ("oracle_skips_return_sort", [("replace", "karpal-verify/tests/common/mod.rs", "                require_sort(\n                    &value,\n                    &symbol.result,\n                    &format!(\"interpretation of `{function}`\"),\n                )?;\n", "")], [T('law_semantics')]),
 ("oracle_skips_argument_sort", [("replace", "karpal-verify/tests/common/mod.rs", "                for value in &values {\n                    require_sort(value, &Sort::Int, &format!(\"argument of `{function}`\"))?;\n                }", "                for value in &values {\n                    let _ = value;\n                }")], [T('law_semantics')]),
 ("gpu_binder_is_label", [("replace", "karpal-verify/src/gpu.rs", "fn fresh_binder(label: &str, reserved: &[&str]) -> String {\n", "fn fresh_binder(label: &str, reserved: &[&str]) -> String {\n    if !label.is_empty() {\n        return String::from(label);\n    }\n")], [T('gpu_obligations')]),
 ("interns_variables", [("replace", "karpal-verify/src/obligation.rs", "            Declaration::Variable { .. } => self.declarations.push(declaration),", "            Declaration::Variable { .. } => {\n                if !self.declarations.contains(&declaration) {\n                    self.declarations.push(declaration);\n                }\n            }")], [T('law_semantics')]),
]
MUTANTS = [{"name": n, "edits": e, "groups": g} for n, e, g in MUTANTS]
EXPECTED = {
 "ring_right": {"verdict":"KILL", "failed_tests":["ring_right_inverse_uses_the_negation_symbol"]},
 "ring_right_in": {"verdict":"KILL", "failed_tests":["ring_right_inverse_uses_the_negation_symbol"], "anchor_occurrences":2},
 "derive_group": {"verdict":"KILL", "failed_tests":["derived_group_passes_identity_and_inverse_in_order"]},
 "backend_variant": {"verdict":"KILL", "failed_tests":["karpal-verify/src/trust.rs - trust::Certified (line 227)"]},
 "assume_checked_overclaims": {"verdict":"KILL", "failed_tests":["assume_checked_checks_the_statement_and_requires_the_rest"]},
 "oracle_builtin_overrides_declaration": {"verdict":"KILL", "failed_tests":["a_declared_integer_valued_le_is_not_a_comparison", "built_in_comparisons_require_the_predicate_signature"]},
 "oracle_skips_return_sort": {"verdict":"KILL", "failed_tests":["ill_sorted_interpretations_are_errors"]},
 "oracle_skips_argument_sort": {"verdict":"SURVIVOR"},
 "gpu_binder_is_label": {"verdict":"KILL", "failed_tests":["gpu_binders_never_collide_with_their_predicates"]},
 "interns_variables": {"verdict":"KILL", "failed_tests":["duplicate_variable_declarations_remain_an_error"]},
}
if __name__ == "__main__":
    only = set(sys.argv[1:]) or None
    run_suite("u31-u20", HISTORICAL_REV, MUTANTS, EXPECTED, only=only)
