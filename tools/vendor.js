// Vendor the SDK's registry dependencies for offline builds in the DSH
// sandbox, where cargo's Schannel TLS is broken: download each locked crate
// from static.crates.io over node's TLS, extract it into vendor/, and let a
// directory source replace crates.io.
//
// Usage: node tools/vendor.js <path-to-Cargo.lock> <vendor-dir>
"use strict";
const https = require("https");
const fs = require("fs");
const path = require("path");
const { execFileSync } = require("child_process");

const lockPath = process.argv[2];
const vendorDir = process.argv[3];

const lock = fs.readFileSync(lockPath, "utf8");
const packages = [];
let current = null;
for (const raw of lock.split(/\r?\n/)) {
  const line = raw.trim();
  if (line === "[[package]]") {
    current = {};
    continue;
  }
  if (!current) continue;
  const name = /^name\s*=\s*"([^"]+)"$/.exec(line);
  const version = /^version\s*=\s*"([^"]+)"$/.exec(line);
  const source = /^source\s*=\s*"([^"]+)"$/.exec(line);
  if (name) current.name = name[1];
  if (version) current.version = version[1];
  if (source) current.source = source[1];
  if (line === "" && current && current.name && current.version) {
    packages.push(current);
    current = null;
  }
}
if (current && current.name && current.version) packages.push(current);

const registry = packages.filter(
  (p) => p.source && p.source.startsWith("registry+https://github.com/rust-lang/crates.io-index")
);
console.log(`locked packages: ${packages.length}, registry: ${registry.length}`);

function get(url, redirects = 0) {
  return new Promise((resolve, reject) => {
    https
      .get(url, (res) => {
        if (res.statusCode >= 300 && res.statusCode < 400 && res.headers.location && redirects < 5) {
          res.resume();
          return resolve(get(res.headers.location, redirects + 1));
        }
        if (res.statusCode !== 200) {
          res.resume();
          return reject(new Error(`HTTP ${res.statusCode} for ${url}`));
        }
        const chunks = [];
        res.on("data", (c) => chunks.push(c));
        res.on("end", () => resolve(Buffer.concat(chunks)));
      })
      .on("error", reject);
  });
}

fs.mkdirSync(vendorDir, { recursive: true });
async function main() {
let ok = 0;
let skip = 0;
let fail = 0;
for (const pkg of registry) {
  const dir = path.join(vendorDir, `${pkg.name}-${pkg.version}`);
  if (fs.existsSync(path.join(dir, "Cargo.toml"))) {
    skip++;
    continue;
  }
  const url = `https://static.crates.io/crates/${pkg.name}/${pkg.name}-${pkg.version}.crate`;
  try {
    const buf = await get(url);
    const cratePath = path.join(vendorDir, `${pkg.name}-${pkg.version}.crate`);
    fs.writeFileSync(cratePath, buf);
    // Windows ships bsdtar as tar.exe.
    execFileSync("tar", ["-xf", cratePath, "-C", vendorDir], { stdio: "ignore" });
    fs.unlinkSync(cratePath);
    if (!fs.existsSync(path.join(dir, "Cargo.toml"))) {
      throw new Error(`no Cargo.toml after extract: ${dir}`);
    }
    ok++;
  } catch (e) {
    fail++;
    console.error(`FAIL ${pkg.name}-${pkg.version}: ${e.message}`);
  }
}
console.log(`downloaded ${ok}, cached ${skip}, failed ${fail}`);
if (fail > 0) process.exit(1);
}
main().catch((e) => { console.error(e); process.exit(1); });
