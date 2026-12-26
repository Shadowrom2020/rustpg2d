#!/usr/bin/env python3
"""The coverage map of the tests, by NAMES (no line is executed, nothing is measured): which
source files each kind of test plausibly reaches, and what nothing names.

    python3 scripts/coverage/map.py                 the tables as Markdown, on stdout
    python3 scripts/coverage/map.py --write DOC     the same between DOC's `<!-- map:begin -->`
                                                    and `<!-- map:end -->` lines
    python3 scripts/coverage/map.py --why FILE      for one source file: which test names what
    python3 scripts/coverage/map.py --name NAME     who names one function, script function,
                                                    word, field or variant

Run from anywhere; it reads the repository it lies in (never `saves/`). Standard library only.
The method and its limits: `Documentation/dev/test-coverage.md`.
"""
import os
import re
import sys
from collections import defaultdict

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
CRATES = ["engine", "content", "editor-core", "studio", "game", "gfx", "checkout", "checkout-filled", "packaging", "xtask"]

# Method names the standard library and everyday code use too: a test calling `x.insert(…)` says
# nothing about a `pub fn insert` of ours. With the other two rules (under four letters; a public
# `fn` of that name in more than one file) this is the whole of what is excluded.
STOP = set("""
new default from into clone len is_empty iter iter_mut next push pop insert remove contains extend
get get_mut set take replace clear find filter map collect count any all min max sum abs floor ceil
round sqrt join split trim parse format write read open close load save run start stop update draw
show status word label name kind title text path file dir exists create delete list index first last
sort sorted reverse drain retain chain zip flatten fold position unwrap expect lock send recv wait
spawn build apply check reset add sub mul div with value values keys entry key size width height
rect pos color id log report error begin end play pause resume select focus left right down up
from_str to_string as_str as_ref eq cmp hash fmt drop deref
lerp clamp normalize length distance dot cross rotate perp translate scale center union
intersect expand shrink fract signum exists
""".split())


def read(path):
    with open(path, encoding="utf-8", errors="replace") as f:
        return f.read()


def rel(path):
    return os.path.relpath(path, ROOT).replace(os.sep, "/")


def walk(top, ext=None):
    """Every file under `top`, sorted; never a `saves`, `target` or `__pycache__` folder."""
    out = []
    for base, dirs, files in os.walk(os.path.join(ROOT, top)):
        dirs[:] = sorted(d for d in dirs if d not in ("saves", "target", "__pycache__"))
        out += [os.path.join(base, f) for f in sorted(files) if ext is None or f.endswith(ext)]
    return out


# ------------------------------------------------------------------------------- reading Rust

def lex(src):
    """(code, strings): `code` is `src` with comments, and the insides of string and char
    literals, blanked (same length, same lines); `strings` is a list of (offset, literal text)."""
    out = list(src)
    strings = []
    i, n = 0, len(src)

    def blank(a, b):
        for k in range(a, b):
            if out[k] != "\n":
                out[k] = " "

    token = re.compile(r'//|/\*|b?r(#*)"|b?"|b?\'')
    while i < n:
        m = token.search(src, i)
        if not m:
            break
        a, t = m.start(), m.group(0)
        if (t[0] in "br") and a > 0 and (src[a - 1].isalnum() or src[a - 1] == "_"):
            i = a + 1
            continue
        if t == "//":
            b = src.find("\n", a)
            b = n if b < 0 else b
            blank(a, b)
        elif t == "/*":
            depth, b = 1, a + 2
            while b < n and depth:
                if src.startswith("/*", b):
                    depth, b = depth + 1, b + 2
                elif src.startswith("*/", b):
                    depth, b = depth - 1, b + 2
                else:
                    b += 1
            blank(a, b)
        elif m.group(1) is not None:
            end = '"' + m.group(1)
            b = src.find(end, m.end())
            b = n if b < 0 else b
            strings.append((a, src[m.end():b]))
            blank(m.end(), b)
            b += len(end)
        elif t.endswith('"'):
            b = m.end()
            while b < n and src[b] != '"':
                b += 2 if src[b] == "\\" else 1
            strings.append((a, src[m.end():b].replace('\\"', '"')))
            blank(m.end(), b)
            b += 1
        else:  # a char literal or a lifetime
            c = re.compile(r"(\\u\{[0-9a-fA-F]+\}|\\x[0-9a-fA-F]{2}|\\.|[^\\'\n])'").match(src, m.end())
            if c:
                blank(m.end(), c.end() - 1)
                b = c.end()
            else:
                b = m.end()
        i = b
    return "".join(out), strings


def block_end(code, at):
    """The offset after the `{…}` (or `;`) that starts the item at or after `at`."""
    depth = 0
    for i in range(at, len(code)):
        c = code[i]
        if c in "([":
            depth += 1
        elif c in ")]":
            depth -= 1
        elif c == ";" and depth == 0:
            return i + 1
        elif c == "{" and depth == 0:
            d = 0
            for j in range(i, len(code)):
                if code[j] == "{":
                    d += 1
                elif code[j] == "}":
                    d -= 1
                    if d == 0:
                        return j + 1
            return len(code)
    return len(code)


CFG_TEST = re.compile(r"#\[cfg\(\s*(?:test|all\(\s*test\b[^\]]*)\s*\)\]")
MOD_DECL = re.compile(r"\bmod\s+(\w+)\s*;")


class Source:
    def __init__(self, path):
        self.path = rel(path)
        self.crate = self.path.split("/")[1]
        self.raw = read(path)
        self.code, self.strings = lex(self.raw)
        self.test_spans = []
        for m in CFG_TEST.finditer(self.code):
            if not any(a <= m.start() < b for a, b in self.test_spans):
                self.test_spans.append((m.start(), block_end(self.code, m.end())))
        self.test_only = False

    def children(self, test_only):
        """The files of this file's `mod NAME;` lines, with whether each is under `cfg(test)`."""
        base = os.path.dirname(self.path)
        stem = os.path.basename(self.path)[:-3]
        inner = base if stem in ("mod", "lib", "main") else f"{base}/{stem}"
        for m in MOD_DECL.finditer(self.code):
            head = self.raw[max(0, m.start() - 200):m.start()]
            named = re.search(r'#\[path\s*=\s*"([^"]+)"\]\s*(?:pub(?:\([^)]*\))?\s+)?$', head)
            tries = [f"{base}/{named.group(1)}"] if named else [f"{inner}/{m.group(1)}.rs", f"{inner}/{m.group(1)}/mod.rs"]
            under = test_only or any(a <= m.start() < b for a, b in self.test_spans)
            for t in tries:
                yield os.path.normpath(t).replace(os.sep, "/"), under

    def split(self):
        """(code without tests, test code, strings without tests, test strings)."""
        if self.test_only:
            return "", self.code, [], [s for _, s in self.strings]
        outside, inside, last = [], [], 0
        for a, b in self.test_spans:
            outside.append(self.code[last:a])
            inside.append(self.code[a:b])
            last = b
        outside.append(self.code[last:])

        def within(k):
            return any(a <= k < b for a, b in self.test_spans)

        return "".join(outside), "\n".join(inside), [s for k, s in self.strings if not within(k)], [s for k, s in self.strings if within(k)]


def load_sources():
    files = {}
    for c in CRATES:
        for p in walk(f"crates/{c}/src", ".rs"):
            s = Source(p)
            files[s.path] = s
        build = os.path.join(ROOT, f"crates/{c}/build.rs")
        if os.path.exists(build):
            s = Source(build)
            files[s.path] = s
    changed = True
    while changed:
        changed = False
        for s in list(files.values()):
            for child, under in s.children(s.test_only):
                c = files.get(child)
                if c and under and not c.test_only:
                    c.test_only = changed = True
                    c.parent = s.path
    return files


def crate_deps():
    """crate folder -> the crate folders its tests can reach (itself and everything it depends on)."""
    names = {}
    for c in CRATES:
        toml = read(os.path.join(ROOT, f"crates/{c}/Cargo.toml"))
        names[re.search(r'^name\s*=\s*"([^"]+)"', toml, re.M).group(1)] = c
    # The workspace's own names for them (`gfx = { package = "rustpg-gfx", … }`).
    for alias, package in re.findall(r'^([\w-]+)\s*=\s*\{[^}\n]*package\s*=\s*"([^"]+)"', read(os.path.join(ROOT, "Cargo.toml")), re.M):
        if package in names:
            names[alias] = names[package]
    for alias, folder in re.findall(r'^([\w-]+)\s*=\s*\{[^}\n]*path\s*=\s*"crates/([\w-]+)"', read(os.path.join(ROOT, "Cargo.toml")), re.M):
        names[alias] = folder
    direct = {}
    for c in CRATES:
        toml = read(os.path.join(ROOT, f"crates/{c}/Cargo.toml"))
        found = set()
        for section in re.split(r"^\[", toml, flags=re.M):
            if re.match(r"(?:target\..*\.)?(?:dev-|build-)?dependencies", section):
                found |= {names[n] for n in re.findall(r"^([\w-]+)\s*(?:\.workspace)?\s*=", section, re.M) if n in names}
        direct[c] = found
    out = {}
    for c in CRATES:
        seen, todo = {c}, [c]
        while todo:
            for d in direct[todo.pop()]:
                if d not in seen:
                    seen.add(d)
                    todo.append(d)
        out[c] = seen
    return out


# ------------------------------------------------------------------------------- the names

PUB_FN = re.compile(r"\bpub(?:\s*\([^)]*\))?\s+(?:(?:const|unsafe|async)\s+)*fn\s+(\w+)")
ANY_FN = re.compile(r"\bfn\s+(\w+)")
PUB_TYPE = re.compile(r"\bpub(?:\s*\([^)]*\))?\s+(?:struct|enum|trait|type)\s+([A-Z]\w*)")
CALL = re.compile(r"(?<![\w!])([a-z_]\w*)\s*(?:::<[^()]{0,80}>)?\(")
PATH_END = re.compile(r"::([a-z_]\w*)\b(?!::)")
CAMEL = re.compile(r"\b([A-Z][a-z0-9]+[A-Z]?\w*)\b")


def calls_in(code):
    """The lower-case names called (or named at the end of a path) in a piece of code."""
    defs = {m.start(1) for m in ANY_FN.finditer(code)}
    out = {m.group(1) for m in CALL.finditer(code) if m.start(1) not in defs}
    return out | set(PATH_END.findall(code))


class Index:
    def __init__(self, files, deps):
        self.files, self.deps = files, deps
        self.code = {p: s.split() for p, s in files.items()}
        fns, types, stems = defaultdict(set), defaultdict(set), defaultdict(set)
        for p, s in files.items():
            if s.test_only:
                continue
            body = self.code[p][0]
            for n in PUB_FN.findall(body):
                fns[n].add(p)
            for n in PUB_TYPE.findall(body):
                types[n].add(p)
            stems[self.stem(p)].add(p)
        self.fns = {n: next(iter(v)) for n, v in fns.items() if len(v) == 1 and len(n) >= 4 and n not in STOP}
        self.types = {n: next(iter(v)) for n, v in types.items() if len(v) == 1 and len(n) >= 4}
        self.modules = []
        for stem, paths in stems.items():
            if stem in ("lib", "main", "tests", "test", "std"):
                continue
            for p in paths:
                if len(paths) == 1:
                    rx = rf"(?:\b{stem}::|::{stem}\b)"
                else:
                    up = self.parent_stem(p)
                    rx = rf"\b{up}::(?:\{{[^}}]*\b)?{stem}\b"
                self.modules.append((stem, re.compile(rx), p))
        self.by_stem = defaultdict(list)
        for stem, rx, p in self.modules:
            self.by_stem[stem].append((rx, p))

    def modules_in(self, code):
        """The files whose module path the code names."""
        found = set()
        for a in re.findall(r"(?=\b(\w+)::)", code):
            found.add(a)
        for a in re.findall(r"::(?:\{[^}]*?\b)?(\w+)", code):
            found.add(a)
        for group in re.findall(r"::\{([^{}]*)\}", code):
            found |= set(re.findall(r"\w+", group))
        return {p for stem in found for rx, p in self.by_stem.get(stem, ()) if rx.search(code)}

    @staticmethod
    def stem(path):
        name = os.path.basename(path)[:-3]
        return os.path.basename(os.path.dirname(path)) if name == "mod" else name

    def parent_stem(self, path):
        d = os.path.dirname(path)
        if os.path.basename(path) == "mod.rs":
            d = os.path.dirname(d)
        d = os.path.basename(d)
        if d == "src":
            crate = path.split("/")[1]
            return {"engine": "rustpg_engine", "editor-core": "editor_core", "content": "rustpg_content"}.get(crate, "crate")
        return d


# ------------------------------------------------------------------------------- the tables of the code

def braces(code, at):
    """The body `{…}` of the item at `at` as (start, end)."""
    a = code.find("{", at)
    return (a, block_end(code, at)) if a >= 0 else (at, at)


def fn_body(src, name):
    m = re.search(rf"\bfn\s+{name}\b", src.code)
    if not m:
        return None
    end = block_end(src.code, m.end())
    return (m.start(), end)


def variants(src, enum):
    m = re.search(rf"^pub enum {enum}\s*\{{", src.code, re.M)
    a, b = braces(src.code, m.start())
    body, depth, out, start = src.code[a + 1:b - 1], 0, [], 0
    for i, c in enumerate(body + ","):
        if c in "({[":
            depth += 1
        elif c in ")}]":
            depth -= 1
        elif c == "," and depth == 0:
            item = re.sub(r"#\[[^\]]*(?:\][^\]]*)?\]", " ", body[start:i])
            found = re.match(r"\s*([A-Z]\w*)", item)
            if found:
                out.append(found.group(1))
            start = i + 1
    return out


def script_api(files):
    """name -> line in script_api.rs."""
    s = files["crates/engine/src/script_api.rs"]
    at = s.raw.index("pub const API: &[ApiFn]")
    out = {}
    for m in re.finditer(r'^    (?:\[[^\]]*\]\s*)*"(\w+)"\(', s.raw[at:], re.M):
        out.setdefault(m.group(1), s.raw.count("\n", 0, at + m.start()) + 1)
    return out


def table_names(files, path, const):
    """The names of a `("word", …)` table in alphabetical order, with what stands after each."""
    s = files[path]
    at = s.raw.index(const)
    end = block_end(s.code, at + len(const))
    part = s.raw[at:end]
    found = list(re.finditer(r'^    \("([\w.-]+)",\s*', part, re.M))
    return {m.group(1): part[m.end():(found[k + 1].start() if k + 1 < len(found) else len(part))] for k, m in enumerate(found)}


def commands(files):
    """command id -> (line, body)."""
    s = files["crates/editor-core/src/commands.rs"]
    at = s.raw.index("pub const COMMANDS")
    found = list(re.finditer(r'^        id: "([\w.]+)",', s.raw[at:], re.M))
    out = {}
    for k, m in enumerate(found):
        end = at + (found[k + 1].start() if k + 1 < len(found) else len(s.raw) - at)
        out[m.group(1)] = (s.raw.count("\n", 0, at + m.start()) + 1, s.code[at + m.start():end])
    return out


def agent_tools(files):
    """tool -> (line, the workspace function it runs)."""
    s = files["crates/editor-core/src/mcp/tools.rs"]
    at = s.code.index("mcp_tools! {\nplain")
    out = {}
    for m in re.finditer(r"^    (\w+): [A-Z]\w*(?:\([^)]*\))? => ([^\n]*)", s.code[at:], re.M):
        fn = re.search(r"(mcp_\w+)", m.group(2))
        out[m.group(1)] = (s.raw.count("\n", 0, at + m.start()) + 1, fn.group(1) if fn else None)
    return out


def status_fields(files):
    """field -> (owning file, line in status.rs)."""
    path = "crates/engine/src/runtime/status.rs"
    s = files[path]
    body = s.split()[0]
    start = fn_body(s, "status")
    all_fns = defaultdict(list)
    for p, f in files.items():
        if p.startswith("crates/engine/src/") and not f.test_only:
            for m in ANY_FN.finditer(f.split()[0]):
                all_fns[m.group(1)].append(p)
    out = {}

    def owner(text):
        for n in re.findall(r"(\w+)\(", text):
            if (n.endswith("_status") or n in ("report", "status", "said")) and len(set(all_fns.get(n, []))) == 1:
                return all_fns[n][0]
        return path

    part = s.raw[start[0]:start[1]]
    for m in re.finditer(r'out\.(?:put|debug)\("(\w+)",(.*)', part):
        out[m.group(1)] = (owner(m.group(2)), s.raw.count("\n", 0, start[0] + m.start()) + 1)
    # The parts that write their own keys (`out.part(self.xp_status())`): the keys of their strings.
    del body
    for m in re.finditer(r"out\.part\(self\.(?:\w+\.borrow_mut\(\)\.)?(\w+)\(", part):
        fn = m.group(1)
        line = s.raw.count("\n", 0, start[0] + m.start()) + 1
        for p in sorted(set(all_fns.get(fn, []))):
            f = files[p]
            span = fn_body(f, fn)
            for at, text in f.strings:
                if span and span[0] <= at < span[1]:
                    for key in re.findall(r"(?:^|[\s\"\[])([a-z_]{2,})=(?=[\{\[\"\d])", text):
                        out.setdefault(key, (p, line))
    return out


# ------------------------------------------------------------------------------- the tests

KINDS = ["play", "integ", "stage", "walk", "agent"]


class Test:
    def __init__(self, kind, label, crates, code="", strings=(), path=None):
        self.kind, self.label, self.crates, self.code, self.strings, self.path = kind, label, crates, code, list(strings), path
        self.text = "\n".join(self.strings)
        self.own = set(ANY_FN.findall(code))
        # The `name=` words of its strings, and its file as written.
        self.keys = set(re.findall(r"(?<!\w)(\w+)=", self.text))
        self.raw = None


def py_strings(text):
    """The string literals of a Python stage, the names of its checks left out."""
    text = "\n".join(line for line in text.splitlines() if not line.lstrip().startswith("#"))
    text = re.sub(r'"""[\s\S]*?"""', '""', text)
    text = re.sub(r"""(\.(?:check|expect|note)\(\s*)f?("(?:\\.|[^"\\\n])*"|'(?:\\.|[^'\\\n])*')""", r'\1""', text)
    return [a or b for a, b in re.findall(r""""((?:\\.|[^"\\\n])*)"|'((?:\\.|[^'\\\n])*)'""", text)]


def without_comments(text):
    return "\n".join(line for line in text.splitlines() if not line.lstrip().startswith("#"))


def load_tests(files, deps, index):
    tests = []
    for p, s in files.items():
        _, code, _, strings = index.code[p]
        if code.strip():
            tests.append(Test("unit", p, deps[s.crate], code, strings, p))
    for c in CRATES:
        for path in walk(f"crates/{c}/tests", ".rs"):
            r = rel(path)
            name = os.path.basename(r)[:-3]
            kind = "play" if "/tests/play/" in r else "integ"
            if kind == "play" and name in ("common", "main"):
                name = f"({name})"
            code, strings = lex(read(path))
            tests.append(Test(kind, name if kind == "play" else f"{c}/{name}", deps[c], code, [t for _, t in strings], r))
    for path in walk("scripts/playthrough/stages", ".txt"):
        text = without_comments(read(path))
        tests.append(Test("stage", os.path.basename(path).split("-")[0], deps["game"], "", text.splitlines(), rel(path)))
    for path in walk("scripts/editor-walk/stages", ".py"):
        tests.append(Test("walk", os.path.basename(path).split("-")[0], deps["studio"], "", py_strings(read(path)), rel(path)))
    for path in walk("crates/studio/examples", ".rs"):
        code, strings = lex(read(path))
        tests.append(Test("agent", os.path.basename(path)[:-3], deps["studio"], code, [t for _, t in strings], rel(path)))
    return tests


_STARTS = {}


def statements(strings, word):
    """Whether `word` starts a command in one of the strings (`wait 1; WORD …`)."""
    joined = "\n".join(strings)
    found = _STARTS.get(joined)
    if found is None:
        found = _STARTS[joined] = set(re.findall(r"(?:^|;|\\n|\n)[^\S\n]*([\w.-]+)(?=$|[\s;\"'\\])", joined, re.M))
    return word in found


class Reach:
    def __init__(self):
        self.by = defaultdict(lambda: defaultdict(lambda: defaultdict(set)))  # file -> kind -> test -> names

    def add(self, path, test, why):
        if test.kind == "unit" and test.path == path:
            return
        if path.split("/")[1] in test.crates:
            self.by[path][test.kind][test.label].add(why)


# ------------------------------------------------------------------------------- putting it together

class Map:
    def __init__(self):
        self.files = load_sources()
        self.deps = crate_deps()
        self.index = Index(self.files, self.deps)
        self.tests = load_tests(self.files, self.deps, self.index)
        self.api = script_api(self.files)
        self.auto = table_names(self.files, "crates/game/src/words.rs", "const WORDS")
        self.words = table_names(self.files, "crates/studio/src/words.rs", "pub const WORDS")
        self.commands = commands(self.files)
        self.tools = agent_tools(self.files)
        self.fields = status_fields(self.files)
        events = self.files["crates/engine/src/events/mod.rs"]
        self.variants = {e: variants(events, e) for e in ("Action", "Cond", "TriggerOn")}
        self.reach = Reach()
        self.called_by = None
        self.script_targets = self.follow_script()
        self.word_targets = self.follow_words()
        self.command_targets = {c: self.targets(body) for c, (_, body) in self.commands.items()}
        self.run_reach()

    # -- what each name leads to

    def targets(self, code, skip=()):
        """The source files a piece of code calls into, by the public names it uses."""
        out = {self.index.fns[n] for n in calls_in(code) if n in self.index.fns}
        out |= {self.index.types[n] for n in CAMEL.findall(code) if n in self.index.types}
        out |= self.index.modules_in(code)
        return out - set(skip)

    def follow_script(self):
        """script function -> the files its registration and the actions it pushes lead to."""
        out = defaultdict(set)
        self.script_actions = defaultdict(set)
        arms = self.action_arms()
        for p, s in self.files.items():
            if not p.startswith("crates/engine/src/script/") or s.test_only:
                continue
            for at, text in s.strings:
                if text not in self.api or not re.search(r"register\w*(?:::<[^>]*>)?\(\s*$", s.code[max(0, at - 40):at]):
                    continue
                start = s.code.rfind("\n", 0, at) + 1
                end = block_end(s.code, start)
                body = s.code[start:end]
                # (and the helpers of the same file the registration hands on to: `pic_show`, `say_with`).
                for helper in sorted(calls_in(body)):
                    span = fn_body(s, helper)
                    if span and helper != "register":
                        body += s.code[span[0]:span[1]]
                out[text].add(p)
                out[text] |= self.targets(body)
                self.script_actions[text] |= set(re.findall(r"Action::(\w+)", body))
                for a in re.findall(r"Action::(\w+)", body):
                    out[text] |= arms.get(a, set())
        return out

    def action_arms(self):
        """Action variant -> the files its arm of `runtime/execute/` (a file a group) calls into."""
        out = {}
        for path in sorted(p for p in self.files if p.startswith("crates/engine/src/runtime/execute/") and not p.endswith("/mod.rs")):
            out.update(self.group_arms(self.files[path]))
        return out

    def group_arms(self, s):
        code = self.index.code[s.path][0]
        found = list(re.finditer(r"^(\s+)Action::(\w+)[^\n]*=>", code, re.M))
        least = min((len(m.group(1).strip("\n")) for m in found), default=0)
        found = [m for m in found if len(m.group(1).strip("\n")) == least]
        out = {}
        for k, m in enumerate(found):
            end = found[k + 1].start() if k + 1 < len(found) else len(code)
            out[m.group(2)] = self.targets(code[m.start():end]) | {s.path}
        return out

    def follow_words(self):
        """autoplay word -> the files its handler in game/src/words.rs calls into."""
        s = self.files["crates/game/src/words.rs"]
        out = {}
        for word, rest in self.auto.items():
            handler = re.search(r"Autoplay::(\w+)", rest).group(1)
            span = fn_body(s, handler)
            if not span:
                out[word] = set()
                continue
            code, raw = s.code[span[0]:span[1]], s.raw[span[0]:span[1]]
            arm = re.search(rf'^\s*(?:"\w+"\s*\|\s*)*"{word}"(?:\s*\|\s*"\w+")*\s*(?:if [^=]*)?=>', raw, re.M)
            if arm:
                a = arm.end()
                depth, b = 0, a
                while b < len(code):
                    if code[b] in "([{":
                        depth += 1
                    elif code[b] in ")]}":
                        depth -= 1
                        if depth < 0 or (depth == 0 and code[b] == "}" and code[a:b].lstrip().startswith("{")):
                            break
                    elif code[b] == "," and depth == 0:
                        break
                    b += 1
                code, raw = code[a:b + 1], raw[a:b + 1]
            found = self.targets(code)
            # A word that only queues (`self.turns.push(…)`): what the game's loop does with the queue.
            for queue in re.findall(r"self\.(\w+)\.push\(", code):
                found |= self.queue_targets(queue, word)
            for n, targets in self.script_targets.items():
                if re.search(rf"\b{n}\(", raw):
                    found |= targets
            out[word] = found
        return out

    def queue_targets(self, queue, word):
        """The files the game's loop calls into for one of the autoplay's queues (`a.turns`), for
        `skill_cmds` only the arm of the word."""
        s = self.files["crates/game/src/main.rs"]
        m = re.search(rf"for [^\n]* in std::mem::take\(&mut a\.{queue}\)", s.code)
        if not m:
            return set()
        a, b = braces(s.code, m.end())
        code, raw = s.code[a:b], s.raw[a:b]
        arms = list(re.finditer(r'^ {20}(?:("[^\n]*?|_) =>)', raw, re.M))
        if arms:
            pick = next((k for k, m in enumerate(arms) if f'"{word}"' in m.group(1)), len(arms) - 1)
            end = arms[pick + 1].start() if pick + 1 < len(arms) else len(code)
            code = code[arms[pick].start():end]
        return self.targets(code)

    def tab_files(self):
        """tab name (`kind`, `def`, `history`…) -> the studio files that draw such a tab."""
        shell = self.files["crates/studio/src/shell.rs"]
        # (The free function; the method of the same name only hands on to it.)
        at = shell.code.index("pub fn tab_named(ws")
        span = (at, block_end(shell.code, at))
        variant_of = dict(re.findall(r'\("(\w+)",[^\n]*?=>\s*(?:\{\s*)?Tab::(\w+)', shell.raw[span[0]:span[1]]))
        variant_of.update({"def": "Def", "kind": "Kind", "settings": "Settings"})
        viewers = {p: f for p, f in self.files.items() if p.startswith("crates/studio/src/") and re.search(r"impl[^\n{]*\bViewer\b", f.code)}
        kinds = self.pages_fields()
        out = {}
        for name, variant in variant_of.items():
            found = set()
            for m in re.finditer(rf"^\s*Tab::{variant}\b[^\n]*=>(.*(?:\n\s+.*){{0,5}}?)(?=\n\s*Tab::|\n\s*\}}\n)", shell.code, re.M):
                for field in re.findall(r"pages\.(\w+)", m.group(1)):
                    found |= {f"crates/studio/src/{kinds[field]}.rs"} if field in kinds else set()
                for fn in re.findall(r"self\.(\w+)\(", m.group(1)):
                    found |= {p for p, f in viewers.items() if re.search(rf"\bfn {fn}\b", f.code)}
                for fn in re.findall(r"self\.(\w+)\.show\(", m.group(1)):
                    if f"crates/studio/src/{fn}view.rs" in self.files:
                        found.add(f"crates/studio/src/{fn}view.rs")
            out[name] = {p for p in found if p in self.files}
        return out

    def pages_fields(self):
        """Field of `Pages` -> the module of its type."""
        shell = self.files["crates/studio/src/shell.rs"]
        pages = shell.code[shell.code.index("pub struct Pages"):]
        pages = pages[:block_end(pages, 0)]
        return dict(re.findall(r"pub (\w+):[^,\n]*?crate::(\w+)::", pages))

    def word_files(self, word):
        """editor script word -> the studio files its handler leads to."""
        rest = self.words[word]
        out = set()
        studio = {p: f for p, f in self.files.items() if p.startswith("crates/studio/src/") and not f.test_only}
        code = rest
        for n in re.findall(r"(?:Studio::|s\.)(\w+_words?)\b", rest):
            for p, f in studio.items():
                span = fn_body(f, n)
                if span:
                    out.add(p)
                    code += f.code[span[0]:span[1]]
        for m in re.findall(r"crate::(\w+)::", code):
            out.add(f"crates/studio/src/{m}.rs")
        kinds = self.pages_fields()
        for field in re.findall(r"pages\.(\w+)", code):
            if field in kinds:
                out.add(f"crates/studio/src/{kinds[field]}.rs")
        return {p for p in out if p in self.files}

    # -- which test names what

    def run_reach(self):
        ix, add = self.index, self.reach.add
        word_files = {w: self.word_files(w) for w in self.words}
        tab_files = self.tab_files()
        arms = self.action_arms()
        for t in self.tests:
            code, text = t.code, t.text
            if code:
                called = calls_in(code) - t.own
                for n in called & ix.fns.keys():
                    add(ix.fns[n], t, n)
                for n in set(CAMEL.findall(code)) & ix.types.keys():
                    add(ix.types[n], t, n)
                for p in ix.modules_in(code):
                    add(p, t, f"{ix.stem(p)}::")
                for a in set(re.findall(r"Action::(\w+)", code)):
                    for p in arms.get(a, ()):
                        add(p, t, f"Action::{a}")
            # Script functions written in the test's strings (console lines, scripts it writes).
            scripted = [s for s in t.strings if "(" in s]
            if t.kind in ("unit", "play", "integ", "stage", "agent"):
                used = {n for s in scripted for n in re.findall(r"(?<![\w.:])([a-z_]\w*)\(", s)}
                for n in used & self.script_targets.keys():
                    for p in self.script_targets[n]:
                        add(p, t, f"script {n}")
            # Status fields.
            for field, (owner, _) in self.fields.items():
                if self.reads_field(t, field):
                    add(owner, t, f"status {field}=")
                    add("crates/engine/src/runtime/status.rs", t, f"status {field}=")
            # Autoplay words: the game's runs.
            if t.kind == "stage":
                add("crates/game/src/main.rs", t, "a game run")
                add("crates/game/src/words.rs", t, "a game run")
                for w, targets in self.word_targets.items():
                    if statements(t.strings, w):
                        for p in targets:
                            add(p, t, f"word {w}")
            # Editor script words and commands.
            if t.kind in ("walk", "unit", "integ"):
                if t.kind == "walk":
                    add("crates/studio/src/main.rs", t, "an editor run")
                    add("crates/studio/src/words.rs", t, "an editor run")
                    for tab, targets in tab_files.items():
                        if any(re.search(rf"\btab(?:click)? {tab}\b", s) for s in t.strings):
                            for p in targets:
                                add(p, t, f"tab {tab}")
                    for w, targets in word_files.items():
                        if statements(t.strings, w):
                            for p in targets:
                                add(p, t, f"word {w}")
                if not (t.path or "").endswith("every_command.rs") and "editor-core" in t.crates:
                    for c, targets in self.command_targets.items():
                        if c in text and statements(t.strings, c):
                            add("crates/editor-core/src/commands.rs", t, f"command {c}")
                            for p in targets:
                                add(p, t, f"command {c}")
            # The sweep over every command runs the two lists it has, not the third.
            if (t.path or "").endswith("every_command.rs"):
                raw = read(os.path.join(ROOT, t.path))
                not_run = raw[raw.index("const NOT_RUN"):]
                not_run = set(re.findall(r'\("([\w.]+)",', not_run[:not_run.index("\n];")]))
                for c, targets in self.command_targets.items():
                    if c not in not_run:
                        for p in targets:
                            add(p, t, f"command {c} (the sweep)")
            # Agent tools.
            if t.kind in ("agent", "walk"):
                for tool, (_, fn) in self.tools.items():
                    if tool in t.strings and fn in ix.fns:
                        add(ix.fns[fn], t, f"tool {tool}")

    def reads_field(self, t, field):
        if t.kind == "walk" and t.label != "06":
            return False
        if t.kind == "agent":
            return False
        if field in t.keys:
            return True
        # `field(&game, "map")` and its like: a helper reading one field by name.
        if t.kind in ("unit", "play", "integ") and field in t.strings:
            if t.raw is None:
                t.raw = read(os.path.join(ROOT, t.path))
            return bool(re.search(rf'\b\w*(?:field|status|said|value)\w*\([^;\n]*?"{field}"', t.raw))
        return False

    # -- the lists of what nothing names

    def modules(self):
        rows = []
        for p, s in sorted(self.files.items()):
            if s.test_only:
                continue
            total = s.raw.count("\n")
            test_lines = sum(s.raw.count("\n", a, b) + 1 for a, b in s.test_spans)
            own = len(re.findall(r"#\[(?:tokio::)?test\b", s.code))
            for q, c in self.files.items():
                if c.test_only and self.root_of(q) == p:
                    own += len(re.findall(r"#\[(?:tokio::)?test\b", c.code))
            rows.append((p, total - test_lines, own, self.reach.by.get(p, {})))
        return rows

    def root_of(self, path):
        while self.files[path].test_only:
            path = getattr(self.files[path], "parent", path)
            if not getattr(self.files[path], "parent", None):
                break
        return path

    def unreached(self, at_least=200):
        return [(p, n) for p, n, own, by in self.modules() if n >= at_least and not own and not by]

    def callers(self, path):
        """The other files whose code (not their tests) calls a public function or names a public
        type of `path`, or the module itself."""
        if self.called_by is None:
            self.called_by = defaultdict(set)
            for p, s in self.files.items():
                if not s.test_only:
                    for q in self.targets(self.index.code[p][0]):
                        if q != p:
                            self.called_by[q].add(p)
        return self.called_by.get(path, set())

    def rhai_calls(self):
        """script function -> the places that call it."""
        out = defaultdict(set)

        def scan(text, where):
            for line in text.splitlines():
                line = line.split("//")[0]
                for m in re.finditer(r"(?<!fn )(?<![\w:])([a-z_]\w*)\(", line):
                    if m.group(1) in self.api:
                        out[m.group(1)].add(where)

        for top in ("example_project", "assets/starter_library"):
            for p in walk(top, ".rhai"):
                scan(read(p), "rhai " + top)
        for p in walk("Documentation/manual", ".md"):
            for block in re.findall(r"^```(?:rhai|rust|js)[^\n]*\n([\s\S]*?)^```", read(p), re.M):
                scan(block, "manual")
        for t in self.tests:
            if t.kind in ("play", "stage", "unit", "integ"):
                for s in t.strings:
                    scan(s, t.kind)
        return out

    def auto_uses(self):
        """autoplay word -> (run by a test or script, named by a document)."""
        runs = []
        for p in walk("scripts"):
            r = rel(p)
            if r.startswith("scripts/coverage/"):
                continue
            if r.startswith("scripts/editor-walk/") and not r.endswith("09-agents.py"):
                continue
            if r.endswith((".txt", ".sh", ".py")):
                text = without_comments(read(p))
                runs += text.splitlines() + py_strings(text)
                runs += [m for m in re.findall(r"""(?:AUTOPLAY|script)\w*=["']([^"'\n]*)""", text)]
        for t in self.tests:
            if t.kind in ("play", "agent", "integ", "unit"):
                runs += [s for s in t.strings if "/studio/" not in (t.path or "") or t.kind == "agent"]
        docs = []
        for p in walk("Documentation", ".md") + [os.path.join(ROOT, f) for f in ("README.md", "CLAUDE.md", "AGENTS.md")]:
            if p.endswith("test-coverage.md"):
                continue
            text = read(p)
            docs += re.findall(r"`([^`\n]+)`", text)
            for block in re.findall(r"^```[^\n]*\n([\s\S]*?)^```", text, re.M):
                docs += block.splitlines()
        docs += [m for d in docs for m in re.findall(r"""AUTOPLAY=["']([^"']*)""", d)]
        return {w: (statements(runs, w), statements(docs, w)) for w in self.auto}

    def editor_uses(self):
        strings = []
        for p in walk("scripts"):
            r = rel(p)
            if r.startswith(("scripts/coverage/", "scripts/playthrough/")) or not r.endswith((".txt", ".sh", ".py")):
                continue
            text = without_comments(read(p))
            if r.endswith(".py"):
                strings += py_strings(text)
            else:
                strings += text.splitlines() + re.findall(r"""(?:SCRIPT|script)\w*=["']([^"'\n]*)""", text)
        for t in self.tests:
            if t.kind in ("unit", "integ", "agent") and "editor-core" in t.crates and not (t.path or "").endswith("every_command.rs"):
                strings += t.strings
        words = {w for w in self.words if statements(strings, w)}
        cmds = {c for c in self.commands if statements(strings, c)}
        sweep = read(os.path.join(ROOT, "crates/editor-core/tests/every_command.rs"))
        swept = sweep[sweep.index("const UNDONE"):sweep.index("const NOT_RUN")]
        not_swept = {c for c in self.commands if f'("{c}",' not in swept}
        return words, cmds, not_swept

    def tool_calls(self):
        called, walked = set(), set()
        for t in self.tests:
            for tool in self.tools:
                if tool in t.strings:
                    if t.kind == "agent":
                        called.add(tool)
                    if t.kind == "walk":
                        walked.add(tool)
        return called, walked

    def variant_uses(self):
        """(enum, variant) -> the places that use it."""
        out = defaultdict(set)

        def data(text, where):
            for n in re.findall(r"\bon:\s*(\w+)", text):
                out[("TriggerOn", n)].add(where)
            for enum, keys in (("Cond", "conditions|shown_if"), ("Action", "actions|then|otherwise")):
                for m in re.finditer(rf"\b(?:{keys}):\s*\[", text):
                    depth, i, quoted, inner = 1, m.end(), False, []
                    while i < len(text) and depth:
                        c = text[i]
                        if quoted:
                            if c == "\\":
                                i += 1
                            elif c == '"':
                                quoted = False
                        elif c == '"':
                            quoted = True
                        else:
                            depth += (c in "([{") - (c in ")]}")
                            inner.append(c)
                        i += 1
                    for n in re.findall(r"\b([A-Z]\w*)", "".join(inner)):
                        if n in self.variants[enum]:
                            out[(enum, n)].add(where)

        def scripted(text, where):
            for n in re.findall(r"(?<![\w.:])([a-z_]\w*)\(", "\n".join(line.split("//")[0] for line in text.splitlines())):
                for a in self.script_actions.get(n, ()):
                    out[("Action", a)].add(where)

        for top, where in (("example_project", "example"), ("assets/starter_library", "starter library")):
            for p in walk(top, ".rhai"):
                scripted(read(p), where)
            for p in walk(top, ".ron"):
                data(read(p), where)
            for p in walk(top, ".map"):
                data(map_payload(p), where)
        for p in walk("Documentation/manual", ".md"):
            for block in re.findall(r"^```(?:rhai|rust|js)[^\n]*\n([\s\S]*?)^```", read(p), re.M):
                scripted(block, "manual")
        for t in self.tests:
            if t.kind in ("play", "stage", "unit", "integ", "agent"):
                where = t.kind
                for enum, names in self.variants.items():
                    alias = "Action|Effect" if enum == "Action" else enum
                    for n in re.findall(rf"\b(?:{alias})::(\w+)", t.code):
                        out[(enum, n)].add(where)
                for s in t.strings:
                    data(s, where)
                    scripted(s, where)
                    # (Agent tools and the unit tests of the editor write them as JSON.)
                    for enum, names in self.variants.items():
                        for n in names:
                            if re.search(rf'\{{\s*\\?"{n}\\?"\s*:', s):
                                out[(enum, n)].add(where)
        return out


def lz4_block(data, size):
    """One LZ4 block (what `lz4_flex` writes after its 4-byte size)."""
    out = bytearray()
    i, n = 0, len(data)
    while i < n:
        token = data[i]
        i += 1
        lit = token >> 4
        if lit == 15:
            while True:
                lit += data[i]
                i += 1
                if data[i - 1] != 255:
                    break
        out += data[i:i + lit]
        i += lit
        if i >= n:
            break
        back = data[i] | data[i + 1] << 8
        i += 2
        length = token & 15
        if length == 15:
            while True:
                length += data[i]
                i += 1
                if data[i - 1] != 255:
                    break
        length += 4
        start = len(out) - back
        if back >= length:
            out += out[start:start + length]
        else:
            out += (out[start:] * (length // back + 1))[:length]
    if len(out) != size:
        raise ValueError(f"{len(out)} bytes unpacked, {size} claimed")
    return bytes(out)


def map_payload(path):
    """A map file unpacked: `RPGMAP`, version, size, LZ4 block; its text holds the triggers in RON."""
    with open(path, "rb") as f:
        b = f.read()
    if b[:6] != b"RPGMAP":
        raise SystemExit(f"{rel(path)}: not a map file (git-ignored or not filled in?)")
    return lz4_block(b[14:], int.from_bytes(b[10:14], "little")).decode("utf-8", "replace")


# ------------------------------------------------------------------------------- the report

def names(found, most):
    found = sorted(found)
    if not found:
        return ""
    shown = found if most is None else found[:most]
    return " ".join(shown) + (f" +{len(found) - len(shown)}" if len(found) > len(shown) else "")


def report(m, full=False):
    out = []
    say = out.append
    rows = m.modules()
    most = None if full else 3

    say("### Totals by crate\n")
    say("| Crate | files | lines without tests | unit tests | files with unit tests | reached by play / integration / stage / walk / agent | 200+ lines nothing reaches |")
    say("|---|---:|---:|---:|---:|---|---:|")
    for c in CRATES:
        own = [r for r in rows if r[0].split("/")[1] == c]
        if not own:
            continue
        by = " / ".join(str(sum(1 for r in own if k in r[3])) for k in KINDS)
        none = sum(1 for p, _ in m.unreached() if p.split("/")[1] == c)
        say(f"| `{c}` | {len(own)} | {sum(r[1] for r in own)} | {sum(r[2] for r in own)} | {sum(1 for r in own if r[2])} | {by} | {none} |")
    kinds = defaultdict(int)
    for t in m.tests:
        kinds[t.kind] += 1
    play = sum(len(re.findall(r"#\[test\]", t.code)) for t in m.tests if t.kind == "play")
    say(f"\nRead: {kinds['play']} files of play tests ({play} tests), {kinds['integ']} other integration test files, "
        f"{kinds['stage']} playthrough stages, {kinds['walk']} editor-walk stages, {kinds['agent']} agent clients.\n")

    say("## 1. Modules against tests\n")
    say("*unit*: tests in the file or in its own test modules. *others*: how many other files' unit tests name it. *play*, *integration*: test files. "
        "*stages*, *walk*: the stage numbers. *agent*: `mcp_smoke` / `mcp_build`. `+N`: N more (`--why FILE` lists them with the names).\n")
    for c in CRATES:
        own = [r for r in rows if r[0].split("/")[1] == c]
        if not own:
            continue
        say(f"### `crates/{c}`\n")
        say("| File | lines | unit | others | play | integration | stages | walk | agent |")
        say("|---|---:|---:|---:|---|---|---|---|---|")
        for p, lines, unit, by in own:
            short = p[len(f"crates/{c}/"):]
            cells = [names(by.get("play", {}), most), names(by.get("integ", {}), most),
                     names(by.get("stage", {}), None if full else 6), names(by.get("walk", {}), None if full else 6), names(by.get("agent", {}), most)]
            say(f"| `{short}` | {lines} | {unit or ''} | {len(by.get('unit', {})) or ''} | " + " | ".join(cells) + " |")
        say("")

    say("## 2. What nothing names\n")

    none = m.unreached()
    say(f"### Source files with 200+ lines that no test of any kind reaches ({len(none)})\n")
    say("After each: the files whose code (tests aside) calls into it by these names, *reached* ones first (a `*`): "
        "with one of those the file is very likely run through it, without being named by a test.\n")
    reached = {p for p, _, own, by in rows if own or by}
    for p, lines in sorted(none, key=lambda r: (-r[1], r[0])):
        found = sorted(m.callers(p), key=lambda c: (c not in reached, c))
        shown = ", ".join(f"`{c[len('crates/'):]}`{' *' if c in reached else ''}" for c in found[:3])
        say(f"- `{p}` ({lines}): " + (shown + (f" +{len(found) - 3}" if len(found) > 3 else "") if found else "no caller found by name"))

    calls = m.rhai_calls()
    counted = lambda w: w.startswith("rhai ") or w in ("play", "stage", "manual")
    silent = [n for n in sorted(m.api) if not any(counted(w) for w in calls.get(n, ()))]
    bare = [n for n in silent if not calls.get(n)]
    say(f"\n### Script functions no `.rhai` file, play test, stage or manual example calls ({len(silent)} of {len(m.api)})\n")
    say("Defined in the table of `crates/engine/src/script_api.rs` (the line in brackets).\n")
    say(f"- **Not called by a unit test either ({len(bare)}):** " + (", ".join(f"`{n}` ({m.api[n]})" for n in bare) or "none"))
    rest = [n for n in silent if n not in bare]
    say(f"- **Called by unit tests only ({len(rest)}):** " + (", ".join(f"`{n}` ({m.api[n]})" for n in rest) or "none"))

    auto = m.auto_uses()
    nowhere = sorted(w for w, (run, doc) in auto.items() if not run and not doc)
    docs_only = sorted(w for w, (run, doc) in auto.items() if not run and doc)
    say(f"\n### Autoplay words no test, stage, script or document uses ({len(nowhere)} of {len(auto)})\n")
    say("Defined in `crates/game/src/words.rs`.\n")
    say("- " + (", ".join(f"`{w}`" for w in nowhere) or "none (the manual's `17-testing.md` names every word: a test sees to it)"))
    say(f"\nOnly documents name them, nothing runs them ({len(docs_only)}): " + (", ".join(f"`{w}`" for w in docs_only) or "none") + ".")

    read_by = {f: {t.kind for t in m.tests if m.reads_field(t, f)} for f in m.fields}
    unread = sorted(f for f, k in read_by.items() if not k & {"play", "stage", "integ", "walk"})
    say(f"\n### `status` fields no test or stage reads ({len(unread)} of {len(m.fields)})\n")
    say("Written in `crates/engine/src/runtime/status.rs` (the line in brackets), or by the part it calls (the file after it). "
        "* = a unit test reads it.\n")
    for f in unread:
        owner, line = m.fields[f]
        where = "" if owner.endswith("runtime/status.rs") else f", `{owner[len('crates/engine/src/'):]}`"
        say(f"- `{f}` ({line}){where}{' *' if 'unit' in read_by[f] else ''}")

    words, cmds, not_swept = m.editor_uses()
    lost = sorted(set(m.words) - words)
    say(f"\n### Editor script words no test, walk stage or script uses ({len(lost)} of {len(m.words)})\n")
    say("Defined in `crates/studio/src/words.rs`.\n")
    say("- " + (", ".join(f"`{w}`" for w in lost) or "none"))
    plain = sorted(set(m.commands) - cmds)
    never = [c for c in plain if c in not_swept]
    say(f"\n### Editor commands ({len(m.commands)}) no test, walk stage or script names\n")
    say("Defined in `crates/editor-core/src/commands.rs` (the line in brackets). `crates/editor-core/tests/every_command.rs` runs "
        f"{len(m.commands) - len(not_swept)} of them (that they run and undo), the others are in its `NOT_RUN` list.\n")
    say(f"- **Not run at all ({len(never)}):** " + (", ".join(f"`{c}` ({m.commands[c][0]})" for c in never) or "none"))
    only = [c for c in plain if c not in never]
    say(f"- **Run by the sweep alone ({len(only)}):** " + (", ".join(f"`{c}` ({m.commands[c][0]})" for c in only) or "none"))

    called, walked = m.tool_calls()
    lost = sorted(set(m.tools) - called)
    say(f"\n### Agent server tools `mcp_smoke` / `mcp_build` do not call ({len(lost)} of {len(m.tools)})\n")
    say("Listed in `crates/editor-core/src/mcp/tools.rs` (the line in brackets). `*` = the editor walk's stage 09 (or another stage) calls it.\n")
    say("- " + (", ".join(f"`{t}` ({m.tools[t][0]}){' *' if t in walked else ''}" for t in lost) or "none"))
    say(f"\nNeither the clients nor a walk stage: " + (", ".join(f"`{t}`" for t in lost if t not in walked) or "none") + ".")

    uses = m.variant_uses()
    say("\n### `Action`, `Cond` and `TriggerOn` variants that neither the example, a play test nor a stage uses\n")
    say("Defined in `crates/engine/src/events/mod.rs`. Searched: every `.ron` and every map (unpacked) of `example_project/`, "
        "the play tests, the playthrough stages. After each: where else it is found.\n")
    for enum, all_names in m.variants.items():
        lost = sorted(n for n in all_names if not uses.get((enum, n), set()) & {"example", "play", "stage"})
        say(f"- **{enum}** ({len(lost)} of {len(all_names)}):" + ("" if lost else " none"))
        for n in lost:
            other = sorted({"unit": "unit tests", "integ": "integration tests", "agent": "agent clients", "manual": "manual examples"}.get(w, w) for w in uses.get((enum, n), ()))
            say(f"  - `{n}`" + (f" ({', '.join(other)})" if other else " (nowhere)"))
    return "\n".join(out) + "\n"


def why(m, wanted):
    for p in sorted(m.files):
        if p.endswith(wanted):
            print(p)
            for kind, tests in sorted(m.reach.by.get(p, {}).items()):
                for label, found in sorted(tests.items()):
                    print(f"  {kind:6} {label}: {', '.join(sorted(found)[:8])}")


def about(m, name):
    for t in m.tests:
        hit = re.search(rf"(?<![\w]){re.escape(name)}(?![\w])", t.code + "\n" + t.text)
        if hit:
            print(f"{t.kind:6} {t.path}")
    print("index:", m.index.fns.get(name) or m.index.types.get(name) or "(not a unique public name)")


def main(argv):
    m = Map()
    if argv[:1] == ["--why"]:
        why(m, argv[1])
    elif argv[:1] == ["--name"]:
        about(m, argv[1])
    elif argv[:1] == ["--write"]:
        doc = read(argv[1])
        a, b = "<!-- map:begin -->\n", "<!-- map:end -->\n"
        head, rest = doc.split(a, 1)
        tail = rest.split(b, 1)[1]
        with open(argv[1], "w", encoding="utf-8", newline="\n") as f:
            f.write(head + a + report(m) + b + tail)
    else:
        sys.stdout.write(report(m, full="--full" in argv))


if __name__ == "__main__":
    main(sys.argv[1:])
