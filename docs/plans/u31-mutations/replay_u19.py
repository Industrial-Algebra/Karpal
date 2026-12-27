#!/usr/bin/env python3
import sys
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parent))
from mutation_support import HISTORICAL_REV, run_suite

T = lambda *n: ['-p', 'karpal-verify', '--test', *n]
DEEP_TRAITS = T('term_depth', 'a_deep_term_clones_drops_and_compares_on_a_small_stack')
DEEP_DEBUG = T('term_depth', 'deep_debug_formatting_is_stack_safe')
DROP_BLOCK = '''impl Drop for Term {
    fn drop(&mut self) {
        let mut stack = Vec::new();
        take_term_children(self, &mut stack);
        while let Some(mut term) = stack.pop() {
            take_term_children(&mut term, &mut stack);
        }
    }
}

'''
MUTANTS = [
 ("clone_recursive", [("replace_impl", "karpal-verify/src/obligation.rs", "impl Clone for Term {", """impl Clone for Term {
    fn clone(&self) -> Self {
        match self {
            Term::Var(name) => Term::Var(name.clone()),
            Term::Bool(value) => Term::Bool(*value),
            Term::Int(value) => Term::Int(*value),
            Term::App { function, args } => Term::App { function: function.clone(), args: args.iter().map(|t| t.clone()).collect() },
            Term::Arith { op, args } => Term::Arith { op: *op, args: args.iter().map(|t| t.clone()).collect() },
            Term::Eq(left, right) => Term::Eq(Box::new((**left).clone()), Box::new((**right).clone())),
            Term::And(terms) => Term::And(terms.iter().map(|t| t.clone()).collect()),
            Term::Or(terms) => Term::Or(terms.iter().map(|t| t.clone()).collect()),
            Term::Not(inner) => Term::Not(Box::new((**inner).clone())),
            Term::Implies(left, right) => Term::Implies(Box::new((**left).clone()), Box::new((**right).clone())),
        }
    }
}
""")], [DEEP_TRAITS]),
 ("drop_recursive", [("remove_block", "karpal-verify/src/obligation.rs", DROP_BLOCK)], [DEEP_TRAITS]),
 ("debug_recursive", [("replace_impl", "karpal-verify/src/obligation.rs", "impl core::fmt::Debug for Term {", """impl core::fmt::Debug for Term {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Term::Var(name) => f.debug_tuple("Var").field(name).finish(),
            Term::Bool(value) => f.debug_tuple("Bool").field(value).finish(),
            Term::Int(value) => f.debug_tuple("Int").field(value).finish(),
            Term::App { function, args } => f.debug_struct("App").field("function", function).field("args", args).finish(),
            Term::Arith { op, args } => f.debug_struct("Arith").field("op", op).field("args", args).finish(),
            Term::Eq(left, right) => f.debug_tuple("Eq").field(left).field(right).finish(),
            Term::And(terms) => f.debug_tuple("And").field(terms).finish(),
            Term::Or(terms) => f.debug_tuple("Or").field(terms).finish(),
            Term::Not(inner) => f.debug_tuple("Not").field(inner).finish(),
            Term::Implies(left, right) => f.debug_tuple("Implies").field(left).field(right).finish(),
        }
    }
}
""")], [DEEP_DEBUG]),
 ("eq_recursive", [("replace_impl", "karpal-verify/src/obligation.rs", "impl PartialEq for Term {", """impl PartialEq for Term {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Term::Var(a), Term::Var(b)) => a == b,
            (Term::Bool(a), Term::Bool(b)) => a == b,
            (Term::Int(a), Term::Int(b)) => a == b,
            (Term::App { function: fa, args: aa }, Term::App { function: fb, args: ab }) => fa == fb && aa == ab,
            (Term::Arith { op: oa, args: aa }, Term::Arith { op: ob, args: ab }) => oa == ob && aa == ab,
            (Term::Eq(al, ar), Term::Eq(bl, br)) => al == bl && ar == br,
            (Term::And(a), Term::And(b)) => a == b,
            (Term::Or(a), Term::Or(b)) => a == b,
            (Term::Not(a), Term::Not(b)) => a == b,
            (Term::Implies(al, ar), Term::Implies(bl, br)) => al == bl && ar == br,
            _ => false,
        }
    }
}
""")], [DEEP_TRAITS]),
 ("hash_recursive", [("replace_impl", "karpal-verify/src/obligation.rs", "impl Hash for Term {", """impl Hash for Term {
    fn hash<H: core::hash::Hasher>(&self, state: &mut H) {
        match self {
            Term::Var(name) => { 0u8.hash(state); name.hash(state); }
            Term::Bool(value) => { 1u8.hash(state); value.hash(state); }
            Term::Int(value) => { 2u8.hash(state); value.hash(state); }
            Term::App { function, args } => { 3u8.hash(state); function.hash(state); for a in args { a.hash(state); } }
            Term::Arith { op, args } => { 4u8.hash(state); arith_op_tag(*op).hash(state); for a in args { a.hash(state); } }
            Term::Eq(left, right) => { 5u8.hash(state); left.hash(state); right.hash(state); }
            Term::And(terms) => { 6u8.hash(state); for a in terms { a.hash(state); } }
            Term::Or(terms) => { 7u8.hash(state); for a in terms { a.hash(state); } }
            Term::Not(inner) => { 8u8.hash(state); inner.hash(state); }
            Term::Implies(left, right) => { 9u8.hash(state); left.hash(state); right.hash(state); }
        }
    }
}
""")], [DEEP_TRAITS]),
 ("budget_skips_connectives", [("replace", "karpal-verify/src/obligation.rs", """        count += 1;
        match current {
            Term::Var(_) | Term::Bool(_) | Term::Int(_) => {}
            Term::App { args, .. } | Term::Arith { args, .. } => {
                for arg in args.iter().rev() {
                    stack.push(arg);
                }
            }
            Term::Eq(left, right) | Term::Implies(left, right) => {
                stack.push(right);
                stack.push(left);
            }
            Term::And(terms) | Term::Or(terms) => {
                for item in terms.iter().rev() {
                    stack.push(item);
                }
            }
            Term::Not(inner) => stack.push(inner),
        }""","""        match current {
            Term::Var(_) | Term::Bool(_) | Term::Int(_) => count += 1,
            Term::App { args, .. } | Term::Arith { args, .. } => {
                count += 1;
                for arg in args.iter().rev() {
                    stack.push(arg);
                }
            }
            Term::Eq(left, right) | Term::Implies(left, right) => {
                stack.push(right);
                stack.push(left);
            }
            Term::And(terms) | Term::Or(terms) => {
                for item in terms.iter().rev() {
                    stack.push(item);
                }
            }
            Term::Not(inner) => stack.push(inner),
        }""")], [T('term_depth')]),
 ("budget_empty_skipped", [("replace", "karpal-verify/src/obligation.rs", """            Term::And(terms) | Term::Or(terms) => {
                for item in terms.iter().rev() {
                    stack.push(item);
                }
            }
            Term::Not(inner) => stack.push(inner),
        }
    }
    count
}""","""            Term::And(terms) | Term::Or(terms) => {
                if terms.is_empty() {
                    count -= 1;
                }
                for item in terms.iter().rev() {
                    stack.push(item);
                }
            }
            Term::Not(inner) => stack.push(inner),
        }
    }
    count
}""")], [T('term_depth')]),
 ("budget_off_by_one", [("replace", "karpal-verify/src/obligation.rs", "        if nodes > TERM_NODE_BUDGET {", "        if nodes >= TERM_NODE_BUDGET {")], [T('term_depth'), T('validation_limits'), T('identity_binding')]),
]
MUTANTS = [{"name": n, "edits": e, "groups": g} for n, e, g in MUTANTS]
EXPECTED = {
 "clone_recursive": {"verdict":"KILL(abort)", "abort_signal":"SIGABRT (signal 6)"},
 "drop_recursive": {"verdict":"KILL(abort)", "abort_signal":"SIGABRT (signal 6)"},
 "debug_recursive": {"verdict":"KILL(abort)", "abort_signal":"SIGABRT (signal 6)"},
 "eq_recursive": {"verdict":"KILL(abort)", "abort_signal":"SIGABRT (signal 6)"},
 "hash_recursive": {"verdict":"KILL(abort)", "abort_signal":"SIGABRT (signal 6)"},
 "budget_skips_connectives": {"verdict":"KILL", "failed_tests":["empty_connectives_count_toward_the_budget", "every_term_node_counts_toward_the_budget"]},
 "budget_empty_skipped": {"verdict":"KILL", "failed_tests":["empty_connectives_count_toward_the_budget"]},
 "budget_off_by_one": {"verdict":"KILL", "failed_tests":["empty_connectives_count_toward_the_budget", "every_term_node_counts_toward_the_budget"]},
}
if __name__ == "__main__":
    only = set(sys.argv[1:]) or None
    run_suite("u31-u19", HISTORICAL_REV, MUTANTS, EXPECTED, only=only)
