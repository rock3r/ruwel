#!/usr/bin/env python3
"""Updates a real app from version 1 to 2 with a signed feed, and takes back a version 3 that crashes (#415).

  python3 tools/updater_smoke.py         needs a display. On Linux, `xvfb-run` is enough

It builds rune-intui/app/examples/updating.rs as three versions, and makes their packages and a feed with
a key of its own. A server on this computer gives them to the app. All is in one new folder in
the temporary folder of the system. It goes when all is good.
"""
import functools
import hashlib
import http.server
import json
import os
import pathlib
import platform
import shutil
import signal
import subprocess
import sys
import tempfile
import threading
import time

ROOT = pathlib.Path(__file__).resolve().parent.parent
WORKSPACE = ROOT / "rune-intui"
TARGET = pathlib.Path(os.environ.get("CARGO_TARGET_DIR", WORKSPACE / "target"))
MAC, WINDOWS = sys.platform == "darwin", sys.platform == "win32"
EXE = ".exe" if WINDOWS else ""
ARM = platform.machine().lower() in ("arm64", "aarch64")
ARCH = "aarch64" if ARM else "x86_64"
PACKAGE = f"macos-{ARCH}" if MAC else f"windows-{ARCH}" if WINDOWS else f"linux-{ARCH}-folder"
VERSIONS = {"1.0.0": {}, "2.0.0": {}, "3.0.0": {"UPDATING_CRASHES": "1"}}
PLIST = """<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict><key>CFBundleIdentifier</key><string>dev.ruwel.updating</string><key>CFBundleExecutable</key><string>updating</string>
<key>CFBundleName</key><string>Updating</string><key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>{0}</string><key>CFBundleVersion</key><string>{0}</string></dict></plist>
"""


def run(*command, **more):
    return subprocess.run([str(part) for part in command], check=True, **more)


class Test:
    def __init__(self, folder):
        self.folder, self.server = folder, folder / "server"
        self.data = folder / "data"
        self.server.mkdir()

    def build(self):
        env = {**os.environ, "UPDATING_FOLDER": str(self.data / "updater")}
        run("cargo", "build", "-q", "-p", "ruwel-update", cwd=WORKSPACE, env=env)
        run("cargo", "build", "-q", "-p", "rune-update", "--features", "packaging", "--bin", "rune-update-pack", cwd=ROOT / "vendor/rune",
            env={**env, "CARGO_TARGET_DIR": str(TARGET / "rune-cli")})
        for version, more in VERSIONS.items():
            run("cargo", "build", "-q", "-p", "ruwel-app", "--features", "self-update", "--example", "updating", cwd=WORKSPACE,
                env={**env, "UPDATING_VERSION": version, **more})
            self.pack(version, TARGET / f"debug/examples/updating{EXE}")

    def pack(self, version, program):
        """What a user has, and the same as the package of an update."""
        tree = self.folder / version / ("Updating.app" if MAC else "updating")
        place = tree / ("Contents/MacOS" if MAC else "" if WINDOWS else "bin")
        place.mkdir(parents=True)
        shutil.copy2(program, place / f"updating{EXE}")
        if not WINDOWS:
            run("strip", place / "updating", stderr=subprocess.DEVNULL)
        if MAC:
            (tree / "Contents/Info.plist").write_text(PLIST.format(version))
            run("codesign", "--force", "--sign", "-", tree, stderr=subprocess.DEVNULL)
        prefix = ["--root-prefix", tree.name] if MAC else []
        run(TARGET / f"rune-cli/debug/rune-update-pack{EXE}", "--app-dir", tree, "--out", self.server / f"{version}.tar.zst", "--target", PACKAGE,
            "--zstd-level", "3", *prefix, stdout=subprocess.DEVNULL)

    def feed(self, address, versions, broken=False, inside=None, end="tar.zst", kind=PACKAGE):
        self.address, self.number = address, getattr(self, "number", 0) + 1
        sign, key = TARGET / f"debug/ruwel-update{EXE}", self.folder / "test.key"
        if not key.exists():
            self.public = run(sign, "new-key", key, capture_output=True, text=True).stdout.split()[-1]
        releases = []
        for version in versions:
            package = self.server / f"{inside or version}.{end}"
            digest = hashlib.sha256(package.read_bytes() + (b"!" if broken else b"")).hexdigest()
            releases.append({"version": version, "date": "2026-12-30", "notes": "", "page": "https://notes.example/get",
                             "packages": {kind: {"url": f"{address}/{package.name}", "size": package.stat().st_size, "sha256": digest}}})
        plain = self.folder / "feed.json"
        plain.write_text(json.dumps({"app": "dev.ruwel.updating", "number": self.number, "expires": "9999-12-31", "releases": releases}))
        run(sign, "sign", key, plain, self.server / "updates", stdout=subprocess.DEVNULL)

    def appimage(self, version):
        """The program with a file system behind it, as in an AppImage. A real one starts with another program, which opens that."""
        tree, image, system = self.folder / version / "updating", self.server / f"{version}.AppImage", self.folder / "system"
        run("mksquashfs", tree, system, "-noappend", "-quiet", "-no-progress", stdout=subprocess.DEVNULL)
        image.write_bytes((tree / "bin/updating").read_bytes() + system.read_bytes())
        image.chmod(0o755)

    def install(self, version="1.0.0"):
        """The place of the app, after `version` was put there anew, with none of the updater's files."""
        for old in (self.data, self.folder / "apps"):
            # Windows keeps the files of a program for a moment after its end.
            for _ in range(50):
                shutil.rmtree(old, ignore_errors=True)
                if not old.exists():
                    break
                time.sleep(0.2)
        self.log = self.folder / "log"
        self.log.unlink(missing_ok=True)
        tree = self.folder / version / ("Updating.app" if MAC else "updating")
        place = self.folder / "apps" / tree.name
        if PACKAGE.startswith("linux"):
            place.parent.mkdir()
            # It also makes a link in `~/.local/bin`.
            (self.folder / "home").mkdir(exist_ok=True)
            run(tree / "bin/updating", "--install-linux", "--prefix", place, "--no-xdg", stdout=subprocess.DEVNULL, env={**os.environ, "HOME": str(self.folder / "home")})
        else:
            shutil.copytree(tree, place, symlinks=True)
        self.place = place
        if WINDOWS:
            # What the setup writes.
            receipt = {"app": "updating", "app_id": "dev.ruwel.updating", "artifact": "updating", "channel": "stable", "method": "direct", "root": str(place)}
            (place / "install.json").write_text(json.dumps(receipt))
        return place / ("Contents/MacOS/updating" if MAC else f"updating{EXE}" if WINDOWS else "bin/updating")

    def start(self, program, what="restart", **more):
        (self.folder / "settings").mkdir(exist_ok=True)
        with open(self.folder / "output", "a") as output:
            self.last = subprocess.Popen([program, f"{self.address}/updates", self.public, self.data / "settings", self.log, what], stdout=output, stderr=output, env={**os.environ, **more})
        return self.last

    def lines(self):
        return self.log.read_text().splitlines() if self.log.exists() else []

    def wait(self, line, count=1, seconds=60):
        end = time.monotonic() + seconds
        while sum(line in one for one in self.lines()) < count:
            if time.monotonic() > end:
                output = (self.folder / "output").read_text()[-3000:]
                raise SystemExit(f"FAILED: no {line!r}, and the last app that the test started {'runs' if self.last.poll() is None else 'ended'}\n" + "\n".join(self.lines()) + f"\n--- output\n{output}")
            time.sleep(0.05)

    def wait_for_2(self):
        """The updater must see the window of version 2 before the test ends it. Otherwise it puts version 1 back, as it should."""
        self.wait("2.0.0 start")
        time.sleep(4)

    def stop(self, program):
        """Ends the copies of the app that this test started: nothing else runs from its folder."""
        if WINDOWS:
            subprocess.run(["powershell", "-NoProfile", "-c", f"Get-Process updating -ErrorAction 0 | Where-Object Path -eq '{program}' | Stop-Process -Force"])
        else:
            subprocess.run(["pkill", "-f", f"^{program} "])
        time.sleep(0.5)

    def version(self, program):
        return run(program, "--version", capture_output=True, text=True).stdout.split()[1]


def check(what, good):
    print(("ok      " if good else "FAILED  ") + what, flush=True)
    if not good:
        raise SystemExit(1)


def main():
    began = time.monotonic()
    # Not in the checkout: the updater refuses an app in a folder that other users can change.
    folder = pathlib.Path(tempfile.mkdtemp(prefix="updater-")).resolve()
    test = Test(folder)
    program = None
    handler = functools.partial(type("Quiet", (http.server.SimpleHTTPRequestHandler,), {"log_message": lambda *_: None}), directory=str(test.server))
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), handler)
    # The app that stops a download closes the connection.
    server.handle_error = lambda *_: None
    threading.Thread(target=server.serve_forever, daemon=True).start()
    address = f"http://127.0.0.1:{server.server_port}"
    try:
        test.build()
        print(f"built in {time.monotonic() - began:.0f} s", flush=True)

        test.feed(address, ["2.0.0"])
        program = test.install()
        test.start(program)
        test.wait_for_2()
        check("version 1 becomes version 2, and it starts", test.version(program) == "2.0.0" and "1.0.0 quits" in test.lines())
        check("version 2 starts once", test.lines().count("2.0.0 start") == 1)
        check("version 2 can update itself too", MAC or (test.place / "install.json").exists())
        test.stop(program)

        program = test.install()
        test.start(program, UPDATING_SLOW="1")
        # Only the first copy that makes its updater can install.
        test.wait("1.0.0 made its updater")
        other = test.start(program, "idle")
        test.wait_for_2()
        check("another copy of the app that runs goes on", test.version(program) == "2.0.0" and other.poll() is None)
        other.kill()
        test.stop(program)

        program = test.install()
        other = test.start(program, "idle", UPDATING_SLOW="1")
        test.wait("1.0.0 made its updater")
        test.start(program)
        test.wait("1.0.0 Failed")
        check("only the first copy installs", test.version(program) == "1.0.0" and other.poll() is None)
        print("        " + test.lines()[-1])
        test.stop(program)

        program = test.install()
        test.start(program, "refuse")
        test.wait("refuses")
        test.wait("1.0.0 Ready", 2)
        time.sleep(2)
        check("an app that says no goes on, and the version stays ready", test.version(program) == "1.0.0")
        test.stop(program)

        program = test.install()
        app = test.start(program, "regret")
        test.wait("says yes")
        # It quits by itself two seconds later.
        time.sleep(1)
        check("the app stays open when the user stops the update during the question", app.poll() is None and "1.0.0 quits" not in test.lines())
        test.wait("1.0.0 quits")
        app.wait(30)
        time.sleep(3)
        check("a version that the user stops during the question doesn't start", test.version(program) == "1.0.0" and not any("2.0.0" in line for line in test.lines()))

        program = test.install()
        test.start(program, "stop")
        test.wait_for_2()
        check("a download that the user stopped can start again", "1.0.0 stops" in test.lines())
        test.stop(program)

        program = test.install()
        app = test.start(program, UPDATING_DEAF="1")
        test.wait("1.0.0 Failed")
        check("an app whose updater doesn't start stays open", test.version(program) == "1.0.0" and app.poll() is None and "1.0.0 quits" not in test.lines())
        print("        " + test.lines()[-1])
        test.wait("1.0.0 quits")
        app.wait(30)
        check("the user can still quit it", True)
        test.stop(program)

        test.feed(address, ["2.0.0"], broken=True)
        program = test.install()
        test.start(program)
        test.wait("1.0.0 Failed(\"the download is damaged")
        check("a package with another SHA-256 is refused", test.version(program) == "1.0.0")
        print("        " + test.lines()[-1])
        test.stop(program)

        test.feed(address, ["4.0.0"], inside="2.0.0")
        program = test.install()
        test.start(program)
        test.wait("1.0.0 Failed")
        check("a package with another version than the feed says is refused", test.version(program) == "1.0.0")
        print("        " + test.lines()[-1])
        test.stop(program)

        test.feed(address, ["3.0.0"])
        program = test.install()
        test.start(program)
        test.wait("3.0.0 start")
        test.wait("1.0.0 start", 2)
        test.wait("Reverted")
        check("a version that crashes goes, and version 1 is back", test.version(program) == "1.0.0")
        test.stop(program)

        before = test.lines().count("1.0.0 start")
        test.log.unlink()
        test.start(program)
        test.wait("1.0.0 start")
        time.sleep(3)
        check("the next start doesn't say it again", not any("Reverted" in line for line in test.lines()) and before == 2)
        test.stop(program)

        if shutil.which("mksquashfs") and PACKAGE.startswith("linux"):
            for version in ("1.0.0", "2.0.0"):
                test.appimage(version)
            test.feed(address, ["2.0.0"], end="AppImage", kind=f"linux-{ARCH}-appimage")
            test.install()
            program = folder / "apps/Updating.AppImage"
            shutil.copy2(test.server / "1.0.0.AppImage", program)
            test.start(program, APPIMAGE=str(program))
            test.wait_for_2()
            check("an AppImage becomes the new one", program.read_bytes() == (test.server / "2.0.0.AppImage").read_bytes())
            test.stop(program)

        victim, planted = folder / "victim", folder / "planted"
        for one in (victim, planted):
            one.mkdir()
            (one / "file").write_text(one.name)
        program = test.install()
        code = subprocess.run([program, "--apply-update", "--wait", "0", "--dest", victim, "--staged", planted, "--exe-rel", "file", "--updates", test.data / "updater",
                               "--version", "9.0.0", "--ready-dir", planted, "--relaunch"], capture_output=True).returncode
        check("another program can't use the app to replace a folder", code == 2 and (victim / "file").read_text() == "victim" and planted.exists())
        if WINDOWS:
            code = subprocess.run([program, "--install-windows", "--quiet", "--no-launch", "--payload", test.server / "2.0.0.tar.zst"], capture_output=True).returncode
            check("another program can't use the setup to install its package", code == 2 and test.version(program) == "1.0.0")
    finally:
        server.shutdown()
        if program:
            test.stop(program)
    shutil.rmtree(folder)
    print(f"all good, {time.monotonic() - began:.0f} s")


if __name__ == "__main__":
    signal.signal(signal.SIGTERM, lambda *_: sys.exit(1))
    main()
