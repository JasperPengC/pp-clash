#!/usr/bin/env node
// The same approved notices are included by every installer.
import fs from 'node:fs';
import path from 'node:path';
import { createHash } from 'node:crypto';
import { fileURLToPath } from 'node:url';

const DOCUMENTS = ['LICENSE', 'THIRD_PARTY_NOTICES.md', 'SOURCE_CODE.md', 'PROJECT_POLICY.md', 'PRIVACY.md'];
const LICENSES = ['mihomo.txt', 'sub-store.txt', 'node.txt', 'phosphor-icons.txt', 'lucide.txt', 'apache-2.0.txt'];

function readFile(root, relative) {
  const file = path.join(root, relative);
  if (!fs.lstatSync(file).isFile() || fs.lstatSync(file).isSymbolicLink()) {
    throw new Error(`许可材料必须是普通文件：${relative}`);
  }
  const resolved = fs.realpathSync(file);
  if (!resolved.startsWith(`${fs.realpathSync(root)}${path.sep}`)) throw new Error(`许可文件越界：${relative}`);
  const data = fs.readFileSync(file);
  if (!data.length) throw new Error(`许可材料不能为空：${relative}`);
  return data;
}

function expectedFiles(root) {
  const json = file => JSON.parse(readFile(root, file));
  const version = json('package.json').version;
  if (!/^\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?$/.test(version)) throw new Error('应用版本无效');
  const files = new Map(DOCUMENTS.map(file => [file, readFile(root, file)]));
  for (const file of LICENSES) files.set(`licenses/${file}`, readFile(root, `licenses/${file}`));
  files.set('source-location.json', Buffer.from(`${JSON.stringify({
    schema: 1,
    applicationVersion: version,
    mihomoVersion: json('scripts/resources.lock.json').kernelVersion,
    subStoreVersion: json('scripts/sub-store/upstream-lock.json').version,
    release: `https://github.com/JasperPengC/pp-clash/releases/tag/v${version}`,
    sourceArchive: `https://github.com/JasperPengC/pp-clash/releases/download/v${version}/PP_Clash-${version}-corresponding-source.tar.gz`,
    sourceManifest: `https://github.com/JasperPengC/pp-clash/releases/download/v${version}/PP_Clash-${version}-source-manifest.json`,
    terms: 'Third-party licenses apply to their respective components. Source access does not require a purchase or account with the project.',
  }, null, 2)}\n`));
  const hashes = [...files].sort(([a], [b]) => a.localeCompare(b, 'en')).map(([file, data]) =>
    `${createHash('sha256').update(data).digest('hex')}  ${file}\n`).join('');
  files.set('SHA256SUMS', Buffer.from(hashes));
  return files;
}

export function prepareLegal(root, { check = false } = {}) {
  root = path.resolve(root);
  const files = expectedFiles(root);
  const output = path.join(root, 'src-tauri/resources/legal');
  if (fs.existsSync(output) && fs.lstatSync(output).isSymbolicLink()) throw new Error('许可输出目录不能是符号链接');
  if (check) {
    for (const [relative, data] of files) {
      if (!readFile(output, relative).equals(data)) throw new Error(`许可材料已变更或被修改：${relative}`);
    }
    const entries = fs.readdirSync(output, { recursive: true, withFileTypes: true });
    if (entries.some(item => !item.isFile() && !item.isDirectory())) throw new Error('许可输出包含链接或特殊文件');
    const actual = entries.filter(item => item.isFile());
    if (actual.length !== files.size) throw new Error('许可输出包含意外文件');
    return output;
  }
  fs.mkdirSync(path.dirname(output), { recursive: true });
  const stage = fs.mkdtempSync(path.join(path.dirname(output), '.legal-'));
  const previous = `${stage}-previous`;
  try {
    for (const [relative, data] of files) {
      const file = path.join(stage, relative);
      fs.mkdirSync(path.dirname(file), { recursive: true });
      fs.writeFileSync(file, data);
    }
    if (fs.existsSync(output)) fs.renameSync(output, previous);
    try { fs.renameSync(stage, output); }
    catch (error) {
      if (fs.existsSync(previous)) fs.renameSync(previous, output);
      throw error;
    }
  } finally {
    fs.rmSync(stage, { recursive: true, force: true });
    fs.rmSync(previous, { recursive: true, force: true });
  }
  return output;
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const args = process.argv.slice(2);
  const index = args.indexOf('--root');
  const root = index >= 0 ? args[index + 1] : fileURLToPath(new URL('..', import.meta.url));
  if (index >= 0 && (!root || root.startsWith('--'))) throw new Error('--root 需要目录');
  console.log(`许可材料${args.includes('--check') ? '校验' : '准备'}完成：${prepareLegal(root, { check: args.includes('--check') })}`);
}
