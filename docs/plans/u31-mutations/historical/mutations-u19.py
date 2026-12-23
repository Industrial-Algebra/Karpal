import os, subprocess, sys, pathlib, json, time
ROOT=pathlib.Path('/tmp/verify-wave2/mut-u19'); ENV=dict(os.environ, RUSTUP_TOOLCHAIN='nightly-2026-12-11', CARGO_TARGET_DIR='/tmp/verify-wave2/mut-u19/target')
O='karpal-verify/src/obligation.rs'; R='karpal-verify/src/runner.rs'; PB='karpal-verify/src/proof_bridge.rs'
TA=['-p','karpal-verify','--test','transcript_authority']; RP=['-p','karpal-verify','--test','runner_policy']; RS=['-p','karpal-verify','--test','report_summaries']; TB=['-p','karpal-verify','--test','trust_boundary']; IB=['-p','karpal-verify','--test','identity_binding']; PL=['-p','karpal-verify','--test','plan_binding']; BL=['-p','karpal-verify','--test','builder_labels']; LIB=['-p','karpal-verify','--lib']
T=lambda *n:['-p','karpal-verify','--test',*n]
MUTANTS=[
 ('clone_recursive',[('IMPL','impl Clone for Term {',"""impl Clone for Term {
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
""")],[T('term_depth')]),
 ('drop_recursive',[('DELETE','impl Drop for Term {',None)],[T('term_depth')]),
 ('debug_recursive',[('IMPL','impl core::fmt::Debug for Term {',"""impl core::fmt::Debug for Term {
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
""")],[T('term_depth')]),
 ('eq_recursive',[('IMPL','impl PartialEq for Term {',"""impl PartialEq for Term {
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
""")],[T('term_depth')]),
 ('hash_recursive',[('IMPL','impl Hash for Term {',"""impl Hash for Term {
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
""")],[T('term_depth'),T('identity_binding')]),
 ('budget_skips_connectives',[('karpal-verify/src/obligation.rs',"""        count += 1;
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
        }""")],[T('term_depth')]),
 ('budget_empty_skipped',[('karpal-verify/src/obligation.rs',"""            Term::And(terms) | Term::Or(terms) => {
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
}""")],[T('term_depth')]),
 ('budget_off_by_one',[('karpal-verify/src/obligation.rs',"        if nodes > TERM_NODE_BUDGET {","        if nodes >= TERM_NODE_BUDGET {")],[T('term_depth'),T('validation_limits'),T('identity_binding')]),
]

def run(args, timeout=900):
    t=time.time()
    try:
        r=subprocess.run(args,cwd=ROOT,env=ENV,capture_output=True,text=True,timeout=timeout); return r.returncode,(r.stdout+r.stderr),time.time()-t
    except subprocess.TimeoutExpired: return 'timeout','',time.time()-t
def evidence(out):
    failed=sorted({l.split(' --- FAILED')[0].strip() for l in out.splitlines() if ' --- FAILED' in l})
    failed+=sorted({l.split(' ... FAILED')[0].replace('test ','').strip() for l in out.splitlines() if l.startswith('test ') and l.endswith(' ... FAILED')})
    compile_err=[l for l in out.splitlines() if l.startswith('error') and ('could not compile' in l or l.startswith('error[E'))]
    return failed, compile_err
def restore(): subprocess.run(['git','checkout','--','.'],cwd=ROOT); subprocess.run(['git','clean','-fdq'],cwd=ROOT)
def cargo(groups):
    out=''; t=time.time()
    for g in groups:
        rc,o,_=run(['cargo','test','-q']+g); out+=o
        if rc!=0: return rc,out,time.time()-t
    return 0,out,time.time()-t
ONLY=set(sys.argv[1:]); results={}
groups={tuple(g) for _,_,gs in MUTANTS for g in gs}
for g in sorted(groups):
    if ONLY and not any(tuple(g) in [tuple(x) for x in gs] for n,_,gs in MUTANTS if n in ONLY): continue
    restore(); rc,out,_=cargo([list(g)]); print(f"CONTROL {g[-1]}: rc={rc}", flush=True)
    if rc!=0: print(out[-400:])
for name,edits,gs in MUTANTS:
    if ONLY and name not in ONLY: continue
    restore()
    try:
        for path,old,new in edits:
            f=ROOT/('karpal-verify/src/obligation.rs' if path in ('IMPL','DELETE') else path); s=f.read_text()
            if path in ('IMPL','DELETE'):
                lines=s.split('\n'); start=lines.index(old); end=next(i for i in range(start+1,len(lines)) if lines[i]=='}')
                body=[] if new is None else new.rstrip('\n').split('\n')
                lines[start+1:end]=body[1:-1]; f.write_text('\n'.join(lines)); continue
            assert s.count(old)==1,(path,old[:60],s.count(old)); f.write_text(s.replace(old,new))
    except AssertionError as e:
        print(f"ANCHOR-MISS {name}: {e}"); results[name]={'verdict':'ANCHOR-MISS'}; continue
    rc,out,dt=cargo(gs); failed,compile_err=evidence(out)
    v='KILL(abort)' if (rc!=0 and not compile_err and ('has overflowed its stack' in out or 'aborting' in out)) else ('KILL' if (rc!=0 and failed and not compile_err and 'test result: FAILED' in out) else ('KILL(compile)' if rc!=0 and compile_err else ('SURVIVOR' if rc==0 else 'INCONCLUSIVE')))
    results[name]={'rc':str(rc),'verdict':v,'failed_tests':failed,'compile_err':compile_err[:2]}; print(f"{v:14} {name:34} rc={rc} {dt:.0f}s  killed_by={len(failed)}: {failed[:3]}", flush=True)
    if v=='INCONCLUSIVE': print(out[-600:])
restore(); json.dump(results,open('/tmp/verify-wave2/mutations-u19.json','w'),indent=1)
k=sum(r['verdict'] in ('KILL','KILL(abort)') for r in results.values()); kc=sum(r['verdict']=='KILL(compile)' for r in results.values()); s=sum(r['verdict']=='SURVIVOR' for r in results.values()); am=sum(r['verdict']=='ANCHOR-MISS' for r in results.values())
print(f"TOTALS: {k} test-kills / {kc} compile-kills / {s} survivors / {am} anchor-miss of {len(results)}")
