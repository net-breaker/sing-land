import { execFileSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(__dirname, "..", "..");
const targetDir = path.join(repoRoot, "controller", "resources", "geoip");
const archiveUrl =
  process.env.SING_GEOIP_ARCHIVE_URL ||
  "https://github.com/SagerNet/sing-geoip/archive/refs/heads/rule-set.tar.gz";

const force = process.argv.includes("--force");
const isGeoipSrs = (name) => /^geoip-[a-z0-9._-]+\.srs$/i.test(name);

fs.mkdirSync(targetDir, { recursive: true });
const existing = fs.readdirSync(targetDir).filter(isGeoipSrs).length;
if (existing > 0 && !force) {
  console.log(`GeoIP rule-sets already present (${existing} files). Pass --force to re-download.`);
  process.exit(0);
}

const tmpDir = fs.mkdtempSync(path.join(os.tmpdir(), "singland-geoip-"));
try {
  console.log(`Downloading ${archiveUrl}...`);
  const res = await fetch(archiveUrl, { signal: AbortSignal.timeout(60_000) });
  if (!res.ok) throw new Error(`HTTP ${res.status} ${res.statusText}`);

  const archivePath = path.join(tmpDir, "rule-set.tar.gz");
  fs.writeFileSync(archivePath, Buffer.from(await res.arrayBuffer()));
  execFileSync("tar", ["-xzf", archivePath, "-C", tmpDir, "--strip-components=1"]);

  const files = fs.readdirSync(tmpDir).filter(isGeoipSrs);
  if (!files.includes("geoip-cn.srs")) {
    throw new Error(`Expected geoip-cn.srs in archive (found ${files.length} files)`);
  }

  for (const name of fs.readdirSync(targetDir)) {
    if (name.endsWith(".srs")) fs.unlinkSync(path.join(targetDir, name));
  }
  for (const name of files) {
    fs.copyFileSync(path.join(tmpDir, name), path.join(targetDir, name));
  }
  if (!fs.existsSync(path.join(targetDir, ".gitkeep"))) {
    fs.writeFileSync(path.join(targetDir, ".gitkeep"), "");
  }

  console.log(`Installed ${files.length} GeoIP rule-sets into ${path.relative(repoRoot, targetDir)}`);
} finally {
  fs.rmSync(tmpDir, { recursive: true, force: true });
}
