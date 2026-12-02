#!/usr/bin/env node
import fs from 'node:fs';
import path from 'node:path';
import yaml from 'js-yaml';

const errors = [];
const fail = (where, message) => errors.push(`${where}: ${message}`);
const isObject = value => value && typeof value === 'object' && !Array.isArray(value);
const expression = value => String(value ?? '').trim().replace(/^\$\{\{\s*([\s\S]*?)\s*\}\}$/, '$1').trim();
const repoGuard = "github.repository == 'JasperPengC/pp-clash'";
const needs = job => Array.isArray(job?.needs) ? job.needs : [job?.needs].filter(Boolean);
const containsSecret = value => /secrets\s*[.\[]/i.test(JSON.stringify(value));

function dependsOn(workflow, id, ancestor, seen = new Set()) {
  if (seen.has(id)) return false;
  seen.add(id);
  return needs(workflow.jobs?.[id]).some(parent => parent === ancestor || dependsOn(workflow, parent, ancestor, seen));
}

function permissions(value, where, publish = false) {
  const allowed = publish ? 'write' : 'read';
  if (!isObject(value) || Object.keys(value).some(key => key !== 'contents') || value.contents !== allowed) {
    fail(where, `permissions must be exactly contents: ${allowed}`);
  }
}

function trustedPreflight(workflow, file, condition) {
  const job = workflow.jobs?.preflight;
  if (!job) return fail(file, 'trusted release preflight is required');
  const expected = condition ? `!inputs.${condition} || ${repoGuard}` : repoGuard;
  if (expression(job.if) !== expected) fail(file, 'preflight repository guard is required');
  const steps = job.steps || [];
  const checkout = steps.findIndex(step => /^actions\/checkout@/.test(step.uses || ''));
  const origin = steps.findIndex(step => step.run?.trim() === 'node scripts/check-release-origin.mjs');
  if (checkout < 0 || steps[checkout].with?.['fetch-depth'] !== 0) fail(file, 'preflight checkout requires full history (fetch-depth: 0)');
  if (origin <= checkout) fail(file, 'release origin gate must run after checkout');
  if (origin >= 0 && condition && expression(steps[origin].if) !== `inputs.${condition}`) fail(file, 'release origin gate must cover the privileged input');
  if (origin >= 0 && [...steps.slice(0, origin + 1), workflow.env, job.env].some(containsSecret)) fail(file, 'signing secrets must only be read after the release origin gate');
  if (origin >= 0 && Object.keys(steps[origin].env || {}).some(key => key.startsWith('GITHUB_'))) fail(file, 'release origin gate must use the GitHub-provided context');
}

function releaseContracts(workflow, file) {
  trustedPreflight(workflow, file);
  const push = workflow.on?.push;
  if (!isObject(workflow.on) || Object.keys(workflow.on).length !== 1 ||
      !isObject(push) || Object.keys(push).length !== 1 ||
      !Array.isArray(push.tags) || push.tags.length !== 1 || push.tags[0] !== 'v*') {
    fail(file, 'the application release event must be a version tag push only');
  }
  for (const id of Object.keys(workflow.jobs || {})) {
    if (id !== 'preflight' && !dependsOn(workflow, id, 'preflight')) fail(file, `${id} must be gated by trusted preflight`);
    const job = workflow.jobs[id];
    if (containsSecret(workflow.env) || containsSecret(job.env)) fail(file, 'signing secrets cannot be in workflow or job env');
    if (job.secrets && id !== 'android') fail(file, 'signing secrets can only be forwarded to the Android workflow');
    for (const step of job.steps || []) {
      if (containsSecret(step) && !(id === 'preflight' && step.name === 'Verify Android signing before starting builders')) fail(file, 'release signing secrets are limited to the checked preflight signing step');
    }
  }
  for (const id of ['checks', 'source']) if (!needs(workflow.jobs?.[id]).includes('preflight')) fail(file, `${id} must depend on trusted preflight`);
  const source = workflow.jobs?.source;
  if (!source?.steps?.some(step => step.run?.includes('python3 scripts/prepare-source-release.py --ref "$GITHUB_SHA" --output artifacts'))) fail(file, 'corresponding source must be generated from GITHUB_SHA');
  const verify = workflow.jobs?.['verify-artifacts'];
  if (!needs(verify).includes('source')) fail(file, 'artifact verification must wait for source');
  for (const [id, checksum] of [['verify-artifacts', false], ['publish', true]]) {
    const steps = workflow.jobs?.[id]?.steps || [];
    if (!steps.some(step => step.with?.name === 'release-source' && /^actions\/download-artifact@/.test(step.uses || ''))) fail(file, `${id} must download release-source`);
    if (!steps.some(step => /validate-release\.py files/.test(step.run || '') && /--source(?:\s|$)/.test(step.run) && step.run.includes('--source-commit "$GITHUB_SHA"') && (!checksum || /--verify-checksums/.test(step.run)))) fail(file, `${id} must validate corresponding source against GITHUB_SHA${checksum ? ' and existing checksums' : ''}`);
  }
  const publish = workflow.jobs?.publish;
  if (publish?.environment !== 'release') fail(file, 'publish must use the release environment');
  if (expression(publish?.if) !== "github.event_name == 'push' && startsWith(github.ref, 'refs/tags/v')" ||
      !needs(publish).includes('verify-artifacts')) {
    fail(file, 'publish requires a version tag push and successful artifact verification');
  }
}

function androidContracts(workflow, file) {
  trustedPreflight(workflow, file, 'release');
  if (!needs(workflow.jobs?.engine).includes('preflight')) fail(file, 'Android engine must wait for preflight');
  const build = workflow.jobs?.build;
  if (!dependsOn(workflow, 'build', 'preflight')) fail(file, 'Android build must be gated by trusted preflight');
  if (containsSecret(workflow.env) || containsSecret(build?.env)) fail(file, 'Android signing secrets cannot be in workflow or job env');
  const steps = build?.steps || [];
  const prepare = steps.findIndex(step => step.name === 'Prepare and verify release signing');
  const dependencies = steps.findIndex(step => step.run?.trim() === 'npm ci');
  const finalBuild = steps.findIndex(step => step.name === 'Build and verify Android artifacts');
  const buildPreparation = steps.findIndex(step => step.run?.trim() === 'bash scripts/build-android.sh "$BUILD_MODE" --prepare');
  if (prepare < 0 || dependencies < 0 || prepare <= dependencies || finalBuild <= prepare) fail(file, 'Android signing preparation must follow dependency installation and precede the final build');
  if (buildPreparation <= dependencies || buildPreparation >= prepare || steps[finalBuild]?.run?.trim() !== 'bash scripts/build-android.sh "$BUILD_MODE" --skip-prepare') fail(file, 'Android dependency preparation must finish before signing and final build must use --skip-prepare');
  if (expression(steps[prepare]?.if) !== 'inputs.release') fail(file, 'Android signing preparation must only run for release builds');
  for (const value of Object.values(steps[finalBuild]?.env || {})) {
    if (containsSecret(value) && !expression(value).startsWith('inputs.release && ')) fail(file, 'debug builds must not receive signing credentials');
  }
  for (let index = 0; index < steps.length; index++) {
    if (containsSecret(steps[index]) && ![prepare, finalBuild].includes(index)) fail(file, 'Android signing secrets are limited to signing preparation and final build');
  }
}

try {
  const args = process.argv.slice(2);
  if (args.length && (args.length !== 2 || args[0] !== '--directory')) throw new Error('usage: check-workflow-policy.mjs [--directory PATH]');
  const directory = path.resolve(args[1] || '.github/workflows');
  const files = fs.readdirSync(directory).filter(name => /\.ya?ml$/.test(name));
  if (!files.length) throw new Error('no workflows found');
  const workflows = new Map(files.map(file => [file, yaml.load(fs.readFileSync(path.join(directory, file), 'utf8'))]));
  for (const [file, workflow] of workflows) {
    if (!isObject(workflow)) { fail(file, 'workflow must be a mapping'); continue; }
    permissions(workflow.permissions, file);
    let events = workflow.on;
    if (typeof events === 'string') events = { [events]: null };
    if (Array.isArray(events)) events = Object.fromEntries(events.map(event => [event, null]));
    if (!isObject(events) || !Object.keys(events).length) fail(file, 'explicit event allowlist is required');
    for (const [event, config] of Object.entries(events || {})) {
      if (['workflow_dispatch', 'workflow_call'].includes(event)) continue;
      if (event === 'push' && file === 'release.yml' && isObject(config) && Object.keys(config).length === 1 && JSON.stringify(config.tags) === '["v*"]') continue;
      fail(file, `event ${event} is outside the approved event allowlist`);
    }
    if (!isObject(workflow.jobs) || !Object.keys(workflow.jobs).length) fail(file, 'at least one job is required');
    for (const [id, job] of Object.entries(workflow.jobs || {})) {
      const where = `${file}:${id}`;
      if (job.permissions !== undefined) permissions(job.permissions, where, id === 'publish' && ['release.yml', 'android-runtime.yml'].includes(file));
      const checkUse = use => {
        if (typeof use !== 'string') return;
        if (use.startsWith('./')) {
          if (use.includes('..') || !/^\.\/\.github\/workflows\/[^/]+\.ya?ml$/.test(use) || !workflows.has(path.basename(use))) fail(where, `unresolved local reusable workflow ${use}`);
        } else if (!/^[\w.-]+\/[\w./-]+@[0-9a-f]{40}$/i.test(use)) fail(where, `external uses requires a full commit SHA: ${use}`);
      };
      if (job.uses) checkUse(job.uses);
      else if (!Number.isInteger(job['timeout-minutes']) || job['timeout-minutes'] < 1 || job['timeout-minutes'] > 360) fail(where, 'runner job timeout must be between 1 and 360 minutes');
      for (const step of job.steps || []) {
        checkUse(step.uses);
        if (/^actions\/checkout@/.test(step.uses || '') && step.with?.['persist-credentials'] !== false) fail(where, 'checkout must set persist-credentials: false');
      }
    }
    if (file === 'release.yml') releaseContracts(workflow, file);
    if (file === 'android.yml') androidContracts(workflow, file);
    if (file === 'android-runtime.yml') {
      trustedPreflight(workflow, file, 'publish');
      if (!needs(workflow.jobs?.engine).includes('preflight')) fail(file, 'runtime build must wait for preflight');
      const publish = workflow.jobs?.publish;
      if (expression(publish?.if) !== `inputs.publish && ${repoGuard}` || !needs(publish).includes('preflight') || publish?.environment !== 'release') fail(file, 'runtime publish requires trusted preflight, repository guard and release environment');
    }
  }
} catch (error) {
  fail('input', error.message);
}
if (errors.length) {
  console.error(`workflow policy rejected:\n${errors.join('\n')}`);
  process.exitCode = 1;
} else console.log('workflow policy verified');
