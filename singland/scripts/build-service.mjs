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
const targetArgIdx = process.argv.indexOf("--target");
const targetTriple =
  (targetArgIdx >= 0 ? process.argv[targetArgIdx + 1] : undefined) ||
  process.env.TAURI_BUILD_TARGET ||
  "";
const binName = process.platform === "win32" ? "singland-service.exe" : "singland-service";

const cargoArgs = ["build", "--manifest-path", manifestPath, "-p", "singland-service"];
if (!isDebug) {
  cargoArgs.push("--release");
}
if (targetTriple) {
  cargoArgs.push("--target", targetTriple);
}

console.log(
  `Building singland-service (${profile}${targetTriple ? `, target=${targetTriple}` : ""})...`
);
execFileSync("cargo", cargoArgs, { stdio: "inherit", cwd: singlandDir });

const builtBin = targetTriple
  ? path.join(tauriDir, "target", targetTriple, profile, binName)
  : path.join(tauriDir, "target", profile, binName);
if (!fs.existsSync(builtBin)) {
  throw new Error(`Expected built service binary at: ${builtBin}`);
}

const destDir = path.join(singlandDir, "resources", "service");
fs.mkdirSync(destDir, { recursive: true });
const destBin = path.join(destDir, binName);
fs.copyFileSync(builtBin, destBin);

if (process.platform !== "win32") {
  fs.chmodSync(destBin, 0o755);
}

console.log(`Staged ${binName} -> ${path.relative(singlandDir, destBin)}`);
