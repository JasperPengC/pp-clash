"""Run the real shell orchestration and preparation-state checker offline."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest

SCRIPTS = Path(__file__).resolve().parents[1]
NODE = shutil.which("node")


@unittest.skipIf(os.name == "nt", "POSIX Android build orchestration")
class AndroidBuildCredentialIsolationTests(unittest.TestCase):
    def setUp(self):
        self.work = tempfile.TemporaryDirectory()
        self.addCleanup(self.work.cleanup)
        self.root = Path(self.work.name)
        (self.root / "scripts").mkdir()
        shutil.copy2(SCRIPTS / "build-android.sh", self.root / "scripts/build-android.sh")
        state = SCRIPTS / "check-android-build-state.mjs"
        if state.exists():
            shutil.copy2(state, self.root / "scripts" / state.name)
        for name in ["package.json", "package-lock.json", "scripts/configure-android.mjs",
                     "scripts/check-android-signing.mjs", "scripts/resources.lock.json",
                     "scripts/prepare-android-core.py", "scripts/prepare-android-geodata.py",
                     "scripts/android-core-patches/source-lock.json",
                     "scripts/sub-store/runtime-lock.json", "scripts/sub-store/android-runtime-artifacts-lock.json",
                     "src-tauri/android-core/go.mod", "src-tauri/resources/sub-store/manifest.json"]:
            target = self.root / name
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_text('{}\n')
        tools = self.root / "tools"
        tools.mkdir()
        fixture = tools / "fixture"
        fixture.write_text(f"#!{sys.executable}\n" + '''
import json, os, pathlib, shutil, sys
name = pathlib.Path(sys.argv[0]).name
args = sys.argv[1:]
root = pathlib.Path(os.environ['PPCLASH_TEST_ROOT'])
if name == 'node' and args[0] == 'scripts/check-android-build-state.mjs':
    os.execv(os.environ['REAL_NODE'], [os.environ['REAL_NODE'], *args])
with (root / 'commands.jsonl').open('a') as log:
    secrets = sorted(key for key in os.environ if key.startswith('PPCLASH_ANDROID_') or key == 'KEYSTORE_BASE64')
    log.write(json.dumps({'name':name, 'args':args, 'secrets':secrets})+'\\n')
if name == 'python3' and args[0] == 'scripts/prepare-android-core.py':
    output = pathlib.Path(args[args.index('--output')+1])
    (output/'core').mkdir(parents=True, exist_ok=True)
if name == 'python3' and args[0] == 'scripts/prepare-android-geodata.py':
    (root/'src-tauri/android-core/geodata.zip').write_bytes(b'fixture dataset')
if name == 'go' and args[0] == 'install':
    for binary in ['gomobile','gobind']:
        target = pathlib.Path(os.environ['GOBIN'])/binary
        shutil.copy2(root/'tools/fixture', target)
if name == 'go' and args[:2] == ['list','-m']:
    print('v1.19.34')
if name == 'gomobile' and '-o' in args:
    pathlib.Path(args[args.index('-o')+1]).write_bytes(b'prepared AAR')
if name == 'npm' and 'init' in args:
    project = root/'src-tauri/gen/android/app'
    project.mkdir(parents=True)
    (project/'build.gradle.kts').write_text('prepared gradle')
if name == 'npm' and 'build' in args:
    sys.exit(42)
''')
        fixture.chmod(0o755)
        for command in ["node", "python3", "go", "npm", "gomobile"]:
            (tools / command).symlink_to(fixture)
        self.env = dict(os.environ, PATH=f"{tools}:{os.environ['PATH']}", ANDROID_HOME=str(self.root / "sdk"),
                        PPCLASH_TEST_ROOT=str(self.root), REAL_NODE=NODE)
        for name in list(self.env):
            if name.startswith("PPCLASH_ANDROID_") or name == "KEYSTORE_BASE64":
                del self.env[name]

    def run_build(self, phase, **credentials):
        return subprocess.run(["bash", "scripts/build-android.sh", "release", phase], cwd=self.root,
                              env=dict(self.env, **credentials), capture_output=True, text=True, timeout=15)

    def commands(self):
        path = self.root / "commands.jsonl"
        return [json.loads(line) for line in path.read_text().splitlines()] if path.exists() else []

    def test_skip_prepare_rejects_absent_state_before_any_compiler_or_signing_check(self):
        result = self.run_build("--skip-prepare", PPCLASH_ANDROID_STORE_PASSWORD="credential-fixture")
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("preparation", result.stderr.lower())
        self.assertEqual(self.commands(), [])

    def test_prepare_never_passes_credentials_to_dependencies_and_stops_before_final_build(self):
        result = self.run_build("--prepare", PPCLASH_ANDROID_STORE_PASSWORD="credential-fixture",
                                KEYSTORE_BASE64="keystore-fixture")
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        commands = self.commands()
        self.assertTrue(any(row["name"] == "go" and row["args"][0] == "install" for row in commands))
        self.assertFalse(any(row["secrets"] for row in commands))
        self.assertFalse(any(row["name"] == "npm" and "build" in row["args"] for row in commands))
        self.assertTrue((self.root / ".cache/android-build/prepared.json").exists())

    def test_final_build_verifies_state_without_reinstalling_or_downloading(self):
        prepared = self.run_build("--prepare")
        self.assertEqual(prepared.returncode, 0, prepared.stderr)
        (self.root / "commands.jsonl").unlink()
        result = self.run_build("--skip-prepare", PPCLASH_ANDROID_STORE_PASSWORD="credential-fixture")
        self.assertEqual(result.returncode, 42, result.stdout + result.stderr)
        rows = self.commands()
        self.assertTrue(any(row["name"] == "npm" and "build" in row["args"] for row in rows))
        self.assertFalse(any(row["name"] in ["go", "gomobile", "python3"] for row in rows))
        self.assertFalse(any("prepare" in row["args"] or "init" in row["args"] for row in rows))

    def test_prepare_again_removes_generated_tauri_links_before_sealing(self):
        prepared = self.run_build("--prepare")
        self.assertEqual(prepared.returncode, 0, prepared.stderr)
        built_library = self.root / "src-tauri/target/previous.so"
        built_library.parent.mkdir(parents=True)
        built_library.write_bytes(b"previous Tauri build")
        generated = self.root / "src-tauri/gen/android/app/src/main/jniLibs"
        for abi, target in [("arm64-v8a", built_library), ("x86_64", built_library.with_name("missing.so"))]:
            abi_dir = generated / abi
            abi_dir.mkdir(parents=True)
            (abi_dir / "libppclash_lib.so").symlink_to(target)
            (abi_dir / "libppclash_node.so").write_bytes(b"prepared Node runtime")

        repeated = self.run_build("--prepare")
        self.assertEqual(repeated.returncode, 0, repeated.stdout + repeated.stderr)
        self.assertEqual(built_library.read_bytes(), b"previous Tauri build")
        for abi in ["arm64-v8a", "x86_64"]:
            self.assertFalse((generated / abi / "libppclash_lib.so").is_symlink())
            self.assertEqual((generated / abi / "libppclash_node.so").read_bytes(), b"prepared Node runtime")

    def test_final_build_rejects_changed_inputs_or_prepared_outputs(self):
        prepared = self.run_build("--prepare")
        self.assertEqual(prepared.returncode, 0, prepared.stderr)
        for name in ["src-tauri/android-core/go.mod", ".cache/android-build/mihomo.aar",
                     "src-tauri/gen/android/app/build.gradle.kts"]:
            with self.subTest(name=name):
                target = self.root / name
                original = target.read_bytes()
                target.write_bytes(b"tampered")
                (self.root / "commands.jsonl").unlink(missing_ok=True)
                result = self.run_build("--skip-prepare")
                self.assertNotEqual(result.returncode, 0)
                self.assertIn("preparation", result.stderr.lower())
                self.assertFalse(self.commands())
                target.write_bytes(original)

    def test_final_build_rejects_a_different_android_toolchain_location(self):
        prepared = self.run_build("--prepare")
        self.assertEqual(prepared.returncode, 0, prepared.stderr)
        (self.root / "commands.jsonl").unlink()
        result = self.run_build("--skip-prepare", ANDROID_HOME=str(self.root / "other-sdk"))
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("preparation", result.stderr.lower())
        self.assertFalse(self.commands())


if __name__ == "__main__":
    unittest.main()
