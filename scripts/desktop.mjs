import { execFileSync } from 'node:child_process';
import { copyFileSync, mkdirSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

process.chdir(fileURLToPath(new URL('..', import.meta.url)));
const [mode = 'build', ...args] = process.argv.slice(2);
if (!['build','dev','bundle','test','smoke'].includes(mode)) throw Error('Unknown desktop command');
const run = (command, argv) => execFileSync(command, argv, {stdio:'inherit'});
const rust = execFileSync('rustc', ['-vV'], {encoding:'utf8'});
const host = /^host: (.+)$/m.exec(rust)[1].trim();
const version = /^release: (\d+)\.(\d+)/m.exec(rust);
const toolchain = process.env.PPCLASH_GPUI_TOOLCHAIN || (Number(version[2]) < 100 ? '1.100.0' : '');
const target = args.includes('--target') ? args[args.indexOf('--target') + 1] : undefined;
const release = (mode === 'bundle' && !args.includes('--debug')) || args.includes('--release');
const profile = release ? 'release' : 'debug';
const triple = target || host;
const ext = triple.includes('windows') ? '.exe' : '';
const name = 'ppclash-desktop';
const cargo = (cmd, crate) => run('cargo', [
  ...(toolchain ? ['+' + toolchain] : []), cmd, '--locked', '--manifest-path', 'crates/' + crate + '/Cargo.toml',
  ...(target ? ['--target', target] : []), ...(release ? ['--release'] : []),
  '--target-dir', 'crates/' + crate + '/target',
]);
if (mode === 'test') {
  cargo('test','app-core');
  cargo('test','desktop-gpui');
} else {
  cargo('build','desktop-gpui');
  const source = join('crates/desktop-gpui/target',target || '', profile,name + ext);
  const dest = join(process.env.CARGO_TARGET_DIR || 'src-tauri/target', target || '', profile);
  mkdirSync(dest, {recursive:true});
  if (mode === 'bundle') {
    mkdirSync('src-tauri/binaries', {recursive:true});
    copyFileSync(source, 'src-tauri/binaries/' + name + '-' + triple + ext);
    const config = JSON.stringify({bundle:{externalBin:['binaries/' + name]}});
    run(process.execPath,['node_modules/@tauri-apps/cli/tauri.js','build','--config',config,...args]);
  } else {
    copyFileSync(source,join(dest,name + ext));
    if (mode === 'dev') run(process.execPath,['node_modules/@tauri-apps/cli/tauri.js','dev',...args]);
    if (mode === 'smoke') {
      run(process.execPath,['scripts/smoke-gpui.mjs',source]);
      process.env.VITE_DESKTOP_SMOKE = '1';
      run(process.execPath, [process.env.npm_execpath, 'run', 'build']);
      run('cargo',['build' ,'--locked','--manifest-path','src-tauri/Cargo.toml']);
      run(process.execPath,['scripts/smoke-desktop.mjs',join(dest,'ppclash'+ext)]);
    }
  }
}
