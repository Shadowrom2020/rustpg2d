"""The Publishing page: its checks, the Linux kinds built into WORK (folder, zip, Flatpak; the
AppImage needs a download, which is blocked here: the page must say so), Windows and macOS only
offered or refused, and the exported game started once.

Needs `cargo build --release -p rustpg-game`."""
import os, shutil, signal, subprocess, zipfile

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))


def stage(t):
    if not t.expect("a release game to export", os.path.exists(os.path.join(ROOT, "target/release/rustpg-game")), "cargo build --release -p rustpg-game first"):
        return
    project, out = t.example(), t.fresh("out")
    os.makedirs(out)
    # (No network: the AppImage runtime cannot be fetched.)
    dead = "http://127.0.0.1:9"
    t.extra_env = {"https_proxy": dead, "HTTPS_PROXY": dead, "http_proxy": dead}

    s = t.editor(project, "publish")
    s.check("the Publishing page", ["tab publish", "wait 2", "status"], has="[publish]")
    s.shot("publishing", 1.0)
    s.check("name and folder", ["publish name Walk Game", f"publish out {out}", "publish linux on", "publish zip on", "publish windows off", "publish macos off", "publish appimage off", "publish flatpak off", "publish pack on", "wait 1", "publish check"], has="writes: Linux", hasnt="stop:")
    s.check("an empty name stops it", ["publish name ", "wait 0.8", "publish check"], has="stop:")
    s.do("publish name Walk Game")
    s.check("Windows: offered or refused with words", ["publish windows on", "wait 1.5", "publish check", "labels Windows"], has="Windows")
    s.shot("windows-on", 0.8)
    s.check("macOS: offered or refused with words", ["publish windows off", "publish macos on", "wait 1.5", "publish check", "labels macOS"], has="macOS")
    s.shot("macos-on", 0.8)
    s.do("publish macos off")
    s.check("an icon set and taken back", [f"publish icon {os.path.join(ROOT, 'example_project/icons/items/potion.png')}", "wait 1", "status", "publish icon -", "wait 0.5", "status"], has="icon=")
    s.check("export Linux folder and zip", ["publish go", "publish wait", "wait 2", "status"], has="result=done")
    s.shot("exported", 1.0)
    s.run()

    made = sorted(os.listdir(out))
    t.note(f"made: {made}")
    folder = next((os.path.join(out, f) for f in made if os.path.isdir(os.path.join(out, f))), None)
    archive = next((os.path.join(out, f) for f in made if f.endswith(".zip")), None)
    t.expect("the Linux folder", folder is not None and os.path.exists(os.path.join(folder, "data.pack")), f"{made}")
    t.expect("the zip", archive is not None and zipfile.ZipFile(archive).testzip() is None and any(n.endswith("data.pack") for n in zipfile.ZipFile(archive).namelist()), f"{made}")

    # ---- the exported game: title, a map, quit
    if folder:
        games = [f for f in os.listdir(folder) if os.access(os.path.join(folder, f), os.X_OK) and os.path.isfile(os.path.join(folder, f))]
        if t.expect("an executable in the folder", len(games) == 1, f"{games}"):
            env = t.work.env("game")
            title, inside = os.path.join(t.pictures, "game-title.png"), os.path.join(t.pictures, "game-map.png")
            for name, args, words in (("title", [], f"wait 3; status; shot {title}; quit"), ("a map", ["--no-title", "--map", "village"], f"wait 3; status; shot {inside}; quit")):
                env["RUSTPG_AUTOPLAY"] = words
                log = os.path.join(t.logs, f"game-{name.replace(' ', '-')}.log")
                with open(log, "w") as f:
                    p = subprocess.Popen([os.path.join(folder, games[0]), *args], env=env, stdout=f, stderr=subprocess.STDOUT, cwd=t.work.path, start_new_session=True)
                    try:
                        code = p.wait(120)
                    except subprocess.TimeoutExpired:
                        os.killpg(p.pid, signal.SIGKILL)
                        code = "timeout"
                with open(log, errors="replace") as f:
                    said = f.read()
                t.expect(f"the exported game: {name}, quit", code == 0 and "[autoplay]" in said and "panicked" not in said, f"exit {code} ({log})")
                t.expect(f"the exported game: {name}, its picture", os.path.exists(title if name == "title" else inside), log)

    # ---- the packages
    a = t.editor(t.example("appimage"), "appimage")
    a.do("tab publish", "wait 1", "publish name Walk Game", f"publish out {t.fresh('out-appimage')}", "publish linux on", "publish zip off", "publish windows off", "publish macos off", "publish flatpak off", "publish appimage on", "wait 1")
    a.check("AppImage without its runtime: said why", ["publish check", "publish go", "publish wait", "wait 2", "status", "toasts"], match=r"could not download the AppImage runtime|result=done")
    a.shot("appimage", 1.0)
    a.check("an export whose AppImage failed is not said to be done", "status", has="result=failed", known="E16")
    a.run()

    if shutil.which("flatpak"):
        flat = t.fresh("out-flatpak")
        f = t.editor(t.example("flatpak"), "flatpak", timeout=600)
        f.do("tab publish", "wait 1", "publish name Walk Game", f"publish out {flat}", "publish linux on", "publish zip off", "publish windows off", "publish macos off", "publish appimage off", "publish flatpak on", "wait 1")
        f.check("Flatpak bundle built or refused with words", ["publish check", "publish go", "publish wait", "wait 2", "status", "toasts"], match=r"result=(done|failed)")
        f.shot("flatpak", 1.0)
        f.run()
        bundles = [x for x in os.listdir(flat)] if os.path.isdir(flat) else []
        t.note(f"flatpak export made: {bundles}")
        t.expect("the Flatpak bundle file", any(x.endswith(".flatpak") for x in bundles), f"{bundles} (see {t.logs}/flatpak.log)")

    c = t.editor(t.example("cancel"), "cancel")
    stopped = t.fresh("out-cancel")
    c.do("tab publish", "wait 1", "publish name Walk Game", f"publish out {stopped}", "publish linux on", "publish zip on", "publish windows off", "publish macos off", "publish appimage off", "publish flatpak off", "wait 1")
    c.check("cancel an export", ["publish go", "publish cancel", "publish wait", "wait 2", "status"], match=r"result=(cancelled|done)")
    c.run()
