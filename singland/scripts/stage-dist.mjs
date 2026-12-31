import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const singlandDir = path.resolve(__dirname, "..");
const distDir = path.join(singlandDir, "dist");

const sources = [
  {
    name: "controller",
    src: path.resolve(singlandDir, "..", "frontend", "dist", "controller"),
    dest: path.join(distDir, "controller")
  },
  {
    name: "editor",
    src: path.resolve(singlandDir, "..", "frontend", "dist", "editor"),
    dest: path.join(distDir, "editor")
  },
  {
    name: "tray-panel",
    src: path.resolve(singlandDir, "..", "frontend", "dist", "tray-panel"),
    dest: path.join(distDir, "tray-panel")
  }
];

fs.rmSync(distDir, { recursive: true, force: true });
fs.mkdirSync(distDir, { recursive: true });

for (const { name, src, dest } of sources) {
  if (!fs.existsSync(src)) {
    throw new Error(`Missing built ${name} output at: ${src}. Run build:${name} first.`);
  }
  fs.cpSync(src, dest, { recursive: true });
  console.log(`Staged ${name} -> ${path.relative(singlandDir, dest)}`);
}
