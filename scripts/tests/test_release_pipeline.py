"""离线执行发布门禁和安装包命名入口，不调用 GitHub 或实际编译。"""
import hashlib
import io
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tarfile
import tempfile
import unittest
import zipfile

SCRIPTS = Path(__file__).resolve().parents[1]
PACKAGES = [
    "PP_Clash-0.2.1-macos-x86_64.dmg",
    "PP_Clash-0.2.1-macos-aarch64.dmg",
    "PP_Clash-0.2.1-windows-amd64-setup.exe",
    "PP_Clash-0.2.1-windows-arm64-setup.exe",
    "PP_Clash-0.2.1-linux-amd64.deb",
    "PP_Clash-0.2.1-linux-amd64.rpm",
    "PP_Clash-0.2.1-linux-amd64.AppImage",
    "PP_Clash-0.2.1-linux-arm64.deb",
    "PP_Clash-0.2.1-linux-arm64.rpm",
    "PP_Clash-0.2.1-linux-arm64.AppImage",
]


class ReleaseGateTests(unittest.TestCase):
    def run_gate(self, *args):
        return subprocess.run([sys.executable, str(SCRIPTS / "validate-release.py"),
                               *args], capture_output=True, text=True)

    def source_fixture(self, root, bad_license=False, extra_license=False, commit=None, forged_license=False):
        """Write a tiny independent source/notice delivery, using no builder mocks."""
        prefix = 'PP_Clash-0.2.1'
        payloads = {'application/LICENSE': b'license fixture\n',
                    'application/package.json': b'{"version":"0.2.1"}\n'}
        metadata = {'schema': 1, 'version': '0.2.1', 'sourceCommit': 'a' * 40,
                    'components': [{'name': 'application', 'version': '0.2.1'}],
                    'entries': [{'path': name, 'type': 'file', 'mode': 0o644,
                                 'bytes': len(data), 'sha256': hashlib.sha256(data).hexdigest()}
                                for name, data in sorted(payloads.items())]}
        archive = root / f'{prefix}-corresponding-source.tar.gz'
        with tarfile.open(archive, 'w:gz') as tar:
            for name, data in {**payloads, 'SOURCE-MANIFEST.json': json.dumps(metadata).encode()}.items():
                item = tarfile.TarInfo(name); item.mode = 0o644; item.size = len(data)
                tar.addfile(item, io.BytesIO(data))
        metadata['archiveSha256'] = hashlib.sha256(archive.read_bytes()).hexdigest()
        metadata['archiveBytes'] = archive.stat().st_size
        (root / f'{prefix}-source-manifest.json').write_text(json.dumps(metadata))
        license_data = b'license fixture\n'
        license_manifest = {'schema': 1, 'version': '0.2.1', 'sourceCommit': commit or 'a' * 40,
                            'entries': [{'path': 'application/LICENSE', 'bytes': len(license_data),
                                         'sha256': hashlib.sha256(license_data).hexdigest()}]}
        if forged_license:
            license_data = b'rewritten without source agreement\n'
            license_manifest['entries'][0].update(bytes=len(license_data), sha256=hashlib.sha256(license_data).hexdigest())
        with zipfile.ZipFile(root / f'{prefix}-licenses.zip', 'w') as bundle:
            bundle.writestr('application/LICENSE', b'bad' if bad_license else license_data)
            bundle.writestr('LICENSES-MANIFEST.json', json.dumps(license_manifest))
            if extra_license:
                bundle.writestr('../escape', b'not in manifest')

    def test_only_a_matching_version_tag_can_publish(self):
        for ref, publish, success in [
            ("refs/heads/main", "false", True),
            ("refs/tags/v0.2.1", "false", True),
            ("refs/tags/v0.2.1", "true", True),
            ("refs/heads/main", "true", False),
            ("refs/tags/v0.2.0", "false", False),
            ("refs/tags/v0.2.0", "true", False),
        ]:
            with self.subTest(ref=ref, publish=publish):
                result = self.run_gate("ref", "--version", "0.2.1", "--ref", ref,
                                       "--publish", publish)
                self.assertEqual(result.returncode == 0, success, result.stderr)

    def test_source_delivery_cannot_be_omitted_from_source_required_release(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            for name in PACKAGES:
                (root / name).write_bytes(b'release fixture')
            result = self.run_gate('files', '--version', '0.2.1', '--directory', tmp, '--source')
            self.assertNotEqual(result.returncode, 0)
            self.assertIn('corresponding-source.tar.gz', result.stderr)
            self.assertFalse((root / 'SHA256SUMS').exists())

    def test_fake_source_delivery_is_rejected_before_checksums_are_created(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            for name in PACKAGES + ['PP_Clash-0.2.1-corresponding-source.tar.gz',
                                    'PP_Clash-0.2.1-source-manifest.json', 'PP_Clash-0.2.1-licenses.zip']:
                (root / name).write_bytes(b'not verified source')
            result = self.run_gate('files', '--version', '0.2.1', '--directory', tmp, '--source')
            self.assertNotEqual(result.returncode, 0)
            self.assertNotIn('unrecognized arguments', result.stderr)
            self.assertFalse((root / 'SHA256SUMS').exists())

    def test_complete_source_delivery_is_verified_and_included_in_checksums(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            for index, name in enumerate(PACKAGES):
                nested = root / f'runner-{index}' / name
                nested.parent.mkdir(); nested.write_bytes(b'release fixture')
            self.source_fixture(root)
            result = self.run_gate('files', '--version', '0.2.1', '--directory', tmp, '--source')
            self.assertEqual(result.returncode, 0, result.stderr)
            lines = (root / 'SHA256SUMS').read_text().splitlines()
            self.assertEqual(len(lines), 13)
            for line in lines:
                digest, name = line.split('  ')
                self.assertEqual(digest, hashlib.sha256((root / name).read_bytes()).hexdigest())
            result = self.run_gate('files', '--version', '0.2.1', '--directory', tmp,
                                   '--source', '--verify-checksums')
            self.assertEqual(result.returncode, 0, result.stderr)

    def test_changed_unsafe_or_mismatched_license_stops_before_mutating_release(self):
        for args in [{'bad_license': True}, {'extra_license': True}, {'commit': 'b' * 40}, {'forged_license': True}]:
            with self.subTest(args=args), tempfile.TemporaryDirectory() as tmp:
                root = Path(tmp)
                for name in PACKAGES:
                    nested = root / 'runner' / name
                    nested.parent.mkdir(exist_ok=True); nested.write_bytes(b'release fixture')
                self.source_fixture(root, **args)
                result = self.run_gate('files', '--version', '0.2.1', '--directory', tmp, '--source')
                self.assertNotEqual(result.returncode, 0)
                self.assertIn('许可', result.stderr)
                self.assertFalse((root / 'SHA256SUMS').exists())
                self.assertTrue((root / 'runner' / PACKAGES[0]).is_file())

    def test_same_version_source_from_another_commit_is_rejected(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            for name in PACKAGES:
                (root / name).write_bytes(b'release fixture')
            self.source_fixture(root)
            result = self.run_gate('files', '--version', '0.2.1', '--directory', tmp,
                                   '--source', '--source-commit', 'b' * 40)
            self.assertNotEqual(result.returncode, 0)
            self.assertIn('源提交不一致', result.stderr)
            self.assertFalse((root / 'SHA256SUMS').exists())
            result = self.run_gate('files', '--version', '0.2.1', '--directory', tmp,
                                   '--source', '--source-commit', 'a' * 40)
            self.assertEqual(result.returncode, 0, result.stderr)

    def test_complete_package_set_generates_correct_checksums(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            for name in PACKAGES:
                (root / name).write_bytes(b"release fixture")
            result = self.run_gate("files", "--version", "0.2.1", "--directory", tmp)
            self.assertEqual(result.returncode, 0, result.stderr)
            lines = (root / "SHA256SUMS").read_text().splitlines()
            self.assertEqual(len(lines), 10)
            for line in lines:
                digest, name = line.split("  ")
                self.assertEqual(digest, hashlib.sha256((root / name).read_bytes()).hexdigest())
            # 重跑门禁允许已存在的校验文件。
            self.assertEqual(self.run_gate("files", "--version", "0.2.1",
                                          "--directory", tmp).returncode, 0)

    def test_android_release_requires_both_abis_and_bundle(self):
        android = ["ppclash-android-arm64-v8a-v0.2.1.apk",
                   "ppclash-android-x86_64-v0.2.1.apk", "ppclash-android-v0.2.1.aab"]
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            for name in PACKAGES + android:
                (root / name).write_bytes(b"release fixture")
            result = self.run_gate("files", "--version", "0.2.1", "--directory", tmp, "--android")
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertEqual(len((root / "SHA256SUMS").read_text().splitlines()), 13)
            (root / android[1]).unlink()
            result = self.run_gate("files", "--version", "0.2.1", "--directory", tmp, "--android", "--verify-checksums")
            self.assertNotEqual(result.returncode, 0)
            self.assertIn(android[1], result.stderr)

    def test_complete_package_set_from_nested_workflow_artifacts_is_flattened(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            for index, name in enumerate(PACKAGES):
                nested = root / f"runner-{index}" / "release" / "bundle"
                nested.mkdir(parents=True)
                (nested / name).write_bytes(b"release fixture")
            result = self.run_gate("files", "--version", "0.2.1", "--directory", tmp)
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertEqual({path.name for path in root.iterdir()}, set(PACKAGES) | {"SHA256SUMS"})
            self.assertEqual(len((root / "SHA256SUMS").read_text().splitlines()), 10)

    def test_duplicate_nested_package_names_are_rejected(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            for name in PACKAGES:
                (root / name).write_bytes(b"release fixture")
            duplicate = root / "nested" / PACKAGES[0]
            duplicate.parent.mkdir()
            duplicate.write_bytes(b"duplicate package")
            result = self.run_gate("files", "--version", "0.2.1", "--directory", tmp)
            self.assertNotEqual(result.returncode, 0)
            self.assertIn("重复", result.stderr)

    def test_changed_package_or_manifest_is_rejected_without_overwriting_checksums(self):
        for changed in ["package", "manifest"]:
            with self.subTest(changed=changed), tempfile.TemporaryDirectory() as tmp:
                root = Path(tmp)
                for name in PACKAGES:
                    (root / name).write_bytes(b"release fixture")
                result = self.run_gate("files", "--version", "0.2.1", "--directory", tmp)
                self.assertEqual(result.returncode, 0, result.stderr)
                manifest = root / "SHA256SUMS"
                if changed == "package":
                    (root / PACKAGES[0]).write_bytes(b"changed after verification")
                else:
                    manifest.write_bytes(b"invalid checksum manifest\n")
                original = manifest.read_bytes()
                result = self.run_gate("files", "--version", "0.2.1", "--directory", tmp)
                self.assertNotEqual(result.returncode, 0)
                self.assertIn("SHA256SUMS", result.stderr)
                self.assertEqual(manifest.read_bytes(), original)

    def test_publish_requires_an_existing_checksum_manifest(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            for name in PACKAGES:
                (root / name).write_bytes(b"release fixture")
            result = self.run_gate("files", "--version", "0.2.1", "--directory", tmp,
                                   "--verify-checksums")
            self.assertNotEqual(result.returncode, 0)
            self.assertIn("缺少 SHA256SUMS", result.stderr)
            self.assertFalse((root / "SHA256SUMS").exists())

    def test_publish_verifies_nested_packages_against_existing_manifest(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            lines = []
            for index, name in enumerate(sorted(PACKAGES)):
                nested = root / f"runner-{index}" / "bundle" / name
                nested.parent.mkdir(parents=True)
                payload = name.encode()
                nested.write_bytes(payload)
                lines.append(f"{hashlib.sha256(payload).hexdigest()}  {name}\n")
            manifest = root / "SHA256SUMS"
            manifest.write_bytes("".join(lines).encode())
            original = manifest.read_bytes()
            result = self.run_gate("files", "--version", "0.2.1", "--directory", tmp,
                                   "--verify-checksums")
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertEqual(manifest.read_bytes(), original)
            self.assertEqual({path.name for path in root.iterdir()}, set(PACKAGES) | {"SHA256SUMS"})

    def test_missing_wrong_version_architecture_or_empty_package_is_rejected(self):
        for replacement in [None, "PP_Clash-0.2.0-windows-arm64-setup.exe",
                            "PP_Clash-0.2.1-windows-x86-setup.exe", "empty"]:
            with self.subTest(replacement=replacement), tempfile.TemporaryDirectory() as tmp:
                root = Path(tmp)
                for name in PACKAGES:
                    (root / name).write_bytes(b"release fixture")
                path = root / PACKAGES[3]
                if replacement == "empty":
                    path.write_bytes(b"")
                else:
                    path.unlink()
                    if replacement:
                        (root / replacement).write_bytes(b"unexpected package")
                result = self.run_gate("files", "--version", "0.2.1", "--directory", tmp)
                self.assertNotEqual(result.returncode, 0)
                self.assertFalse((root / "SHA256SUMS").exists())


@unittest.skipIf(os.name == "nt", "POSIX Bash fixture")
class InstallerNamingTests(unittest.TestCase):
    def test_multiple_candidates_fail_without_moving_any_file(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / "scripts").mkdir()
            shutil.copy2(SCRIPTS / "ci.sh", root / "scripts/ci.sh")
            (root / "package.json").write_text('{"version":"0.2.1"}')
            directory = root / "src-tauri/target/x86_64-pc-windows-msvc/release/bundle/nsis"
            directory.mkdir(parents=True)
            for name in ["previous.exe", "latest.exe"]:
                (directory / name).write_bytes(name.encode())
            result = subprocess.run(["bash", str(root / "scripts/ci.sh"),
                                     "normalize-windows-installer"], capture_output=True, text=True)
            self.assertNotEqual(result.returncode, 0)
            self.assertEqual(sorted(p.name for p in directory.iterdir()), ["latest.exe", "previous.exe"])

    def test_fresh_installer_replaces_previous_normalized_output(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / "scripts").mkdir()
            shutil.copy2(SCRIPTS / "ci.sh", root / "scripts/ci.sh")
            # 实际调用 node 读取版本，避免测试替身代替命名逻辑。
            (root / "package.json").write_text('{"version":"0.2.1"}')
            directory = root / "src-tauri/target/x86_64-pc-windows-msvc/release/bundle/nsis"
            directory.mkdir(parents=True)
            dest = directory / PACKAGES[2]
            dest.write_bytes(b"old package")
            (directory / "new-build.exe").write_bytes(b"new package")
            result = subprocess.run(["bash", str(root / "scripts/ci.sh"),
                                     "normalize-windows-installer"], capture_output=True, text=True)
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertEqual(dest.read_bytes(), b"new package")
            self.assertEqual(list(directory.iterdir()), [dest])

    def test_old_normalized_installer_is_not_accepted_as_a_new_build(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / "scripts").mkdir()
            shutil.copy2(SCRIPTS / "ci.sh", root / "scripts/ci.sh")
            (root / "package.json").write_text('{"version":"0.2.1"}')
            directory = root / "src-tauri/target/x86_64-pc-windows-msvc/release/bundle/nsis"
            directory.mkdir(parents=True)
            dest = directory / PACKAGES[2]
            dest.write_bytes(b"old package")
            result = subprocess.run(["bash", str(root / "scripts/ci.sh"),
                                     "normalize-windows-installer"], capture_output=True, text=True)
            self.assertNotEqual(result.returncode, 0)
            self.assertEqual(dest.read_bytes(), b"old package")
            self.assertEqual(list(directory.iterdir()), [dest])


if __name__ == "__main__":
    unittest.main()
