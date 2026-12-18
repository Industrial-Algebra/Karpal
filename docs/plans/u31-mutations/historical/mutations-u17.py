import os, subprocess, sys, pathlib, json, time
ROOT=pathlib.Path('/tmp/verify-wave2/mut-u17'); ENV=dict(os.environ, RUSTUP_TOOLCHAIN='nightly-2026-12-11', CARGO_TARGET_DIR='/tmp/verify-wave2/mut-u17/target')
O='karpal-verify/src/obligation.rs'; R='karpal-verify/src/runner.rs'; PB='karpal-verify/src/proof_bridge.rs'
TA=['-p','karpal-verify','--test','transcript_authority']; RP=['-p','karpal-verify','--test','runner_policy']; RS=['-p','karpal-verify','--test','report_summaries']; TB=['-p','karpal-verify','--test','trust_boundary']; IB=['-p','karpal-verify','--test','identity_binding']; PL=['-p','karpal-verify','--test','plan_binding']; BL=['-p','karpal-verify','--test','builder_labels']; LIB=['-p','karpal-verify','--lib']
T=lambda *n:['-p','karpal-verify','--test',*n]
MUTANTS=[('truncated_still_trusted', [('karpal-verify/src/runner.rs', '        if self.output_truncated {\n            return false;\n        }\n', '')], [['-p', 'karpal-verify', '--test', 'transcript_authority']]),
 ('reason_value_unchecked',
  [('karpal-verify/src/runner.rs', '    SMT_REASON_UNKNOWN_VALUES\n        .contains(&value.as_str())\n        .then_some(value)\n}', '    let _ = SMT_REASON_UNKNOWN_VALUES;\n    Some(value)\n}')],
  [['-p', 'karpal-verify', '--test', 'transcript_authority']]),
 ('reason_nested_allowed', [('karpal-verify/src/runner.rs', "        || inner.contains('(')\n        || inner.contains(')')\n", '')], [['-p', 'karpal-verify', '--test', 'transcript_authority']]),
 ('lean_json_substring_fields',
  [('karpal-verify/src/runner.rs',
    '            let severity = decode_top_level_string_field(trimmed, "severity");\n            let message = decode_top_level_string_field(trimmed, "message");',
    '            let severity = Ok(crate::json::decode_json_string_value(trimmed, "severity"));\n            let message = Ok(crate::json::decode_json_string_value(trimmed, "message"));')],
  [['-p', 'karpal-verify', '--test', 'transcript_authority'], ['-p', 'karpal-verify', '--test', 'json_validity']]),
 ('lean_json_trailing_allowed',
  [('karpal-verify/src/json.rs', '    cursor.skip_whitespace();\n    if !cursor.at_end() {\n        return Err(JsonRecordError::Incomplete);\n    }\n    Ok(found)', '    let _ = cursor.at_end();\n    Ok(found)')],
  [['-p', 'karpal-verify', '--test', 'transcript_authority'], ['-p', 'karpal-verify', '--test', 'json_validity']]),
 ('lean_malformed_trusted',
  [('karpal-verify/src/runner.rs', '            .count()\n            + self.malformed_lines.len()\n    }', '            .count()\n    }')],
  [['-p', 'karpal-verify', '--test', 'transcript_authority']]),
 ('cache_equality_dropped',
  [('karpal-verify/src/runner.rs',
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
    '        }\n',
    '')],
  [['-p', 'karpal-verify', '--test', 'transcript_authority']]),
 ('stored_status_check_dropped',
  [('karpal-verify/src/runner.rs', '        if classify_status(self.plan.kind, true, &self.stdout, &self.stderr) != self.status {\n            return false;\n        }\n', '')],
  [['-p', 'karpal-verify', '--test', 'transcript_authority']]),
 ('kani_exit_check_dropped',
  [('karpal-verify/src/runner.rs', '        if self.exit_code != Some(0) {\n            return false;\n        }\n', '        if self.exit_code.is_none() {\n            return false;\n        }\n')],
  [['-p', 'karpal-verify', '--test', 'transcript_authority']]),
 ('diagnostics_from_cache',
  [('karpal-verify/src/report.rs', '.and_then(|result| result.parsed_lean_output())', '.and_then(|result| result.lean_output.as_ref())')],
  [['-p', 'karpal-verify', '--test', 'transcript_authority'], ['-p', 'karpal-verify', '--test', 'report_summaries']])]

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
            f=ROOT/path; s=f.read_text(); assert s.count(old)>=1,(path,old[:60],s.count(old)); f.write_text(s.replace(old,new))
    except AssertionError as e:
        print(f"ANCHOR-MISS {name}: {e}"); results[name]={'verdict':'ANCHOR-MISS'}; continue
    rc,out,dt=cargo(gs); failed,compile_err=evidence(out)
    v='KILL' if (rc!=0 and failed and not compile_err and 'test result: FAILED' in out) else ('KILL(compile)' if rc!=0 and compile_err else ('SURVIVOR' if rc==0 else 'INCONCLUSIVE'))
    results[name]={'rc':str(rc),'verdict':v,'failed_tests':failed,'compile_err':compile_err[:2]}; print(f"{v:14} {name:34} rc={rc} {dt:.0f}s  killed_by={len(failed)}: {failed[:3]}", flush=True)
    if v=='INCONCLUSIVE': print(out[-600:])
restore(); json.dump(results,open('/tmp/verify-wave2/mutations-u17.json','w'),indent=1)
k=sum(r['verdict']=='KILL' for r in results.values()); kc=sum(r['verdict']=='KILL(compile)' for r in results.values()); s=sum(r['verdict']=='SURVIVOR' for r in results.values()); am=sum(r['verdict']=='ANCHOR-MISS' for r in results.values())
print(f"TOTALS: {k} test-kills / {kc} compile-kills / {s} survivors / {am} anchor-miss of {len(results)}")
