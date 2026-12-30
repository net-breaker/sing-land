import { execFileSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const singlandDir = path.resolve(__dirname, "..");
const tauriDir = path.join(singlandDir, "src-tauri");
const manifestPath = path.join(tauriDir, "Cargo.toml");

const isDebug = process.argv.includes("--debug");
const profile = isDebug ? "debug" : "release";
const binName = process.platform === "win32" ? "singland-service.exe" : "singland-service";

const cargoArgs = ["build", "--manifest-path", manifestPath, "-p", "singland-service"];
if (!isDebug) {
  cargoArgs.push("--release");
}

console.log(`Building singland-service (${profile})...`);
execFileSync("cargo", cargoArgs, { stdio: "inherit", cwd: singlandDir });

const builtBin = path.join(tauriDir, "target", profile, binName);
if (!fs.existsSync(builtBin)) {
  throw new Error(`Expected built service binary at: ${builtBin}`);
}

const destDir = path.join(tauriDir, "resources", "service");
fs.mkdirSync(destDir, { recursive: true });
const destBin = path.join(destDir, binName);
fs.copyFileSync(builtBin, destBin);

if (process.platform !== "win32") {
  fs.chmodSync(destBin, 0o755);
}

console.log(`Staged ${binName} -> ${path.relative(singlandDir, destBin)}`);
