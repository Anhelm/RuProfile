#!/usr/bin/env node
// Provisions the pinned Horizon mod SDK into .horizon/sdk/api/crates/ so the
// mod builds with plain cargo. The Horizon launcher does this itself when it
// stages a native mod; this script mirrors that layout for local development.
//
// Sources, in order:
//   1. an extracted SDK directory (env RUPERMS_SDK_DIR or ../sdk-<commit> next
//      to this repo),
//   2. the GitHub release asset sdk-<commit>.tar.xz of horizon-rust/horizon.
//
// Usage: node tools/fetch-sdk.js
'use strict';
const fs = require('fs');
const path = require('path');
const https = require('https');
const { spawnSync } = require('child_process');

const PINNED_HORIZON_COMMIT = '32847fd831fbc510add5a2596e3350a8df2d0790';
const MIXINS_COMMIT = '4b21053b491513f3991272cca1898e39889de06c';

const repoRoot = path.resolve(__dirname, '..');
const sdkRoot = path.join(repoRoot, '.horizon', 'sdk', 'api');
const cratesDir = path.join(sdkRoot, 'crates');

function log(msg) { console.log('[fetch-sdk] ' + msg); }
function fail(msg) { console.error('[fetch-sdk] ERROR: ' + msg); process.exit(1); }

function copyCrates(fromDir) {
  const from = path.join(fromDir, 'crates');
  if (!fs.existsSync(path.join(from, 'horizon-mod-api'))) {
    fail('no crates/horizon-mod-api under ' + fromDir);
  }
  fs.rmSync(cratesDir, { recursive: true, force: true });
  fs.mkdirSync(path.dirname(cratesDir), { recursive: true });
  fs.cpSync(from, cratesDir, { recursive: true });
  log('crates copied to ' + cratesDir);
}

function download(url, dest) {
  return new Promise((resolve, reject) => {
    const get = (u, redirects) => {
      if (redirects > 5) return reject(new Error('too many redirects'));
      https.get(u, (res) => {
        if (res.statusCode >= 300 && res.statusCode < 400 && res.headers.location) {
          return get(new URL(res.headers.location, u).toString(), redirects + 1);
        }
        if (res.statusCode !== 200) return reject(new Error('HTTP ' + res.statusCode + ' for ' + u));
        const file = fs.createWriteStream(dest);
        res.pipe(file);
        file.on('finish', () => file.close(resolve));
      }).on('error', reject);
    };
    get(url, 0);
  });
}

async function main() {
  const manifest = path.join(repoRoot, 'horizon-mod.toml');
  const manifestText = fs.readFileSync(manifest, 'utf8');
  if (!manifestText.includes('horizon = "' + PINNED_HORIZON_COMMIT + '"')) {
    fail('horizon-mod.toml no longer pins ' + PINNED_HORIZON_COMMIT + '; update this script');
  }
  if (!manifestText.includes('mixins = "' + MIXINS_COMMIT + '"')) {
    fail('horizon-mod.toml no longer pins mixins ' + MIXINS_COMMIT + '; update this script');
  }

  const envDir = process.env.RUPERMS_SDK_DIR;
  const candidates = [];
  if (envDir) candidates.push(envDir);
  const parent = path.dirname(repoRoot);
  candidates.push(path.join(parent, 'sdk-' + PINNED_HORIZON_COMMIT.slice(0, 8)));

  for (const dir of candidates) {
    if (fs.existsSync(path.join(dir, 'crates', 'horizon-mod-api'))) {
      log('using local SDK at ' + dir);
      copyCrates(dir);
      return;
    }
  }

  const tag = 'sdk-' + PINNED_HORIZON_COMMIT;
  // The release ships the API sources as api-source.tar.xz (crate sources +
  // Cargo.lock + sdk.json); the other assets are prebuilt engine archives.
  const url = 'https://github.com/horizon-rust/horizon/releases/download/' + tag + '/api-source.tar.xz';
  const archive = path.join(repoRoot, '.horizon', 'sdk.tar.xz');
  // Extract into a staging folder OUTSIDE the destination: the archive may
  // contain a top-level directory, and copying a folder into its own subtree
  // fails.
  const staging = path.join(repoRoot, '.horizon', 'sdk-tmp');
  fs.mkdirSync(staging, { recursive: true });
  log('downloading ' + url);
  await download(url, archive);
  log('extracting...');
  const extracted = spawnSync('tar', ['-xf', archive, '-C', staging], { stdio: 'ignore' });
  if (extracted.error) throw extracted.error;
  if (extracted.status !== 0) throw new Error('tar extraction failed with code ' + extracted.status);
  const nested = path.join(staging, PINNED_HORIZON_COMMIT);
  if (fs.existsSync(path.join(nested, 'crates', 'horizon-mod-api'))) {
    copyCrates(nested);
  } else {
    copyCrates(staging);
  }
  fs.rmSync(staging, { recursive: true, force: true });
}

main().catch((e) => fail(e.message));
