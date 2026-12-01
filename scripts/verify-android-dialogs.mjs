// Run the reusable screen suite in a disposable APK; never replace an existing package.
import { spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, realpathSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve, sep } from 'node:path';
import { fileURLToPath } from 'node:url';

const repo = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const args = process.argv.slice(2);
if (args.includes('--help') || !args[0]) {
  console.log('Usage: node scripts/verify-android-dialogs.mjs <isolated Gradle project under .cache> [adb serial]\nRequires a VITE_DEVICE_QA=1 .dialogqa arm64 debug APK and its androidTest APK. Saves evidence and always uninstalls the disposable packages.');
  process.exit(args.includes('--help') ? 0 : 1);
}
const project = realpathSync(args[0]);
const cache = realpathSync(join(repo, '.cache'));
if (!project.startsWith(cache + sep)) throw new Error('Only use an isolated project under this repository’s .cache');
const sdk = process.env.ANDROID_HOME ?? join(cache, 'android-toolchain/sdk');
const adb = join(sdk, 'platform-tools/adb');
const pkg = 'com.ppclash.app.dialogqa';
const apk = join(project, 'app/build/outputs/apk/arm64/debug/app-arm64-debug.apk');
const tests = join(project, 'app/build/outputs/apk/androidTest/arm64/debug/app-arm64-debug-androidTest.apk');
if (!existsSync(adb) || !existsSync(apk) || !existsSync(tests)) throw new Error('Missing SDK adb or prepared QA APKs');
const gradle = readFileSync(join(project, 'app/build.gradle.kts'), 'utf8');
if (!gradle.includes('applicationIdSuffix = ".dialogqa"')) throw new Error('Expected the disposable .dialogqa project');

function run(command, parameters, { allowFailure = false, timeout = 180_000 } = {}) {
  const result = spawnSync(command, parameters, { cwd: repo, encoding: 'utf8', maxBuffer: 8 * 1024 * 1024, timeout });
  if (result.error) throw result.error;
  if (result.status !== 0 && !allowFailure) throw new Error(`${command} failed (${result.status}): ${result.stderr || result.stdout}`);
  return result;
}
const connected = run(adb, ['devices']).stdout.split('\n').filter(line => /\tdevice$/.test(line)).map(line => line.split('\t')[0]);
const serial = args[1] ?? (connected.length === 1 ? connected[0] : null);
if (!serial || !connected.includes(serial)) throw new Error('Specify one authorized, connected adb serial');
const device = (parameters, options) => run(adb, ['-s', serial, ...parameters], options);
for (const name of [pkg, `${pkg}.test`]) {
  if (device(['shell', 'pm', 'path', name], { allowFailure: true }).stdout.includes('package:')) {
    throw new Error(`Existing ${name} must be preserved; this runner only owns fresh disposable packages`);
  }
}
mkdirSync(join(cache, 'dialog-layout-evidence'), { recursive: true });
const evidence = mkdtempSync(join(cache, 'dialog-layout-evidence/run-'));
const installed = [];
let failure;
try {
  for (const [file, name] of [[apk, pkg], [tests, `${pkg}.test`]]) {
    // Record ownership before installing, so partial installs are cleaned as well.
    installed.push(name);
    console.log(`Installing disposable ${name}…`);
    // A file-backed install also works with OEM confirmation screens (OPPO/ColorOS).
    const result = device(['install', '--no-streaming', '-t', file]);
    if (!result.stdout.includes('Success')) throw new Error(result.stdout || result.stderr);
  }
  console.log('Running real dialog, orientation, keyboard and synthetic update checks…');
  const methods = [
    'updateStatesStayCenteredAndReadableInBothOrientationsAndThemes',
    'actualSubscriptionDialogAvoidsRealKeyboardAfterRotation',
    'dismissingDownloadKeepsTheTaskAndInstallerFailureCanBeRetried',
    'nativeUpdateRejectsInvalidMetadataWithoutCreatingAnInstaller',
  ];
  // Each invocation gets a fresh Tauri process; recreating its last Activity exits the event loop.
  let transcript = '';
  let geometry = '';
  for (const method of methods) {
    console.log(`Checking ${method}…`);
    const result = device(['shell', 'am', 'instrument', '-w', '-r', '-e', 'waitForActivitiesToComplete', 'false', '-e', 'class',
      `com.ppclash.app.DialogLayoutInstrumentedTest#${method}`, `${pkg}.test/androidx.test.runner.AndroidJUnitRunner`], { allowFailure: true, timeout: 300_000 });
    transcript += result.stdout + result.stderr;
    writeFileSync(join(evidence, 'instrumentation.txt'), transcript);
    const pid = device(['shell', 'pidof', pkg], { allowFailure: true }).stdout.trim();
    const log = device(['logcat', '-d', ...(/^\d+$/.test(pid) ? ['--pid', pid] : []), '-s', 'PPClashDialogQA:I', '*:S'], { allowFailure: true });
    geometry += `${method}\n${log.stdout}\n`;
    writeFileSync(join(evidence, 'geometry.txt'), geometry);
    if (result.status !== 0 || !/OK \(1 test\)/.test(result.stdout) || /FAILURES!!!|INSTRUMENTATION_FAILED/.test(result.stdout)) {
      failure = new Error(`Dialog suite failed (${method}); see ${join(evidence, 'instrumentation.txt')}`);
      break;
    }
  }
  device(['pull', `/sdcard/Android/data/${pkg}/files/layout-qa`, join(evidence, 'screenshots')], { allowFailure: true });
  if (failure) throw failure;
  console.log(`OK (${methods.length} tests)`);
} catch (error) { failure = error; }
finally {
  for (const name of installed.reverse()) {
    const result = device(['uninstall', name], { allowFailure: true });
    if (!result.stdout.includes('Success') && device(['shell', 'pm', 'path', name], { allowFailure: true }).stdout.includes('package:')) {
      failure ??= new Error(`Could not remove disposable package ${name}: ${result.stdout || result.stderr}`);
    }
  }
  console.log(`Evidence: ${evidence}`);
}
if (failure) throw failure;
