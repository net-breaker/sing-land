import { execFileSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const SEMVER_RE =
  /^\d+\.\d+\.\d+(?:-[0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*)?(?:\+[0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*)?$/;

const rawArg = process.argv[2]?.trim();
if (!rawArg || rawArg === "-h" || rawArg === "--help") {
  console.error("Usage: node scripts/bump-version.mjs <semver>");
  console.error("Example: node scripts/bump-version.mjs 0.2.0");
  process.exit(rawArg ? 0 : 1);
}

const nextVersion = rawArg.replace(/^v/i, "");
if (!SEMVER_RE.test(nextVersion)) {
  console.error(`Invalid semver version: "${rawArg}"`);
  process.exit(1);
}

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const tauriDir = path.resolve(__dirname, "..", "src-tauri");
const cargoTomlPath = path.join(tauriDir, "Cargo.toml");

const content = fs.readFileSync(cargoTomlPath, "utf8");
const pattern = /(\[workspace\.package\][\s\S]*?^version\s*=\s*")([^"]+)(")/m;
const match = content.match(pattern);
if (!match) {
  console.error(`Could not find [workspace.package].version in ${cargoTomlPath}`);
  process.exit(1);
}

const prevVersion = match[2];
const updated = content.replace(pattern, `$1${nextVersion}$3`);
fs.writeFileSync(cargoTomlPath, updated, "utf8");

execFileSync("cargo", ["update", "--manifest-path", cargoTomlPath, "--workspace", "--offline"], {
  stdio: "inherit",
  cwd: tauriDir
});

console.log(`Updated Singland workspace version: ${prevVersion} -> ${nextVersion}`);
console.log("Synced singland/src-tauri/Cargo.toml and singland/src-tauri/Cargo.lock.");
