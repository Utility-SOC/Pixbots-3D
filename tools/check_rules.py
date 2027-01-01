#!/usr/bin/env python3
"""The plan's rules, checked by a machine (docs/archive/EXEC_PLAN.md section 1). Run before every push (tools/push_main.sh does).

    python3 -I tools/check_rules.py [--base REF] [--no-bench] [--self-test]

Hard failures (exit 1):
  - platform float maths (`.sin(`, `.atan2(`, `.hypot(`, ...) in a sim crate: it gives different bits on different OSes, a lockstep
    desync. Use pixbots_dmath (`x.dsin()`). Test modules are not checked.
  - a developer's note in text the player reads ("TODO", "NOT PORTED", "IN THE LOG", a file path): say it in plain words instead
  - a bench hash changed or differs between two runs (tools/perf_gate.py --hash-only: no timing verdict, so a busy machine cannot hide it)
  - a test filter in tools/validate.sh matches no test any more (a renamed test silently empties a validate step)
  - a switch in tools/system_flags.txt is not parsed by the game, or is missing from an "all new systems" desktop shortcut
Warnings (printed, not failing):
  - world.rs or main.rs grew by more than 150 lines since REF (default origin/main): move a system into its own module
  - a file over 2,500 lines (tests aside)
  - a function over 150 lines is new or got longer since REF
  - a new command-line switch since REF that is not in tools/system_flags.txt (if it turns a game system on, add it there and to the shortcuts)
"""
import os
import re
import subprocess
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
HOT = ["crates/pixbots_sim/src/world.rs", "crates/pixbots_app/src/main.rs"]
SWITCHES = "crates/pixbots_app/src/args.rs"  # the command line (in main.rs until 2026-12-26)
GROWTH_LIMIT = 150
FILE_LIMIT = 2500  # lines in one file, tests aside
FN_LIMIT = 150
SHORTCUTS = [os.path.expanduser("~/Desktop/Pixbots3D-Overnight.desktop"), os.path.expanduser("~/Desktop/Pixbots3D-Overnight-Mythic.desktop")]


def sh(cmd, **kw):
    return subprocess.run(cmd, cwd=ROOT, capture_output=True, text=True, **kw)


def validate_filters(text):
    """[(line number, [crates], [filters])] for every `cargo test ... -p CRATE ... FILTER` in a validate script."""
    out = []
    for n, line in enumerate(text.splitlines(), 1):
        for m in re.finditer(r"cargo test ([^|;)]*?)2>&1", line):
            toks = m.group(1).split()
            crates, filters, i = [], [], 0
            while i < len(toks):
                t = toks[i]
                if t == "-p" and i + 1 < len(toks):
                    crates.append(toks[i + 1])
                    i += 2
                    continue
                if not t.startswith("-") and "=" not in t:
                    filters.append(t)
                i += 1
            if crates and filters:
                out.append((n, crates, filters))
    return out


def functions(src):
    """{name: length in lines} of every fn in Rust source (by indentation of its closing brace)."""
    lines = src.split("\n")
    out = {}
    i = 0
    while i < len(lines):
        m = re.match(r"\s*(pub(\([^)]*\))? )?fn (\w+)", lines[i])
        if m and lines[i].rstrip().endswith("{"):
            ind = len(lines[i]) - len(lines[i].lstrip())
            j = i + 1
            while j < len(lines) and not (lines[j].startswith(" " * ind + "}") and len(lines[j]) - len(lines[j].lstrip()) == ind):
                j += 1
            name = m.group(3)
            out[name] = max(out.get(name, 0), j - i)
        i += 1
    return out


SIM_CRATES = ["pixbots_sim", "pixbots_core", "pixbots_director", "pixbots_build", "pixbots3d_core"]
# code outside those crates that decides what a LAN game does: every machine runs it for itself, so it must agree to the last bit too
LOCKSTEP = ["crates/pixbots_net/src/setup.rs", "plugins/pixbots_modes/src/"]
PLATFORM_MATHS = re.compile(r"\.(sin_cos|sin|cos|tan|atan2|hypot|powf|exp|ln|mul_add|asin|acos|atan|cbrt|tanh|exp_m1|ln_1p)\(")


def platform_maths(src):
    """[(line number, call)] of platform float maths in Rust source, outside comments and outside the test module at the end."""
    out = []
    for n, line in enumerate(src.split("\n"), 1):
        if line.strip() == "#[cfg(test)]" and n < len(src.split("\n")):
            nxt = src.split("\n")[n].strip()
            if nxt.startswith("mod ") or nxt.startswith("pub mod "):
                break
        code = line.split("//", 1)[0]
        out += [(n, m.group(1)) for m in PLATFORM_MATHS.finditer(code)]
    return out


# the game's own text on the screen is in capitals, so a string with a small letter outside its {} is a file name, a switch or a console line
UI_TEXT = ("crates/pixbots_app/src/", "crates/pixbots_build/src/")
DEV_NOTES = re.compile(r"\bTODO\b|\bFIXME\b|NOT PORTED|NOT IMPLEMENTED|NOT WIRED|STAND-IN|IN THE LOG|~/|\.(JSON|RS|MD)\b")


def developer_notes(src):
    """[(line number, text)] of on-screen strings in Rust source that hold a developer's note; comments and the test modules are left out."""
    out, lines = [], src.split("\n")
    for n, line in enumerate(lines, 1):
        if line.strip() == "#[cfg(test)]" and n < len(lines) and re.match(r"(pub )?mod \w+ \{", lines[n].strip()):
            break
        if line.lstrip().startswith("//"):
            continue
        for m in re.finditer(r'"((?:[^"\\]|\\.)*)"|//', line):
            if m.group(1) is None:
                break  # the rest of the line is a comment
            shown = re.sub(r"\{[^}]*\}|\\.", " ", m.group(1))
            if DEV_NOTES.search(shown) and not re.search("[a-z]", shown):
                out.append((n, m.group(1)))
    return out


def at_ref(ref, path):
    r = sh(["git", "show", f"{ref}:{path}"])
    return r.stdout if r.returncode == 0 else None


def rust_files():
    for top in ("crates", "plugins"):
        for d, _, fs in os.walk(os.path.join(ROOT, top)):
            if "/target" in d:
                continue
            for f in fs:
                if f.endswith(".rs"):
                    yield os.path.relpath(os.path.join(d, f), ROOT)


def check(base, bench):
    fails, warns = [], []
    # 0. no platform float maths in the sim
    found = 0
    for p in rust_files():
        if p.endswith("tests.rs"):
            continue  # a file of tests (`#[cfg(test)] mod tests;`), like the test modules inside other files
        if any(p.startswith(f"crates/{c}/src/") for c in SIM_CRATES) or any(p.startswith(x) for x in LOCKSTEP):
            for n, call in platform_maths(open(os.path.join(ROOT, p)).read()):
                fails.append(f"{p}:{n}: .{call}() is the OS's maths (different bits per OS); use pixbots_dmath (.d{call}())")
                found += 1
    if not found:
        print("ok   no platform float maths in the sim crates or the LAN setup and game modes")
    # no developer's notes on the screen
    notes = [f"{p}:{n}: the player would read \"{t}\"" for p in rust_files() if p.startswith(UI_TEXT) for n, t in developer_notes(open(os.path.join(ROOT, p)).read())]
    fails += notes
    if not notes:
        print("ok   no developer's notes in the text on the screen")
    # 1. bench hashes, no timing
    if bench:
        r = sh([sys.executable, "-I", "tools/perf_gate.py", "0", "--hash-only"])
        last = (r.stdout.strip().splitlines() or ["(no output)"])[-1]
        if r.returncode != 0:
            fails.append("bench hashes: " + " | ".join(l for l in r.stdout.splitlines() if "FAIL" in l) or last)
        else:
            print("ok   bench hashes unchanged and deterministic")
    # 2. validate.sh filters still match tests
    listed = {}
    for n, crates, filters in validate_filters(open(os.path.join(ROOT, "tools/validate.sh")).read()):
        names = []
        for c in crates:
            if c not in listed:
                r = sh(["cargo", "test", "--profile", "quick", "-q", "-p", c, "--", "--list"])
                listed[c] = [l.rsplit(": ", 1)[0] for l in r.stdout.splitlines() if l.endswith(": test")]
            names += listed[c]
        for f in filters:
            if not any(f in t for t in names):
                fails.append(f"validate.sh line {n}: the filter '{f}' matches no test in {', '.join(crates)}")
    if not any("validate.sh" in f for f in fails):
        print(f"ok   every validate.sh test filter matches a test ({sum(len(v) for v in listed.values())} tests listed)")
    # 3. system switches: parsed by the game and in the shortcuts
    args_rs = open(os.path.join(ROOT, SWITCHES)).read()
    reg = [l.split("#")[0].strip() for l in open(os.path.join(ROOT, "tools/system_flags.txt"))]
    reg = [l for l in reg if l]
    for flag in reg:
        if f'"{flag}"' not in args_rs:
            fails.append(f"system_flags.txt: the game does not parse {flag}")
    present = [s for s in SHORTCUTS if os.path.exists(s)]
    for s in present:
        text = open(s).read()
        missing = [f for f in reg if not re.search(re.escape(f) + r"(\s|$)", text)]
        if missing:
            fails.append(f"{os.path.basename(s)} lacks {' '.join(missing)} (every system switch goes into the all-systems shortcuts)")
    if not present:
        print("note the all-systems desktop shortcuts are not on this machine: not checked")
    elif not any("shortcut" in f or "system_flags" in f for f in fails):
        print(f"ok   {len(reg)} system switches parsed and in {len(present)} shortcut(s)")
    for p in rust_files():
        if not p.endswith("tests.rs"):
            lines = open(os.path.join(ROOT, p)).read().count("\n")
            if lines > FILE_LIMIT:
                warns.append(f"{p} is {lines} lines: split it by system (the limit is {FILE_LIMIT})")
    # 4. growth and long functions since the base
    if sh(["git", "rev-parse", "--verify", "-q", base]).returncode != 0:
        warns.append(f"no ref {base}: growth not checked")
    else:
        for p in HOT:
            old = at_ref(base, p)
            if old is not None:
                grew = len(open(os.path.join(ROOT, p)).read().split("\n")) - len(old.split("\n"))
                if grew > GROWTH_LIMIT:
                    warns.append(f"{p} grew {grew} lines since {base}: put new systems in their own module")
        for p in rust_files():
            new = functions(open(os.path.join(ROOT, p)).read())
            old = functions(at_ref(base, p) or "")
            for name, n in new.items():
                if n > FN_LIMIT and n > old.get(name, 0):
                    warns.append(f"{p}: fn {name} is {n} lines ({'new' if name not in old else 'was ' + str(old[name])})")
        old_args = at_ref(base, SWITCHES) or at_ref(base, HOT[1]) or ""
        new_switches = set(re.findall(r'"(--[a-z0-9-]+)" *(?:\||=>)', args_rs)) - set(re.findall(r'"(--[a-z0-9-]+)" *(?:\||=>)', old_args))
        for f in sorted(new_switches - set(reg)):
            warns.append(f"new switch {f}: if it turns a game system on, add it to tools/system_flags.txt and the shortcuts")
    for w in warns:
        print("warn " + w)
    for f in fails:
        print("FAIL " + f)
    print(f"check_rules: {len(fails)} failure(s), {len(warns)} warning(s)")
    return 1 if fails else 0


def self_test():
    v = 'n=$(cargo test --release -p pixbots_sim -- table_plan table_changes 2>&1 | grep x)\nif cargo test --release -q -p pixbots_build -p pixbots_app rack 2>&1 | grep -q ok; then ok; fi\ncargo test --workspace --release 2>&1'
    got = validate_filters(v)
    assert got == [(1, ["pixbots_sim"], ["table_plan", "table_changes"]), (2, ["pixbots_build", "pixbots_app"], ["rack"])], got
    src = "fn a() {\n    x();\n}\n\nimpl X {\n    pub fn b(&self) -> u32 {\n        1\n    }\n}\n"
    assert functions(src) == {"a": 2, "b": 2}, functions(src)
    m = "fn f(x: f32) -> f32 {\n    x.sin() + x.dcos() // y.atan2(x)\n}\n#[cfg(test)]\nmod tests {\n    fn t() { 1f32.hypot(2.0); }\n}\n"
    assert platform_maths(m) == [(2, "sin")], platform_maths(m)
    ui = 'fn f() {\n    toast("RULES NOT PORTED"); // "TODO"\n    open("~/save.json");\n    say("THE {todo} REASON IS IN THE LOG");\n    say("COULD NOT COPY LOG");\n}\n#[cfg(test)]\nmod tests {\n    const X: &str = "TODO";\n}\n'
    assert developer_notes(ui) == [(2, "RULES NOT PORTED"), (4, "THE {todo} REASON IS IN THE LOG")], developer_notes(ui)
    print("check_rules self-test: ok")


if __name__ == "__main__":
    a = sys.argv[1:]
    if "--self-test" in a:
        self_test()
        sys.exit(0)
    base = a[a.index("--base") + 1] if "--base" in a else "origin/main"
    sys.exit(check(base, "--no-bench" not in a))
