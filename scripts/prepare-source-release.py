#!/usr/bin/env python3
"""Build and verify pinned PP Clash corresponding-source delivery attachments.

Dependency installation always disables lifecycle scripts. Only committed application
files are exported; delivery tooling is separately identified for historical releases.
"""
import argparse
import base64
import gzip
import hashlib
import io
import json
import os
from pathlib import Path, PurePosixPath
import re
import shutil
import sqlite3
import stat
import subprocess
import sys
import tarfile
import tempfile
import urllib.request
from urllib.parse import quote, urlsplit
import zipfile

ROOT = Path(__file__).resolve().parents[1]
INTERNAL_MANIFEST = 'SOURCE-MANIFEST.json'
MAX_ENTRIES = 1000000
MAX_FILE_BYTES = 2 * 1024 ** 3
MAX_TOTAL_BYTES = 16 * 1024 ** 3
MAX_MANIFEST_BYTES = 64 * 1024 ** 2


def sha256(path):
    value = hashlib.sha256()
    with Path(path).open('rb') as handle:
        for chunk in iter(lambda: handle.read(1024 * 1024), b''):
            value.update(chunk)
    return value.hexdigest()


def json_bytes(value):
    return (json.dumps(value, ensure_ascii=False, sort_keys=True, indent=2) + '\n').encode()


def write_json(path, value):
    Path(path).parent.mkdir(parents=True, exist_ok=True)
    Path(path).write_bytes(json_bytes(value))


def verify_download(path, expected):
    if not re.fullmatch(r'[0-9a-f]{64}', expected or '') or sha256(path) != expected:
        raise ValueError('SHA-256 摘要不匹配: ' + Path(path).name)
    return Path(path)


def safe_path(name):
    if not isinstance(name, str) or not name or len(name) > 4096 or '\\' in name or '\0' in name:
        raise ValueError('Unsafe archive path / 路径')
    clean = name.rstrip('/')
    parts = PurePosixPath(clean).parts
    if (not clean or name.startswith('/') or ':' in parts[0]
            or any(part in ('', '.', '..') for part in clean.split('/'))):
        raise ValueError('Unsafe archive path / 路径: ' + name)
    return clean


def safe_link(name, target):
    if not isinstance(target, str) or not target or len(target) > 4096 or '\\' in target or '\0' in target or target.startswith('/'):
        raise ValueError('Unsafe archive link / 链接: ' + name)
    for part in target.split('/'):
        if ':' in part:
            raise ValueError('Unsafe archive link / 链接: ' + name)
    # Do not collapse '..' before resolving preceding symbolic links. For example
    # d -> '.', escape -> d/../outside escapes even though lexical collapse does not.
    return list(PurePosixPath(name).parent.parts) + target.split('/')


def validate_links(rows):
    entries = {row['path']: row for row in rows}
    for row in rows:
        name = row['path']
        for parent in PurePosixPath(name).parents:
            if str(parent) == '.':
                continue
            if str(parent) in entries and entries[str(parent)]['type'] != 'directory':
                raise ValueError('Archive entry has a non-directory parent / 路径: ' + name)
        if row['type'] == 'symlink':
            pending = safe_link(name, row['target'])
            resolved, expansions = [], 0
            while pending:
                component = pending.pop(0)
                if component in ('', '.'):
                    continue
                if component == '..':
                    if not resolved:
                        raise ValueError('Escaping archive link / 链接: ' + name)
                    resolved.pop()
                    continue
                resolved.append(component)
                linked = entries.get('/'.join(resolved))
                if linked and linked['type'] == 'symlink':
                    expansions += 1
                    if expansions > 100:
                        raise ValueError('Cyclic/excessively nested archive link / 链接: ' + name)
                    safe_link(linked['path'], linked['target'])
                    resolved.pop()
                    pending = linked['target'].split('/') + pending


def tar_rows(archive):
    rows, members, total = [], [], 0
    seen = set()
    for item in archive:
        name = safe_path(item.name)
        if name in seen:
            raise ValueError('Duplicate archive path / 重复路径: ' + name)
        seen.add(name)
        if len(seen) > MAX_ENTRIES or item.size < 0 or item.size > MAX_FILE_BYTES:
            raise ValueError('Archive exceeds entry/size limit / 归档大小限制')
        total += item.size
        if total > MAX_TOTAL_BYTES:
            raise ValueError('Archive exceeds total size limit / 归档大小限制')
        if item.isdir():
            kind, mode = 'directory', 0o755
        elif item.isfile() and not item.issparse():
            kind, mode = 'file', 0o755 if item.mode & 0o111 else 0o644
        elif item.issym():
            kind, mode = 'symlink', 0o777
            safe_link(name, item.linkname)
        else:
            raise ValueError('Unsupported archive entry type / 归档类型: ' + name)
        row = {'path': name, 'type': kind, 'mode': mode}
        if kind == 'file':
            row['bytes'] = item.size
        if kind == 'symlink':
            row['target'] = item.linkname
        rows.append(row)
        members.append(item)
    validate_links(rows)
    return rows, members


def extract_archive(payload, output):
    """Safely extract tar bytes or a path; reject links as entry parents and bombs."""
    output = Path(output)
    if output.is_symlink() or (output.exists() and any(output.iterdir())):
        raise ValueError('Extraction output must be empty and not a link')
    output.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix='.source-extract-', dir=output.parent) as temporary:
        stage = Path(temporary) / 'tree'; stage.mkdir()
        source = {'fileobj': io.BytesIO(payload)} if isinstance(payload, bytes) else {'name': str(payload)}
        try:
            with tarfile.open(mode='r:*', **source) as archive:
                rows, members = tar_rows(archive)
                for row, item in zip(rows, members):
                    target = stage / row['path']
                    target.parent.mkdir(parents=True, exist_ok=True)
                    if row['type'] == 'directory':
                        target.mkdir(exist_ok=True)
                    elif row['type'] == 'file':
                        with archive.extractfile(item) as reader, target.open('xb') as writer:
                            shutil.copyfileobj(reader, writer, 1024 * 1024)
                        target.chmod(row['mode'])
                for row in rows:
                    if row['type'] == 'symlink':
                        (stage / row['path']).symlink_to(row['target'])
            if output.exists():
                output.rmdir()
            stage.rename(output)
        except (tarfile.TarError, EOFError, OSError) as error:
            raise ValueError('Invalid archive / 无效归档: ' + str(error)) from error
    return output


def snapshot_git(root, ref, output):
    """Export the exact commit with git archive, never a working-tree copy."""
    root = Path(root)
    if not isinstance(ref, str) or ref.startswith('-'):
        raise ValueError('Invalid Git reference')
    commit = subprocess.check_output(['git', '-C', str(root), 'rev-parse', '--verify', ref + '^{commit}'], text=True).strip()
    if not re.fullmatch(r'[0-9a-f]{40}', commit):
        raise ValueError('Expected full Git commit')
    tree = subprocess.check_output(['git', '-C', str(root), 'ls-tree', '-r', commit], text=True)
    if any(line.startswith('160000 ') for line in tree.splitlines()):
        raise ValueError('Submodules require explicit source delivery locks')
    with tempfile.TemporaryDirectory(prefix='ppclash-snapshot-') as temporary:
        archive = Path(temporary) / 'source.tar'
        with archive.open('wb') as handle:
            subprocess.run(['git', '-C', str(root), 'archive', '--format=tar', commit], stdout=handle, check=True)
        extract_archive(archive, output)
    return commit


def tree_entries(root):
    root = Path(root)
    rows = []
    total = 0
    for directory, dirs, files in os.walk(root, followlinks=False):
        for name in sorted(dirs + files):
            path = Path(directory) / name
            relative = safe_path(path.relative_to(root).as_posix())
            info = path.lstat()
            if stat.S_ISLNK(info.st_mode):
                row = {'path': relative, 'type': 'symlink', 'mode': 0o777, 'target': os.readlink(path)}
                safe_link(relative, row['target'])
            elif stat.S_ISDIR(info.st_mode):
                row = {'path': relative, 'type': 'directory', 'mode': 0o755}
            elif stat.S_ISREG(info.st_mode):
                row = {'path': relative, 'type': 'file', 'mode': 0o755 if info.st_mode & 0o111 else 0o644,
                       'bytes': info.st_size, 'sha256': sha256(path)}
                total += info.st_size
                if info.st_size > MAX_FILE_BYTES or total > MAX_TOTAL_BYTES:
                    raise ValueError('Source tree exceeds archive size limit')
            else:
                raise ValueError('Unsupported source file type: ' + relative)
            rows.append(row)
            if len(rows) > MAX_ENTRIES:
                raise ValueError('Too many source entries')
    rows.sort(key=lambda entry: entry['path'])
    validate_links(rows)
    return rows


def check_metadata(metadata, version):
    if (metadata.get('schema') != 1 or metadata.get('version') != version
            or not re.fullmatch(r'[0-9A-Za-z][0-9A-Za-z.+-]*', version or '')):
        raise ValueError('Source version / 版本不匹配')
    if not re.fullmatch(r'[0-9a-f]{40}', metadata.get('sourceCommit', '')) or not metadata.get('components'):
        raise ValueError('Invalid source manifest / 清单元数据')


def archive_tree(root, archive_path, metadata):
    root, archive_path = Path(root), Path(archive_path)
    check_metadata(metadata, metadata.get('version'))
    if (root / INTERNAL_MANIFEST).exists():
        raise ValueError('Reserved source manifest path exists')
    manifest = {**metadata, 'entries': tree_entries(root)}
    encoded = json_bytes(manifest)
    if len(encoded) > MAX_MANIFEST_BYTES:
        raise ValueError('Source manifest exceeds limit')
    archive_path.parent.mkdir(parents=True, exist_ok=True)
    with archive_path.open('wb') as raw, gzip.GzipFile(filename='', fileobj=raw, mode='wb', mtime=0) as compressed:
        with tarfile.open(fileobj=compressed, mode='w', format=tarfile.PAX_FORMAT) as archive:
            for row in manifest['entries']:
                item = tarfile.TarInfo(row['path'])
                item.mode, item.mtime = row['mode'], 0
                item.uid = item.gid = 0; item.uname = item.gname = ''
                if row['type'] == 'directory':
                    item.type = tarfile.DIRTYPE; archive.addfile(item)
                elif row['type'] == 'symlink':
                    item.type = tarfile.SYMTYPE; item.linkname = row['target']; archive.addfile(item)
                else:
                    item.size = row['bytes']
                    with (root / row['path']).open('rb') as handle:
                        archive.addfile(item, handle)
            item = tarfile.TarInfo(INTERNAL_MANIFEST); item.mode = 0o644; item.size = len(encoded)
            archive.addfile(item, io.BytesIO(encoded))
    return {**manifest, 'archiveSha256': sha256(archive_path), 'archiveBytes': archive_path.stat().st_size}


def verify_archive(archive_path, manifest, version):
    archive_path = Path(archive_path)
    if isinstance(manifest, (str, Path)):
        if Path(manifest).stat().st_size > MAX_MANIFEST_BYTES:
            raise ValueError('Source manifest exceeds limit')
        manifest = json.loads(Path(manifest).read_bytes())
    check_metadata(manifest, version)
    if len(json_bytes(manifest)) > MAX_MANIFEST_BYTES:
        raise ValueError('Source manifest exceeds limit')
    verify_download(archive_path, manifest.get('archiveSha256'))
    if manifest.get('archiveBytes') != archive_path.stat().st_size:
        raise ValueError('Source manifest archive size / 清单不匹配')
    expected = {key: value for key, value in manifest.items() if key not in ('archiveSha256', 'archiveBytes')}
    try:
        with tarfile.open(archive_path, mode='r:gz') as archive:
            rows, members = tar_rows(archive)
            internal = [(row, item) for row, item in zip(rows, members) if row['path'] == INTERNAL_MANIFEST]
            if len(internal) != 1 or internal[0][0]['type'] != 'file' or internal[0][0]['bytes'] > MAX_MANIFEST_BYTES:
                raise ValueError('Missing or invalid internal source manifest / 清单')
            if json.loads(archive.extractfile(internal[0][1]).read()) != expected:
                raise ValueError('Internal and external source manifest / 清单不匹配')
            actual, package = [], None
            for row, item in zip(rows, members):
                if row['path'] == INTERNAL_MANIFEST:
                    continue
                if row['type'] == 'file':
                    value = hashlib.sha256()
                    handle = archive.extractfile(item)
                    for chunk in iter(lambda: handle.read(1024 * 1024), b''):
                        value.update(chunk)
                    row['sha256'] = value.hexdigest()
                    if row['path'] == 'application/package.json':
                        if row['bytes'] > 1024 * 1024:
                            raise ValueError('Invalid application version / 版本')
                        package = json.loads(archive.extractfile(item).read())
                actual.append(row)
            if actual != manifest.get('entries'):
                raise ValueError('Source entries differ from manifest / 清单摘要不匹配')
            if not package or package.get('version') != version:
                raise ValueError('Application version / 版本不匹配')
    except (tarfile.TarError, EOFError, json.JSONDecodeError) as error:
        raise ValueError('Invalid source archive / 归档清单') from error
    return manifest


def is_license_path(path):
    """Shared exact license/notice/guide selection for source and ZIP verification."""
    path = PurePosixPath(path)
    return bool(re.match(r'(?i)^(licen[cs]es?|copying|copyright|notice|authors)([._-].*)?$', path.name)
                or path.name in ('THIRD_PARTY_NOTICES.md', 'SOURCE_CODE.md')
                or any(part.lower() in ('licenses', 'licences', 'notices') for part in path.parts[:-1]))


def license_bundle(root, output, metadata):
    """Deliver actual license/notice texts, with a non-self-referential ZIP manifest."""
    root, output = Path(root), Path(output)
    entries, payloads, total = [], [], 0
    candidates = []
    for directory, dirs, files in os.walk(root, followlinks=False):
        for name in files:
            path = Path(directory) / name
            relative = path.relative_to(root).as_posix()
            if is_license_path(relative):
                candidates.append((relative, path))
    for relative, path in sorted(candidates):
        if path.is_symlink():
            # Preserve links in source; ZIP entries correspond exactly to ordinary
            # source manifest files so a separate verifier can bind every byte.
            continue
        if not path.is_file():
            continue
        size = path.stat().st_size
        if size > 32 * 1024 ** 2:
            raise ValueError('License text exceeds 32 MiB')
        total += size
        if total > 128 * 1024 ** 2:
            raise ValueError('License bundle exceeds 128 MiB')
        entries.append({'path': relative, 'sha256': sha256(path), 'bytes': size})
        payloads.append((relative, path))
    if not entries:
        raise ValueError('License bundle has no license texts')
    manifest = {key: metadata[key] for key in ('schema', 'version', 'sourceCommit')}
    manifest['entries'] = entries
    if len(entries) + 1 > 20000 or len(json_bytes(manifest)) > 4 * 1024 ** 2:
        raise ValueError('License manifest exceeds safe count/size limit')
    if total + len(json_bytes(manifest)) > 128 * 1024 ** 2:
        raise ValueError('License bundle including manifest exceeds 128 MiB')
    output.parent.mkdir(parents=True, exist_ok=True)
    with zipfile.ZipFile(output, 'w', compression=zipfile.ZIP_DEFLATED, compresslevel=9) as archive:
        for name, path in payloads:
            item = zipfile.ZipInfo(name, (1980, 1, 1, 0, 0, 0)); item.external_attr = 0o100644 << 16
            item.compress_type = zipfile.ZIP_DEFLATED
            archive.writestr(item, path.read_bytes())
        item = zipfile.ZipInfo('LICENSES-MANIFEST.json', (1980, 1, 1, 0, 0, 0)); item.external_attr = 0o100644 << 16
        item.compress_type = zipfile.ZIP_DEFLATED
        archive.writestr(item, json_bytes(manifest))
    return manifest


def run(command, cwd, env=None, log=None):
    print('Source delivery: ' + ' '.join(str(part) for part in command[:4]), file=sys.stderr, flush=True)
    environment = {**os.environ, 'LC_ALL': 'C', 'TZ': 'UTC', **(env or {})}
    if log:
        with Path(log).open('w') as handle:
            result = subprocess.run([str(part) for part in command], cwd=cwd, env=environment, stdout=handle, stderr=subprocess.STDOUT)
        if result.returncode:
            tail = Path(log).read_text(errors='replace').splitlines()[-12:]
            raise ValueError('Dependency collection failed: ' + '\n'.join(tail))
        return ''
    result = subprocess.run([str(part) for part in command], cwd=cwd, env=environment, capture_output=True, text=True)
    if result.returncode:
        raise ValueError('Dependency collection failed: ' + result.stderr[-5000:])
    return result.stdout


def download(url, path, expected, mirrors=()):
    path = Path(path); path.parent.mkdir(parents=True, exist_ok=True)
    if path.exists():
        return verify_download(path, expected)
    for candidate in mirrors:
        if Path(candidate).is_file():
            verify_download(candidate, expected)
            shutil.copyfile(candidate, path)
            return verify_download(path, expected)
    temporary = path.with_name(path.name + '.partial')
    try:
        request = urllib.request.Request(url, headers={'User-Agent': 'PPClash-source-delivery/1'})
        with urllib.request.urlopen(request, timeout=120) as reader, temporary.open('wb') as writer:
            shutil.copyfileobj(reader, writer, 1024 * 1024)
        verify_download(temporary, expected)
        temporary.rename(path)
    finally:
        if temporary.exists():
            temporary.unlink()
    return path


def copy_archive_source(archive, destination, stage):
    unpack = stage / ('unpack-' + destination.name)
    extract_archive(archive, unpack)
    contents = list(unpack.iterdir())
    if len(contents) != 1 or not contents[0].is_dir() or contents[0].is_symlink():
        raise ValueError('Upstream source archive needs one top-level directory')
    destination.parent.mkdir(parents=True, exist_ok=True)
    contents[0].rename(destination)
    unpack.rmdir()


def require_hash(root, relative, expected):
    path = root / safe_path(relative)
    if path.is_symlink():
        raise ValueError('Pinned input must not be a symlink: ' + relative)
    verify_download(path, expected)
    return path


def parse_json_stream(text):
    decoder, offset, rows = json.JSONDecoder(), 0, []
    while offset < len(text):
        while offset < len(text) and text[offset].isspace():
            offset += 1
        if offset == len(text):
            break
        row, offset = decoder.raw_decode(text, offset); rows.append(row)
    return rows


def validate_locked_inputs(app, lock):
    """Supplemental source pins may not silently disagree with a release's pins."""
    resources = json.loads((app / 'scripts/resources.lock.json').read_bytes())
    core = json.loads((app / 'scripts/android-core-patches/source-lock.json').read_bytes())
    substore = json.loads((app / 'scripts/sub-store/upstream-lock.json').read_bytes())
    android = json.loads((app / 'scripts/sub-store/android-runtime-lock.json').read_bytes())
    desktop = json.loads((app / 'scripts/sub-store/runtime-lock.json').read_bytes())
    if resources['kernelVersion'] != lock['mihomo']['version'] or core['version'] != lock['mihomo']['version']:
        raise ValueError('Mihomo source lock conflict / 冲突')
    for key, expected in lock['subStore'].items():
        if key == 'patchSha256':
            require_hash(app, 'scripts/sub-store/strict-errors.patch', expected)
        elif substore.get(key) != expected:
            raise ValueError('Sub-Store reviewed source lock conflict / 冲突: ' + key)
    if (android['version'] != lock['node']['version'] or desktop['version'] != lock['node']['version']
            or android['source']['sha256'] != lock['node']['archiveSha256']):
        raise ValueError('Node reviewed source lock conflict / 冲突')


def extract_go_source(path, output, module, version, expected):
    """Recompute Go's h1 zip checksum before expanding, never trust cache Dir."""
    prefix = module + '@' + version + '/'
    checksum, total, names = hashlib.sha256(), 0, set()
    file_hashes = {}
    with zipfile.ZipFile(path) as archive:
        rows = sorted(archive.infolist(), key=lambda item: item.filename)
        for item in rows:
            name = safe_path(item.filename)
            if item.filename in names or not item.filename.startswith(prefix):
                raise ValueError('Invalid Go module zip checksum path / 摘要路径')
            names.add(item.filename)
            if item.is_dir():
                continue
            if stat.S_ISLNK(item.external_attr >> 16) or item.file_size > MAX_FILE_BYTES:
                raise ValueError('Invalid Go source zip entry')
            total += item.file_size
            if total > MAX_TOTAL_BYTES or len(rows) > MAX_ENTRIES:
                raise ValueError('Go source zip exceeds size limit')
            digest = hashlib.sha256()
            with archive.open(item) as handle:
                for chunk in iter(lambda: handle.read(1024 * 1024), b''):
                    digest.update(chunk)
            file_hashes[item.filename] = digest.hexdigest()
            checksum.update((file_hashes[item.filename] + '  ' + item.filename + '\n').encode())
        actual = 'h1:' + base64.b64encode(checksum.digest()).decode()
        if actual != expected:
            raise ValueError('Go source zip checksum / 摘要不匹配: ' + module)
        output = Path(output)
        output.mkdir(parents=True)
        for item in rows:
            if item.is_dir():
                continue
            relative = safe_path(item.filename[len(prefix):])
            target = output / relative; target.parent.mkdir(parents=True, exist_ok=True)
            with archive.open(item) as reader, target.open('xb') as writer:
                shutil.copyfileobj(reader, writer, 1024 * 1024)
            target.chmod(0o644)
    return {output / name[len(prefix):]: digest for name, digest in file_hashes.items()}


def gomobile_version(script):
    matches = re.findall(r'^[ \t]*mobile="([^"\n]+)"[ \t]*$', script, re.M)
    if len(matches) != 1:
        raise ValueError('Release build script must contain exactly one Gomobile pin')
    return matches[0]


def collect_go(app, tree, cache, stage, components, lock):
    go = os.environ.get('SOURCE_GO', 'go')
    core = app / 'src-tauri/android-core'
    build = (app / 'scripts/build-android.sh').read_text()
    mobile = gomobile_version(build)
    if mobile != lock['gomobileVersion']:
        raise ValueError('Gomobile source lock differs from release build script')
    environment = {'GOFLAGS': '', 'GOWORK': 'off', 'GOTOOLCHAIN': 'local',
                   'GOPATH': str(cache / 'go'), 'GOMODCACHE': os.environ.get('SOURCE_GOMODCACHE', str(cache / 'go/pkg/mod'))}
    # Work on copies of module locks. `download all` may add transitive test sums;
    # keep original source bytes, and publish the generated sum evidence too.
    rows, lock_evidence = [], []
    for label, source_root in [('android-core', core), ('mihomo', tree / 'upstream/mihomo')]:
        work = stage / ('go-module-' + label); work.mkdir()
        original = {}
        for name in ('go.mod', 'go.sum'):
            shutil.copyfile(source_root / name, work / name)
            original[name] = sha256(source_root / name)
        module_text = (work / 'go.mod').read_text()
        if re.search(r'=>\s*(?:\.{1,2}/|/|[A-Za-z]:)', module_text):
            raise ValueError('Local Go module replacements need an explicit source delivery lock')
        selected = parse_json_stream(run([go, 'mod', 'download', '-json', 'all'], work, environment))
        if label == 'android-core' and not any(row.get('Path') == 'github.com/metacubex/mihomo' and row.get('Version') == lock['mihomo']['version'] and not row.get('Replace') for row in selected):
            raise ValueError('Android wrapper differs from locked Mihomo source version')
        if sha256(work / 'go.mod') != original['go.mod']:
            raise ValueError('Go source selection changed the pinned go.mod')
        # Existing go.sum assertions must still exist verbatim. New transitive
        # assertions are produced by Go's checksum-verified module downloader.
        if not set((source_root / 'go.sum').read_text().splitlines()).issubset(set((work / 'go.sum').read_text().splitlines())):
            raise ValueError('Go downloader replaced a pinned checksum')
        destination = tree / 'dependencies/go/locks' / label; destination.mkdir(parents=True)
        for name in ('go.mod', 'go.sum'):
            shutil.copyfile(work / name, destination / name)
        lock_evidence.append({'name': label, 'sourceLocks': original,
                              'downloadLocks': {name: sha256(work / name) for name in original},
                              'path': destination.relative_to(tree).as_posix()})
        rows += selected
    tool = stage / 'gomobile-module'; tool.mkdir()
    (tool / 'go.mod').write_text('module source.delivery/gomobile\n\ngo 1.26.0\n\nrequire golang.org/x/mobile ' + mobile + '\n')
    run([go, 'mod', 'download', 'golang.org/x/mobile'], tool, environment)
    # A synthetic import selects gomobile and gobind's dependency graph too.
    (tool / 'tools.go').write_text('package tools\nimport (_ "golang.org/x/mobile/cmd/gomobile"; _ "golang.org/x/mobile/cmd/gobind")\n')
    run([go, 'mod', 'tidy'], tool, environment)
    rows += parse_json_stream(run([go, 'mod', 'download', '-json', 'all'], tool, environment))
    proxy = tree / 'dependencies/go/proxy'; proxy.mkdir(parents=True)
    inventory = {}
    verified_inputs = {}
    for row in rows:
        if row.get('Error') or not row.get('Zip') or not row.get('Sum') or not row.get('GoModSum'):
            raise ValueError('Incomplete Go module source record: ' + row.get('Path', '?'))
        key = row['Path'] + '@' + row['Version']
        # The tool graph can legitimately select another version of the same path.
        source = Path(row['Zip'])
        prefix = Path(environment['GOMODCACHE']).resolve() / 'cache/download'
        files = {}
        for field, suffix in (('Zip', '.zip'), ('GoMod', '.mod'), ('Info', '.info')):
            item = Path(row[field]).resolve()
            relative = item.relative_to(prefix)
            target = proxy / relative; target.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(item, target)
            files[suffix] = {'path': 'dependencies/go/proxy/' + relative.as_posix(), 'sha256': sha256(item), 'bytes': item.stat().st_size}
        # Independently verify both go.sum forms and extract the verified zip.
        content_hash = hashlib.sha256(Path(row['GoMod']).read_bytes()).hexdigest()
        mod_sum = 'h1:' + base64.b64encode(hashlib.sha256((content_hash + '  go.mod\n').encode()).digest()).decode()
        if mod_sum != row['GoModSum']:
            raise ValueError('Go module go.mod checksum / 摘要不匹配: ' + key)
        expanded = tree / 'dependencies/go/modules' / key
        if not expanded.exists():
            verified_inputs.update(extract_go_source(source, expanded, row['Path'], row['Version'], row['Sum']))
        inventory[key] = {'module': row['Path'], 'version': row['Version'], 'sum': row['Sum'], 'goModSum': row['GoModSum'], 'files': files}
    destination = tree / 'dependencies/go/gomobile-tools'; destination.mkdir(parents=True)
    for name in ('go.mod', 'go.sum', 'tools.go'):
        shutil.copyfile(tool / name, destination / name)
    write_json(tree / 'evidence/go-modules.json', [inventory[key] for key in sorted(inventory)])
    write_json(tree / 'evidence/go-locks.json', lock_evidence)
    components.append({'name': 'Go module dependencies and gomobile', 'version': mobile, 'modules': len(inventory),
                       'source': 'dependencies/go/modules', 'offlineProxy': 'dependencies/go/proxy', 'checksums': 'evidence/go-modules.json'})
    return verified_inputs


def cargo_archive_provenance(vendor, cargo_home, locks):
    """Look up matched vendor files in registry archives verified against Cargo.lock."""
    checksums = {}
    # Cargo generates these quoted fields. Limit provenance to the crates.io registry.
    for lock in locks:
        for package in lock.read_text().split('[[package]]\n')[1:]:
            fields = dict(re.findall(r'^(name|version|source|checksum) = "([^"\n]+)"$', package, re.M))
            if fields.get('source') != 'registry+https://github.com/rust-lang/crates.io-index':
                continue
            crate = fields['name'] + '-' + fields['version']
            checksums.setdefault(crate, set()).add(fields['checksum'])

    def member_digest(path):
        if vendor not in path.parents:
            return None
        relative = path.relative_to(vendor)
        crate = relative.parts[0]
        expected = checksums.get(crate, set())
        if len(expected) != 1:
            return None
        for archive in sorted((cargo_home / 'registry/cache').glob('*/' + crate + '.crate')):
            if not archive.is_file() or archive.is_symlink() or sha256(archive) not in expected:
                continue
            with tarfile.open(archive, 'r:gz') as packed:
                entries = [entry for entry in packed if entry.name == relative.as_posix()]
                if len(entries) != 1 or not entries[0].isfile() or entries[0].issparse():
                    return None
                digest = hashlib.sha256()
                with packed.extractfile(entries[0]) as reader:
                    for chunk in iter(lambda: reader.read(1024 * 1024), b''):
                        digest.update(chunk)
                return digest.hexdigest()
        return None

    return member_digest


def collect_cargo(app, tree, cache, stage, components):
    cargo = os.environ.get('SOURCE_CARGO', 'cargo')
    vendor = tree / 'dependencies/cargo/vendor'
    vendor.parent.mkdir(parents=True)
    environment = {'CARGO_HOME': os.environ.get('SOURCE_CARGO_HOME', str(cache / 'cargo')), 'CARGO_NET_GIT_FETCH_WITH_CLI': 'true'}
    manifests = [app / 'src-tauri/Cargo.toml', app / 'crates/app-core/Cargo.toml',
                 app / 'crates/desktop-gpui/Cargo.toml']
    native = app / 'scripts/sub-store/native-tests/Cargo.toml'
    if native.is_file():
        manifests.append(native)
    before = {str(path): sha256(path.with_name('Cargo.lock')) for path in manifests}
    command = [cargo, 'vendor', '--locked', '--versioned-dirs', '--manifest-path', manifests[0]]
    for path in manifests[1:]:
        command += ['--sync', path]
    command.append(vendor)
    config = run(command, app, environment)
    if before != {str(path): sha256(Path(path).with_name('Cargo.lock')) for path in before}:
        raise ValueError('Cargo vendor changed the release Cargo.lock')
    # Cargo emits an absolute source directory; only a portable relative path is public.
    config = config.replace(str(vendor), '../dependencies/cargo/vendor')
    (tree / 'dependencies/cargo/config.toml').write_text(config)
    crates = []
    for item in sorted(vendor.iterdir()):
        checksum = json.loads((item / '.cargo-checksum.json').read_text())
        for relative, expected in checksum['files'].items():
            require_hash(item, relative, expected)
        crates.append({'name': item.name, 'packageChecksum': checksum.get('package'),
                       'source': 'dependencies/cargo/vendor/' + item.name})
    write_json(tree / 'evidence/cargo-crates.json', crates)
    components.append({'name': 'Cargo dependencies (all platforms)', 'version': 'Cargo.lock', 'crates': len(crates),
                       'source': 'dependencies/cargo/vendor', 'checksums': 'evidence/cargo-crates.json'})
    return cargo_archive_provenance(vendor, Path(environment['CARGO_HOME']),
                                    [path.with_name('Cargo.lock') for path in manifests])


def validate_npm_integrity(path, integrity):
    algorithms = []
    for field in (integrity or '').split():
        algorithm, separator, encoded = field.partition('-')
        if separator and algorithm in ('sha512', 'sha384', 'sha256', 'sha1'):
            algorithms.append((algorithm, encoded))
    if not algorithms:
        raise ValueError('npm lock lacks supported integrity')
    # All declared digests are checked, including reused download cache entries.
    data = Path(path).read_bytes()
    for algorithm, encoded in algorithms:
        if base64.b64encode(hashlib.new(algorithm, data).digest()).decode() != encoded:
            raise ValueError('npm package integrity mismatch / 摘要: ' + Path(path).name)


def clean_dependency_metadata(root):
    """Discard host installation metadata/shims; frozen offline install rebuilds it."""
    for directory, dirs, files in os.walk(root, followlinks=False):
        if '.bin' in dirs:
            path = Path(directory) / '.bin'
            if path.is_symlink():
                path.unlink()
            else:
                shutil.rmtree(path)
            dirs.remove('.bin')
        for name in ('.modules.yaml', '.pnpm-workspace-state-v1.json'):
            if name in files:
                (Path(directory) / name).unlink()


def source_file_hashes(root):
    """Record regular files immediately after extracting a verified archive."""
    hashes = {}
    for directory, _, names in os.walk(root):
        for name in names:
            path = Path(directory) / name
            if not path.is_symlink() and path.is_file():
                hashes[path] = sha256(path)
    return hashes


def audit_local_paths(tree, pristine, prefixes, verified_inputs=None, cargo_provenance=None):
    """Reject generated host paths and record matches in verified public files."""
    verified_inputs = verified_inputs or {}
    patterns = {label: str(path).encode() for label, path in prefixes.items() if str(path) != '/'}
    overlap = max((len(value) for value in patterns.values()), default=1) - 1
    evidence = []
    for directory, dirs, files in os.walk(tree, followlinks=False):
        for name in sorted(files):
            path = Path(directory) / name
            if path.is_symlink():
                continue
            matches, previous = set(), b''
            with path.open('rb') as handle:
                for chunk in iter(lambda: handle.read(1024 * 1024), b''):
                    content = previous + chunk
                    matches.update(label for label, value in patterns.items() if value in content)
                    previous = content[-overlap:] if overlap else b''
            if not matches:
                continue
            relative = path.relative_to(tree)
            digest = sha256(path)
            reason = None
            if not matches.intersection(('stage', 'cache')) and relative.parts[0] == 'application':
                baseline = Path(pristine).joinpath(*relative.parts[1:])
                if baseline.is_file() and not baseline.is_symlink() and digest == sha256(baseline):
                    reason = 'unchanged historical application source'
            if matches == {'home'}:
                original = verified_inputs.get(path)
                if original is None and cargo_provenance is not None:
                    original = cargo_provenance(path)
                if digest == original:
                    reason = 'unchanged checksum-verified upstream input'
            if reason is None:
                raise ValueError('Generated local / 本机路径泄露: ' + relative.as_posix())
            evidence.append({'path': relative.as_posix(), 'categories': sorted(matches),
                             'sha256': digest, 'reason': reason})
    return sorted(evidence, key=lambda row: row['path'])


def copy_pnpm_store(store, destination):
    """Verify pnpm 11 CAS bytes and copy only portable package input storage."""
    source = Path(store) / 'v11'
    index = source / 'index.db'
    if index.is_symlink() or not index.is_file():
        raise ValueError('Missing pinned pnpm 11 store index')
    # This invocation's isolated store is quiescent after pnpm exits. Recover
    # any committed WAL rows and make the copied index independent of sidecars.
    connection = sqlite3.connect(index)
    try:
        if connection.execute('PRAGMA integrity_check').fetchone()[0] != 'ok':
            raise ValueError('pnpm index integrity check failed')
        if connection.execute('PRAGMA journal_mode=DELETE').fetchone()[0] != 'delete':
            raise ValueError('pnpm index could not be exported without WAL')
    finally:
        connection.close()
    rows = []
    for directory, dirs, files in os.walk(source / 'files', followlinks=False):
        for name in dirs:
            if (Path(directory) / name).is_symlink():
                raise ValueError('Symlink in pnpm CAS source')
        for name in files:
            path = Path(directory) / name
            relative = path.relative_to(source / 'files')
            expected = ''.join(relative.parts).removesuffix('-exec')
            if path.is_symlink() or len(relative.parts) != 2 or not re.fullmatch(r'[0-9a-f]{128}', expected):
                raise ValueError('Unexpected pnpm CAS file path')
            value = hashlib.sha512()
            with path.open('rb') as handle:
                for chunk in iter(lambda: handle.read(1024 * 1024), b''):
                    value.update(chunk)
            if value.hexdigest() != expected:
                raise ValueError('pnpm CAS SHA-512 / 摘要不匹配')
            rows.append({'path': 'v11/files/' + relative.as_posix(), 'sha512': expected, 'bytes': path.stat().st_size})
    if not rows:
        raise ValueError('Empty pnpm dependency store')
    target = Path(destination) / 'v11'; target.mkdir(parents=True)
    shutil.copytree(source / 'files', target / 'files', symlinks=False)
    shutil.copyfile(index, target / 'index.db')
    # pnpm's projects/* bookkeeping records absolute importer paths; it is not
    # package source and is reconstructed by offline install, so never publish it.
    return sorted(rows, key=lambda row: row['path'])


def npm_source_lock(lock_path, label, supplements):
    """Hydrate missing historical registry digests from reviewed, frozen evidence.

    Never edit the application lock or claim newly retrieved digests were present
    when the historical binaries were built. No live metadata resolution occurs.
    """
    pinned = json.loads(Path(lock_path).read_bytes())
    packages = pinned.get('packages')
    if not isinstance(packages, dict) or not packages:
        raise ValueError('Only npm package-lock packages format is supported')
    needed = {name for name, record in packages.items()
              if name and (not record.get('resolved') or not record.get('integrity'))}
    supplement = supplements.get(label, {})
    if needed and (supplement.get('packageLockSha256') != sha256(lock_path)
                   or set(supplement.get('packages', {})) != needed):
        raise ValueError('Missing or mismatched frozen npm supplement / lock: ' + label)
    for name in sorted(needed):
        record = packages[name]
        extra = supplement['packages'][name]
        package = record.get('name') or name.rsplit('node_modules/', 1)[-1]
        version = record.get('version', '')
        if (not re.fullmatch(r'(?:@[a-z0-9._-]+/)?[a-z0-9._-]+', package)
                or not re.fullmatch(r'\d+\.\d+\.\d+(?:[-+][0-9A-Za-z.+-]+)?', version)
                or extra.get('name') != package or extra.get('version') != version):
            raise ValueError('npm supplement package/version mismatch: ' + name)
        expected_metadata = 'https://registry.npmjs.org/' + quote(package, safe='@') + '/' + quote(version, safe='')
        parsed = urlsplit(extra.get('resolved', ''))
        if (extra.get('metadataUrl') != expected_metadata or parsed.scheme != 'https'
                or parsed.netloc != 'registry.npmjs.org' or not parsed.path.endswith('.tgz')
                or parsed.query or parsed.fragment or not extra.get('integrity')):
            raise ValueError('Invalid registry npm supplement: ' + name)
        for field in ('resolved', 'integrity'):
            if record.get(field) and record[field] != extra[field]:
                raise ValueError('npm supplement conflicts with historical ' + field + ': ' + name)
            record[field] = extra[field]
    return pinned, needed


def collect_npm(app, tree, cache, stage, components, lock):
    npm = os.environ.get('SOURCE_NPM', 'npm')
    environment = {'npm_config_cache': str(cache / 'npm-cache'), 'npm_config_ignore_scripts': 'true',
                   'npm_config_audit': 'false', 'npm_config_fund': 'false'}
    roots = [('frontend', app), ('sub-store-toolchain', app / 'scripts/sub-store/toolchain')]
    verified_inputs = {}
    for label, source in roots:
        lock_path = source / 'package-lock.json'
        pinned, supplemented = npm_source_lock(lock_path, label, lock.get('npmSupplement', {}))
        # npm installs from a separate, fully pinned lock. The historical app
        # snapshot is never rewritten to make its incomplete lock look complete.
        install_root = stage / ('npm-install-' + label); install_root.mkdir()
        shutil.copyfile(source / 'package.json', install_root / 'package.json')
        write_json(install_root / 'package-lock.json', pinned)
        before = sha256(install_root / 'package-lock.json')
        run([npm, 'ci', '--ignore-scripts', '--include=dev', '--include=optional', '--no-audit', '--no-fund'], install_root, environment, stage / (label + '-npm.log'))
        if sha256(install_root / 'package-lock.json') != before:
            raise ValueError('npm ci changed the frozen source package-lock.json')
        packages, inventory = pinned.get('packages'), []
        if not packages:
            raise ValueError('Only npm package-lock packages format is supported')
        sources = tree / 'dependencies/npm' / label / 'packages'; sources.mkdir(parents=True)
        extracted = {}
        for name, record in sorted(packages.items()):
            if not name:
                continue
            url, integrity = record.get('resolved'), record.get('integrity')
            if not url or not url.startswith('https://') or not integrity:
                raise ValueError('Unpinned/non-HTTPS npm dependency: ' + name)
            parsed = urlsplit(url)
            if parsed.username or parsed.password or parsed.query or parsed.fragment:
                raise ValueError('Credential-bearing npm dependency URL is not publishable: ' + name)
            identity = hashlib.sha256((url + '\n' + integrity).encode()).hexdigest()
            cached = cache / 'npm-tarballs' / (identity + '.tgz'); cached.parent.mkdir(parents=True, exist_ok=True)
            if not cached.exists():
                temporary = cached.with_suffix('.partial')
                try:
                    with urllib.request.urlopen(urllib.request.Request(url, headers={'User-Agent': 'PPClash-source-delivery/1'}), timeout=120) as reader, temporary.open('wb') as writer:
                        shutil.copyfileobj(reader, writer)
                    validate_npm_integrity(temporary, integrity); temporary.rename(cached)
                finally:
                    if temporary.exists(): temporary.unlink()
            validate_npm_integrity(cached, integrity)
            target = sources / (identity + '.tgz')
            shutil.copyfile(cached, target)
            expanded = sources / identity
            if not expanded.exists():
                extract_archive(cached, expanded)
                extracted[identity] = source_file_hashes(expanded)
                verified_inputs.update(extracted[identity])
            # npm's installed copy qualifies only if its bytes still match the
            # corresponding member of this specific integrity-checked tarball.
            installed = sources.parent / safe_path(name)
            for path, digest in extracted[identity].items():
                member = path.relative_to(expanded)
                if member.parts[0] == 'package':
                    verified_inputs[installed / member.relative_to('package')] = digest
            inventory.append({'lockPath': name, 'version': record['version'], 'url': url, 'integrity': integrity,
                              'sourceBasis': 'registry-supplement' if name in supplemented else 'application-lock',
                              'sha256': sha256(cached), 'archive': target.relative_to(tree).as_posix(),
                              'source': expanded.relative_to(tree).as_posix()})
        # Installed source tree covers direct/dev dependencies; raw verified tarballs
        # also retain every locked foreign-platform optional package.
        target = tree / 'dependencies/npm' / label / 'node_modules'
        shutil.move(str(install_root / 'node_modules'), target)
        clean_dependency_metadata(target)
        for name in ('package.json', 'package-lock.json'):
            shutil.copyfile(source / name, target.parent / name)
        shutil.copyfile(install_root / 'package-lock.json', target.parent / 'source-package-lock.json')
        write_json(tree / ('evidence/npm-' + label + '.json'), inventory)
        components.append({'name': 'npm ' + label + ' dependencies (production/dev/all locked optional)', 'version': 'package-lock.json',
                           'packages': len(inventory), 'source': target.parent.relative_to(tree).as_posix(),
                           'checksums': 'evidence/npm-' + label + '.json'})
    return verified_inputs


def collect_substore(app, tree, cache, stage, components):
    lock = json.loads((app / 'scripts/sub-store/upstream-lock.json').read_bytes())
    if not re.fullmatch(r'[0-9a-f]{40}', lock.get('commit', '')):
        raise ValueError('Sub-Store requires a full upstream commit')
    archive = download('https://codeload.github.com/' + lock['repository'] + '/tar.gz/' + lock['commit'],
                       cache / ('downloads/sub-store-' + lock['commit'] + '.tar.gz'), lock['archiveSha256'],
                       [ROOT / ('.cache/sub-store-reference-20261121/upstream-' + lock['version'] + '.tar.gz')])
    upstream = tree / 'upstream/sub-store'
    copy_archive_source(archive, upstream, stage)
    require_hash(upstream, 'backend/pnpm-lock.yaml', lock['upstreamLockSha256'])
    package = json.loads((upstream / 'backend/package.json').read_bytes())
    if package.get('packageManager') != lock['packageManager']:
        raise ValueError('Sub-Store package manager differs from lock')
    patched = tree / 'adapted/sub-store'
    patched.parent.mkdir(parents=True, exist_ok=True)
    shutil.copytree(upstream, patched, symlinks=True)
    patch = app / 'scripts/sub-store/strict-errors.patch'
    # This is the exact patch exported from the selected application commit.
    run(['patch', '--batch', '--fuzz=0', '-p1', '-i', patch], patched)
    backend = patched / 'backend'
    corepack = tree / 'dependencies/npm/sub-store-toolchain/node_modules/corepack/dist/pnpm.js'
    if not corepack.is_file():
        raise ValueError('Pinned corepack missing after npm ci')
    node = os.environ.get('SOURCE_NODE', 'node')
    corepack_cache = stage / 'corepack'
    environment = {'COREPACK_HOME': str(corepack_cache), 'COREPACK_ENABLE_DOWNLOAD_PROMPT': '0',
                   'COREPACK_DEFAULT_TO_LATEST': '0', 'COREPACK_ENABLE_STRICT': '1',
                   'npm_config_cache': str(cache / 'npm-cache'), 'npm_config_ignore_scripts': 'true',
                   'XDG_CACHE_HOME': str(cache / 'xdg'), 'PNPM_HOME': str(cache / 'pnpm-home')}
    # Only this invocation's pinned dependency graph may enter the public tree.
    # Never copy a persistent/global store: it can contain private/unrelated packages.
    store = stage / 'pnpm-store'
    before = sha256(backend / 'pnpm-lock.yaml')
    # The pinned pnpm 11 --force also installs foreign-platform optional packages.
    run([node, corepack, 'install', '--frozen-lockfile', '--ignore-scripts', '--ignore-pnpmfile', '--force', '--store-dir', store], backend, environment, stage / 'sub-store-pnpm.log')
    if sha256(backend / 'pnpm-lock.yaml') != before:
        raise ValueError('Frozen pnpm install changed the adapted lock')
    destination = tree / 'dependencies/pnpm/store'; destination.parent.mkdir(parents=True)
    cas_entries = copy_pnpm_store(store, destination)
    write_json(tree / 'evidence/pnpm-store.json', cas_entries)
    # modules.yaml is host-specific bookkeeping containing absolute store paths.
    # It is intentionally omitted; offline install recreates it from the lock/store.
    clean_dependency_metadata(backend / 'node_modules')
    # Corepack's signed registry payload/cache is a build tool, separately delivered.
    if corepack_cache.exists():
        shutil.copytree(corepack_cache, tree / 'dependencies/pnpm/corepack-cache', symlinks=True)
    write_json(tree / 'evidence/sub-store.json', {**lock, 'patch': 'application/scripts/sub-store/strict-errors.patch',
               'patchSha256': sha256(patch), 'adaptedLockSha256': before,
               'installScripts': False, 'store': 'dependencies/pnpm/store'})
    components.append({'name': 'Sub-Store', 'version': lock['version'], 'commit': lock['commit'], 'archiveSha256': lock['archiveSha256'],
                       'source': 'upstream/sub-store', 'adaptedSource': 'adapted/sub-store', 'checksums': 'evidence/sub-store.json'})


def collect_upstreams(app, tree, cache, stage, components, lock):
    resources = json.loads((app / 'scripts/resources.lock.json').read_bytes())
    patch_lock = json.loads((app / 'scripts/android-core-patches/source-lock.json').read_bytes())
    mihomo = lock['mihomo']
    if resources['kernelVersion'] != mihomo['version'] or patch_lock['version'] != mihomo['version']:
        raise ValueError('Mihomo source/binary/patch version conflict')
    archive = download(mihomo['url'], cache / ('downloads/mihomo-' + mihomo['version'] + '.tar.gz'), mihomo['archiveSha256'],
                       [ROOT / ('.cache/release-risk-hardening-20261201/downloads/mihomo-' + mihomo['version'] + '.tar.gz')])
    source = tree / 'upstream/mihomo'; copy_archive_source(archive, source, stage)
    if not (source / 'LICENSE').is_file():
        raise ValueError('Missing Mihomo GPL license')
    patch = require_hash(app, 'scripts/android-core-patches/' + patch_lock['patch'], patch_lock['patchSha256'])
    for name, hashes in patch_lock['files'].items():
        require_hash(source, name, hashes['sourceSha256'])
    adapted = tree / 'adapted/mihomo-android'; adapted.parent.mkdir(parents=True, exist_ok=True)
    shutil.copytree(source, adapted, symlinks=True)
    run(['patch', '--batch', '--fuzz=0', '-p1', '-i', patch], adapted)
    for name, hashes in patch_lock['files'].items():
        require_hash(adapted, name, hashes['patchedSha256'])
    components.append({'name': 'Mihomo', **mihomo, 'source': 'upstream/mihomo', 'adaptedSource': 'adapted/mihomo-android',
                       'patch': 'application/scripts/android-core-patches/' + patch_lock['patch']})
    runtime = json.loads((app / 'scripts/sub-store/android-runtime-lock.json').read_bytes())
    desktop = json.loads((app / 'scripts/sub-store/runtime-lock.json').read_bytes())
    if desktop['version'] != runtime['version']:
        raise ValueError('Desktop/Android Node source version conflict')
    node = runtime['source']
    archive = download(node['url'], cache / 'downloads' / node['archive'], node['sha256'])
    source = tree / 'upstream/node'; copy_archive_source(archive, source, stage)
    verified_node_inputs = source_file_hashes(source)
    if not (source / 'LICENSE').is_file():
        raise ValueError('Missing Node license')
    patches = []
    for label in ('androidPatch', 'darwinPatch', 'linuxHostPatch'):
        value = runtime[label]
        require_hash(app, value['path'], value['sha256'])
        for name, hashes in value['files'].items():
            require_hash(source, name, hashes['before'])
        patch_test = stage / ('node-patch-' + label); patch_test.mkdir()
        for name in value['files']:
            target = patch_test / name; target.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(source / name, target)
        run(['patch', '--batch', '--fuzz=0', '-p1', '-i', app / value['path']], patch_test)
        for name, hashes in value['files'].items():
            require_hash(patch_test, name, hashes['after'])
        patches.append({'name': label, 'path': 'application/' + value['path'], 'sha256': value['sha256']})
    components.append({'name': 'Node.js', 'version': runtime['version'], 'url': node['url'], 'archiveSha256': node['sha256'],
                       'source': 'upstream/node', 'androidPatches': patches})
    return verified_node_inputs


def build_release(ref, output, cache):
    output, cache = Path(output).resolve(), Path(cache).resolve()
    output.mkdir(parents=True, exist_ok=True); cache.mkdir(parents=True, exist_ok=True)
    lock_file = Path(__file__).with_name('source-release-lock.json')
    lock = json.loads(lock_file.read_bytes())
    if lock.get('schema') != 1 or not re.fullmatch(r'[0-9a-f]{40}', lock['mihomo']['commit']):
        raise ValueError('Invalid reviewed source delivery lock')
    with tempfile.TemporaryDirectory(prefix='source-release-', dir=cache) as temporary:
        stage = Path(temporary); tree = stage / 'tree'; tree.mkdir()
        app = tree / 'application'
        commit = snapshot_git(ROOT, ref, app)
        version = json.loads((app / 'package.json').read_bytes())['version']
        metadata = {'schema': 1, 'version': version, 'sourceCommit': commit, 'components': []}
        check_metadata({**metadata, 'components': [{'name': 'PP Clash'}]}, version)
        version_files = [app / 'src-tauri/tauri.conf.json', app / 'src-tauri/tauri.android.conf.json']
        for path in version_files:
            if path.is_file():
                selected = json.loads(path.read_bytes()).get('version')
                if selected and selected != version:
                    raise ValueError('App version conflict: ' + path.name)
        cargo_version = re.search(r'^version\s*=\s*"([^"]+)"', (app / 'src-tauri/Cargo.toml').read_text(), re.M)
        if not cargo_version or cargo_version.group(1) != version:
            raise ValueError('Cargo/application version conflict')
        embedded_lock = app / 'scripts/source-release-lock.json'
        if embedded_lock.exists() and json.loads(embedded_lock.read_bytes()) != lock:
            raise ValueError('Reviewed delivery lock conflicts with selected release lock')
        validate_locked_inputs(app, lock)
        delivery = tree / 'delivery-tools'; delivery.mkdir()
        for path in [Path(__file__), lock_file, ROOT / 'SOURCE_CODE.md']:
            if path.is_file(): shutil.copyfile(path, delivery / path.name)
        (delivery / 'tests').mkdir()
        shutil.copyfile(ROOT / 'scripts/tests/test_source_release.py', delivery / 'tests/test_source_release.py')
        (delivery / 'README.txt').write_text('These source-delivery tools are the reviewed supplement used to assemble this archive.\nThey are separate from the application commit, especially when supplementing historical releases.\n')
        metadata['components'].append({'name': 'PP Clash', 'version': version, 'commit': commit, 'source': 'application'})
        metadata['components'].append({'name': 'Source delivery tools (supplement)', 'version': '1', 'source': 'delivery-tools',
                                       'lockSha256': sha256(lock_file), 'builderSha256': sha256(Path(__file__))})
        # Source licenses are copied before dependency installs; no generated app
        # files or private working-tree material are copied into this snapshot.
        verified_inputs = collect_upstreams(app, tree, cache, stage, metadata['components'], lock)
        verified_inputs.update(collect_go(app, tree, cache, stage, metadata['components'], lock))
        cargo_provenance = collect_cargo(app, tree, cache, stage, metadata['components'])
        verified_inputs.update(collect_npm(app, tree, cache, stage, metadata['components'], lock))
        collect_substore(app, tree, cache, stage, metadata['components'])
        # Verify all committed application bytes still match a clean snapshot.
        pristine = stage / 'pristine'; snapshot_git(ROOT, commit, pristine)
        if tree_entries(app) != tree_entries(pristine):
            raise ValueError('Source collection changed committed application files')
        (tree / 'REBUILD.md').write_text(REBUILD_TEXT)
        write_json(tree / 'evidence/source-inputs.json', {'schema': 1, 'sourceCommit': commit, 'version': version,
                   'deliveryLockSha256': sha256(lock_file), 'inputs': [
                       {'path': str(path.relative_to(tree)), 'sha256': sha256(path)} for path in sorted(app.glob('scripts/**/*.json'))
                       if path.name.endswith('lock.json') or path.name == 'resources.lock.json']})
        path_evidence = audit_local_paths(
            tree, pristine, {'stage': stage, 'cache': cache, 'checkout': ROOT, 'home': Path.home()},
            verified_inputs, cargo_provenance=cargo_provenance,
        )
        write_json(tree / 'evidence/historical-paths.json', path_evidence)
        shutil.rmtree(pristine)
        name = 'PP_Clash-' + version
        completed = stage / 'completed'; completed.mkdir()
        archive = completed / (name + '-corresponding-source.tar.gz')
        manifest_path = completed / (name + '-source-manifest.json')
        licenses = completed / (name + '-licenses.zip')
        manifest = archive_tree(tree, archive, metadata)
        verify_archive(archive, manifest, version)
        write_json(manifest_path, manifest)
        license_bundle(tree, licenses, metadata)
        for artifact in (archive, manifest_path, licenses):
            artifact.replace(output / artifact.name)
        print(json.dumps({'version': version, 'sourceCommit': commit, 'archive': archive.name, 'manifest': manifest_path.name,
                          'licenses': licenses.name, 'archiveSha256': manifest['archiveSha256']}, indent=2))
        return manifest


REBUILD_TEXT = '''# Rebuilding PP Clash from this source delivery

`application/` is the exact Git commit in SOURCE-MANIFEST.json. `delivery-tools/`
contains separately identified source-delivery tooling. Upstream source, local
patches, adapted source, dependency locks, source packages and evidence accompany it.
Generated host installation metadata and command shims are omitted and recreated
by frozen offline installation. Historical public application files containing
old build path examples are retained only byte-for-byte from the selected commit.
Files from locked dependency archives sharing the home directory prefix are retained
only when they match the verified archive and contain no current staging, cache,
or checkout path. evidence/historical-paths.json records relative files and
categories without repeating the actual machine paths. Newly generated local paths
are rejected.
Do not copy the author's signing keys or credentials: use your own certificate/key.
Official signatures and byte-identical builds are not promised.

Frontend: copy dependencies/npm/frontend/node_modules into application/node_modules,
or populate an isolated npm cache with `npm cache add --ignore-scripts PATH.tgz`
for the verified tarballs in dependencies/npm/frontend/packages, then run
`npm ci --offline --ignore-scripts --include=dev` in a separate build copy of
application after copying dependencies/npm/frontend/source-package-lock.json
over that copy's package-lock.json. The original application lock is unchanged.
For historical locks missing resolved/integrity fields, the source lock freezes
exact-version registry metadata retrieved later. evidence/npm-frontend.json
distinguishes registry-supplement from application-lock. This supplements the
available source inputs; it does not prove the bytes used in historical binaries.
Package install
scripts were disabled during delivery. Native tooling may require a trusted,
platform-appropriate build step before `npm run build` / Tauri packaging.

Rust: merge dependencies/cargo/config.toml into application/.cargo/config.toml,
adjust its directory relative to that config file, then use cargo --offline
--locked. Cargo vendor includes locked dependencies for every target, not only
the machine that generated this archive. Build the platform using application/README
and the scripts in application/scripts. The host Rust toolchain is a prerequisite.

Go: set GOPROXY=file://ABSOLUTE_PATH/dependencies/go/proxy, GOSUMDB=off,
GOFLAGS=-mod=readonly, GOWORK=off. The zip files, .mod/.info and go.sum checksums
are supplied; expanded module source is in dependencies/go/modules. The exact
Gomobile/Gobind graph has its own go.mod/go.sum in dependencies/go/gomobile-tools.
Android wrapper code is application/src-tauri/android-core. To build patched
Mihomo, follow application/scripts/prepare-android-core.py and build-android.sh;
the original source, server-lifecycle.patch and adapted source are included.

Sub-Store: original source is upstream/sub-store; adapted/sub-store has the
strict-errors patch already applied. Copy/point the supplied pinned Corepack
(toolchain npm dependencies) at dependencies/pnpm/corepack-cache, then in its
backend run `pnpm install --offline --frozen-lockfile --ignore-scripts --store-dir
ABSOLUTE_PATH/dependencies/pnpm/store`, followed by `node bundle-esbuild.js`.
Do not apply the strict-errors patch a second time to adapted source.

Node: upstream/node is the full official source release (including its bundled
third-party notices). Android target, Linux host and Darwin host patches and
before/after hashes are in application/scripts/sub-store/android-runtime-lock.json.
Apply the Android patch plus only the host-specific patch on clean upstream
source; use application/scripts/sub-store/build-android-runtime.cjs for the
configuration, NDK/API requirements, smoke checks and output validation.

Scope and external build prerequisites: this delivery supplies application,
Mihomo/Go, Node, Sub-Store, npm/pnpm and Cargo source inputs. General-purpose
compilers, host OS SDK/system libraries, Android SDK/NDK/JDK/Gradle, Maven build
plugins and their separately licensed platform libraries are not bundled here.
The npm registry tarballs include all locked optional native package variants;
some such upstream packages distribute prebuilt binaries in their preferred
registry package. This delivery does not assert that those binaries' separate
upstream native projects are fully vendored. Consult their notices/source
repositories when rebuilding those optional tools. Geodata is data, separately
identified by application/scripts/resources.lock.json, not compiled program source.
These boundaries are disclosed; this archive does not promise a network-free
Android/system-toolchain bootstrap or complete legal immunity.
'''


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--ref', default='HEAD', help='Exact application Git ref to export')
    parser.add_argument('--output', type=Path, default=ROOT / 'artifacts')
    parser.add_argument('--cache', type=Path, default=ROOT / '.cache/source-release')
    parser.add_argument('--verify', action='store_true')
    parser.add_argument('--archive', type=Path)
    parser.add_argument('--manifest', type=Path)
    parser.add_argument('--version')
    args = parser.parse_args()
    try:
        if args.verify:
            if not args.archive or not args.manifest or not args.version:
                parser.error('--verify requires --archive, --manifest, --version')
            verify_archive(args.archive, args.manifest, args.version)
            print('Verified corresponding-source archive: ' + args.archive.name)
        else:
            build_release(args.ref, args.output, args.cache)
    except (ValueError, OSError, subprocess.SubprocessError) as error:
        parser.exit(1, str(error) + '\n')


if __name__ == '__main__':
    main()
