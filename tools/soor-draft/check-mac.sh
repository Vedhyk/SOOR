#!/bin/bash
# Test the exact nested bundle, including the editor and the SwiftTerm resources.
set -euo pipefail
app="${1:?expected path to SOOR Draft.app}"
bin="$app/Contents/MacOS"
test -x "$bin/SoorDraft"
test -x "$bin/normalize"
test -x "$app/Contents/Resources/soor-draft-editor"
test -d "$app/Contents/Resources/SwiftTerm_SwiftTerm.bundle"
codesign --verify --deep --strict "$app"
"$bin/SoorDraft" --check-bridge
echo "SOOR Draft shortcut and editor test passed."
python3 - "$bin/SoorDraft" <<'PY'
import json, select, subprocess, sys
def read(proc):
    if not select.select([proc.stdout], [], [], 6)[0]:
        raise RuntimeError("Timed out waiting for widget")
    return proc.stdout.readline().strip()

for finish in (False, True):
    with subprocess.Popen([sys.argv[1], "--check-widget"], stdin=subprocess.PIPE,
                          stdout=subprocess.PIPE, bufsize=0) as proc:
        assert read(proc) == b"ready"
        proc.stdin.write(b"start\n")
        assert read(proc) == b"recording"
        if finish:
            proc.stdin.write(b"stop\n")
            assert json.loads(read(proc)) == "ខ្មែរ SOOR ស្ត្រី"
        proc.stdin.close()
        assert proc.wait(timeout=5) == 0
        assert proc.stdout.read() == b""
print("SOOR widget cancel, stop and single draft handoff passed.")
PY
