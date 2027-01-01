"""Builds all tests and runs them side by side, the longest first. Much faster than `cargo test --workspace`, with the same tests.

    python tools/tests.py                 all of them
    python tools/tests.py --only themes   the parts with this in their name
    python tools/tests.py --jobs 4        fewer at the same time

After a run of all of them without a failure, on a commit without other changes, it writes the commit into
target/tests-passed. tools/publish.ps1 takes no other one.
"""
import argparse, json, os, pathlib, re, subprocess, sys, time
from concurrent.futures import ThreadPoolExecutor, as_completed

ROOT = pathlib.Path(__file__).resolve().parent.parent
LOGS = ROOT / "target" / "test-logs"
PASSED, TIMES = ROOT / "target" / "tests-passed", LOGS / "times.json"
# Each test of these files is as long as all of another file.
ONE_BY_ONE = ["languages", "light_themes"]


def git(*args):
    return subprocess.run(["git", *args], cwd=ROOT, capture_output=True, text=True, check=True).stdout.strip()


def state():
    """The commit, unless something else lies on top of it."""
    return None if git("status", "--porcelain") else git("rev-parse", "HEAD")


def build(env):
    """The programs with tests in them, and the variables that they expect."""
    cargo = ["cargo", "test", "--workspace", "--locked", "--no-run", "--message-format", "json-render-diagnostics"]
    done = subprocess.run(cargo, cwd=ROOT, env=env, stdout=subprocess.PIPE, text=True, encoding="utf-8")
    if done.returncode:
        sys.exit(done.returncode)
    programs = []
    for line in done.stdout.splitlines():
        made = json.loads(line)
        if made.get("reason") != "compiler-artifact" or not made.get("executable"):
            continue
        folder, target = os.path.dirname(made["manifest_path"]), made["target"]
        if made["profile"]["test"]:
            programs.append((f"{os.path.basename(folder)}/{target['name']}/{target['kind'][0]}", made["executable"], folder))
        else:
            env["CARGO_BIN_EXE_" + target["name"]] = made["executable"]
    return programs


def parts(programs, env):
    for name, program, folder in programs:
        if not name.startswith("umbrify-lab/all/"):
            yield name, program, folder, []
            continue
        here = {**env, "CARGO_MANIFEST_DIR": folder}
        listed = subprocess.run([program, "--list"], cwd=folder, env=here, capture_output=True, text=True, check=True).stdout
        files = {}
        for test in re.findall(r"^(\S+): test$", listed, re.M):
            file = test.split("::")[0]
            files.setdefault(test if file in ONE_BY_ONE else file, []).append(test)
        for part, tests in files.items():
            yield f"umbrify-lab/{part}", program, folder, ["--exact", *tests]


def main():
    ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ask.add_argument("--jobs", type=int, default=max(1, (os.cpu_count() or 4) // 3))
    ask.add_argument("--only", nargs="*", default=[])
    said = ask.parse_args()
    LOGS.mkdir(parents=True, exist_ok=True)
    began, commit = time.time(), state()
    env = {"CARGO_PROFILE_DEV_DEBUG": "0", **os.environ, "UMBRIFY_SILENT_AUDIO": "1", "RUST_GLASS_DRAW": "on-demand"}
    programs = build(env)
    print(f"built in {time.time() - began:.0f} s", flush=True)
    folders = [str(ROOT / "target/debug/deps"), str(ROOT / "target/debug")]
    env["PATH"] = os.pathsep.join([*folders, env["PATH"]])
    times = json.loads(TIMES.read_text()) if TIMES.exists() else {}
    work = [w for w in parts(programs, env) if not said.only or any(o in w[0] for o in said.only)]
    work.sort(key=lambda w: -times.get(w[0], 600 if "::" in w[0] else 20))

    def run(part):
        name, program, folder, args = part
        start, log = time.time(), LOGS / (re.sub(r"[/:]+", "-", name) + ".log")
        with open(log, "wb") as out:
            code = subprocess.run([program, "--test-threads=3", *args], cwd=folder, env={**env, "CARGO_MANIFEST_DIR": folder},
                                  stdout=out, stderr=subprocess.STDOUT).returncode
        return name, code, time.time() - start, log

    counts, bad = [0, 0, 0], 0
    with ThreadPoolExecutor(said.jobs) as pool:
        for one in as_completed([pool.submit(run, part) for part in work]):
            name, code, took, log = one.result()
            times[name], text = took, log.read_text(encoding="utf-8", errors="replace")
            for found in re.findall(r"test result: \w+\. (\d+) passed; (\d+) failed; (\d+) ignored", text):
                counts = [a + int(b) for a, b in zip(counts, found)]
            if code:
                bad += 1
                print("FAILED", name, *re.findall(r"^test (\S+) \.\.\. FAILED", text, re.M), log, flush=True)
    TIMES.write_text(json.dumps(times))
    print("{} passed, {} failed, {} ignored".format(*counts), f"in {time.time() - began:.0f} s")
    if bad or not work:
        sys.exit(1)
    if not said.only and commit and commit == state():
        PASSED.write_text(commit + "\n")
        print(f"{commit} passed all tests.")


if __name__ == "__main__":
    main()
