import { execFileSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const singlandDir = path.resolve(__dirname, "..");
const tauriDir = path.join(singlandDir, "src-tauri");
const cargoTomlPath = path.join(tauriDir, "Cargo.toml");

if (process.platform !== "linux") {
  console.log("Skipping Arch package build on non-Linux platform.");
  process.exit(0);
}

const targetArgIdx = process.argv.indexOf("--target");
const targetTriple =
  (targetArgIdx >= 0 ? process.argv[targetArgIdx + 1] : undefined) ||
  process.env.TAURI_BUILD_TARGET ||
  "";

function resolveVersion() {
  const text = fs.readFileSync(cargoTomlPath, "utf8");
  const match = text.match(/\[workspace\.package\][\s\S]*?^version\s*=\s*"([^"]+)"/m);
  if (!match) {
    throw new Error(`Failed to resolve workspace version from ${cargoTomlPath}`);
  }
  return match[1];
}

function resolveArch() {
  if (targetTriple.startsWith("aarch64-")) return "aarch64";
  if (targetTriple.startsWith("x86_64-")) return "x86_64";
  if (process.arch === "arm64") return "aarch64";
  if (process.arch === "x64") return "x86_64";
  throw new Error(`Unsupported Linux architecture: ${process.arch}`);
}

function computeDirSize(dir) {
  let total = 0;
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    const fullPath = path.join(dir, entry.name);
    if (entry.isDirectory()) {
      total += computeDirSize(fullPath);
    } else if (entry.isFile() || entry.isSymbolicLink()) {
      total += fs.lstatSync(fullPath).size;
    }
  }
  return total;
}

const bundleRoot = targetTriple
  ? path.join(tauriDir, "target", targetTriple, "release", "bundle")
  : path.join(tauriDir, "target", "release", "bundle");

const debDir = path.join(bundleRoot, "deb");
if (!fs.existsSync(debDir)) {
  throw new Error(`Expected Tauri deb bundle directory at: ${debDir}`);
}

const debFiles = fs.readdirSync(debDir).filter((name) => name.endsWith(".deb"));
if (debFiles.length === 0) {
  throw new Error(`No .deb package found in: ${debDir}`);
}

const debPath = path.join(debDir, debFiles[0]);
const rawVersion = resolveVersion();
// Pacman pkgver cannot contain hyphens; map prerelease hyphens to underscores.
const pkgver = `${rawVersion.replace(/-/g, "_")}-1`;
const arch = resolveArch();
const archOutDir = path.join(bundleRoot, "arch");
fs.mkdirSync(archOutDir, { recursive: true });
const outFile = path.join(archOutDir, `singland-${pkgver}-${arch}.pkg.tar.zst`);

const stagingDir = fs.mkdtempSync(path.join(os.tmpdir(), "singland-arch-pkg-"));

try {
  execFileSync("dpkg-deb", ["-x", debPath, stagingDir], { stdio: "inherit" });

  const installedSize = computeDirSize(stagingDir);
  const buildDate = Math.floor(Date.now() / 1000);

  const pkginfo = [
    "pkgname = singland",
    "pkgbase = singland",
    `pkgver = ${pkgver}`,
    "pkgdesc = A GUI for sing-box",
    "url = https://github.com/anonysoul/Singland",
    `builddate = ${buildDate}`,
    "packager = Singland CI <service@anonysoul.com>",
    `size = ${installedSize}`,
    `arch = ${arch}`,
    "license = MIT",
    "depend = webkit2gtk-4.1",
    "depend = gtk3",
    "depend = libayatana-appindicator",
    "depend = librsvg",
    "depend = openssl",
    "depend = hicolor-icon-theme",
    "",
  ].join("\n");

  const installScript = `find_resource_dir() {
  for dir in \\
    "/usr/lib/Singland" \\
    "/usr/lib/singland" \\
    "/usr/share/Singland" \\
    "/usr/share/singland"
  do
    if [ -x "$dir/service/singland-service" ] && [ -f "$dir/sing-box/sing-box" ]; then
      echo "$dir"
      return 0
    fi
  done
  return 1
}

post_install() {
  if RES_DIR="$(find_resource_dir)"; then
    EXTRA_ARGS=""
    if [ -d "$RES_DIR/geoip" ]; then
      EXTRA_ARGS="$EXTRA_ARGS --geoip-src $RES_DIR/geoip"
    fi
    if [ -d "$RES_DIR/geosite" ]; then
      EXTRA_ARGS="$EXTRA_ARGS --geosite-src $RES_DIR/geosite"
    fi
    "$RES_DIR/service/singland-service" install \\
      --singbox-src "$RES_DIR/sing-box/sing-box" \\
      $EXTRA_ARGS \\
      --default-config "$RES_DIR/config/default.json" || true
    if [ -x "$RES_DIR/ctl/singland-ctl" ]; then
      mkdir -p /usr/local/bin || true
      ln -sf "$RES_DIR/ctl/singland-ctl" /usr/local/bin/singland-ctl || true
    fi
  fi
  if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database -q || true
  fi
}

post_upgrade() {
  post_install
}

pre_remove() {
  if [ -x "/usr/local/lib/singland/singland-service" ]; then
    "/usr/local/lib/singland/singland-service" uninstall || true
  fi
  if [ -L "/usr/local/bin/singland-ctl" ]; then
    CTL_TARGET="$(readlink "/usr/local/bin/singland-ctl" 2>/dev/null || true)"
    case "$CTL_TARGET" in
      /usr/lib/Singland/ctl/singland-ctl|/usr/lib/singland/ctl/singland-ctl|/usr/share/Singland/ctl/singland-ctl|/usr/share/singland/ctl/singland-ctl)
        rm -f /usr/local/bin/singland-ctl || true
        ;;
    esac
  fi
}

post_remove() {
  if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database -q || true
  fi
}
`;

  fs.writeFileSync(path.join(stagingDir, ".PKGINFO"), pkginfo, "utf8");
  fs.writeFileSync(path.join(stagingDir, ".INSTALL"), installScript, "utf8");

  const topEntries = fs
    .readdirSync(stagingDir)
    .sort((a, b) => {
      // Keep pacman metadata files (.PKGINFO, .INSTALL) first in the archive.
      const aDot = a.startsWith(".") ? 0 : 1;
      const bDot = b.startsWith(".") ? 0 : 1;
      if (aDot !== bDot) return aDot - bDot;
      return a.localeCompare(b);
    });

  execFileSync(
    "tar",
    ["--zstd", "--owner=0", "--group=0", "-cf", outFile, "-C", stagingDir, ...topEntries],
    { stdio: "inherit" }
  );

  console.log(`Built Arch package: ${path.relative(singlandDir, outFile)}`);
} finally {
  fs.rmSync(stagingDir, { recursive: true, force: true });
}
