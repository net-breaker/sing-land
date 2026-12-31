import esbuild from "esbuild";
import fs from "node:fs";
import http from "node:http";
import path from "node:path";
import { fileURLToPath } from "node:url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const frontendDir = path.resolve(__dirname, "..");
const repoRoot = path.resolve(frontendDir, "..");
const srcDir = path.join(frontendDir, "projects", "tray-panel");
const outDir = path.join(frontendDir, "dist", "tray-panel");
const sharedLogo = path.join(frontendDir, "projects", "shared", "assets", "logo.svg");

const isServe = process.argv.includes("--serve");
const portArg = process.argv.find((arg) => arg.startsWith("--port="));
const port = portArg ? Number.parseInt(portArg.split("=")[1], 10) : 8030;

function resolveTwemojiDir() {
  const candidates = [
    path.join(frontendDir, "node_modules", "@sableclient", "twemoji-font", "dist"),
    path.join(repoRoot, "node_modules", "@sableclient", "twemoji-font", "dist")
  ];
  for (const dir of candidates) {
    if (fs.existsSync(path.join(dir, "index.css"))) {
      return dir;
    }
  }
  return null;
}

function copyStaticFiles() {
  fs.mkdirSync(outDir, { recursive: true });
  for (const file of ["index.html", "styles.css"]) {
    fs.copyFileSync(path.join(srcDir, file), path.join(outDir, file));
  }
  if (fs.existsSync(sharedLogo)) {
    fs.copyFileSync(sharedLogo, path.join(outDir, "logo.svg"));
  }
  const twemojiDir = resolveTwemojiDir();
  if (twemojiDir) {
    const destTwemoji = path.join(outDir, "twemoji");
    const destFiles = path.join(destTwemoji, "files");
    fs.mkdirSync(destFiles, { recursive: true });
    fs.copyFileSync(path.join(twemojiDir, "index.css"), path.join(destTwemoji, "index.css"));
    const woff2 = path.join(twemojiDir, "files", "twemoji.woff2");
    if (fs.existsSync(woff2)) {
      fs.copyFileSync(woff2, path.join(destFiles, "twemoji.woff2"));
    }
  }
}

const buildOptions = {
  entryPoints: [path.join(srcDir, "main.ts")],
  outfile: path.join(outDir, "main.js"),
  bundle: true,
  format: "esm",
  target: ["es2022"],
  minify: !isServe,
  sourcemap: isServe,
  logLevel: "info"
};

if (!isServe) {
  fs.rmSync(outDir, { recursive: true, force: true });
  copyStaticFiles();
  await esbuild.build(buildOptions);
  console.log(`Built tray-panel -> ${path.relative(frontendDir, outDir)}`);
} else {
  copyStaticFiles();
  const ctx = await esbuild.context(buildOptions);
  await ctx.watch();

  fs.watch(srcDir, (_event, filename) => {
    if (filename === "index.html" || filename === "styles.css") {
      try {
        copyStaticFiles();
      } catch {
        // Ignore transient write lock
      }
    }
  });

  const mimeTypes = {
    ".html": "text/html; charset=utf-8",
    ".css": "text/css; charset=utf-8",
    ".js": "application/javascript; charset=utf-8",
    ".map": "application/json; charset=utf-8",
    ".svg": "image/svg+xml",
    ".woff2": "font/woff2"
  };

  const server = http.createServer((req, res) => {
    const reqPath = (req.url || "/").split("?")[0];
    const rel = reqPath === "/" ? "index.html" : reqPath.replace(/^\/+/, "");
    const filePath = path.resolve(outDir, rel);
    if (!filePath.startsWith(outDir) || !fs.existsSync(filePath)) {
      res.writeHead(404);
      res.end("Not Found");
      return;
    }
    const ext = path.extname(filePath);
    res.writeHead(200, { "Content-Type": mimeTypes[ext] || "application/octet-stream" });
    fs.createReadStream(filePath).pipe(res);
  });

  server.listen(port, "127.0.0.1", () => {
    console.log(`Tray panel dev server running at http://localhost:${port}`);
  });
}
