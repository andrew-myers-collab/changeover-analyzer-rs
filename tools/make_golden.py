"""Write the golden files from the original Python tool.

Usage (from the root of this repository):
    python tools/make_golden.py PATH/TO/changeover-analyzer

For each line of golden/cases.txt the script runs the original and writes
golden/<name>.out (stdout) and golden/<name>.err (stderr). It also writes
golden/demo.out from the demo of the original. It checks each exit code.
"""
import os
import subprocess
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
GOLDEN = os.path.join(ROOT, "golden")


def write(name, text):
    with open(os.path.join(GOLDEN, name), "w", encoding="utf-8", newline="\n") as f:
        f.write(text.replace("\r\n", "\n"))


def main(original):
    env = dict(os.environ, PYTHONPATH=os.path.abspath(original), PYTHONIOENCODING="utf-8")
    with open(os.path.join(GOLDEN, "cases.txt"), encoding="utf-8") as f:
        lines = [x.strip() for x in f if x.strip() and not x.startswith("#")]
    for line in lines:
        name, code, args = line.split("|")
        p = subprocess.run([sys.executable, "-m", "changeover", *args.split()], cwd=ROOT,
                           env=env, capture_output=True, text=True, encoding="utf-8")
        if p.returncode != int(code):
            raise SystemExit(f"{name}: exit {p.returncode}, expected {code}")
        write(name + ".out", p.stdout)
        write(name + ".err", p.stderr)
    p = subprocess.run([sys.executable, os.path.join(original, "demo.py")], env=env,
                       capture_output=True, text=True, encoding="utf-8", check=True)
    write("demo.out", p.stdout)
    print(f"{len(lines)} cases and demo.out written")


if __name__ == "__main__":
    main(sys.argv[1])
