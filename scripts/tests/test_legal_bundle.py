"""Verify installer legal resources are self-contained and fail closed."""
import json
from pathlib import Path
import subprocess
import tempfile
import unittest

SCRIPT = Path(__file__).resolve().parents[1] / 'prepare-legal.mjs'


class LegalBundleTests(unittest.TestCase):
    def fixture(self, root):
        (root / 'scripts/sub-store').mkdir(parents=True)
        (root / 'licenses').mkdir()
        (root / 'package.json').write_text('{"version":"0.2.5"}')
        (root / 'scripts/resources.lock.json').write_text('{"kernelVersion":"v1.19.34"}')
        (root / 'scripts/sub-store/upstream-lock.json').write_text('{"version":"2.44.16"}')
        for name in ('LICENSE', 'THIRD_PARTY_NOTICES.md', 'SOURCE_CODE.md', 'PROJECT_POLICY.md', 'PRIVACY.md'):
            (root / name).write_text(f'public text: {name}\n')
        for name in ('mihomo.txt', 'sub-store.txt', 'node.txt', 'phosphor-icons.txt', 'lucide.txt', 'apache-2.0.txt'):
            (root / 'licenses' / name).write_text(f'upstream license: {name}\n')

    def run_builder(self, root, *args):
        return subprocess.run(['node', str(SCRIPT), '--root', str(root), *args], text=True,
                              capture_output=True, timeout=15)

    def test_pack_contains_license_texts_and_exact_version_source_location(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp); self.fixture(root)
            result = self.run_builder(root)
            self.assertEqual(result.returncode, 0, result.stderr)
            output = root / 'src-tauri/resources/legal'
            self.assertEqual((output / 'licenses/mihomo.txt').read_text(), 'upstream license: mihomo.txt\n')
            self.assertEqual((output / 'LICENSE').read_text(), 'public text: LICENSE\n')
            location = json.loads((output / 'source-location.json').read_text())
            self.assertEqual(location['applicationVersion'], '0.2.5')
            self.assertEqual(location['sourceArchive'], 'https://github.com/JasperPengC/pp-clash/releases/download/v0.2.5/PP_Clash-0.2.5-corresponding-source.tar.gz')
            self.assertEqual(location['mihomoVersion'], 'v1.19.34')
            self.assertEqual(self.run_builder(root, '--check').returncode, 0)
            (output / 'licenses/mihomo.txt').write_text('tampered')
            result = self.run_builder(root, '--check')
            self.assertNotEqual(result.returncode, 0)

    def test_missing_license_stops_and_preserves_previous_pack(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp); self.fixture(root)
            self.assertEqual(self.run_builder(root).returncode, 0)
            output = root / 'src-tauri/resources/legal'
            previous = (output / 'source-location.json').read_bytes()
            (root / 'licenses/mihomo.txt').unlink()
            result = self.run_builder(root)
            self.assertNotEqual(result.returncode, 0)
            self.assertIn('mihomo.txt', result.stderr)
            self.assertEqual((output / 'source-location.json').read_bytes(), previous)

    def test_private_files_and_external_symlinks_are_not_copied(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp); self.fixture(root)
            (root / 'private.json').write_text('private state')
            (root / 'licenses/private.txt').write_text('not an approved license')
            self.assertEqual(self.run_builder(root).returncode, 0)
            output = root / 'src-tauri/resources/legal'
            self.assertFalse((output / 'private.json').exists())
            self.assertFalse((output / 'licenses/private.txt').exists())
            (root / 'licenses/mihomo.txt').unlink()
            (root / 'licenses/mihomo.txt').symlink_to(root / 'private.json')
            self.assertNotEqual(self.run_builder(root).returncode, 0)

    def test_check_rejects_unlisted_links_in_the_pack(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp); self.fixture(root)
            self.assertEqual(self.run_builder(root).returncode, 0)
            (root / 'private.json').write_text('private state')
            (root / 'src-tauri/resources/legal/unlisted').symlink_to(root / 'private.json')
            self.assertNotEqual(self.run_builder(root, '--check').returncode, 0)


if __name__ == '__main__':
    unittest.main()
