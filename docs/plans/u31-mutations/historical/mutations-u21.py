import os, subprocess, sys, pathlib, json, time
ROOT=pathlib.Path('/tmp/verify-wave2/mut-u21'); ENV=dict(os.environ, RUSTUP_TOOLCHAIN='nightly-2026-12-11', CARGO_TARGET_DIR='/tmp/verify-wave2/mut-u21/target')
O='karpal-verify/src/obligation.rs'; R='karpal-verify/src/runner.rs'; PB='karpal-verify/src/proof_bridge.rs'
TA=['-p','karpal-verify','--test','transcript_authority']; RP=['-p','karpal-verify','--test','runner_policy']; RS=['-p','karpal-verify','--test','report_summaries']; TB=['-p','karpal-verify','--test','trust_boundary']; IB=['-p','karpal-verify','--test','identity_binding']; PL=['-p','karpal-verify','--test','plan_binding']; BL=['-p','karpal-verify','--test','builder_labels']; LIB=['-p','karpal-verify','--lib']
T=lambda *n:['-p','karpal-verify','--test',*n]
LIB=['-p','karpal-verify','--lib','snapshot_file_never_reuses']
MUTANTS=[('snapshot_reused',
  [('karpal-verify/src/runner.rs', '            format!("karpal-verify-{pid}-{nanos}-{counter}-{prefix}")', '            format!("karpal-verify-{pid}-{prefix}")'),
   ('karpal-verify/src/runner.rs', '            format!("karpal-verify-{pid}-{nanos}-{counter}-{prefix}-{nonce}")', '            format!("karpal-verify-{pid}-{prefix}-{nonce}")'),
   ('karpal-verify/src/runner.rs',
    '            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {\n                nonce += 1;\n',
    '            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {\n'
    '                if let Ok(existing) = fs::read(&path)\n'
    '                    && existing == bytes\n'
    '                {\n'
    '                    return Ok(path);\n'
    '                }\n'
    '                nonce += 1;\n')],
  [['-p', 'karpal-verify', '--test', 'snapshots'], ['-p', 'karpal-verify', '--lib', 'snapshot_file_never_reuses']]),
 ('guard_installed_late',
  [('karpal-verify/src/runner.rs', '        let mut snapshot_guard = None;\n', '        let mut snapshot_guard: Option<SnapshotGuard> = None;\n        let mut late_guard_path: Option<PathBuf> = None;\n'),
   ('karpal-verify/src/runner.rs', '            snapshot_guard = Some(SnapshotGuard { path: snapshot });\n', '            late_guard_path = Some(snapshot.clone());\n'),
   ('karpal-verify/src/runner.rs',
    '        let mut command = Command::new(&plan.executable);',
    '        snapshot_guard = late_guard_path.map(|path| SnapshotGuard { path });\n        let mut command = Command::new(&plan.executable);')],
  [['-p', 'karpal-verify', '--test', 'snapshots']]),
 ('expiry_after_completion',
  [('karpal-verify/src/runner.rs',
    '            if Instant::now() >= deadline_at {\n                return false;\n            }\n            if *done {\n                return true;\n            }\n',
    '            if *done {\n                return true;\n            }\n            if Instant::now() >= deadline_at {\n                return false;\n            }\n')],
  [['-p', 'karpal-verify', '--test', 'snapshots'], ['-p', 'karpal-verify', '--test', 'deadlines']]),
 ('try_wait_accepts_late',
  [('karpal-verify/src/runner.rs',
    '                Ok(Some(status)) => {\n'
    '                    if Instant::now() >= deadline_at {\n'
    '                        let _ = child.kill();\n'
    '                        let _ = child.wait();\n'
    '                        let stdout = stdout_capture.bytes();\n'
    '                        let stderr = stderr_capture.bytes();\n'
    '                        let truncated = stdout_capture.truncated() || stderr_capture.truncated();\n'
    '                        return deadline_failure(\n'
    '                            plan,\n'
    '                            self.per_process,\n'
    '                            stdout,\n'
    '                            stderr,\n'
    '                            truncated,\n'
    '                            backend_version,\n'
    '                            artifact_digest_at_execution,\n'
    '                        );\n'
    '                    }\n'
    '                    break status;\n'
    '                }\n',
    '                Ok(Some(status)) => break status,\n')],
  [['-p', 'karpal-verify', '--test', 'snapshots'], ['-p', 'karpal-verify', '--test', 'deadlines']]),
 ('late_completion_unchecked',
  [('karpal-verify/src/runner.rs',
    '            if Instant::now() >= deadline_at {\n                return false;\n            }\n            if *done {\n                return true;\n            }\n',
    '            if *done {\n                return true;\n            }\n            if Instant::now() >= deadline_at {\n                return false;\n            }\n'),
   ('karpal-verify/src/runner.rs',
    '                Ok(Some(status)) => {\n'
    '                    if Instant::now() >= deadline_at {\n'
    '                        let _ = child.kill();\n'
    '                        let _ = child.wait();\n'
    '                        let stdout = stdout_capture.bytes();\n'
    '                        let stderr = stderr_capture.bytes();\n'
    '                        let truncated = stdout_capture.truncated() || stderr_capture.truncated();\n'
    '                        return deadline_failure(\n'
    '                            plan,\n'
    '                            self.per_process,\n'
    '                            stdout,\n'
    '                            stderr,\n'
    '                            truncated,\n'
    '                            backend_version,\n'
    '                            artifact_digest_at_execution,\n'
    '                        );\n'
    '                    }\n'
    '                    break status;\n'
    '                }\n',
    '                Ok(Some(status)) => break status,\n')],
  [['-p', 'karpal-verify', '--test', 'snapshots'], ['-p', 'karpal-verify', '--test', 'deadlines']]),
 ('fifo_read',
  [('karpal-verify/src/runner.rs', '            if !metadata.is_file() {\n                return fail(format!("input is not a regular file: {input}"), None);\n            }\n', '')],
  [['-p', 'karpal-verify', '--test', 'snapshots']]),
 ('deadline_unchecked_add',
  [('karpal-verify/src/runner.rs',
    '        let Some(deadline_at) = started.checked_add(self.per_process) else {\n            return fail("deadline out of range".into(), None);\n        };',
    '        let deadline_at = started + self.per_process;')],
  [['-p', 'karpal-verify', '--test', 'snapshots']]),
 ('lossy_path',
  [('karpal-verify/src/runner.rs',
    '            let snapshot_valid = snapshot_guard\n'
    '                .as_ref()\n'
    '                .and_then(|guard| guard.path.to_str())\n'
    '                .map(str::to_string);\n'
    '            let Some(snapshot_string) = snapshot_valid else {\n'
    '                drop(snapshot_guard);\n'
    '                return fail(\n'
    '                    "snapshot path is not valid UTF-8".into(),\n'
    '                    artifact_digest_at_execution,\n'
    '                );\n'
    '            };\n',
    '            let snapshot_string = snapshot_guard\n                .as_ref()\n                .map(|guard| guard.path.to_string_lossy().into_owned())\n                .unwrap_or_default();\n')],
  [['-p', 'karpal-verify', '--test', 'snapshots']]),
 ('ci_links_hardcoded',
  [('karpal-verify/src/session.rs',
    '            let directory = module\n'
    '                .artifact_path\n'
    '                .as_deref()\n'
    '                .and_then(|path| Path::new(path).parent())\n'
    '                .map(Path::to_path_buf)\n'
    '                .unwrap_or_else(|| root.join("lean"));',
    '            let _ = &module.artifact_path;\n            let directory = root.join("lean");')],
  [['-p', 'karpal-verify', '--test', 'session_ci']])]

def run(args, timeout=1800):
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
    v='KILL(abort)' if (rc!=0 and not compile_err and ('has overflowed its stack' in out or 'aborting' in out)) else ('KILL' if (rc!=0 and failed and not compile_err and 'test result: FAILED' in out) else ('KILL(compile)' if rc!=0 and compile_err else ('SURVIVOR' if rc==0 else 'INCONCLUSIVE')))
    results[name]={'rc':str(rc),'verdict':v,'failed_tests':failed,'compile_err':compile_err[:2]}; print(f"{v:14} {name:34} rc={rc} {dt:.0f}s  killed_by={len(failed)}: {failed[:3]}", flush=True)
    if v=='INCONCLUSIVE': print(out[-600:])
restore(); json.dump(results,open('/tmp/verify-wave2/mutations-u21.json','w'),indent=1)
k=sum(r['verdict'] in ('KILL','KILL(abort)') for r in results.values()); kc=sum(r['verdict']=='KILL(compile)' for r in results.values()); s=sum(r['verdict']=='SURVIVOR' for r in results.values()); am=sum(r['verdict']=='ANCHOR-MISS' for r in results.values())
print(f"TOTALS: {k} test-kills / {kc} compile-kills / {s} survivors / {am} anchor-miss of {len(results)}")
