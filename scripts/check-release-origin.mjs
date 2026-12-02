#!/usr/bin/env node
// This gate deliberately fetches origin/main; a local tracking ref is not evidence.
import fs from 'node:fs';
import { execFileSync } from 'node:child_process';

try {
  if (process.argv.length !== 2) throw new Error('unexpected arguments');
  const repository = process.env.GITHUB_REPOSITORY;
  const ref = process.env.GITHUB_REF;
  const sha = process.env.GITHUB_SHA;
  const event = process.env.GITHUB_EVENT_NAME;
  if (repository !== 'JasperPengC/pp-clash') throw new Error('repository must be JasperPengC/pp-clash');
  const version = JSON.parse(fs.readFileSync('package.json', 'utf8')).version;
  if (!/^\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?$/.test(version)) throw new Error('invalid application version');
  if (!['workflow_dispatch', 'workflow_call', 'push'].includes(event)) throw new Error('event is not approved');
  if (ref !== 'refs/heads/main' && ref !== `refs/tags/v${version}`) throw new Error('ref must be main or the exact application version tag');
  if (event === 'push' && ref !== `refs/tags/v${version}`) throw new Error('push event requires the exact version tag');
  if (!/^[0-9a-f]{40}$/i.test(sha || '')) throw new Error('invalid source commit');
  const git = (...args) => execFileSync('git', args, { encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'] }).trim();
  if (git('rev-parse', '--is-shallow-repository') !== 'false') throw new Error('full Git history is required');
  if (git('rev-parse', 'HEAD') !== sha) throw new Error('checked out commit does not match GITHUB_SHA');
  git('fetch', '--no-tags', 'origin', '+refs/heads/main:refs/remotes/origin/main');
  const target = ref === 'refs/heads/main' ? 'refs/remotes/origin/main' : ref;
  if (git('rev-parse', `${target}^{commit}`) !== sha) throw new Error('requested ref does not match the source commit');
  try {
    git('merge-base', '--is-ancestor', sha, 'refs/remotes/origin/main');
  } catch {
    throw new Error('source commit is not in origin/main history');
  }
  console.log(`release origin verified: ${repository} ${ref} ${sha}`);
} catch (error) {
  console.error(`release origin rejected: ${error.message}`);
  process.exitCode = 1;
}
