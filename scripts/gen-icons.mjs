// Generates the Lopio app icons (PNG set + .ico) from the official SVG.
// Usage: node scripts/gen-icons.mjs
import { Resvg } from "@resvg/resvg-js";
import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const outDir = join(root, "src-tauri", "icons");
mkdirSync(outDir, { recursive: true });

// The official Lopio mark: a ring with a dot in the bottom right.
const SVG = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100"><rect width="100" height="100" rx="22" fill="#0A1128"/><path d="M54.5 75.6A26 26 0 1 1 75.6 54.5" fill="none" stroke="#3B82F6" stroke-width="9" stroke-linecap="round"/><circle cx="68.4" cy="68.4" r="6" fill="#93C5FD"/></svg>`;

function renderPng(width) {
  const resvg = new Resvg(SVG, {
    fitTo: { mode: "width", value: width },
    background: "rgba(0,0,0,0)",
  });
  return Buffer.from(resvg.render().asPng());
}

const sizes = [16, 24, 32, 48, 64, 128, 256, 512];
const pngs = new Map();
for (const s of sizes) pngs.set(s, renderPng(s));

// Plain PNG files used by the Tauri bundler.
writeFileSync(join(outDir, "32x32.png"), pngs.get(32));
writeFileSync(join(outDir, "128x128.png"), pngs.get(128));
writeFileSync(join(outDir, "128x128@2x.png"), pngs.get(256));
writeFileSync(join(outDir, "icon.png"), pngs.get(512));

// ICO container with embedded PNGs (supported since Vista).
const icoSizes = [16, 24, 32, 48, 64, 128, 256];
const header = Buffer.alloc(6);
header.writeUInt16LE(0, 0); // reserved
header.writeUInt16LE(1, 2); // type: icon
header.writeUInt16LE(icoSizes.length, 4);

let offset = 6 + icoSizes.length * 16;
const entries = [];
for (const s of icoSizes) {
  const data = pngs.get(s);
  const e = Buffer.alloc(16);
  e.writeUInt8(s === 256 ? 0 : s, 0); // width
  e.writeUInt8(s === 256 ? 0 : s, 1); // height
  e.writeUInt8(0, 2); // palette colors
  e.writeUInt8(0, 3); // reserved
  e.writeUInt16LE(1, 4); // color planes
  e.writeUInt16LE(32, 6); // bits per pixel
  e.writeUInt32LE(data.length, 8);
  e.writeUInt32LE(offset, 12);
  entries.push(e);
  offset += data.length;
}
const ico = Buffer.concat([header, ...entries, ...icoSizes.map((s) => pngs.get(s))]);
writeFileSync(join(outDir, "icon.ico"), ico);

console.log(`icons written to ${outDir}`);
