import os, subprocess, sys, pathlib, json, time
ROOT=pathlib.Path('/tmp/verify-wave2/mut-u20'); ENV=dict(os.environ, RUSTUP_TOOLCHAIN='nightly-2026-12-11', CARGO_TARGET_DIR='/tmp/verify-wave2/mut-u20/target')
O='karpal-verify/src/obligation.rs'; R='karpal-verify/src/runner.rs'; PB='karpal-verify/src/proof_bridge.rs'
TA=['-p','karpal-verify','--test','transcript_authority']; RP=['-p','karpal-verify','--test','runner_policy']; RS=['-p','karpal-verify','--test','report_summaries']; TB=['-p','karpal-verify','--test','trust_boundary']; IB=['-p','karpal-verify','--test','identity_binding']; PL=['-p','karpal-verify','--test','plan_binding']; BL=['-p','karpal-verify','--test','builder_labels']; LIB=['-p','karpal-verify','--lib']
T=lambda *n:['-p','karpal-verify','--test',*n]
MUTANTS=[
 ('ring_right',[('karpal-verify/src/bundle.rs',"            add,\n            neg,\n            zero,","            add,\n            \"other\",\n            zero,")],[T('law_semantics')]),
 ('ring_right_in',[('karpal-verify/src/bundle.rs',"            signature.try_binary(\"add\")?,\n            signature.try_unary(\"neg\")?,","            signature.try_binary(\"add\")?,\n            \"other\",")],[T('law_semantics')]),
 ('derive_group',[('karpal-verify-derive/src/lib.rs',"                    #identity,\n                    #inverse,","                    #inverse,\n                    #identity,")],[['-p','karpal-verify-derive','--test','export_obligations']]),
 ('backend_variant',[('karpal-verify/src/trust.rs',"_phantom: PhantomData<fn(B) -> B>,","_phantom: PhantomData<fn() -> B>,")],[['-p','karpal-verify','--doc','trust::Certified']]),
 ('assume_checked_overclaims',[('karpal-verify/src/trust.rs',"    /// cannot check that the supplied obligation is the canonical statement\n","    /// checks that the supplied obligation is the canonical statement\n")],[T('trust_boundary')]),
 ('oracle_builtin_overrides_declaration',[('karpal-verify/tests/common/mod.rs',"                )?;\n                return Ok(Some(value));\n            }\n            if is_comparison_name(function) {","                )?;\n                if !is_comparison_name(function) {\n                    return Ok(Some(value));\n                }\n            }\n            if is_comparison_name(function) {")],[T('law_semantics')]),
 ('oracle_skips_return_sort',[('karpal-verify/tests/common/mod.rs',"                require_sort(\n                    &value,\n                    &symbol.result,\n                    &format!(\"interpretation of `{function}`\"),\n                )?;\n","")],[T('law_semantics')]),
 ('oracle_skips_argument_sort',[('karpal-verify/tests/common/mod.rs',"                for value in &values {\n                    require_sort(value, &Sort::Int, &format!(\"argument of `{function}`\"))?;\n                }","                for value in &values {\n                    let _ = value;\n                }")],[T('law_semantics')]),
 ('gpu_binder_is_label',[('karpal-verify/src/gpu.rs',"fn fresh_binder(label: &str, reserved: &[&str]) -> String {\n","fn fresh_binder(label: &str, reserved: &[&str]) -> String {\n    if !label.is_empty() {\n        return String::from(label);\n    }\n")],[T('gpu_obligations')]),
 ('interns_variables',[('karpal-verify/src/obligation.rs',"            Declaration::Variable { .. } => self.declarations.push(declaration),","            Declaration::Variable { .. } => {\n                if !self.declarations.contains(&declaration) {\n                    self.declarations.push(declaration);\n                }\n            }")],[T('law_semantics')]),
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
            f=ROOT/path; s=f.read_text(); assert s.count(old)==1,(path,old[:60],s.count(old)); f.write_text(s.replace(old,new))
    except AssertionError as e:
        print(f"ANCHOR-MISS {name}: {e}"); results[name]={'verdict':'ANCHOR-MISS'}; continue
    rc,out,dt=cargo(gs); failed,compile_err=evidence(out)
    v='KILL' if (rc!=0 and failed and not compile_err and 'test result: FAILED' in out) else ('KILL(compile)' if rc!=0 and compile_err else ('SURVIVOR' if rc==0 else 'INCONCLUSIVE'))
    results[name]={'rc':str(rc),'verdict':v,'failed_tests':failed,'compile_err':compile_err[:2]}; print(f"{v:14} {name:34} rc={rc} {dt:.0f}s  killed_by={len(failed)}: {failed[:3]}", flush=True)
    if v=='INCONCLUSIVE': print(out[-600:])
restore(); json.dump(results,open('/tmp/verify-wave2/mutations-u20.json','w'),indent=1)
k=sum(r['verdict']=='KILL' for r in results.values()); kc=sum(r['verdict']=='KILL(compile)' for r in results.values()); s=sum(r['verdict']=='SURVIVOR' for r in results.values()); am=sum(r['verdict']=='ANCHOR-MISS' for r in results.values())
print(f"TOTALS: {k} test-kills / {kc} compile-kills / {s} survivors / {am} anchor-miss of {len(results)}")
