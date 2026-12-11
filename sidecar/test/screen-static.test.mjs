// Screen requirements read off the files rather than a running screen (#676):
// the app icon, the window's configuration and capabilities, and the patch the
// install puts into the terminal's WebGL renderer.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readdirSync, readFileSync, statSync } from "node:fs";
import { join } from "node:path";
import { inflateSync } from "node:zlib";

const root = new URL("../../", import.meta.url);
const path = (relative) => new URL(relative, root);
const read = (relative) => readFileSync(path(relative), "utf8").replace(/\r\n?/g, "\n");

/** Every file under a directory of the repository, as repository-relative paths. */
function walk(relative) {
  return readdirSync(path(relative)).flatMap((name) => {
    const child = `${relative}/${name}`;
    return statSync(path(child)).isDirectory() ? walk(child) : [child];
  });
}

/** The four corner pixels' alpha of an 8-bit RGBA PNG. */
function cornerAlpha(png) {
  assert.equal(png.subarray(0, 8).toString("hex"), "89504e470d0a1a0a", "a PNG");
  const width = png.readUInt32BE(16), height = png.readUInt32BE(20);
  assert.deepEqual([png[24], png[25]], [8, 6], "8-bit RGBA");
  const idat = [];
  for (let at = 8; at < png.length; ) {
    const length = png.readUInt32BE(at), type = png.toString("ascii", at + 4, at + 8);
    if (type === "IDAT") idat.push(png.subarray(at + 8, at + 8 + length));
    at += 12 + length;
  }
  const raw = inflateSync(Buffer.concat(idat));
  const stride = width * 4;
  const rows = [];
  let previous = Buffer.alloc(stride);
  for (let y = 0; y < height; y++) {
    const filter = raw[y * (stride + 1)];
    const line = Buffer.from(raw.subarray(y * (stride + 1) + 1, (y + 1) * (stride + 1)));
    for (let x = 0; x < stride; x++) {
      const left = x >= 4 ? line[x - 4] : 0, up = previous[x], corner = x >= 4 ? previous[x - 4] : 0;
      const p = left + up - corner, pa = Math.abs(p - left), pb = Math.abs(p - up), pc = Math.abs(p - corner);
      const predicted = [0, left, up, (left + up) >> 1, pa <= pb && pa <= pc ? left : pb <= pc ? up : corner][filter];
      line[x] = (line[x] + predicted) & 0xff;
    }
    rows.push(line);
    previous = line;
  }
  const alpha = (x, y) => rows[y][x * 4 + 3];
  return [alpha(0, 0), alpha(width - 1, 0), alpha(0, height - 1), alpha(width - 1, height - 1)];
}

test("app-icon R-1: one SVG is the source: a blue bubble on a clear ground holding three white dots of one size, the blue once on the root's color and drawn through currentColor, not following --accent", () => {
  const svg = read("src-tauri/app-icon.svg");
  const rootTag = /<svg\b[^>]*>/.exec(svg)[0];
  assert.match(rootTag, /\bcolor="#1e9be8"/);
  assert.equal(svg.match(/#1e9be8/gi).length, 1, "the blue in one place");
  const bubble = /<path\b[^>]*>/.exec(svg)[0];
  assert.match(bubble, /fill="currentColor"/);
  assert.match(bubble, /stroke="currentColor"/);
  const dots = [...svg.matchAll(/<circle\b[^>]*>/g)].map(([tag]) => tag);
  assert.equal(dots.length, 3);
  assert.equal(new Set(dots.map((tag) => /\br="([^"]+)"/.exec(tag)[1])).size, 1, "one size");
  assert.ok(dots.every((tag) => /fill="#ffffff"/i.test(tag)), "white");
  assert.equal(new Set(dots.map((tag) => /\bcy="([^"]+)"/.exec(tag)[1])).size, 1, "in a row");
  assert.doesNotMatch(svg, /<rect\b|background/, "no ground drawn");
  assert.doesNotMatch(svg, /--accent|var\(/);
});

test("app-icon R-2: bundle.icon keeps its five names, and every PNG and every size in icon.ico has a clear ground", () => {
  const config = JSON.parse(read("src-tauri/tauri.conf.json"));
  assert.deepEqual(config.bundle.icon, ["icons/32x32.png", "icons/128x128.png", "icons/128x128@2x.png", "icons/icon.icns", "icons/icon.ico"]);
  const pngs = readdirSync(path("src-tauri/icons")).filter((name) => name.endsWith(".png"));
  assert.ok(pngs.length >= 4);
  for (const name of pngs) assert.deepEqual(cornerAlpha(readFileSync(path(`src-tauri/icons/${name}`))), [0, 0, 0, 0], name);
  const ico = readFileSync(path("src-tauri/icons/icon.ico"));
  const count = ico.readUInt16LE(4);
  assert.ok(count >= 1);
  for (let i = 0; i < count; i++) {
    const entry = 6 + 16 * i;
    const size = ico.readUInt32LE(entry + 8), offset = ico.readUInt32LE(entry + 12);
    assert.deepEqual(cornerAlpha(ico.subarray(offset, offset + size)), [0, 0, 0, 0], `icon.ico entry ${ico[entry] || 256}`);
  }
});

test("titlebar R-1, R-9: the main window has no standard frame and is titled Pullcept by the configuration, which no page changes", () => {
  const [main] = JSON.parse(read("src-tauri/tauri.conf.json")).app.windows;
  assert.equal(main.title, "Pullcept");
  assert.equal(main.decorations, false);
  assert.match(read("index.html"), /<title>Pullcept<\/title>/);
  const writers = walk("src").filter((file) => /\.(ts|mjs|js)$/.test(file) && /document\.title\s*=|setTitle\s*\(/.test(read(file)));
  assert.deepEqual(writers, []);
});

test("app-quit R-8: the webview may destroy and close its window; the close is held back only by the webview's listener, with no Rust wiring", () => {
  const permissions = JSON.parse(read("src-tauri/capabilities/default.json")).permissions;
  assert.ok(permissions.includes("core:window:allow-destroy"));
  assert.ok(permissions.includes("core:window:allow-close"));
  const rust = walk("src-tauri/src").filter((file) => file.endsWith(".rs")).map((file) => [file, read(file).replace(/^\s*\/\/.*$/gm, "")]);
  const wiring = rust.filter(([, source]) => /CloseRequested|prevent_close/.test(source)).map(([file]) => file);
  assert.deepEqual(wiring, []);
  assert.match(read("src/main.ts"), /onCloseRequested\(/);
});

test("terminal-pane R-7: the install patch rounds each block rectangle to whole pixels so neighbours meet without a seam", () => {
  const marker = "/*pullcept#278*/";
  for (const file of ["node_modules/@xterm/addon-webgl/lib/addon-webgl.mjs", "node_modules/@xterm/addon-webgl/lib/addon-webgl.js"]) {
    const source = read(file);
    assert.equal(source.split(marker).length - 1, 1, `${file} is patched once`);
  }
  // The patched draw call, run on a cell 9 device pixels wide (an eighth is 1.125px).
  const source = read("node_modules/@xterm/addon-webgl/lib/addon-webgl.mjs");
  const block = source.slice(source.indexOf(marker) + marker.length, source.indexOf(")}", source.indexOf(marker)) + 2);
  const draw = new Function("i", "t", "n", "a", "l", "u", block);
  const painted = [];
  const ctx = { fillRect: (x, y, w, h) => painted.push([x, y, w, h]) };
  for (const a of [{ x: 0, y: 0, w: 3, h: 4 }, { x: 3, y: 0, w: 5, h: 4 }, { x: 0, y: 4, w: 8, h: 4 }]) draw(ctx, 0.5, 0.25, a, 9 / 8, 17 / 8);
  assert.ok(painted.flat().every(Number.isInteger), JSON.stringify(painted));
  assert.equal(painted[0][0] + painted[0][2], painted[1][0], "left and right meet");
  assert.equal(painted[0][1] + painted[0][3], painted[2][1], "top and bottom meet");
});
