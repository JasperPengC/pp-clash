#!/usr/bin/env python3
"""校验发布引用及完整安装包清单；不连接 GitHub。"""
import argparse
import hashlib
import json
from pathlib import Path, PurePosixPath
import re
import runpy
import shutil
import stat
import zipfile


def verify_licenses(archive, version, source_commit, source_manifest=None, is_license_path=None):
    """核对许可附件的完整清单，不向磁盘解包不受信内容。"""
    with zipfile.ZipFile(archive) as bundle:
        members = bundle.infolist()
        if len(members) > 20000 or sum(item.file_size for item in members) > 128 * 1024 * 1024:
            raise ValueError("许可附件超过安全大小限制")
        paths = {}
        for item in members:
            name = item.filename
            path = PurePosixPath(name)
            mode = item.external_attr >> 16
            if (not name or name != path.as_posix() or path.is_absolute()
                    or any(part in ('', '.', '..') for part in name.split('/'))
                    or '\\' in name or ':' in name or item.is_dir()
                    or stat.S_IFMT(mode) not in (0, stat.S_IFREG) or name in paths or item.flag_bits & 1
                    or item.file_size > 32 * 1024 * 1024):
                raise ValueError(f"许可附件有不安全或重复路径：{name}")
            paths[name] = item
        if 'LICENSES-MANIFEST.json' not in paths:
            raise ValueError("许可附件缺少 LICENSES-MANIFEST.json")
        if paths['LICENSES-MANIFEST.json'].file_size > 4 * 1024 * 1024:
            raise ValueError("许可附件清单过大")
        manifest = json.loads(bundle.read('LICENSES-MANIFEST.json'))
        if (manifest.get('schema') != 1 or manifest.get('version') != version
                or manifest.get('sourceCommit') != source_commit):
            raise ValueError("许可附件版本或源提交与源码清单不一致")
        entries = manifest.get('entries')
        if not isinstance(entries, list):
            raise ValueError("许可附件清单缺少文件条目")
        expected = {}
        for entry in entries:
            name = entry.get('path') if isinstance(entry, dict) else None
            if not isinstance(name, str) or name in expected or name == 'LICENSES-MANIFEST.json':
                raise ValueError("许可附件清单有重复或无效条目")
            expected[name] = entry
        if set(expected) != set(paths) - {'LICENSES-MANIFEST.json'} or not expected:
            raise ValueError("许可附件文件与清单不匹配")
        if source_manifest is not None:
            source_files = {entry['path']: entry for entry in source_manifest['entries']
                            if entry['type'] == 'file' and is_license_path(entry['path'])}
            if set(expected) != set(source_files):
                raise ValueError("许可附件未完整对应源码中的许可与声明")
            for name, entry in expected.items():
                if any(entry.get(field) != source_files[name].get(field) for field in ('sha256', 'bytes')):
                    raise ValueError(f"许可附件与源码中的文本不一致：{name}")
        for name, entry in expected.items():
            item = paths[name]
            if item.file_size != entry.get('bytes'):
                raise ValueError(f"许可附件文件大小不匹配：{name}")
            digest = hashlib.sha256()
            with bundle.open(item) as stream:
                for chunk in iter(lambda: stream.read(1024 * 1024), b''):
                    digest.update(chunk)
            if digest.hexdigest() != entry.get('sha256'):
                raise ValueError(f"许可附件摘要不匹配：{name}")


def verify_source_delivery(version, found, source_commit=None):
    prefix = f"PP_Clash-{version}"
    manifest_file = found[f"{prefix}-source-manifest.json"][0]
    if manifest_file.stat().st_size > 64 * 1024 * 1024:
        raise ValueError("源码清单超过安全大小限制")
    metadata = json.loads(manifest_file.read_bytes())
    if not isinstance(metadata, dict) or not re.fullmatch(r'[0-9a-f]{40}', str(metadata.get('sourceCommit', ''))):
        raise ValueError("源码清单缺少完整源提交")
    if source_commit is not None and metadata['sourceCommit'] != source_commit:
        raise ValueError("源码清单与本次发布的源提交不一致")
    verifier = runpy.run_path(str(Path(__file__).with_name('prepare-source-release.py')))
    verifier['verify_archive'](found[f"{prefix}-corresponding-source.tar.gz"][0], metadata, version)
    verify_licenses(found[f"{prefix}-licenses.zip"][0], version, metadata['sourceCommit'], metadata,
                    verifier['is_license_path'])


def validate_ref(version, ref, publish):
    expected = f"refs/tags/v{version}"
    if (ref.startswith("refs/tags/") or publish) and ref != expected:
        raise ValueError(f"发布标签必须与应用版本一致：需要 {expected}，实际 {ref}")


def validate_files(version, directory, verify_checksums=False, android=False, source=False, source_commit=None):
    if source_commit is not None and (not source or not re.fullmatch(r'[0-9a-f]{40}', source_commit)):
        raise ValueError("--source-commit 需要 --source 和完整源提交")
    names = {f"PP_Clash-{version}-macos-{arch}.dmg" for arch in ("x86_64", "aarch64")}
    names.update(f"PP_Clash-{version}-windows-{arch}-setup.exe" for arch in ("amd64", "arm64"))
    names.update(f"PP_Clash-{version}-linux-{arch}.{ext}"
                 for arch in ("amd64", "arm64") for ext in ("deb", "rpm", "AppImage"))
    if android:
        names.update(f"ppclash-android-{abi}-v{version}.apk" for abi in ("arm64-v8a", "x86_64"))
        names.add(f"ppclash-android-v{version}.aab")
    if source:
        names.update(f"PP_Clash-{version}-{suffix}" for suffix in (
            'corresponding-source.tar.gz', 'source-manifest.json', 'licenses.zip'))
    found = {}
    unexpected = []
    for path in directory.rglob("*"):
        if path.is_dir() and not path.is_symlink():
            continue
        if path.name == "SHA256SUMS" and path.parent == directory:
            continue
        if path.name in names:
            found.setdefault(path.name, []).append(path)
        else:
            unexpected.append(path.relative_to(directory).as_posix())
    duplicates = sorted(name for name, paths in found.items() if len(paths) > 1)
    missing = sorted(names - found.keys())
    if duplicates:
        raise ValueError(f"安装包存在重复文件名：{duplicates}")
    if missing or unexpected:
        raise ValueError(f"安装包清单不匹配；缺少 {missing}；多出 {sorted(unexpected)}")

    manifest = directory / "SHA256SUMS"
    if manifest.is_symlink():
        raise ValueError("校验清单不能是符号链接")
    if verify_checksums and not manifest.is_file():
        raise ValueError("发布前缺少 SHA256SUMS 校验清单")

    for name in sorted(names):
        path = found[name][0]
        if path.is_symlink() or not path.is_file() or path.stat().st_size == 0:
            raise ValueError(f"发布附件必须是非空普通文件：{name}")
    if source:
        verify_source_delivery(version, found, source_commit)

    lines = []
    for name in sorted(names):
        path = found[name][0]
        if path.is_symlink() or not path.is_file() or path.stat().st_size == 0:
            raise ValueError(f"安装包必须是非空普通文件：{name}")
        digest = hashlib.sha256()
        with path.open("rb") as source:
            for chunk in iter(lambda: source.read(1024 * 1024), b""):
                digest.update(chunk)
        lines.append(f"{digest.hexdigest()}  {name}\n")
    checksums = "".join(lines).encode("utf-8")
    if manifest.exists() and manifest.read_bytes() != checksums:
        raise ValueError("安装包与 SHA256SUMS 不一致，保留原校验清单并停止发布")

    for name in sorted(names):
        path = found[name][0]
        if path.parent != directory:
            shutil.move(str(path), str(directory / name))
    for path in sorted((p for p in directory.rglob("*") if p.is_dir() and not p.is_symlink()),
                       key=lambda p: len(p.parts), reverse=True):
        try:
            path.rmdir()
        except OSError:
            pass

    if not manifest.exists():
        manifest.write_bytes(checksums)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    refs = commands.add_parser("ref")
    refs.add_argument("--version", required=True)
    refs.add_argument("--ref", required=True)
    refs.add_argument("--publish", choices=("true", "false"), default="false")
    files = commands.add_parser("files")
    files.add_argument("--version", required=True)
    files.add_argument("--directory", type=Path, required=True)
    files.add_argument("--verify-checksums", action="store_true",
                       help="校验已有 SHA256SUMS；缺失或不匹配时禁止发布")
    files.add_argument("--android", action="store_true", help="同时要求 Android 两种 ABI 的 APK 和 AAB")
    files.add_argument("--source", action="store_true", help="同时要求并核验对应源码、源码清单及许可附件")
    files.add_argument("--source-commit", help="源码附件必须对应的完整 Git 提交")
    args = parser.parse_args()
    try:
        if not re.fullmatch(r"\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?(?:\+[0-9A-Za-z.-]+)?", args.version):
            raise ValueError("应用版本不是合法的发布版本号")
        if args.command == "ref":
            validate_ref(args.version, args.ref, args.publish == "true")
        else:
            validate_files(args.version, args.directory, args.verify_checksums, args.android, args.source, args.source_commit)
    except (ValueError, OSError, KeyError, TypeError, zipfile.BadZipFile) as error:
        parser.exit(1, f"发布校验失败：{error}\n")
    print("发布校验通过")


if __name__ == "__main__":
    main()
