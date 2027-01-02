#!/usr/bin/env node
/**
 * Generate native branded installer/uninstaller assets for Windows (NSIS & WiX)
 * and macOS (DMG) from Singland's SVG logos and brand palette.
 *
 * Outputs:
 *   - src-tauri/windows/assets/nsis-sidebar.bmp  (164x314, 24-bit BMP)
 *   - src-tauri/windows/assets/nsis-header.bmp   (150x57,  24-bit BMP)
 *   - src-tauri/windows/assets/wix-dialog.bmp    (493x312, 24-bit BMP)
 *   - src-tauri/windows/assets/wix-banner.bmp    (493x58,  24-bit BMP)
 *   - src-tauri/macos/dmg-background.png         (1320x800, 144.07 DPI PNG)
 *
 * Requires headless Chrome or Edge installed locally.
 */

import { execFileSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import zlib from "node:zlib";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const singlandRoot = path.resolve(__dirname, "..");
const repoRoot = path.resolve(singlandRoot, "..");

// Full squircle app icon (for dark sidebar focal centerpiece)
const appIconSvgPath = path.join(singlandRoot, "icons", "logo.svg");
// Transparent standalone mark (for light headers & DMG brand badge)
const markSvgPath = path.join(repoRoot, "frontend", "projects", "shared", "assets", "logo.svg");

const windowsAssetsDir = path.join(singlandRoot, "src-tauri", "windows", "assets");
const macosAssetsDir = path.join(singlandRoot, "src-tauri", "macos");

const appIconDataUri = `data:image/svg+xml;base64,${Buffer.from(
  fs.readFileSync(appIconSvgPath, "utf8"),
  "utf8",
).toString("base64")}`;
const markDataUri = `data:image/svg+xml;base64,${Buffer.from(
  fs.readFileSync(markSvgPath, "utf8"),
  "utf8",
).toString("base64")}`;

function findBrowser() {
  const candidates =
    process.platform === "win32"
      ? [
          "C:\\Program Files (x86)\\Microsoft\\Edge\\Application\\msedge.exe",
          "C:\\Program Files\\Microsoft\\Edge\\Application\\msedge.exe",
          "C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe",
          "C:\\Program Files (x86)\\Google\\Chrome\\Application\\chrome.exe",
        ]
      : process.platform === "darwin"
        ? [
            "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
            "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge",
          ]
        : ["/usr/bin/chromium", "/usr/bin/chromium-browser", "/usr/bin/google-chrome"];

  for (const candidate of candidates) {
    if (fs.existsSync(candidate)) {
      return candidate;
    }
  }
  throw new Error("Could not find Chrome or Edge executable to render installer assets.");
}

// ---------------------------------------------------------------------------
// Minimal pure-Node PNG decoder / pHYs writer / 2x supersampler / 24-bit BMP
// ---------------------------------------------------------------------------

const CRC_TABLE = (() => {
  const table = new Uint32Array(256);
  for (let n = 0; n < 256; n++) {
    let c = n;
    for (let k = 0; k < 8; k++) {
      c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
    }
    table[n] = c >>> 0;
  }
  return table;
})();

function crc32(buf) {
  let c = 0xffffffff;
  for (let i = 0; i < buf.length; i++) {
    c = CRC_TABLE[(c ^ buf[i]) & 0xff] ^ (c >>> 8);
  }
  return (c ^ 0xffffffff) >>> 0;
}

function makePngChunk(type, data) {
  const typeBuf = Buffer.from(type, "ascii");
  const lenBuf = Buffer.alloc(4);
  lenBuf.writeUInt32BE(data.length, 0);
  const crcBuf = Buffer.alloc(4);
  crcBuf.writeUInt32BE(crc32(Buffer.concat([typeBuf, data])), 0);
  return Buffer.concat([lenBuf, typeBuf, data, crcBuf]);
}

function setPngDpi(pngBuffer, pixelsPerMeter) {
  const sig = pngBuffer.subarray(0, 8);
  const chunks = [];
  let offset = 8;
  while (offset < pngBuffer.length) {
    const length = pngBuffer.readUInt32BE(offset);
    const type = pngBuffer.subarray(offset + 4, offset + 8).toString("ascii");
    const totalLen = 12 + length;
    if (type !== "pHYs") {
      chunks.push({ type, raw: pngBuffer.subarray(offset, offset + totalLen) });
    }
    offset += totalLen;
  }

  const physData = Buffer.alloc(9);
  physData.writeUInt32BE(pixelsPerMeter, 0);
  physData.writeUInt32BE(pixelsPerMeter, 4);
  physData.writeUInt8(1, 8); // unit = meter
  const physChunk = makePngChunk("pHYs", physData);

  const out = [sig];
  for (const chunk of chunks) {
    out.push(chunk.raw);
    if (chunk.type === "IHDR") {
      out.push(physChunk);
    }
  }
  return Buffer.concat(out);
}

function paethPredictor(a, b, c) {
  const p = a + b - c;
  const pa = Math.abs(p - a);
  const pb = Math.abs(p - b);
  const pc = Math.abs(p - c);
  if (pa <= pb && pa <= pc) return a;
  if (pb <= pc) return b;
  return c;
}

function decodePng(pngBuffer) {
  let width = 0;
  let height = 0;
  let bitDepth = 0;
  let colorType = 0;
  const idatParts = [];

  let offset = 8;
  while (offset < pngBuffer.length) {
    const length = pngBuffer.readUInt32BE(offset);
    const type = pngBuffer.subarray(offset + 4, offset + 8).toString("ascii");
    const data = pngBuffer.subarray(offset + 8, offset + 8 + length);
    if (type === "IHDR") {
      width = data.readUInt32BE(0);
      height = data.readUInt32BE(4);
      bitDepth = data.readUInt8(8);
      colorType = data.readUInt8(9);
    } else if (type === "IDAT") {
      idatParts.push(data);
    }
    offset += 12 + length;
  }

  if (bitDepth !== 8 || (colorType !== 2 && colorType !== 6)) {
    throw new Error(`Unsupported PNG format: bitDepth=${bitDepth}, colorType=${colorType}`);
  }

  const bpp = colorType === 6 ? 4 : 3;
  const stride = width * bpp;
  const inflated = zlib.inflateSync(Buffer.concat(idatParts));
  const raw = Buffer.alloc(height * stride);

  for (let y = 0; y < height; y++) {
    const filter = inflated[y * (stride + 1)];
    const srcStart = y * (stride + 1) + 1;
    const dstStart = y * stride;

    for (let x = 0; x < stride; x++) {
      const byte = inflated[srcStart + x];
      const a = x >= bpp ? raw[dstStart + x - bpp] : 0;
      const b = y > 0 ? raw[dstStart - stride + x] : 0;
      const c = x >= bpp && y > 0 ? raw[dstStart - stride + x - bpp] : 0;

      let val;
      if (filter === 0) val = byte;
      else if (filter === 1) val = (byte + a) & 0xff;
      else if (filter === 2) val = (byte + b) & 0xff;
      else if (filter === 3) val = (byte + ((a + b) >>> 1)) & 0xff;
      else if (filter === 4) val = (byte + paethPredictor(a, b, c)) & 0xff;
      else throw new Error(`Unknown PNG filter type: ${filter}`);

      raw[dstStart + x] = val;
    }
  }

  return { width, height, bpp, data: raw };
}

function downsample2x(width, height, bpp, data) {
  const outW = Math.floor(width / 2);
  const outH = Math.floor(height / 2);
  const out = Buffer.alloc(outW * outH * bpp);
  for (let y = 0; y < outH; y++) {
    for (let x = 0; x < outW; x++) {
      const p00 = (y * 2 * width + x * 2) * bpp;
      const p10 = (y * 2 * width + (x * 2 + 1)) * bpp;
      const p01 = ((y * 2 + 1) * width + x * 2) * bpp;
      const p11 = ((y * 2 + 1) * width + (x * 2 + 1)) * bpp;
      const dst = (y * outW + x) * bpp;
      for (let c = 0; c < bpp; c++) {
        out[dst + c] = Math.round((data[p00 + c] + data[p10 + c] + data[p01 + c] + data[p11 + c]) / 4);
      }
    }
  }
  return { width: outW, height: outH, bpp, data: out };
}

function encodeBmp24(width, height, bpp, data) {
  const rowSize = Math.ceil((width * 3) / 4) * 4;
  const pixelArraySize = rowSize * height;
  const fileSize = 54 + pixelArraySize;
  const buf = Buffer.alloc(fileSize);

  // BITMAPFILEHEADER (14 bytes)
  buf.write("BM", 0, "ascii");
  buf.writeUInt32LE(fileSize, 2);
  buf.writeUInt32LE(54, 10);

  // BITMAPINFOHEADER (40 bytes)
  buf.writeUInt32LE(40, 14); // biSize
  buf.writeInt32LE(width, 18); // biWidth
  buf.writeInt32LE(height, 22); // biHeight (positive = bottom-up)
  buf.writeUInt16LE(1, 26); // biPlanes
  buf.writeUInt16LE(24, 28); // biBitCount
  buf.writeUInt32LE(0, 30); // biCompression = BI_RGB
  buf.writeUInt32LE(pixelArraySize, 34); // biSizeImage
  buf.writeInt32LE(2835, 38); // 72 DPI X
  buf.writeInt32LE(2835, 42); // 72 DPI Y

  for (let y = 0; y < height; y++) {
    const srcRow = (height - 1 - y) * width * bpp;
    const dstRow = 54 + y * rowSize;
    for (let x = 0; x < width; x++) {
      const s = srcRow + x * bpp;
      const d = dstRow + x * 3;
      const r = data[s];
      const g = data[s + 1];
      const b = data[s + 2];
      if (bpp === 4 && data[s + 3] < 255) {
        const alpha = data[s + 3] / 255;
        buf[d] = Math.round(b * alpha + 255 * (1 - alpha));
        buf[d + 1] = Math.round(g * alpha + 255 * (1 - alpha));
        buf[d + 2] = Math.round(r * alpha + 255 * (1 - alpha));
      } else {
        buf[d] = b;
        buf[d + 1] = g;
        buf[d + 2] = r;
      }
    }
  }

  return buf;
}

// ---------------------------------------------------------------------------
// HTML/SVG Templates matching Singland's updated icon & color triad
// (Midnight Navy #090F1A -> #172336 | Blue #60A5FA -> #2563EB | Emerald #34D399 -> #059669)
// ---------------------------------------------------------------------------

const BASE_CSS = `
  * { box-sizing: border-box; margin: 0; padding: 0; }
  html, body {
    overflow: hidden;
    font-family: "Segoe UI Variable Display", "Segoe UI", -apple-system, BlinkMacSystemFont, "Helvetica Neue", sans-serif;
    -webkit-font-smoothing: antialiased;
    text-rendering: geometricPrecision;
  }
`;

function sidebarInnerHtml(height) {
  return `
    <div class="sidebar" style="width:164px;height:${height}px;">
      <svg class="grid-svg" viewBox="0 0 164 ${height}" width="164" height="${height}" xmlns="http://www.w3.org/2000/svg">
        <defs>
          <radialGradient id="gBlue" cx="54%" cy="30%" r="64%">
            <stop offset="0%" stop-color="#3b82f6" stop-opacity="0.30" />
            <stop offset="55%" stop-color="#2563eb" stop-opacity="0.09" />
            <stop offset="100%" stop-color="#090f1a" stop-opacity="0" />
          </radialGradient>
          <radialGradient id="gEmerald" cx="26%" cy="84%" r="58%">
            <stop offset="0%" stop-color="#10b981" stop-opacity="0.20" />
            <stop offset="60%" stop-color="#059669" stop-opacity="0.05" />
            <stop offset="100%" stop-color="#090f1a" stop-opacity="0" />
          </radialGradient>
          <linearGradient id="lineFade" x1="0" y1="0" x2="0" y2="1">
            <stop offset="0%" stop-color="#60a5fa" stop-opacity="0" />
            <stop offset="38%" stop-color="#60a5fa" stop-opacity="0.14" />
            <stop offset="72%" stop-color="#34d399" stop-opacity="0.10" />
            <stop offset="100%" stop-color="#34d399" stop-opacity="0" />
          </linearGradient>
        </defs>
        <rect width="164" height="${height}" fill="url(#gBlue)" />
        <rect width="164" height="${height}" fill="url(#gEmerald)" />
        <!-- Subtle hexagonal & orbital accents echoing the logo -->
        <circle cx="82" cy="116" r="60" fill="none" stroke="rgba(148,163,184,0.10)" stroke-width="1" />
        <circle cx="82" cy="116" r="88" fill="none" stroke="rgba(96,165,250,0.08)" stroke-width="1" stroke-dasharray="3 5" />
        <circle cx="82" cy="116" r="118" fill="none" stroke="rgba(52,211,153,0.06)" stroke-width="1" />
        <line x1="26" y1="0" x2="26" y2="${height}" stroke="url(#lineFade)" stroke-width="1" />
        <line x1="138" y1="0" x2="138" y2="${height}" stroke="url(#lineFade)" stroke-width="1" />
        <!-- Subtle constellation nodes -->
        <circle cx="26" cy="76" r="2" fill="#60a5fa" opacity="0.58" />
        <circle cx="138" cy="154" r="2" fill="#34d399" opacity="0.52" />
        <circle cx="124" cy="58" r="1.5" fill="#93c5fd" opacity="0.50" />
        <circle cx="42" cy="242" r="1.5" fill="#34d399" opacity="0.42" />
      </svg>

      <div class="sidebar-content">
        <div class="icon-wrap">
          <img src="${appIconDataUri}" width="92" height="92" alt="Singland" />
        </div>
        <div class="brand-name">Singland</div>
        <div class="accent-bar"></div>
      </div>
    </div>
  `;
}

const SIDEBAR_CSS = `
  .sidebar {
    position: relative;
    background: linear-gradient(165deg, #131d30 0%, #0f1727 52%, #090f1a 100%);
    overflow: hidden;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    border-right: 1px solid #d9e2ef;
  }
  .grid-svg {
    position: absolute;
    inset: 0;
  }
  .sidebar-content {
    position: relative;
    z-index: 2;
    display: flex;
    flex-direction: column;
    align-items: center;
    margin-top: -12px;
  }
  .icon-wrap {
    width: 92px;
    height: 92px;
    display: flex;
    align-items: center;
    justify-content: center;
    margin-bottom: 14px;
  }
  .icon-wrap img {
    display: block;
    filter: drop-shadow(0 12px 22px rgba(2, 6, 18, 0.58));
  }
  .brand-name {
    color: #f8fafc;
    font-size: 21px;
    font-weight: 700;
    letter-spacing: 0.35px;
    line-height: 1.2;
  }
  .accent-bar {
    margin-top: 14px;
    width: 36px;
    height: 3px;
    border-radius: 99px;
    background: linear-gradient(90deg, #60a5fa 0%, #2563eb 52%, #10b981 100%);
    box-shadow: 0 0 12px rgba(59, 130, 246, 0.55);
  }
`;

function renderNsisSidebarHtml() {
  return `<!doctype html><html><head><meta charset="utf-8"><style>
    ${BASE_CSS}
    ${SIDEBAR_CSS}
    .sidebar { border-right: none; }
    .sidebar::after {
      content: "";
      position: absolute;
      top: 0; right: 0; bottom: 0;
      width: 1px;
      background: linear-gradient(180deg, rgba(255,255,255,0.08), rgba(96,165,250,0.22), rgba(52,211,153,0.16), rgba(255,255,255,0.06));
      z-index: 3;
    }
  </style></head><body>${sidebarInnerHtml(314)}</body></html>`;
}

function renderWixDialogHtml() {
  return `<!doctype html><html><head><meta charset="utf-8"><style>
    ${BASE_CSS}
    ${SIDEBAR_CSS}
    body {
      width: 493px;
      height: 312px;
      background: #ffffff;
      display: flex;
    }
    .right-blank {
      width: 329px;
      height: 312px;
      background: #ffffff;
    }
  </style></head><body>${sidebarInnerHtml(312)}<div class="right-blank"></div></body></html>`;
}

function renderNsisHeaderHtml() {
  return `<!doctype html><html><head><meta charset="utf-8"><style>
    ${BASE_CSS}
    body {
      width: 150px;
      height: 57px;
      background: #ffffff;
      display: flex;
      align-items: center;
      justify-content: center;
    }
    .lockup {
      display: flex;
      align-items: center;
      gap: 9px;
      padding: 7px 14px;
      border-radius: 11px;
      background: linear-gradient(145deg, #f8fafc 0%, #f1f5f9 100%);
      border: 1px solid #e2e8f0;
    }
    .lockup img {
      display: block;
      width: 24px;
      height: 24px;
    }
    .title {
      font-size: 15px;
      font-weight: 700;
      color: #0f172a;
      letter-spacing: 0.15px;
      line-height: 1;
    }
  </style></head><body>
    <div class="lockup">
      <img src="${markDataUri}" alt="Singland" />
      <span class="title">Singland</span>
    </div>
  </body></html>`;
}

function renderWixBannerHtml() {
  return `<!doctype html><html><head><meta charset="utf-8"><style>
    ${BASE_CSS}
    body {
      width: 493px;
      height: 58px;
      background: #ffffff;
      position: relative;
      display: flex;
      align-items: center;
      justify-content: flex-end;
      padding-right: 16px;
      border-bottom: 1px solid #e2e8f0;
    }
    .accent-line {
      position: absolute;
      right: 0;
      bottom: -1px;
      width: 156px;
      height: 2px;
      background: linear-gradient(90deg, rgba(59,130,246,0), #2563eb 55%, #10b981 100%);
    }
    .lockup {
      display: flex;
      align-items: center;
      gap: 8px;
    }
    .lockup img {
      width: 26px;
      height: 26px;
      display: block;
    }
    .title {
      font-size: 15px;
      font-weight: 700;
      color: #0f172a;
      letter-spacing: 0.15px;
    }
  </style></head><body>
    <div class="lockup">
      <img src="${markDataUri}" alt="Singland" />
      <span class="title">Singland</span>
    </div>
    <div class="accent-line"></div>
  </body></html>`;
}

function renderMacosDmgBackgroundHtml() {
  // 1320 x 800 px (2x Retina for 660 x 400 pt window)
  // App icon centered at logical (180, 192) -> physical (360, 384)
  // Applications folder centered at logical (480, 192) -> physical (960, 384)
  return `<!doctype html><html><head><meta charset="utf-8"><style>
    ${BASE_CSS}
    body {
      width: 1320px;
      height: 800px;
      position: relative;
      background:
        radial-gradient(900px 620px at 14% 8%, rgba(59, 130, 246, 0.13), transparent 68%),
        radial-gradient(860px 600px at 88% 92%, rgba(16, 185, 129, 0.10), transparent 70%),
        linear-gradient(160deg, #f7f9fd 0%, #eef2f8 100%);
      overflow: hidden;
    }
    .bg-pattern {
      position: absolute;
      inset: 0;
    }
    .header {
      position: absolute;
      top: 56px;
      left: 0;
      right: 0;
      display: flex;
      justify-content: center;
    }
    .brand-pill {
      display: inline-flex;
      align-items: center;
      gap: 16px;
      padding: 13px 32px;
      border-radius: 999px;
      background: rgba(255, 255, 255, 0.82);
      border: 1px solid rgba(15, 23, 42, 0.08);
      box-shadow: 0 8px 24px rgba(15, 23, 42, 0.06), inset 0 1px 0 rgba(255,255,255,0.95);
    }
    .brand-pill img {
      width: 38px;
      height: 38px;
      display: block;
    }
    .brand-pill .name {
      font-size: 31px;
      font-weight: 700;
      color: #0f172a;
      letter-spacing: -0.2px;
    }
    .slot {
      position: absolute;
      top: 236px;
      width: 336px;
      height: 344px;
      border-radius: 40px;
      background: linear-gradient(168deg, rgba(255, 255, 255, 0.86), rgba(255, 255, 255, 0.58));
      border: 1.5px solid rgba(15, 23, 42, 0.08);
      box-shadow:
        0 18px 44px rgba(15, 23, 42, 0.06),
        inset 0 1.5px 0 rgba(255, 255, 255, 0.95);
    }
    .slot-left {
      left: 192px; /* centered at x = 360 (180pt) */
    }
    .slot-right {
      left: 792px; /* centered at x = 960 (480pt) */
      border: 1.5px dashed rgba(37, 99, 235, 0.30);
      background: linear-gradient(168deg, rgba(239, 246, 255, 0.72), rgba(240, 253, 250, 0.54));
    }
    .arrow-wrap {
      position: absolute;
      top: 364px;
      left: 584px;
      width: 152px;
      height: 88px;
      display: flex;
      align-items: center;
      justify-content: center;
    }
    .arrow-pill {
      width: 124px;
      height: 64px;
      border-radius: 999px;
      background: linear-gradient(135deg, #3b82f6 0%, #2563eb 68%, #059669 135%);
      box-shadow: 0 12px 28px rgba(37, 99, 235, 0.26), inset 0 1px 0 rgba(255,255,255,0.3);
      display: flex;
      align-items: center;
      justify-content: center;
    }
    .footer-hint {
      position: absolute;
      bottom: 64px;
      left: 0;
      right: 0;
      text-align: center;
      font-size: 22px;
      font-weight: 500;
      color: #64748b;
      letter-spacing: 0.2px;
    }
  </style></head><body>
    <svg class="bg-pattern" viewBox="0 0 1320 800" width="1320" height="800" xmlns="http://www.w3.org/2000/svg">
      <defs>
        <pattern id="dots" width="44" height="44" patternUnits="userSpaceOnUse">
          <circle cx="2" cy="2" r="1.5" fill="rgba(37, 99, 235, 0.08)" />
        </pattern>
      </defs>
      <rect width="1320" height="800" fill="url(#dots)" />
    </svg>

    <div class="header">
      <div class="brand-pill">
        <img src="${markDataUri}" alt="Singland" />
        <span class="name">Singland</span>
      </div>
    </div>

    <div class="slot slot-left"></div>
    <div class="slot slot-right"></div>

    <div class="arrow-wrap">
      <div class="arrow-pill">
        <svg width="46" height="46" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round">
          <line x1="5" y1="12" x2="19" y2="12"></line>
          <polyline points="13 6 19 12 13 18"></polyline>
        </svg>
      </div>
    </div>

    <div class="footer-hint">Drag Singland into Applications</div>
  </body></html>`;
}

// ---------------------------------------------------------------------------
// Render pipeline
// ---------------------------------------------------------------------------

function renderHtmlToPng(browserPath, html, width, height, tmpDir, name, scale = 1) {
  const htmlPath = path.join(tmpDir, `${name}.html`);
  const pngPath = path.join(tmpDir, `${name}.png`);
  const userDataDir = path.join(tmpDir, `profile-${name}`);
  fs.writeFileSync(htmlPath, html, "utf8");

  execFileSync(
    browserPath,
    [
      "--headless=new",
      "--disable-gpu",
      "--disable-lcd-text",
      "--no-sandbox",
      "--hide-scrollbars",
      "--disable-extensions",
      `--force-device-scale-factor=${scale}`,
      `--user-data-dir=${userDataDir}`,
      `--window-size=${width},${height}`,
      `--screenshot=${pngPath}`,
      pathToFileURL(htmlPath).href,
    ],
    { stdio: "pipe" },
  );

  const pngBuf = fs.readFileSync(pngPath);
  const decoded = decodePng(pngBuf);
  const expectedW = width * scale;
  const expectedH = height * scale;
  if (decoded.width !== expectedW || decoded.height !== expectedH) {
    throw new Error(
      `Unexpected screenshot size for ${name}: got ${decoded.width}x${decoded.height}, expected ${expectedW}x${expectedH}`,
    );
  }
  return { pngBuf, decoded };
}

function main() {
  const browserPath = findBrowser();
  fs.mkdirSync(windowsAssetsDir, { recursive: true });
  fs.mkdirSync(macosAssetsDir, { recursive: true });

  const tmpDir = fs.mkdtempSync(path.join(os.tmpdir(), "singland-installer-assets-"));
  try {
    const jobs = [
      {
        name: "nsis-sidebar",
        width: 164,
        height: 314,
        format: "bmp",
        outPath: path.join(windowsAssetsDir, "nsis-sidebar.bmp"),
        html: renderNsisSidebarHtml(),
      },
      {
        name: "nsis-header",
        width: 150,
        height: 57,
        format: "bmp",
        outPath: path.join(windowsAssetsDir, "nsis-header.bmp"),
        html: renderNsisHeaderHtml(),
      },
      {
        name: "wix-dialog",
        width: 493,
        height: 312,
        format: "bmp",
        outPath: path.join(windowsAssetsDir, "wix-dialog.bmp"),
        html: renderWixDialogHtml(),
      },
      {
        name: "wix-banner",
        width: 493,
        height: 58,
        format: "bmp",
        outPath: path.join(windowsAssetsDir, "wix-banner.bmp"),
        html: renderWixBannerHtml(),
      },
      {
        name: "dmg-background",
        width: 1320,
        height: 800,
        format: "png-retina",
        outPath: path.join(macosAssetsDir, "dmg-background.png"),
        html: renderMacosDmgBackgroundHtml(),
      },
    ];

    for (const job of jobs) {
      const scale = job.format === "bmp" ? 2 : 1;
      const { pngBuf, decoded } = renderHtmlToPng(
        browserPath,
        job.html,
        job.width,
        job.height,
        tmpDir,
        job.name,
        scale,
      );

      if (job.format === "bmp") {
        const finalImg =
          scale === 2
            ? downsample2x(decoded.width, decoded.height, decoded.bpp, decoded.data)
            : decoded;
        const bmpBuf = encodeBmp24(finalImg.width, finalImg.height, finalImg.bpp, finalImg.data);
        fs.writeFileSync(job.outPath, bmpBuf);
      } else if (job.format === "png-retina") {
        // 5672 px/m = 144.0688 DPI -> prevents macOS Finder phantom scrollbars on 660x400 pt window
        const retinaPng = setPngDpi(pngBuf, 5672);
        fs.writeFileSync(job.outPath, retinaPng);
      }

      console.log(
        `Generated ${path.relative(repoRoot, job.outPath)} (${job.width}x${job.height})`,
      );
    }
  } finally {
    fs.rmSync(tmpDir, { recursive: true, force: true });
  }
}

main();
