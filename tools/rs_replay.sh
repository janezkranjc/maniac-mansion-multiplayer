#!/bin/sh
# Replay a recorded reference run on the Rust engine and say where the two
# first differ. Usage: rs_replay.sh <name>   (name: dupes, win_edsel, ...)
# The reference run is recorded with:
#   MANSION_REFERENCE=1 MANSION_STEP=1 MANSION_CMDLOG=$S/<name>.log MANSION_TRACE=$S/<name>.a python3 tools/<name>.py
S="${MANSION_TRACES:-$(dirname "$0")/../traces}"
cd "$(dirname "$0")/.."
(cd engine-rs && cargo build --release 2>&1 | grep -E "^error" -A8)
RUST_BACKTRACE=1 python3 tools/replay.py "$S/$1.log" "$S/$1.r" > "$S/$1.rout" 2>&1
grep -a -E "panicked|^\s+[0-9]+: mansion_engine" "$S/$1.rout" | grep -v "rust_begin\|panicking" | head -${LINES_BT:-8}
grep -a -A3 "panicked" "$S/$1.rout" | head -5
python3 - "$S/$1.a" "$S/$1.r" <<'PY'
import sys
a=open(sys.argv[1]).read().split('\n'); b=open(sys.argv[2]).read().split('\n')
n=min(len(a),len(b))
for i in range(n):
    if a[i]!=b[i]:
        print("first difference at line %d of %d (rust has %d)"%(i+1,len(a),len(b)))
        for j in range(max(0,i-3),i): print("   ",a[j][:150])
        print("ref ",a[i][:200]); print("rust",b[i][:200])
        ticks=sum(1 for l in a[:i] if l.startswith('E {"ev":"tick"'))
        print("after %d ticks"%ticks)
        break
else:
    print("identical for %d lines (ref %d, rust %d)"%(n,len(a),len(b)))
PY
