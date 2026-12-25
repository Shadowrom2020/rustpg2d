#!/usr/bin/env python3
"""The editor's walk-through: stages (stages/NN-name.py) drive the real editor window through
`RUSTPG_STUDIO_SCRIPT`, each on a scratch copy of the example project (or an empty / new one),
and print PASS / FAIL lines read from what the script printed. See README.md beside this file.

    run.sh WORK [stage-prefix...]      the stages (all, or those whose file name starts so)
                                       (a stage that passed leaves its pictures and logs;
                                       WALK_KEEP=1 keeps its projects too)
    walk.py --try WORK PROJECT WORDS   one script on a scratch project, its output (for writing stages);
                                       PROJECT = example | new | empty | a path | none
"""
import importlib.util, os, re, shutil, signal, subprocess, sys, time

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
BIN = os.environ.get("BIN") or os.path.join(ROOT, "target", "debug")
# The size the editor's window opens with (crates/studio/src/main.rs `window`): what the stages are written for.
WINDOW = (1500, 800)


class Display:
    """A compositor of the walk's own (mutter without a screen: a virtual 1920x1080 monitor), so
    the editor's windows draw at a steady rate and nobody's desktop or pointer is in the way. On a
    covered or blanked desktop the editor drew less than a frame a second. `WALK_DISPLAY=session`
    (or no mutter on the machine) uses the display there is. With `RUSTPG_OFFSCREEN=WxH` set the editor
    and the games open no window at all, so none is started."""

    name = f"rustpg-walk-{os.getpid()}"
    env = {}

    def __enter__(self):
        self.process = None
        runtime = os.environ.get("XDG_RUNTIME_DIR", "")
        if os.environ.get("RUSTPG_OFFSCREEN"):
            print(f"display: none, off screen at {os.environ['RUSTPG_OFFSCREEN']}")
            return self
        if os.environ.get("WALK_DISPLAY") == "session" or not (runtime and shutil.which("mutter") and shutil.which("dbus-run-session")):
            print("display: the session's own")
            return self
        args = ["dbus-run-session", "--", "mutter", "--headless", "--wayland", "--no-x11", "--virtual-monitor", "1920x1080", "--wayland-display", self.name]
        self.process = subprocess.Popen(args, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, start_new_session=True)
        for _ in range(100):
            if os.path.exists(os.path.join(runtime, self.name)):
                time.sleep(1)
                Display.env = {"WAYLAND_DISPLAY": self.name, "RUSTPG_WAYLAND": "1", "DISPLAY": ""}
                print(f"display: a headless mutter ({self.name})")
                return self
            time.sleep(0.1)
        self.__exit__()
        print("display: the session's own (the headless mutter did not come up)")
        return self

    def __exit__(self, *_):
        # (Only the group this class started.)
        if self.process and self.process.poll() is None:
            os.killpg(self.process.pid, signal.SIGTERM)
            try:
                self.process.wait(10)
            except subprocess.TimeoutExpired:
                os.killpg(self.process.pid, signal.SIGKILL)
        self.process, Display.env = None, {}
        return False


class Work:
    """One WORK folder: scratch home, settings, config, library, projects, pictures, logs."""

    def __init__(self, path):
        self.path = os.path.abspath(path)
        real = os.path.realpath(self.path)
        for no in ("example_project", "assets"):
            if real == os.path.join(ROOT, no) or real.startswith(os.path.join(ROOT, no) + os.sep):
                raise SystemExit(f"WORK may not be inside {no}")
        os.makedirs(self.path, exist_ok=True)
        # (Git has most of the example's files in the starter library only.)
        subprocess.run([os.path.join(ROOT, "scripts/fill-example.sh")], check=True)
        # The boxes handed out since a stage began.
        self.boxes = set()

    def clear(self, name, boxes):
        """Removes a stage's folder and the boxes (home, settings, library) its runs used: copies
        of the example fill a disk. Pictures and logs lie elsewhere and stay."""
        for n in {name, *boxes} - {"pictures", "logs"}:
            shutil.rmtree(os.path.join(self.path, n), ignore_errors=True)

    def dir(self, *names):
        p = os.path.join(self.path, *names)
        os.makedirs(p, exist_ok=True)
        return p

    def env(self, box):
        """The environment of a run: everything of the editor's and the user's inside `box`."""
        self.boxes.add(box)
        e = dict(os.environ)
        home = self.dir(box, "home")
        e.update(HOME=home, XDG_CONFIG_HOME=os.path.join(home, ".config"), XDG_DATA_HOME=os.path.join(home, ".local/share"),
                 XDG_CACHE_HOME=os.path.join(home, ".cache"), RUSTPG_SETTINGS_DIR=self.dir(box, "settings"),
                 RUSTPG_EDITOR_CONFIG=self.dir(box, "cfg"), RUSTPG_LIBRARY=self.dir(box, "lib"), RUSTPG_REPO="0",
                 RUSTPG_FOLDER_PROJECTS="1", RUSTPG_MUTE="1")
        for k in ("RUSTPG_STUDIO_SCRIPT", "RUSTPG_AUTOPLAY"):
            e.pop(k, None)
        # (A real key must never be spent by a walk.)
        e.pop("MESHY_API_KEY", None)
        e.setdefault("RUSTPG_STARTER_URL", "http://127.0.0.1:9/none")
        e.update(Display.env)
        if not e.get("DISPLAY"):
            e.pop("DISPLAY", None)
        return e


def copy_example(dest):
    """A fresh copy of the example project, without its saves."""
    shutil.rmtree(dest, ignore_errors=True)
    shutil.copytree(os.path.join(ROOT, "example_project"), dest, ignore=shutil.ignore_patterns("saves"))
    return dest


def run_process(args, env, timeout, log, cwd):
    """Runs a program in a process group of its own; kills that group (only) past `timeout`."""
    with open(log, "w") as out:
        p = subprocess.Popen(args, env=env, stdout=out, stderr=subprocess.STDOUT, cwd=cwd, start_new_session=True)
        try:
            code = p.wait(timeout)
        except subprocess.TimeoutExpired:
            os.killpg(p.pid, signal.SIGKILL)
            p.wait()
            code = "timeout"
    with open(log, errors="replace") as f:
        return code, f.read()


class Script:
    """One start of the editor: words collected, then run at once; checks look at the output of
    the words they name (cut out by markers)."""

    def __init__(self, stage, name, project, box, args, timeout):
        self.stage, self.name, self.project, self.box, self.args, self.timeout = stage, name, project, box, args, timeout
        self.words, self.checks = [], []
        self.n = 0
        self.output = ""
        self.segments = {}

    def do(self, *words):
        for w in words:
            self.words.append(w)
        return self

    def check(self, name, words, has=(), hasnt=(), match=None, known=None):
        """Runs `words` and expects in what they printed every text of `has`, none of `hasnt`,
        and the regular expression `match`. `known="E3"`: the expectation is what should happen and
        finding E3 of Documentation/dev/complete-test-editor.md says it doesn't yet: a miss is
        printed as KNOWN and counted apart, not as a failure."""
        self.n += 1
        a, b = f"begin-{self.n}", f"end-{self.n}"
        self.words.append(f"where {a}")
        self.words.extend([words] if isinstance(words, str) else words)
        self.words.append(f"where {b}")
        self.checks.append((name, a, b, [has] if isinstance(has, str) else list(has), [hasnt] if isinstance(hasnt, str) else list(hasnt), match, known))
        return self

    def shot(self, name, wait=0.6):
        path = os.path.join(self.stage.pictures, f"{name}.png")
        self.words.extend([f"wait {wait}", f'shot "{path}"' if " " in path else f"shot {path}"])
        return self

    def segment(self, a, b):
        start = self.output.find(f'called "{a}"\n')
        end = self.output.find(f'called "{b}"')
        if start < 0 or end < 0:
            return None
        start += len(f'called "{a}"\n')
        return self.output[start:self.output.rfind("\n", 0, end) + 1]

    def run(self):
        work = self.stage.work
        env = work.env(self.box)
        env["RUSTPG_STUDIO_SCRIPT"] = "; ".join(["wait 2"] + self.words + ["quit"])
        env.update(self.stage.extra_env)
        log = os.path.join(self.stage.logs, f"{self.name}.log")
        with open(log + ".script", "w") as f:
            f.write(env["RUSTPG_STUDIO_SCRIPT"].replace("; ", ";\n") + "\n")
        args = [os.path.join(BIN, "rustpg-editor")] + ([self.project] if self.project else []) + self.args
        t = time.time()
        code, self.output = run_process(args, env, self.timeout, log, work.path)
        took = time.time() - t
        for name, a, b, has, hasnt, match, known in self.checks:
            seg = self.segment(a, b)
            if seg is None:
                self.stage.fail(name, f"the run ended before this check (exit {code}, {log})")
                continue
            self.segments[name] = seg
            missing = [h for h in has if h not in seg]
            there = [h for h in hasnt if h in seg]
            if missing or there or (match and not re.search(match, seg)):
                why = (f"no {missing}" if missing else f"has {there}" if there else f"no match for {match}")
                if known:
                    self.stage.known_one(known, name, why)
                else:
                    self.stage.fail(name, f"{why} in: {seg.strip()[:600]}")
            else:
                self.stage.ok(name + (f" ({known} no longer happens)" if known else ""))
        panics = [l for l in self.output.splitlines() if "panicked at" in l]
        if code != 0 or panics:
            self.stage.fail(f"{self.name}: the editor runs and quits", f"exit {code} after {took:.0f} s {panics[:2]} ({log})")
        else:
            self.stage.ok(f"{self.name}: the editor runs and quits ({took:.0f} s)")
        for l in self.output.splitlines():
            if l.startswith("[script] ") or l.startswith("[shot] ") and "failed" in l:
                self.stage.note(f"{self.name}: {l}")
        self.words, self.checks = [], []
        return self


class Stage:
    def __init__(self, work, name):
        self.work, self.name = work, name
        self.pictures = work.dir("pictures", name)
        self.logs = work.dir("logs", name)
        self.passed, self.failed, self.known = 0, 0, 0
        self.extra_env = {}

    def ok(self, name):
        self.passed += 1
        print(f"PASS {self.name}: {name}", flush=True)

    def fail(self, name, why):
        self.failed += 1
        print(f"FAIL {self.name}: {name}: {why}", flush=True)

    def known_one(self, finding, name, why):
        self.known += 1
        print(f"KNOWN {self.name}: {finding} {name}: {why}", flush=True)

    def note(self, text):
        print(f"NOTE {self.name}: {text}", flush=True)

    def expect(self, name, cond, why=""):
        self.ok(name) if cond else self.fail(name, why)
        return cond

    # ---- projects
    def example(self, tag="proj"):
        return copy_example(os.path.join(self.work.dir(self.name), tag))

    def fresh(self, tag):
        """A path in the stage's folder with nothing there (for `project new` / `empty`)."""
        p = os.path.join(self.work.dir(self.name), tag)
        shutil.rmtree(p, ignore_errors=True)
        return p

    def editor(self, project=None, name="run", args=(), timeout=300):
        return Script(self, name, project, self.name, list(args), timeout)


def load(path):
    spec = importlib.util.spec_from_file_location(os.path.basename(path)[:-3].replace("-", "_"), path)
    m = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(m)
    return m


def main(argv):
    if len(argv) >= 4 and argv[0] == "--try":
        work = Work(argv[1])
        st = Stage(work, "try")
        project = {"example": lambda: st.example(), "none": lambda: None}.get(argv[2], lambda: os.path.abspath(argv[2]))()
        s = st.editor(project)
        s.do(*[w.strip() for w in argv[3].split(";")])
        with Display():
            s.run()
        print(s.output)
        return 0
    if not argv:
        print(__doc__)
        return 2
    # (The stages click tiles that a smaller canvas doesn't show: they would fail for no fault of the editor's.)
    size = re.fullmatch(r"\s*(\d+)\s*x\s*(\d+)\s*", os.environ.get("RUSTPG_OFFSCREEN", ""))
    if size and (int(size[1]) < WINDOW[0] or int(size[2]) < WINDOW[1]):
        raise SystemExit(f"RUSTPG_OFFSCREEN={os.environ['RUSTPG_OFFSCREEN']}: the stages need {WINDOW[0]}x{WINDOW[1]} at least, the size of the editor's window")
    work = Work(argv[0])
    if not os.access(os.path.join(BIN, "rustpg-editor"), os.X_OK):
        raise SystemExit(f"no {BIN}/rustpg-editor: cargo build -p rustpg-editor -p rustpg-game")
    stages = sorted(f for f in os.listdir(os.path.join(HERE, "stages")) if f.endswith(".py"))
    if argv[1:]:
        stages = [f for f in stages if any(f.startswith(p) for p in argv[1:])]
    passed = failed = known = 0
    began = time.time()
    display = Display().__enter__()
    for f in stages:
        name = f[:-3]
        shutil.rmtree(os.path.join(work.path, name), ignore_errors=True)
        work.boxes.clear()
        st = Stage(work, name)
        t = time.time()
        try:
            load(os.path.join(HERE, "stages", f)).stage(st)
        except Exception as e:  # a stage that breaks must not end the walk
            st.fail("the stage's own code", repr(e))
        print(f"STAGE {name}: {st.passed} passed, {st.failed} failed, {st.known} known findings, {time.time() - t:.0f} s", flush=True)
        if not st.failed and os.environ.get("WALK_KEEP") != "1":
            work.clear(name, work.boxes)
        passed += st.passed
        failed += st.failed
        known += st.known
    display.__exit__()
    print(f"editor walk: {len(stages)} stages, {passed} passed, {failed} failed, {known} known findings, {time.time() - began:.0f} s (pictures and logs in {work.path})")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
