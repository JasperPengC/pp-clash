"""Exercise source delivery on real Git trees and archives, without network builds."""
import hashlib
import io
import json
import os
from pathlib import Path
import runpy
import subprocess
import tarfile
import tempfile
import unittest

SCRIPT = Path(__file__).resolve().parents[1] / 'prepare-source-release.py'


class SourceReleaseTests(unittest.TestCase):
    def api(self):
        self.assertTrue(SCRIPT.is_file(), 'Corresponding-source builder is missing')
        return runpy.run_path(str(SCRIPT))

    def fixture(self, root):
        (root / 'application').mkdir()
        (root / 'application/package.json').write_text('{"version":"0.2.5"}')
        (root / 'application/LICENSE').write_text('license fixture')
        return {'schema': 1, 'version': '0.2.5', 'sourceCommit': 'a' * 40,
                'components': [{'name': 'fixture', 'version': '1'}]}

    def test_git_snapshot_uses_committed_ref_and_excludes_private_worktree_files(self):
        api = self.api()
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp) / 'repo'; root.mkdir()
            def git(*args):
                return subprocess.check_output(['git', '-C', str(root), *args], text=True).strip()
            git('init', '-q')
            git('config', 'user.name', 'Source fixture')
            git('config', 'user.email', 'fixture@example.invalid')
            (root / 'source.txt').write_text('released source')
            git('add', 'source.txt'); git('commit', '-qm', 'fixture')
            revision = git('rev-parse', 'HEAD')
            (root / 'source.txt').write_text('unreleased change')
            (root / 'private-state.json').write_text('must not be exported')
            output = Path(tmp) / 'snapshot'
            self.assertEqual(api['snapshot_git'](root, revision, output), revision)
            self.assertEqual((output / 'source.txt').read_text(), 'released source')
            self.assertFalse((output / 'private-state.json').exists())

    def test_substore_collection_preserves_previously_adapted_mihomo(self):
        api = self.api()
        with tempfile.TemporaryDirectory() as tmp:
            stage = Path(tmp)
            tree = stage / 'tree'; tree.mkdir()
            app = tree / 'application'; scripts = app / 'scripts/sub-store'
            scripts.mkdir(parents=True)
            sibling = tree / 'adapted/mihomo-android/LICENSE'
            sibling.parent.mkdir(parents=True)
            sibling.write_text('existing Mihomo source')
            cache = stage / 'cache'
            archive = cache / ('downloads/sub-store-' + 'a' * 40 + '.tar.gz')
            archive.parent.mkdir(parents=True)
            files = {
                'upstream/backend/package.json': json.dumps({'packageManager': 'pnpm@11.0.0'}),
                'upstream/backend/pnpm-lock.yaml': 'fixture lock\n',
                'upstream/README.md': 'original\n',
            }
            with tarfile.open(archive, 'w:gz') as bundle:
                for name, text in files.items():
                    payload = text.encode()
                    member = tarfile.TarInfo(name); member.size = len(payload)
                    bundle.addfile(member, io.BytesIO(payload))
            (scripts / 'upstream-lock.json').write_text(json.dumps({
                'repository': 'fixture/sub-store', 'commit': 'a' * 40,
                'version': '1.0.0', 'packageManager': 'pnpm@11.0.0',
                'archiveSha256': hashlib.sha256(archive.read_bytes()).hexdigest(),
                'upstreamLockSha256': hashlib.sha256(b'fixture lock\n').hexdigest(),
            }))
            (scripts / 'strict-errors.patch').write_text(
                '--- a/README.md\n+++ b/README.md\n@@ -1 +1 @@\n-original\n+adapted\n')
            # The real collector must finish copying and patching before it
            # reaches the intentionally absent package-manager prerequisite.
            with self.assertRaisesRegex(ValueError, 'Pinned corepack missing'):
                api['collect_substore'](app, tree, cache, stage, [])
            self.assertEqual(sibling.read_text(), 'existing Mihomo source')
            self.assertEqual((tree / 'adapted/sub-store/README.md').read_text(), 'adapted\n')
            self.assertEqual((tree / 'upstream/sub-store/README.md').read_text(), 'original\n')

    def test_archive_is_repeatable_and_checks_every_file_against_external_manifest(self):
        api = self.api()
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp) / 'tree'; root.mkdir()
            metadata = self.fixture(root)
            archive = Path(tmp) / 'one.tar.gz'
            manifest = api['archive_tree'](root, archive, metadata)
            second = Path(tmp) / 'two.tar.gz'
            api['archive_tree'](root, second, metadata)
            self.assertEqual(archive.read_bytes(), second.read_bytes())
            api['verify_archive'](archive, manifest, '0.2.5')
            manifest['entries'][0]['sha256'] = '0' * 64
            with self.assertRaisesRegex(ValueError, 'manifest|摘要|清单'):
                api['verify_archive'](archive, manifest, '0.2.5')

    def test_unsafe_link_and_archive_traversal_are_rejected(self):
        api = self.api()
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp) / 'tree'; root.mkdir()
            metadata = self.fixture(root)
            (root / 'escape').symlink_to('../outside')
            with self.assertRaisesRegex(ValueError, 'link|链接'):
                api['archive_tree'](root, Path(tmp) / 'bad.tar.gz', metadata)
            payload = io.BytesIO()
            with tarfile.open(fileobj=payload, mode='w') as tar:
                item = tarfile.TarInfo('../escape'); item.size = 1
                tar.addfile(item, io.BytesIO(b'x'))
            with self.assertRaisesRegex(ValueError, 'path|路径'):
                api['extract_archive'](payload.getvalue(), Path(tmp) / 'out')
            self.assertFalse((Path(tmp) / 'escape').exists())

    def test_internal_dependency_symlinks_are_preserved(self):
        api = self.api()
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp) / 'tree'; root.mkdir()
            metadata = self.fixture(root)
            (root / 'application/package-link').symlink_to('package.json')
            archive = Path(tmp) / 'source.tar.gz'
            manifest = api['archive_tree'](root, archive, metadata)
            api['verify_archive'](archive, manifest, '0.2.5')
            entry = next(e for e in manifest['entries'] if e['path'].endswith('package-link'))
            self.assertEqual(entry['target'], 'package.json')

    def test_missing_or_wrong_version_and_modified_payload_are_rejected(self):
        api = self.api()
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp) / 'tree'; root.mkdir()
            metadata = self.fixture(root)
            archive = Path(tmp) / 'source.tar.gz'
            manifest = api['archive_tree'](root, archive, metadata)
            with self.assertRaisesRegex(ValueError, 'version|版本'):
                api['verify_archive'](archive, manifest, '0.2.4')
            with tarfile.open(archive, 'r:gz') as tar:
                rows = [(item, tar.extractfile(item).read() if item.isfile() else None) for item in tar]
            for remove in (True, False):
                changed = Path(tmp) / 'changed.tar.gz'
                with tarfile.open(changed, 'w:gz') as tar:
                    for item, data in rows:
                        if item.name == 'application/LICENSE':
                            if remove: continue
                            data = b'altered'; item.size = len(data)
                        tar.addfile(item, io.BytesIO(data) if data is not None else None)
                with self.assertRaises(ValueError):
                    api['verify_archive'](changed, manifest, '0.2.5')

    def test_download_digest_is_verified_even_when_cache_exists(self):
        api = self.api()
        with tempfile.TemporaryDirectory() as tmp:
            data = Path(tmp) / 'source'; data.write_bytes(b'corrupt cached source')
            with self.assertRaisesRegex(ValueError, 'SHA|摘要'):
                api['verify_download'](data, hashlib.sha256(b'expected source').hexdigest())

    def test_incomplete_historical_npm_lock_uses_frozen_supplement_without_mutation(self):
        api = self.api()
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / 'package-lock.json'
            original = {'lockfileVersion': 3, 'packages': {
                '': {'name': 'fixture', 'version': '1.0.0'},
                'node_modules/@fixture/pkg': {'version': '2.0.0', 'dev': True}}}
            path.write_text(json.dumps(original))
            before = path.read_bytes()
            record = {'name': '@fixture/pkg', 'version': '2.0.0',
                      'resolved': 'https://registry.npmjs.org/@fixture/pkg/-/pkg-2.0.0.tgz',
                      'integrity': 'sha512-' + 'A' * 86 + '==',
                      'metadataUrl': 'https://registry.npmjs.org/@fixture%2Fpkg/2.0.0'}
            supplement = {'frontend': {'packageLockSha256': hashlib.sha256(before).hexdigest(),
                          'retrievedOn': '2026-12-01',
                          'packages': {'node_modules/@fixture/pkg': record}}}
            effective, supplemented = api['npm_source_lock'](path, 'frontend', supplement)
            self.assertEqual(path.read_bytes(), before)
            self.assertEqual(supplemented, {'node_modules/@fixture/pkg'})
            self.assertEqual(effective['packages']['node_modules/@fixture/pkg'], {
                'version': '2.0.0', 'dev': True, 'resolved': record['resolved'], 'integrity': record['integrity']})
            for field, value in [('version', '3.0.0'), ('resolved', 'https://untrusted.invalid/pkg.tgz')]:
                with self.subTest(field=field):
                    changed = json.loads(json.dumps(supplement))
                    changed['frontend']['packages']['node_modules/@fixture/pkg'][field] = value
                    with self.assertRaisesRegex(ValueError, 'supplement|registry|version'):
                        api['npm_source_lock'](path, 'frontend', changed)
            path.write_text(json.dumps(original) + '\n')
            with self.assertRaisesRegex(ValueError, 'supplement|lock'):
                api['npm_source_lock'](path, 'frontend', supplement)

    def test_npm_supplement_cannot_override_existing_integrity_or_missing_evidence(self):
        api = self.api()
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / 'package-lock.json'
            original = {'lockfileVersion': 3, 'packages': {'': {'version': '1.0.0'},
                'node_modules/pkg': {'version': '2.0.0', 'integrity': 'sha512-' + 'A' * 86 + '=='}}}
            path.write_text(json.dumps(original))
            with self.assertRaisesRegex(ValueError, 'supplement'):
                api['npm_source_lock'](path, 'frontend', {})
            supplement = {'frontend': {'packageLockSha256': hashlib.sha256(path.read_bytes()).hexdigest(),
                'packages': {'node_modules/pkg': {'name': 'pkg', 'version': '2.0.0',
                    'resolved': 'https://registry.npmjs.org/pkg/-/pkg-2.0.0.tgz',
                    'integrity': 'sha512-' + 'B' * 86 + '==',
                    'metadataUrl': 'https://registry.npmjs.org/pkg/2.0.0'}}}}
            with self.assertRaisesRegex(ValueError, 'supplement|integrity'):
                api['npm_source_lock'](path, 'frontend', supplement)


    def test_extraction_rejects_duplicates_link_parent_and_size_bombs(self):
        api = self.api()
        for scenario in ('duplicate', 'link-parent', 'size'):
            with self.subTest(scenario=scenario), tempfile.TemporaryDirectory() as tmp:
                payload = io.BytesIO()
                if scenario == 'size':
                    # The extractor must reject the declared size before reading a payload.
                    item = tarfile.TarInfo('huge')
                    item.size = 3 * 1024 ** 3
                    payload.write(item.tobuf(format=tarfile.USTAR_FORMAT))
                    with self.assertRaisesRegex(ValueError, 'Archive exceeds entry/size limit'):
                        api['extract_archive'](payload.getvalue(), Path(tmp) / 'out')
                    continue
                with tarfile.open(fileobj=payload, mode='w') as tar:
                    if scenario == 'duplicate':
                        for _ in range(2):
                            item = tarfile.TarInfo('same'); item.size = 1
                            tar.addfile(item, io.BytesIO(b'x'))
                    else:
                        item = tarfile.TarInfo('alias'); item.type = tarfile.SYMTYPE; item.linkname = 'inside'
                        tar.addfile(item)
                        item = tarfile.TarInfo('alias/file'); item.size = 1
                        tar.addfile(item, io.BytesIO(b'x'))
                with self.assertRaises(ValueError):
                    api['extract_archive'](payload.getvalue(), Path(tmp) / 'out')

    def test_manifest_tampering_and_extra_files_are_rejected(self):
        api = self.api()
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp) / 'tree'; root.mkdir(); metadata = self.fixture(root)
            archive = Path(tmp) / 'source.tar.gz'
            manifest = api['archive_tree'](root, archive, metadata)
            manifest['sourceCommit'] = 'b' * 40
            with self.assertRaisesRegex(ValueError, 'manifest|清单'):
                api['verify_archive'](archive, manifest, '0.2.5')

    def test_safe_extract_restores_executable_and_internal_links(self):
        api = self.api()
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp) / 'tree'; root.mkdir(); metadata = self.fixture(root)
            script = root / 'application/build.sh'; script.write_text('#!/bin/sh\n'); script.chmod(0o755)
            (root / 'application/link').symlink_to('build.sh')
            archive = Path(tmp) / 'source.tar.gz'; api['archive_tree'](root, archive, metadata)
            destination = Path(tmp) / 'out'
            api['extract_archive'](archive.read_bytes(), destination)
            restored = destination / 'application/build.sh'
            self.assertEqual(restored.read_bytes(), script.read_bytes())
            # Windows has no POSIX executable permission to restore.
            if os.name != 'nt':
                self.assertTrue(restored.stat().st_mode & 0o100)
            self.assertTrue((destination / 'application/link').is_symlink())

    def test_licenses_zip_manifest_checks_real_payload(self):
        api = self.api()
        import zipfile
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp) / 'tree'; root.mkdir(); metadata = self.fixture(root)
            target = Path(tmp) / 'licenses.zip'
            api['license_bundle'](root, target, metadata)
            with zipfile.ZipFile(target) as archive:
                manifest = json.loads(archive.read('LICENSES-MANIFEST.json'))
                self.assertEqual(manifest['sourceCommit'], metadata['sourceCommit'])
                for entry in manifest['entries']:
                    data = archive.read(entry['path'])
                    self.assertEqual(hashlib.sha256(data).hexdigest(), entry['sha256'])
                    self.assertEqual(len(data), entry['bytes'])
                self.assertTrue(any(e['path'].endswith('/LICENSE') for e in manifest['entries']))


    def test_release_input_locks_must_match_reviewed_source_lock(self):
        api = self.api()
        repository = SCRIPT.parents[1]
        import shutil
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            for relative in ('scripts/resources.lock.json', 'scripts/android-core-patches/source-lock.json',
                             'scripts/sub-store/upstream-lock.json', 'scripts/sub-store/android-runtime-lock.json',
                             'scripts/sub-store/runtime-lock.json', 'scripts/sub-store/strict-errors.patch'):
                target = root / relative; target.parent.mkdir(parents=True, exist_ok=True)
                shutil.copyfile(repository / relative, target)
            lock = json.loads((repository / 'scripts/source-release-lock.json').read_bytes())
            api['validate_locked_inputs'](root, lock)
            path = root / 'scripts/sub-store/upstream-lock.json'
            changed = json.loads(path.read_bytes()); changed['commit'] = 'b' * 40
            path.write_text(json.dumps(changed))
            with self.assertRaisesRegex(ValueError, 'lock|conflict|冲突'):
                api['validate_locked_inputs'](root, lock)

    def test_go_checksum_verifies_zip_content_not_only_cached_metadata(self):
        api = self.api()
        import base64
        import zipfile
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp); archive = root / 'module.zip'
            prefix = 'example.com/fixture@v1.0.0/'
            contents = {'go.mod': b'module example.com/fixture\n',
                        'main.go': b'package fixture // /fixture/runner/source\n'}
            with zipfile.ZipFile(archive, 'w') as zipped:
                for name, data in contents.items(): zipped.writestr(prefix + name, data)
            expected_lines = ''.join(hashlib.sha256(contents[name]).hexdigest() + '  ' + prefix + name + '\n' for name in sorted(contents))
            expected = 'h1:' + base64.b64encode(hashlib.sha256(expected_lines.encode()).digest()).decode()
            tree = root / 'tree'
            main = tree / 'source/main.go'
            verified = api['extract_go_source'](archive, main.parent, 'example.com/fixture', 'v1.0.0', expected)
            self.assertEqual(main.read_bytes(), contents['main.go'])
            prefixes = {'home': '/fixture/runner'}
            evidence = api['audit_local_paths'](tree, root / 'pristine', prefixes, verified)
            self.assertEqual([row['path'] for row in evidence], ['source/main.go'])
            main.write_bytes(contents['main.go'] + b'// changed\n')
            with self.assertRaisesRegex(ValueError, '本机路径泄露'):
                api['audit_local_paths'](tree, root / 'pristine', prefixes, verified)
            with zipfile.ZipFile(archive, 'a') as zipped: zipped.writestr(prefix + 'extra', b'tampered')
            with self.assertRaisesRegex(ValueError, 'checksum|摘要'):
                api['extract_go_source'](archive, root / 'other', 'example.com/fixture', 'v1.0.0', expected)

    def test_cargo_path_provenance_comes_from_locked_crate_archive(self):
        api = self.api()
        with tempfile.TemporaryDirectory() as tmp:
            tree = Path(tmp) / 'tree'
            home = '/fixture/runner'
            crate = 'fixture-1.0.0'
            vendor = tree / 'dependencies/cargo/vendor'
            member = vendor / crate / '.github/workflows/check.yml'
            member.parent.mkdir(parents=True)
            path = f'{crate}/.github/workflows/check.yml'
            original = f'example: {home}/tool\n'.encode()
            cache = Path(tmp) / 'cargo/registry/cache/registry'
            cache.mkdir(parents=True)
            archive = cache / f'{crate}.crate'
            with tarfile.open(archive, 'w:gz') as packed:
                entry = tarfile.TarInfo(path)
                entry.size = len(original)
                packed.addfile(entry, io.BytesIO(original))
            lock = Path(tmp) / 'Cargo.lock'
            lock.write_text('[[package]]\nname = "fixture"\nversion = "1.0.0"\n'
                            'source = "registry+https://github.com/rust-lang/crates.io-index"\n'
                            f'checksum = "{api["sha256"](archive)}"\n')
            provenance = api['cargo_archive_provenance'](vendor, cache.parents[2], [lock])
            member.write_bytes(original)
            audit = api['audit_local_paths']
            self.assertEqual(len(audit(tree, tree / 'pristine', {'home': home}, cargo_provenance=provenance)), 1)
            member.write_bytes(original + b'# locally modified\n')
            with self.assertRaisesRegex(ValueError, '本机路径泄露'):
                audit(tree, tree / 'pristine', {'home': home}, cargo_provenance=provenance)
            member.write_bytes(original)
            with archive.open('ab') as tampered:
                tampered.write(b'unlocked archive bytes')
            with self.assertRaisesRegex(ValueError, '本机路径泄露'):
                audit(tree, tree / 'pristine', {'home': home}, cargo_provenance=provenance)


    def test_licenses_bundle_includes_third_party_notice_and_delivery_guide(self):
        api = self.api()
        import zipfile
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp) / 'tree'; root.mkdir(); metadata = self.fixture(root)
            (root / 'application/THIRD_PARTY_NOTICES.md').write_text('third party notice')
            (root / 'application/licenses').mkdir()
            (root / 'application/licenses/GPL-3.0.txt').write_text('license fixture text')
            (root / 'delivery-tools').mkdir()
            (root / 'delivery-tools/SOURCE_CODE.md').write_text('source delivery guide')
            target = Path(tmp) / 'licenses.zip'; api['license_bundle'](root, target, metadata)
            with zipfile.ZipFile(target) as archive:
                self.assertIn('application/THIRD_PARTY_NOTICES.md', archive.namelist())
                self.assertIn('application/licenses/GPL-3.0.txt', archive.namelist())
                self.assertIn('delivery-tools/SOURCE_CODE.md', archive.namelist())


    def test_symlink_components_are_resolved_before_parent_traversal(self):
        api = self.api()
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp) / 'tree'; root.mkdir(); metadata = self.fixture(root)
            (root / 'd').symlink_to('.')
            (root / 'escape').symlink_to('d/../outside')
            with self.assertRaisesRegex(ValueError, 'link|链接'):
                api['archive_tree'](root, Path(tmp) / 'bad.tar.gz', metadata)
            payload = io.BytesIO()
            with tarfile.open(fileobj=payload, mode='w') as tar:
                for name, target in [('d', '.'), ('escape', 'd/../outside')]:
                    item = tarfile.TarInfo(name); item.type = tarfile.SYMTYPE; item.linkname = target; tar.addfile(item)
            with self.assertRaisesRegex(ValueError, 'link|链接'):
                api['extract_archive'](payload.getvalue(), Path(tmp) / 'out')


    def test_gomobile_pin_parser_accepts_indented_release_script(self):
        api = self.api()
        expected = 'v0.0.0-20261117202452-47699113848a'
        script = (SCRIPT.parents[1] / 'scripts/build-android.sh').read_text()
        self.assertEqual(api['gomobile_version'](script), expected)
        self.assertEqual(api['gomobile_version']('  mobile="' + expected + '"\n'), expected)
        with self.assertRaises(ValueError): api['gomobile_version']('mobile="one"\n mobile="two"\n')


    def test_generated_dependency_metadata_and_absolute_shims_are_removed(self):
        api = self.api()
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp) / 'node_modules'; root.mkdir()
            for name in ('.modules.yaml', '.pnpm-workspace-state-v1.json'):
                (root / name).write_text('private local absolute path')
            for folder in (root / '.bin', root / '.pnpm/package/node_modules/.bin'):
                folder.mkdir(parents=True); (folder / 'tool').write_text('absolute local shim path')
            source = root / '.pnpm/package/node_modules/package'; source.mkdir()
            (source / 'LICENSE').write_text('public source notice')
            api['clean_dependency_metadata'](root)
            self.assertFalse((root / '.modules.yaml').exists())
            self.assertFalse((root / '.pnpm-workspace-state-v1.json').exists())
            self.assertFalse((root / '.bin').exists())
            self.assertFalse((root / '.pnpm/package/node_modules/.bin').exists())
            self.assertEqual((source / 'LICENSE').read_text(), 'public source notice')


    def test_pnpm_store_copies_only_verified_cas_and_database(self):
        api = self.api()
        import sqlite3
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp); store = root / 'store/v11'; files = store / 'files'
            data = b'locked preferred package source'; digest = hashlib.sha512(data).hexdigest()
            path = files / digest[:2] / digest[2:]; path.parent.mkdir(parents=True); path.write_bytes(data)
            (store / 'projects/private').mkdir(parents=True); (store / 'projects/private/path').write_text('/private/local/path')
            connection = sqlite3.connect(store / 'index.db'); connection.execute('create table package_index(key text primary key, data blob not null)'); connection.close()
            target = root / 'public'
            api['copy_pnpm_store'](root / 'store', target)
            self.assertEqual((target / 'v11/files' / digest[:2] / digest[2:]).read_bytes(), data)
            self.assertFalse((target / 'v11/projects').exists())
            path.write_bytes(b'tampered')
            with self.assertRaisesRegex(ValueError, 'SHA|integrity|摘要'):
                api['copy_pnpm_store'](root / 'store', root / 'rejected')

    def test_pnpm_wal_index_exports_all_rows_without_sidecar_files(self):
        api = self.api()
        import sqlite3
        import sys
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp); store = root / 'store/v11'
            data = b'locked package source'; digest = hashlib.sha512(data).hexdigest()
            path = store / 'files' / digest[:2] / digest[2:]
            path.parent.mkdir(parents=True); path.write_bytes(data)
            index = store / 'index.db'
            connection = sqlite3.connect(index)
            connection.execute('create table package_index(key text primary key, data blob not null)')
            connection.close()
            # pnpm can leave committed rows in WAL when its process exits.
            # A source attachment must include those rows without relying on WAL.
            subprocess.run([sys.executable, '-c',
                "import sqlite3,os,sys; c=sqlite3.connect(sys.argv[1]); "
                "c.execute('PRAGMA journal_mode=WAL'); "
                "c.execute(\"insert into package_index values ('locked', x'736f75726365')\"); "
                "c.commit(); os._exit(0)", str(index)], check=True)
            self.assertTrue(Path(str(index) + '-wal').exists())
            target = root / 'public'
            api['copy_pnpm_store'](store.parent, target)
            exported = target / 'v11/index.db'
            connection = sqlite3.connect(exported)
            try:
                self.assertEqual(connection.execute('select * from package_index').fetchall(),
                                 [('locked', b'source')])
                self.assertEqual(connection.execute('PRAGMA journal_mode').fetchone()[0], 'delete')
                self.assertEqual(connection.execute('PRAGMA integrity_check').fetchone()[0], 'ok')
            finally:
                connection.close()
            self.assertFalse(Path(str(exported) + '-wal').exists())
            self.assertFalse(Path(str(exported) + '-shm').exists())


    def test_local_path_audit_allows_only_unchanged_historical_application_paths(self):
        api = self.api()
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp); tree = root / 'tree'; app = tree / 'application'; app.mkdir(parents=True)
            pristine = root / 'pristine'; pristine.mkdir()
            old = 'example /fixture/home/source checkout command'
            (app / 'README').write_text(old); (pristine / 'README').write_text(old)
            prefixes = {'stage': '/fixture/current-stage', 'cache': '/fixture/cache', 'checkout': '/fixture/home/source', 'home': '/fixture/home'}
            report = api['audit_local_paths'](tree, pristine, prefixes)
            self.assertEqual(report[0]['path'], 'application/README')
            self.assertNotIn('/fixture', json.dumps(report))
            (tree / 'metadata.json').write_text('/fixture/home/private-state')
            with self.assertRaisesRegex(ValueError, 'local|本机'):
                api['audit_local_paths'](tree, pristine, prefixes)
            (tree / 'metadata.json').unlink()
            (app / 'README').write_text('/fixture/current-stage/private-state')
            (pristine / 'README').write_text('/fixture/current-stage/private-state')
            with self.assertRaisesRegex(ValueError, 'local|本机'):
                api['audit_local_paths'](tree, pristine, prefixes)

    def test_local_path_audit_requires_unchanged_pinned_bytes_for_shared_runner_home(self):
        api = self.api()
        with tempfile.TemporaryDirectory() as tmp:
            tree = Path(tmp) / 'tree'
            dependency = tree / 'dependencies/npm/tauri.node'
            dependency.parent.mkdir(parents=True)
            # Build the runner path at runtime so this shipped test passes the audit too.
            runner_home = '/home/' + 'runner'
            upstream = b'\x00' + runner_home.encode() + b'/.cargo/registry/source.rs\x00'
            dependency.write_bytes(upstream)
            prefixes = {'home': runner_home, 'checkout': runner_home + '/work/pp-clash/pp-clash',
                        'stage': runner_home + '/work/_temp/source-release', 'cache': runner_home + '/.cache/source-release'}
            delivery_tests = tree / 'delivery-tools/tests/test_source_release.py'
            delivery_tests.parent.mkdir(parents=True)
            delivery_tests.write_bytes(Path(__file__).read_bytes())
            verified = {dependency: hashlib.sha256(upstream).hexdigest()}
            report = api['audit_local_paths'](tree, tree / 'pristine', prefixes, verified)
            self.assertEqual(report[0]['path'], 'dependencies/npm/tauri.node')
            self.assertNotIn(runner_home, json.dumps(report))
            for contents, pin_changed_bytes in [
                (upstream + b' altered', False),
                *((prefixes[label].encode() + b'/generated', True) for label in ('stage', 'cache', 'checkout')),
            ]:
                with self.subTest(contents=contents):
                    dependency.write_bytes(contents)
                    known = {dependency: hashlib.sha256(contents).hexdigest()} if pin_changed_bytes else verified
                    with self.assertRaisesRegex(ValueError, '本机路径泄露'):
                        api['audit_local_paths'](tree, tree / 'pristine', prefixes, known)


if __name__ == '__main__':
    unittest.main()
