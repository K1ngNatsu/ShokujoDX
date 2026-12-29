# Plants bugs in copies of the engine and counts how many the tests find. A
# bug that no test finds shows where a test is missing.
#
#   python tools/planted-bugs.py [--from <commit>] [--count 24] [--seed 1]
#          [--jobs 4] [--at <file>:<line>:<old>=><new>]... [--app]
#
# It takes lines that changed since <commit> (the last release tag if not
# given) in the engine crates, changes one operator in each (< to >=, && to ||,
# + to - and so on) in a worktree of the last commit, and runs the tests of
# the engine and of emb-cli. Commit your work first. --at plants this bug
# too (a text of the line and its new text); with --at and no --count, only
# these. --app runs the tests of emb-app with no lessons too (slow).
#
# Look at each MISSED line: some changes do no harm (more work, the same
# result). For the others, write a test. Run it before a release with new
# engine code.

import argparse
import concurrent.futures
import os
import random
import re
import shutil
import subprocess
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
CRATES = ["emb-geom", "emb-model", "emb-stitch", "emb-formats", "emb-letter", "emb-art", "emb-sketch"]
CHANGES = [
    (" < ", " >= "), (" > ", " <= "), (" <= ", " > "), (" >= ", " < "), (" == ", " != "), (" != ", " == "),
    (" && ", " || "), (" || ", " && "), (" + ", " - "), (" - ", " + "), (" * ", " / "),
]


def run(args, cwd=ROOT, env=None, limit=1800):
    try:
        p = subprocess.run(args, cwd=cwd, env=env, capture_output=True, timeout=limit)
    except subprocess.TimeoutExpired:
        return 1, "too slow"
    return p.returncode, (p.stdout + p.stderr).decode("utf-8", "replace")


def code_lines(path):
    """The lines of a file before its tests."""
    lines = open(os.path.join(ROOT, path), encoding="utf-8").read().split("\n")
    end = next((i for i, l in enumerate(lines) if l.startswith("#[cfg(test)]")), len(lines))
    return lines[:end]


def places(since):
    """The changes that are possible on the lines that changed since."""
    out = []
    paths = ["crates/%s/src" % c for c in CRATES]
    for path in run(["git", "diff", "--name-only", since, "HEAD", "--"] + paths)[1].split():
        if not path.endswith(".rs") or path.endswith("tests.rs") or not os.path.isfile(os.path.join(ROOT, path)):
            continue
        lines = code_lines(path)
        for head in re.finditer(r"^@@ -\S+ \+(\d+)(?:,(\d+))? @@", run(["git", "diff", "-U0", since, "HEAD", "--", path])[1], re.M):
            first, count = int(head[1]), int(head[2] or 1)
            for n in range(first, min(first + count, len(lines) + 1)):
                text = lines[n - 1]
                if '"' in text or re.match(r"\s*(//|#|assert|debug_assert|where|impl|(pub(\(crate\))? )?(const )?fn )", text):
                    continue
                for old, new in CHANGES:
                    if old in text:
                        out.append((path, n, text, text.replace(old, new, 1)))
    return out


def try_bugs(k, bugs, app):
    """Tries the bugs in a worktree of its own."""
    folder = os.path.join(ROOT, "target", "bugs%d" % k)
    run(["git", "worktree", "add", "--detach", "-f", folder, "HEAD"])
    env = dict(os.environ, CARGO_TARGET_DIR=os.path.join(folder, "t"), CARGO_PROFILE_DEV_DEBUG="0")
    each = [a for c in CRATES + ["emb-cli"] for a in ("-p", c)]
    tests = [["cargo", "test", "-q", "-j", "7"] + each + ["--", "--test-threads=7"]]
    if app:
        tests.append(["cargo", "test", "-q", "-j", "7", "-p", "emb-app", "--", "--test-threads=7", "--skip", "tutorial_steps::"])
    found = []
    try:
        for t in tests:
            code, text = run(t, folder, env, 3600)
            if code:
                sys.exit("the tests fail with no bug:\n" + text[-2000:])
        for path, n, old, new in bugs:
            file = os.path.join(folder, path)
            raw = open(file, "rb").read()
            lines = raw.decode("utf-8").split("\n")
            lines[n - 1] = lines[n - 1].replace(old.rstrip("\r"), new.rstrip("\r"))
            open(file, "wb").write("\n".join(lines).encode("utf-8"))
            result = "MISSED"
            for t in tests:
                code, text = run(t, folder, env)
                if code:
                    result = "no build" if "could not compile" in text else "found"
                    break
            open(file, "wb").write(raw)
            print("%-8s %s:%d  %s  =>  %s" % (result, path, n, old.strip()[:100], new.strip()[:100]), flush=True)
            found.append(result)
    finally:
        run(["git", "worktree", "remove", "--force", folder])
        shutil.rmtree(folder, ignore_errors=True)
    return found


def main():
    a = argparse.ArgumentParser()
    a.add_argument("--from", dest="since")
    a.add_argument("--count", type=int)
    a.add_argument("--seed", type=int, default=1)
    a.add_argument("--jobs", type=int, default=4)
    a.add_argument("--at", action="append", default=[])
    a.add_argument("--app", action="store_true")
    a = a.parse_args()
    bugs = []
    for at in a.at:
        path, n, change = at.split(":", 2)
        old, new = change.split("=>", 1)
        text = code_lines(path)[int(n) - 1]
        if old not in text:
            sys.exit("%s:%s has no %r" % (path, n, old))
        bugs.append((path, int(n), text, text.replace(old, new, 1)))
    count = a.count if a.count is not None else (0 if bugs else 24)
    if count:
        since = a.since or run(["git", "describe", "--tags", "--abbrev=0", "HEAD~1"])[1].strip()
        all_places = places(since)
        random.seed(a.seed)
        bugs += random.sample(all_places, min(count, len(all_places)))
        print("%d places since %s, %d bugs" % (len(all_places), since, len(bugs)), flush=True)
    jobs = max(1, min(a.jobs, len(bugs)))
    with concurrent.futures.ThreadPoolExecutor(jobs) as pool:
        parts = pool.map(lambda k: try_bugs(k, bugs[k::jobs], a.app), range(jobs))
        results = [r for part in parts for r in part]
    built = [r for r in results if r != "no build"]
    print("%d of %d found" % (built.count("found"), len(built)))


if __name__ == "__main__":
    main()
