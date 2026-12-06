#!/usr/bin/env node

import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { join } from "node:path";

const root = fileURLToPath(new URL("..", import.meta.url));
const paths = {
  packageJson: join(root, "package.json"),
  tauriConf: join(root, "src-tauri", "tauri.conf.json"),
  tauriCargo: join(root, "src-tauri", "Cargo.toml"),
  coreCargo: join(root, "src-tauri", "crates", "localserver-core", "Cargo.toml"),
  api: join(root, "src", "lib", "api.ts"),
};

function readJson(path) {
  return JSON.parse(readFileSync(path, "utf8"));
}

function writeJson(path, value) {
  writeFileSync(path, `${JSON.stringify(value, null, 2)}\n`);
}

function bumpPatch(version) {
  const parts = version.split(".").map(Number);
  if (parts.length !== 3 || parts.some((part) => Number.isNaN(part))) {
    throw new Error(`invalid current version: ${version}`);
  }
  parts[2] += 1;
  return parts.join(".");
}

function replaceOnce(path, pattern, version) {
  const content = readFileSync(path, "utf8");
  if (!pattern.test(content)) {
    throw new Error(`version field not found in ${path}`);
  }
  writeFileSync(path, content.replace(pattern, `$1${version}$2`));
}

const args = process.argv.slice(2);
const requested = args.find((arg) => !arg.startsWith("--"));
const current = readJson(paths.packageJson).version;
const next = requested ?? bumpPatch(current);

if (!/^\d+\.\d+\.\d+$/.test(next)) {
  console.error(`Invalid version "${next}". Expected MAJOR.MINOR.PATCH.`);
  process.exit(1);
}

if (args.includes("--dry-run")) {
  console.log(`Localserver version: ${current} -> ${next} (dry run)`);
  process.exit(0);
}

const packageJson = readJson(paths.packageJson);
packageJson.version = next;
writeJson(paths.packageJson, packageJson);

const tauriConf = readJson(paths.tauriConf);
tauriConf.version = next;
writeJson(paths.tauriConf, tauriConf);

replaceOnce(paths.tauriCargo, /(\[package\][\s\S]*?^version = ")[^"]+(")/m, next);
replaceOnce(paths.coreCargo, /(\[package\][\s\S]*?^version = ")[^"]+(")/m, next);
replaceOnce(paths.api, /(version: ")[^"]+(")/, next);

console.log(`Localserver version: ${current} -> ${next}`);
console.log("Updated package.json, tauri.conf.json, app/core Cargo.toml, src/lib/api.ts.");
console.log("Next: update docs (PLANNING/HISTORY) and run cargo test to refresh Cargo.lock.");
