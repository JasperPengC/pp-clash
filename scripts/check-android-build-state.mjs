#!/usr/bin/env node
// Seal preparatory inputs/outputs before credentials are made available.
import fs from 'node:fs';
import path from 'node:path';
import crypto from 'node:crypto';

const root = process.cwd();
const statePath = '.cache/android-build/prepared.json';
const toolchain = { androidHome: process.env.ANDROID_HOME, ndkHome: process.env.NDK_HOME };
const roots = [
  'package.json', 'package-lock.json', 'scripts/build-android.sh', 'scripts/configure-android.mjs',
  'scripts/check-android-build-state.mjs', 'scripts/prepare-android-core.py', 'scripts/prepare-android-geodata.py',
  'scripts/resources.lock.json', 'scripts/android-core-patches', 'scripts/sub-store',
  'src-tauri/android-core', 'src-tauri/resources/sub-store', 'src-tauri/gen/android',
  '.cache/android-core-patched', '.cache/android-build/mihomo.aar', '.cache/android-build/bin/gomobile',
  '.cache/android-build/bin/gobind',
];
const required = ['package.json', 'package-lock.json', 'src-tauri/gen/android/app/build.gradle.kts',
  '.cache/android-core-patched/core', '.cache/android-build/mihomo.aar',
  '.cache/android-build/bin/gomobile', '.cache/android-build/bin/gobind'];
const excluded = new Set(['node_modules', '.cache', '.git', '.gradle', '.idea', 'build', 'target']);

function snapshot() {
  for (const name of required) if (!fs.existsSync(name)) throw new Error(`missing prepared input/output: ${name}`);
  const entries = {};
  function visit(relative) {
    if (!fs.existsSync(relative)) return;
    const stat = fs.lstatSync(relative);
    if (stat.isDirectory()) {
      for (const name of fs.readdirSync(relative).sort()) if (!excluded.has(name)) visit(path.join(relative, name));
    } else if (stat.isFile()) {
      const hash = crypto.createHash('sha256');
      const fd = fs.openSync(relative, 'r');
      try {
        const buffer = Buffer.alloc(1024 * 1024);
        let count;
        while ((count = fs.readSync(fd, buffer, 0, buffer.length, null)) > 0) hash.update(buffer.subarray(0, count));
      } finally { fs.closeSync(fd); }
      entries[relative.split(path.sep).join('/')] = { bytes: stat.size, sha256: hash.digest('hex') };
    } else throw new Error(`unsupported prepared input/output: ${relative}`);
  }
  for (const name of roots) visit(name);
  return entries;
}

try {
  if (process.argv.length !== 3 || !['write', 'verify'].includes(process.argv[2])) throw new Error('usage: check-android-build-state.mjs write|verify');
  const entries = snapshot();
  if (process.argv[2] === 'write') {
    fs.writeFileSync(statePath, JSON.stringify({ schemaVersion: 1, root, toolchain, entries }, null, 2) + '\n', { mode: 0o600 });
    console.log('Android preparation state sealed');
  } else {
    const state = JSON.parse(fs.readFileSync(statePath, 'utf8'));
    if (state.schemaVersion !== 1 || state.root !== root || JSON.stringify(state.toolchain) !== JSON.stringify(toolchain) || !state.entries || Object.keys(state.entries).length !== Object.keys(entries).length) throw new Error('preparation state is missing or incompatible; run --prepare first');
    for (const [name, value] of Object.entries(entries)) {
      if (state.entries[name]?.sha256 !== value.sha256 || state.entries[name]?.bytes !== value.bytes) throw new Error(`prepared input/output changed: ${name}; run --prepare again`);
    }
    console.log('Android preparation state verified');
  }
} catch (error) {
  console.error(`Android preparation rejected: ${error.message}`);
  process.exitCode = 1;
}
