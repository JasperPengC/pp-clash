"""Exercise build orchestration with compiler boundaries replaced by fixtures."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest

SCRIPTS = Path(__file__).resolve().parents[1]


@unittest.skipIf(os.name == "nt", "Android build uses POSIX Bash")
class AndroidBuildPreparationTests(unittest.TestCase):
    def test_missing_runtime_artifact_stops_before_source_compilers(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / 'scripts').mkdir()
            shutil.copy2(SCRIPTS / 'build-android.sh', root / 'scripts/build-android.sh')
            tools = root / 'tools'
            tools.mkdir()
            fixture = tools / 'fixture'
            fixture.write_text(f'#!{sys.executable}\n' + '''
import json, pathlib, sys
name = pathlib.Path(sys.argv[0]).name
with pathlib.Path('commands.jsonl').open('a') as log:
    log.write(json.dumps({'name':name,'args':sys.argv[1:]})+'\\n')
if name=='python3': sys.exit(1)
if name=='node' and 'android-runtime-artifact.cjs' in sys.argv[1]:
    sys.exit(17 if 'prepare' in sys.argv else 19)
sys.exit(91)
''')
            fixture.chmod(0o755)
            for command in ('node', 'python3', 'go', 'npm', 'gomobile'):
                (tools / command).symlink_to(fixture)
            env = dict(os.environ, PATH=f"{tools}{os.pathsep}{os.environ['PATH']}",
                       ANDROID_HOME=str(root / 'sdk'))
            result = subprocess.run(['bash', 'scripts/build-android.sh', 'debug'], cwd=root,
                                    env=env, text=True, capture_output=True, timeout=10)
            self.assertEqual(result.returncode, 17, result.stdout + result.stderr)
            rows = [json.loads(line) for line in (root / 'commands.jsonl').read_text().splitlines()]
            self.assertTrue(any('prepare' in row['args'] for row in rows))
            self.assertFalse(any(row['name'] in ('go', 'gomobile', 'npm') for row in rows))
            self.assertFalse(any('scripts/sub-store/build-android-runtime.cjs' in row['args'] for row in rows))

    def test_fresh_and_existing_projects_clean_outputs_before_tauri_build(self):
        for initialized, offloaded in ((False, False), (True, False), (True, True)):
            with self.subTest(initialized=initialized, offloaded=offloaded), tempfile.TemporaryDirectory() as tmp:
                root = Path(tmp)
                (root / "scripts").mkdir()
                shutil.copy2(SCRIPTS / "build-android.sh", root / "scripts/build-android.sh")
                if offloaded:
                    (root / ".cache").mkdir()
                    (root / "external-build-cache").mkdir()
                    (root / ".cache/android-build").symlink_to(root / "external-build-cache")
                project = root / "src-tauri/gen/android"
                (root / "src-tauri/android-core").mkdir(parents=True)
                (project / "app/build/outputs/apk").mkdir(parents=True)
                (project / "app/build/outputs/apk/stale.apk").write_bytes(b"stale output")
                (project / "app/src").mkdir()
                (project / "app/src/source.kt").write_text("source must survive")
                (project / "app/libs").mkdir()
                (project / "app/libs/mihomo.aar").write_bytes(b"core must survive")
                if initialized:
                    (project / "app/build.gradle.kts").touch()
                    (project / "tauri.settings.gradle").write_text("generated previously")
                # Gradle must evaluate settings even for :app:clean. The fresh
                # Tauri template references a file generated later by Cargo.
                gradlew = project / "gradlew"
                gradlew.write_text("#!/bin/sh\n"
                                   "test -f tauri.settings.gradle || exit 31\n"
                                   "rm -rf app/build\n")
                gradlew.chmod(0o755)
                tools = root / "tools"
                tools.mkdir()
                fixture = tools / "fixture"
                fixture.write_text(f"#!{sys.executable}\n" + '''
import json, os, pathlib, sys
name = pathlib.Path(sys.argv[0]).name
args = sys.argv[1:]
root = pathlib.Path(os.environ["PPCLASH_TEST_ROOT"])
trace = root / "commands.jsonl"
with trace.open("a") as log:
    log.write(json.dumps({"name": name, "args": args, "cwd": str(pathlib.Path.cwd()),
                          "GOFLAGS": os.environ.get("GOFLAGS"), "GOWORK": os.environ.get("GOWORK")}) + "\\n")
if name == "python3" and args[0] == "scripts/prepare-android-core.py":
    output = pathlib.Path(args[args.index("--output") + 1])
    (output / "core").mkdir(parents=True)
if name == "go" and args[:2] == ["list", "-m"]:
    print("v1.19.34")
if name == "npm":
    project = pathlib.Path("src-tauri/gen/android")
    if "init" in args:
        (project / "app/build.gradle.kts").touch()
    elif "build" in args:
        print(json.dumps({
            "clean": not (project / "app/build").exists(),
            "source": (project / "app/src/source.kt").read_text(),
            "core": (project / "app/libs/mihomo.aar").read_bytes().decode(),
            "args": args,
            "commands": [json.loads(line) for line in trace.read_text().splitlines()],
        }))
        sys.exit(42)  # Stop at the real compiler boundary.
''')
                fixture.chmod(0o755)
                for command in ("npm", "node", "go", "gomobile", "python3"):
                    (tools / command).symlink_to(fixture)
                env = dict(os.environ, LC_ALL="C", PATH=f"{tools}{os.pathsep}{os.environ['PATH']}",
                           ANDROID_HOME=str(root / "sdk"), PPCLASH_TEST_ROOT=str(root),
                           GOFLAGS="-modfile=/unrelated/go.mod", GOWORK="/unrelated/go.work")
                result = subprocess.run(["bash", "scripts/build-android.sh", "release"],
                                        cwd=root, env=env, capture_output=True, text=True)
                self.assertEqual(result.returncode, 42, result.stdout + result.stderr)
                observation = json.loads(result.stdout)
                self.assertTrue(observation["clean"], "Old APK output must not be reused")
                self.assertEqual(observation["source"], "source must survive")
                self.assertEqual(observation["core"], "core must survive")
                self.assertIn("--split-per-abi", observation["args"])
                self.assertNotIn("--debug", observation["args"])
                commands = observation["commands"]
                prepares = [command for command in commands if command["name"] == "python3"
                            and command["args"][0] == "scripts/prepare-android-core.py"]
                self.assertEqual(1, len(prepares), "Every build must snapshot the latest patched core")
                output = Path(prepares[0]["args"][prepares[0]["args"].index("--output") + 1])
                self.assertTrue(output.resolve().is_relative_to((root / ".cache").resolve()),
                                "Prepared sources must stay within the project's safe cache")
                native_commands = [command for command in commands
                                   if command["name"] == "gomobile" or
                                   (command["name"] == "go" and command["args"][0] in ("test", "list"))]
                self.assertEqual(3, len(native_commands))
                for command in native_commands:
                    self.assertEqual(str(output / "core"), command["cwd"])
                    self.assertEqual("", command["GOFLAGS"])
                    self.assertEqual("off", command["GOWORK"])
                bind = next(command for command in native_commands if command["name"] == "gomobile")
                self.assertIn("-ldflags=-s -w -X github.com/metacubex/mihomo/constant.Version=v1.19.34", bind["args"])


if __name__ == "__main__":
    unittest.main()
