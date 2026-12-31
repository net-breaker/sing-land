import { execFileSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(__dirname, "..", "..");
const targetDir = path.join(repoRoot, "singland", "resources", "geosite");
const archiveUrl =
  process.env.SING_GEOSITE_ARCHIVE_URL ||
  "https://github.com/SagerNet/sing-geosite/archive/refs/heads/rule-set.tar.gz";

const force = process.argv.includes("--force");

// Curated core Geosite rule-sets covering common China/global split routing,
// ad/privacy blocking, AI/developer services, messaging, media, and gaming.
const CORE_GEOSITE_FILES = [
  // Core split routing & private networks
  "geosite-cn.srs",
  "geosite-geolocation-cn.srs",
  "geosite-geolocation-!cn.srs",
  "geosite-private.srs",
  "geosite-tld-cn.srs",
  "geosite-tld-!cn.srs",
  // Ad & tracker blocking
  "geosite-category-ads-all.srs",
  "geosite-category-ads.srs",
  // AI & developer platforms
  "geosite-openai.srs",
  "geosite-anthropic.srs",
  "geosite-category-ai-!cn.srs",
  "geosite-category-ai-cn.srs",
  "geosite-github.srs",
  "geosite-gitlab.srs",
  "geosite-docker.srs",
  "geosite-cloudflare.srs",
  "geosite-category-dev.srs",
  // Major tech ecosystems
  "geosite-google.srs",
  "geosite-google@cn.srs",
  "geosite-apple.srs",
  "geosite-apple@cn.srs",
  "geosite-icloud.srs",
  "geosite-microsoft.srs",
  "geosite-microsoft@cn.srs",
  "geosite-amazon.srs",
  // Messaging & social
  "geosite-telegram.srs",
  "geosite-twitter.srs",
  "geosite-facebook.srs",
  "geosite-instagram.srs",
  "geosite-discord.srs",
  "geosite-reddit.srs",
  "geosite-whatsapp.srs",
  // Media & streaming
  "geosite-youtube.srs",
  "geosite-netflix.srs",
  "geosite-disney.srs",
  "geosite-spotify.srs",
  "geosite-tiktok.srs",
  "geosite-twitch.srs",
  "geosite-bilibili.srs",
  "geosite-bahamut.srs",
  // Gaming, scholar & misc
  "geosite-steam.srs",
  "geosite-steam@cn.srs",
  "geosite-epicgames.srs",
  "geosite-category-games@cn.srs",
  "geosite-category-scholar-!cn.srs",
  "geosite-category-scholar-cn.srs",
  "geosite-paypal.srs",
  "geosite-wikimedia.srs",
  "geosite-category-companies@cn.srs",
];

const coreSet = new Set(CORE_GEOSITE_FILES.map((n) => n.toLowerCase()));
const isGeositeSrs = (name) => /^geosite-[a-z0-9._!@-]+\.srs$/i.test(name);

fs.mkdirSync(targetDir, { recursive: true });
const existing = fs.readdirSync(targetDir).filter(isGeositeSrs).length;
if (existing > 0 && !force) {
  console.log(`Geosite rule-sets already present (${existing} files). Pass --force to re-download.`);
  process.exit(0);
}

const tmpDir = fs.mkdtempSync(path.join(os.tmpdir(), "singland-geosite-"));
try {
  console.log(`Downloading ${archiveUrl}...`);
  const res = await fetch(archiveUrl, { signal: AbortSignal.timeout(120_000) });
  if (!res.ok) throw new Error(`HTTP ${res.status} ${res.statusText}`);

  const archivePath = path.join(tmpDir, "rule-set.tar.gz");
  fs.writeFileSync(archivePath, Buffer.from(await res.arrayBuffer()));
  execFileSync("tar", ["-xzf", archivePath, "-C", tmpDir, "--strip-components=1"]);

  const available = fs.readdirSync(tmpDir).filter(isGeositeSrs);
  const selected = available.filter((name) => coreSet.has(name.toLowerCase()));
  if (!selected.includes("geosite-cn.srs")) {
    throw new Error(`Expected geosite-cn.srs in archive (found ${available.length} total files)`);
  }

  const missing = CORE_GEOSITE_FILES.filter(
    (expected) => !selected.some((actual) => actual.toLowerCase() === expected.toLowerCase())
  );
  if (missing.length > 0) {
    console.warn(`Skipped ${missing.length} unavailable geosite entries: ${missing.join(", ")}`);
  }

  for (const name of fs.readdirSync(targetDir)) {
    if (name.endsWith(".srs")) fs.unlinkSync(path.join(targetDir, name));
  }
  for (const name of selected) {
    fs.copyFileSync(path.join(tmpDir, name), path.join(targetDir, name));
  }
  if (!fs.existsSync(path.join(targetDir, ".gitkeep"))) {
    fs.writeFileSync(path.join(targetDir, ".gitkeep"), "");
  }

  const totalBytes = selected.reduce(
    (sum, name) => sum + fs.statSync(path.join(targetDir, name)).size,
    0
  );
  const totalMb = (totalBytes / (1024 * 1024)).toFixed(2);
  console.log(
    `Installed ${selected.length} core Geosite rule-sets (${totalMb} MB) into ${path.relative(repoRoot, targetDir)}`
  );
} finally {
  fs.rmSync(tmpDir, { recursive: true, force: true });
}
