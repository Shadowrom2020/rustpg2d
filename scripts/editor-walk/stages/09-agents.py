"""The agent server without a window: mcp_build (a game from nothing, then mcp_smoke's walk), mcp_smoke
on a copy of the example, every tool of the server against the manual's table, and the tools the two
examples never call, each called once by a small client of this stage."""
import json, os, re, shutil, signal, subprocess, time, urllib.request

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
BIN = os.environ.get("BIN") or os.path.join(ROOT, "target", "debug")
PORT = int(os.environ.get("WALK_PORT") or 7791)


class Mcp:
    """Streamable HTTP, as much of it as a tool call needs."""

    def __init__(self, port):
        self.url, self.session, self.n = f"http://127.0.0.1:{port}/mcp", None, 0

    def post(self, message, timeout=180):
        headers = {"Content-Type": "application/json", "Accept": "application/json, text/event-stream"}
        if self.session:
            headers["Mcp-Session-Id"] = self.session
        r = urllib.request.urlopen(urllib.request.Request(self.url, json.dumps(message).encode(), headers), timeout=timeout)
        self.session = r.headers.get("Mcp-Session-Id") or self.session
        body = r.read().decode()
        if "text/event-stream" in r.headers.get("Content-Type", ""):
            for line in body.splitlines():
                if line.startswith("data:") and '"id"' in line:
                    return json.loads(line[5:])
            return None
        return json.loads(body) if body.strip() else None

    def rpc(self, method, params=None):
        self.n += 1
        return self.post({"jsonrpc": "2.0", "id": self.n, "method": method, "params": params or {}})

    def connect(self, wait=120):
        until = time.time() + wait
        while True:
            try:
                self.rpc("initialize", {"protocolVersion": "2025-03-26", "capabilities": {}, "clientInfo": {"name": "editor-walk", "version": "1"}})
                self.post({"jsonrpc": "2.0", "method": "notifications/initialized"})
                return
            except OSError:
                if time.time() > until:
                    raise
                time.sleep(1)

    def call(self, name, args):
        r = self.rpc("tools/call", {"name": name, "arguments": args})
        if "error" in r:
            return True, r["error"]["message"]
        res = r["result"]
        text = "\n".join(c.get("text", "") for c in res.get("content", []) if c["type"] == "text")
        images = sum(c["type"] == "image" for c in res.get("content", []))
        return bool(res.get("isError")), text + (f"\n[{images} picture(s)]" if images else "")


def server(t, box, project, port, fake=None):
    env = t.work.env(box)
    if fake:
        env["RUSTPG_MESHY_FAKE"] = fake
    log = open(os.path.join(t.logs, f"{os.path.basename(project)}-server.log"), "w")
    return subprocess.Popen([os.path.join(BIN, "rustpg-editor"), "--headless", project, "--mcp", str(port), "--seconds", "600"], env=env, stdout=log, stderr=subprocess.STDOUT, cwd=t.work.path, start_new_session=True)


def stop(p):
    if p.poll() is None:
        os.killpg(p.pid, signal.SIGTERM)
        try:
            p.wait(15)
        except subprocess.TimeoutExpired:
            os.killpg(p.pid, signal.SIGKILL)
            p.wait()


def client(t, name, args, box, log, timeout=900, known=None):
    env = t.work.env(box)
    env["BIN"] = BIN
    with open(log, "w") as out:
        p = subprocess.Popen(args, env=env, stdout=out, stderr=subprocess.STDOUT, cwd=t.work.path, start_new_session=True)
        try:
            code = p.wait(timeout)
        except subprocess.TimeoutExpired:
            os.killpg(p.pid, signal.SIGKILL)
            code = "timeout"
    with open(log, errors="replace") as f:
        out = f.read()
    fails = [l for l in out.splitlines() if l.startswith("FAIL")]
    passes = sum(l.startswith("PASS") for l in out.splitlines())
    if known:
        finding, text = known
        theirs = [l for l in fails if text in l]
        if theirs:
            t.known_one(finding, name, theirs[0][:200])
            fails = [l for l in fails if l not in theirs]
            code = 0 if not fails and code == 1 else code
    t.expect(f"{name}: {passes} PASS, {len(fails)} FAIL", code == 0 and not fails and passes > 0, f"exit {code} {fails[:4]} ({log})")
    return out


def stage(t):
    # ---- the two examples, as scripts/ci/smoke.sh runs them
    build = os.path.join(t.work.dir(t.name), "agent-build")
    shutil.rmtree(build, ignore_errors=True)
    client(t, "mcp_build with the tool walk", [os.path.join(BIN, "examples", "mcp_build"), build, str(PORT), "walk"], "build-box", os.path.join(t.logs, "mcp_build.log"))
    for name in ("glen.png", "grove.png", "play-end.png"):
        if os.path.exists(os.path.join(build, name)):
            shutil.copy(os.path.join(build, name), os.path.join(t.pictures, name))
    project = t.example("smoke")
    p = server(t, "smoke-box", project, PORT + 1)
    try:
        client(t, "mcp_smoke headless on the example", [os.path.join(BIN, "examples", "mcp_smoke"), str(PORT + 1), "headless"], "smoke-box", os.path.join(t.logs, "mcp_smoke.log"), known=("E8", "library_add of everything the filters pick"))
    finally:
        stop(p)

    # ---- every tool of the server against the manual's chapter
    fake = t.fresh("meshy-fake")
    os.makedirs(fake)
    shutil.copy(os.path.join(ROOT, "example_project/icons/items/potion.png"), os.path.join(fake, "picture.png"))
    project = t.example("tools")
    p = server(t, "tools-box", project, PORT + 2, fake)
    try:
        c = Mcp(PORT + 2)
        c.connect()
        tools = sorted(x["name"] for x in c.rpc("tools/list")["result"]["tools"])
        with open(os.path.join(ROOT, "Documentation/manual/13-ai-agents.md")) as f:
            manual = f.read()
        table = set()
        for row in re.findall(r"^\| (`[^|]*)\|", manual, re.M):
            table.update(re.findall(r"`([a-z_0-9]+)", row))
        table.update(re.findall(r"^`([a-z_]+) \{", manual, re.M))
        t.expect("every tool of the server is in the manual's chapter", not set(tools) - table, f"not there: {sorted(set(tools) - table)}")
        t.expect("the manual's chapter names no tool the server lacks", not {x for x in table if "_" in x} - set(tools), f"{sorted({x for x in table if '_' in x} - set(tools))}")
        used = set()
        for src in ("common/mod.rs", "mcp_smoke.rs", "mcp_build.rs"):
            with open(os.path.join(ROOT, "crates/studio/examples", src)) as f:
                used.update(re.findall(r'"([a-z_0-9]+)"', f.read()))
        rest = [x for x in tools if x not in used]
        t.note(f"{len(tools)} tools; {len(tools) - len(rest)} called by the examples, {len(rest)} not: {' '.join(rest)}")

        entity = {}
        e, txt = c.call("get_map", {"map": "village", "x": 30, "y": 18, "w": 10, "h": 10})
        m = re.search(r"E (\d+) Character", txt) or re.search(r"E (\d+) ", txt)
        entity["uid"] = int(m.group(1)) if m else 1
        png = os.path.join(ROOT, "example_project/icons/items/potion.png")
        calls = [  # tool, arguments, whether it must answer without an error
            ("redo", {"steps": 1}, False), ("get_object", {"map": "village", "uid": entity["uid"]}, True), ("edit_frames", {"texture": "fireball", "op": "nudge", "frame": 0, "dx": 1, "dy": 0}, True),
            ("texture_colors", {"texture": "fireball"}, True), ("list_defs", {"kind": "items"}, True), ("get_def", {"kind": "items", "id": "potion"}, True), ("def_template", {"kind": "items"}, True),
            ("fields", {"of": "zone"}, True), ("list_scripts", {}, True), ("read_script", {"file": "main.rhai", "from_line": 1, "to_line": 20}, True), ("scripting_api", {"filter": "give"}, True),
            ("events_reference", {}, True), ("find_usages", {"kind": "item", "id": "potion"}, True), ("encounter_difficulty", {"map": "forest", "zone": "rat_den"}, True),
            ("scale_encounter", {"map": "forest", "zone": "rat_den", "aim": "High", "apply": True}, True),
            ("add_trigger", {"map": "village", "owner": {"map": True}, "trigger": {"on": "MapEnter", "actions": [{"SetFlag": {"name": "walk", "value": True}}]}}, False),
            ("update_entity", {"map": "village", "uid": entity["uid"], "patch": {"name": "walker"}}, True), ("remove_entity", {"map": "village", "uid": entity["uid"]}, True),
            ("set_collision", {"map": "village", "rect": [2, 2, 2, 2], "value": "solid"}, True), ("clear_region", {"map": "village", "x": 2, "y": 2, "w": 3, "h": 3}, True),
            ("erase_objects", {"map": "village", "circles": [[10, 10, 3]]}, True), ("remove_zone", {"map": "village", "uid": 0}, False),
            ("create_map", {"name": "walk", "width": 20, "height": 15}, True), ("delete_map", {"map": "walk"}, True), ("delete_def", {"kind": "item", "id": "potion"}, False),
            ("write_asset", {"path": "icons/items/walk.png", "source": png}, True), ("rename_file", {"path": "icons/items/walk.png", "to": "icons/items/walk2.png"}, False),
            ("delete_file", {"path": "textures/fireball.png"}, False), ("edit_world_map", {"world": "emberbrook_region", "changes": [{"do": "place_add", "x": 100, "y": 100, "name": "Walk"}]}, True),
            ("model_info", {"model": "hero"}, True), ("model_sheet", {"model": "hero", "anims": ["idle"], "facings": ["down"]}, False), ("model_check", {"model": "hero"}, False),
            ("import_model", {"path": os.path.join(ROOT, "example_project/models/altar_3d.glb")}, False), ("fit_rig", {"model": "chicken", "template": "rig_bird"}, False),
            ("share_model_clips", {"model": "heroine", "from": "hero", "anims": ["attack_2h"]}, False), ("compact_models", {"files": ["models/altar_3d.glb"]}, True),
            ("kit_build", {"ids": ["no_such_piece"]}, False), ("art_settings", {}, True), ("generate_art", {"kind": "icon", "id": "walk_icon", "description": "a red bottle"}, False),
            ("generate_art", {"kind": "icon", "id": "walk_icon", "description": "a red bottle", "confirm_credits": 3}, True), ("art_jobs", {}, True), ("art_result", {"job": 1}, True),
            ("art_redo", {"job": 1, "picture": "picture", "confirm_credits": 3}, False), ("art_apply", {"job": 1, "id": "walk_icon"}, True),
            ("place_objects", {"map": "village", "prop": "barrel", "points": [[40, 30]]}, True),
        ]
        answers = {}
        for name, args, must in calls:
            try:
                err, txt = c.call(name, args)
            except Exception as ex:
                err, txt = True, repr(ex)
            first = " ".join(txt.split())[:220]
            answers.setdefault(name, []).append(("error: " if err else "") + first)
            t.expect(f"tool {name} answers" + ("" if must else " (may refuse, with words)"), bool(txt.strip()) and (not must or not err), f"{'error' if err else 'no words'}: {first}")
            if name in ("generate_art", "art_jobs", "art_redo"):
                time.sleep(3)
        with open(os.path.join(t.logs, "tool-answers.json"), "w") as f:
            json.dump(answers, f, indent=1)
        missed = [x for x in rest if x not in {n for n, _, _ in calls}]
        t.note(f"tools neither the examples nor this stage call: {' '.join(missed) or '-'}")
        err, txt = c.call("problems", {})
        t.note(f"problems after the tools: {' '.join(txt.split())[:300]}")
    finally:
        stop(p)
