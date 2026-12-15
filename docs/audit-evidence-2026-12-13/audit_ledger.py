import subprocess, os, re, json
files = subprocess.run(['git','ls-files'], capture_output=True, text=True).stdout.splitlines()
rs_tests = 0; ts_test_files = 0
for f in files:
    if f.endswith('.rs'):
        try:
            t = open(f, encoding='utf-8', errors='ignore').read()
            rs_tests += len(re.findall(r'#\[(?:tokio::)?test\]', t))
        except Exception:
            pass
    if '/tests/' in '/' + f and f.endswith('.test.ts'):
        ts_test_files += 1
print('rust #[test] attrs tracked total:', rs_tests)
print('TS test files under */tests/:', ts_test_files)
for lock in ['rust/engine/Cargo.lock','rust/export/Cargo.lock','apps/desktop/src-tauri/Cargo.lock']:
    try:
        t = open(lock, encoding='utf-8', errors='ignore').read()
        print(lock, 'packages=', t.count('[[package]]'))
    except Exception as e:
        print(lock, e)
pj = json.load(open('apps/editor-ui/package.json'))
print('editor-ui direct deps:', len(pj.get('dependencies', {})), 'devDeps:', len(pj.get('devDependencies', {})))
out = r'C:\Users\jishu\AppData\Local\Temp\opencode\octavius-coverage-ledger.csv'
def disp(f):
    if f.startswith('rust/engine/crates/octavius-vcs/'): return 'range+symbol-inspected (subaudit A + spot verify)'
    if f.startswith('rust/engine/crates/octavius-core/'): return 'range+symbol-inspected (subaudit A+D + spot verify)'
    if f.startswith('rust/engine/crates/octavius-format/'): return 'range+symbol-inspected (subaudit A) + tests RUN 19/19'
    if f.startswith('rust/engine/crates/octavius-app/'): return 'symbol-inspected (callers traced)'
    if f.startswith('rust/engine/crates/octavius-playback/'): return 'range-inspected key sections (audio_session sampled, clock)'
    if f.startswith('rust/engine/vendor/'): return 'vendored (transit snapshot + cpal fork); inventory only'
    if f.startswith('rust/export/crates/'): return 'range+symbol-inspected (subaudit B + spot verify)'
    if f.startswith('rust/export/tests/'): return 'inventory+counts; NOT run'
    if f.startswith('apps/editor-ui/src/'): return 'range+symbol-inspected (subaudit C+D); TS suite RUN 3966/3971'
    if f.startswith('apps/editor-ui/tests/'): return 'inventory+sampled; suite RUN'
    if f.startswith('apps/desktop/src-tauri/src/'): return 'symbol-inspected: 261 commands enumerated (subaudit C)'
    if f.startswith('apps/desktop/'): return 'manifest-inspected'
    if f.startswith('apps/native-gpui/'): return 'manifest+inventory only; standalone Phase-1 shell not in shipping path'
    if f.startswith('docs/'): return 'secondary evidence; counted, sampled only'
    if f.startswith('specs/'): return 'counted; canonical schema sampled via CI gate'
    return 'inventory-counted'
with open(out, 'w', encoding='utf-8') as fh:
    fh.write('path,size_bytes,text_lines,disposition\n')
    for f in files:
        try: sz = os.path.getsize(f)
        except Exception: sz = 0
        try:
            head = open(f, 'rb').read(8192)
            if b'\x00' in head:
                ln = 'binary'
            else:
                t = open(f, encoding='utf-8', errors='strict').read()
                ln = t.count(chr(10)) + (0 if t.endswith(chr(10)) or t == '' else 1)
        except Exception:
            ln = 'binary/unreadable'
        fh.write(f'{f},{sz},{ln},"{disp(f)}"\n')
print('ledger written:', out, os.path.getsize(out), 'bytes rows=', len(files))
