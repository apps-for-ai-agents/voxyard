#!/usr/bin/env python3
import os
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)


def main():
    want = open(os.path.join(ROOT, "web", "demo.vxy"), "rb").read()
    with tempfile.TemporaryDirectory() as d:
        env = dict(os.environ, VOXYARD_SEED="19", PYTHONUTF8="1")
        r = subprocess.run([sys.executable, os.path.join(HERE, "agent.py"), d], env=env, capture_output=True, text=True, encoding="utf-8")
        sys.stdout.write(r.stdout[-4000:])
        sys.stderr.write(r.stderr[-4000:])
        if r.returncode != 0:
            sys.exit(f"demo agent exited with {r.returncode}; it exits 0 only when its last check passes")
        got = open(os.path.join(d, "demo.vxy"), "rb").read()
    if got != want:
        sys.exit(f"the demo world ({len(got)} bytes) differs from web/demo.vxy ({len(want)} bytes): determinism broke on this platform")
    print(f"\ndemo world is byte-identical to web/demo.vxy ({len(got)} bytes)")


if __name__ == "__main__":
    main()
