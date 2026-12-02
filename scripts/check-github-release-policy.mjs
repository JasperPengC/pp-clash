#!/usr/bin/env node
// Review and GET-only audit. Applying the proposal requires separate authorization.
import fs from 'node:fs';
import { fileURLToPath } from 'node:url';
import { execFileSync } from 'node:child_process';

const policy = JSON.parse(fs.readFileSync(fileURLToPath(new URL('./github-release-policy.json', import.meta.url)), 'utf8'));
const base = `repos/${policy.repository}`;
const environment = `${base}/environments/${encodeURIComponent(policy.environment.name)}`;
const operations = [
  { method: 'PUT', path: `${base}/actions/permissions`, body: policy.actions },
  { method: 'PUT', path: `${base}/actions/permissions/selected-actions`, body: policy.selectedActions },
  { method: 'PUT', path: `${base}/actions/permissions/workflow`, body: policy.workflowPermissions },
  { method: 'PUT', path: `${base}/private-vulnerability-reporting`, body: {} },
  { method: 'PUT', path: environment, body: policy.environment.configuration },
  ...policy.environment.deploymentPolicies.map(body => ({ method: 'POST', path: `${environment}/deployment-branch-policies`, body })),
  ...policy.rulesets.map(body => ({ method: 'POST', path: `${base}/rulesets`, body })),
];

// Compare intended fields, ignoring response metadata and collection ordering.
function matches(actual, expected) {
  if (Array.isArray(expected)) return Array.isArray(actual) && actual.length === expected.length && expected.every(wanted => actual.some(value => matches(value, wanted)));
  if (expected && typeof expected === 'object') return actual && typeof actual === 'object' && Object.entries(expected).every(([key, wanted]) => matches(actual[key], wanted));
  return actual === expected;
}

function get(endpoint, { optional = false, pages = false } = {}) {
  const args = ['api', '--method', 'GET', '-H', `X-GitHub-Api-Version: ${policy.apiVersion}`];
  if (pages) args.push('--paginate', '--slurp');
  args.push(endpoint);
  try {
    const value = JSON.parse(execFileSync('gh', args, { encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'] }));
    return pages ? value.flat() : value;
  } catch (error) {
    const diagnostic = error.stderr?.toString() || error.message;
    if (optional && /\(HTTP 404\)/.test(diagnostic)) return null;
    throw new Error(`GET ${endpoint} failed: ${diagnostic.trim()}`);
  }
}

function snapshot() {
  const actions = get(`${base}/actions/permissions`);
  const releaseEnvironment = get(environment, { optional: true });
  const summaries = get(`${base}/rulesets?per_page=100`, { pages: true });
  return {
    capturedAt: new Date().toISOString(),
    rulesets: summaries.filter(item => policy.rulesets.some(rule => rule.name === item.name)).map(item => get(`${base}/rulesets/${item.id}`)),
    environment: releaseEnvironment,
    deploymentPolicies: releaseEnvironment ? get(`${environment}/deployment-branch-policies?per_page=100`, { pages: true }).flatMap(page => page.branch_policies) : [],
    actions,
    selectedActions: actions.allowed_actions === 'selected' ? get(`${base}/actions/permissions/selected-actions`) : null,
    workflowPermissions: get(`${base}/actions/permissions/workflow`),
    privateVulnerabilityReporting: get(`${base}/private-vulnerability-reporting`),
    environmentSecretNames: releaseEnvironment ? get(`${environment}/secrets?per_page=100`, { pages: true }).flatMap(page => page.secrets).map(secret => secret.name) : [],
    repositorySecretNames: get(`${base}/actions/secrets?per_page=100`, { pages: true }).flatMap(page => page.secrets).map(secret => secret.name),
  };
}

function audit(state) {
  for (const value of Object.values(state)) if (value?.error) throw new Error(value.error);
  const drift = [];
  for (const rule of policy.rulesets) if (!state.rulesets?.some(actual => actual.name === rule.name && matches(actual, rule))) drift.push(rule.name);
  if (!matches(state.environment?.deployment_branch_policy, policy.environment.configuration.deployment_branch_policy)) drift.push('release environment');
  if (!matches(state.deploymentPolicies, policy.environment.deploymentPolicies)) drift.push('release deployment refs');
  if (!matches(state.actions, policy.actions)) drift.push('actions');
  if (!matches(state.selectedActions, policy.selectedActions)) drift.push('selected actions');
  if (!matches(state.workflowPermissions, policy.workflowPermissions)) drift.push('workflow permissions');
  if (!matches(state.privateVulnerabilityReporting, policy.privateVulnerabilityReporting)) drift.push('private vulnerability reporting');
  if (!policy.environment.secretNames.every(name => state.environmentSecretNames?.includes(name))) drift.push('release environment signing secrets');
  if (policy.environment.secretNames.some(name => state.repositorySecretNames?.includes(name))) drift.push('repository-wide signing secrets');
  return drift;
}

try {
  const args = process.argv.slice(2);
  if (args.includes('--apply')) throw new Error('this tool does not apply remote changes; review the proposal and obtain separate authorization');
  const dryRun = args.length === 0 || (args.length === 1 && args[0] === '--dry-run');
  const liveAudit = args.length === 1 && args[0] === '--audit';
  const offlineAudit = args.length === 2 && args[0] === '--snapshot';
  if (!dryRun && !liveAudit && !offlineAudit) throw new Error('usage: check-github-release-policy.mjs [--dry-run | --audit | --snapshot FILE]');
  const result = { mode: dryRun ? 'dry-run' : 'audit', repository: policy.repository, applied: false, reviewNotes: policy.reviewNotes, operations };
  if (!dryRun) {
    result.snapshot = liveAudit ? snapshot() : JSON.parse(fs.readFileSync(args[1], 'utf8'));
    result.drift = audit(result.snapshot);
    result.compliant = result.drift.length === 0;
    if (!result.compliant) process.exitCode = 1;
  }
  console.log(JSON.stringify(result, null, 2));
} catch (error) {
  console.error(`GitHub release policy: ${error.message}`);
  process.exitCode = 1;
}
