#!/usr/bin/env node
// What the original's style sheets give each element of the page.
//
// The original's look is 17 style sheets that override one another, with
// `@media` rules and rules that depend on the page's state
// (`body[data-screen="home"]`, `[hidden]`, ...). Reading them by eye is how
// values from a rule that a later file replaces end up in a port. This script
// lets a CSS engine (happy-dom, no layout and no drawing) decide which
// declaration wins for every property of every element, for a given window
// width and page state, and prints the winners.
//
//   npm install --prefix /tmp/page-styles happy-dom@15
//   NODE_PATH=/tmp/page-styles/node_modules \
//     node tools/golden/page-styles.mjs <path-to-reference> [options] [selector ...]
//
//   --width N          window width in CSS pixels (default 1280)
//   --height N         window height (default 720)
//   --screen NAME      body[data-screen]: home, battle, ... (default battle)
//   --mode NAME        body[data-mode]: player or developer (default player)
//   --set KEY=VALUE    another body[data-*] entry, e.g. --set controlsOpen=true
//   --show ID          remove the `hidden` attribute of #ID
//   --html SEL=MARKUP  put MARKUP inside the first element that matches SEL: for
//                      what the page's scripts build at run time (replay rows)
//   --json FILE        write everything for all elements that have an id or class
//   --tree SELECTOR    print the element and everything inside it, one line each,
//                      with the sides of padding, margin and border folded together
//   selector ...       print every declaration of the elements that match
//
// How the winners are found: happy-dom's own reading of values is unreliable
// for shorthands (it drops `background: linear-gradient(... rgba() ...)`), but
// it matches selectors, evaluates media queries and orders declarations by
// specificity and position correctly, and it passes custom properties through
// untouched. So every declaration `padding: 0 10px` is rewritten, before the
// engine sees it, to `--p-padding-top: 0; --p-padding-right: 10px; ...`, and
// the engine is asked for those. Properties that are not inherited in CSS get a
// zero-specificity reset so that a parent's value cannot leak into a child.

import { createRequire } from "node:module";
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";

const require = createRequire(import.meta.url);
let Window;
try {
  ({ Window } = require("happy-dom"));
} catch {
  console.error("happy-dom is not installed: see the top of this file");
  process.exit(1);
}

const args = process.argv.slice(2);
const reference = args.shift();
if (!reference || !existsSync(join(reference, "index.html"))) {
  console.error("usage: node tools/golden/page-styles.mjs <path-to-reference> [options] [selector ...]");
  process.exit(1);
}
const options = { width: 1280, height: 720, screen: "battle", mode: "player", set: {}, show: [], html: [], json: null, tree: [] };
const selectors = [];
while (args.length > 0) {
  const arg = args.shift();
  if (arg === "--width") options.width = Number(args.shift());
  else if (arg === "--height") options.height = Number(args.shift());
  else if (arg === "--screen") options.screen = args.shift();
  else if (arg === "--mode") options.mode = args.shift();
  else if (arg === "--set") { const [key, value] = args.shift().split("="); options.set[key] = value; }
  else if (arg === "--show") options.show.push(args.shift());
  else if (arg === "--html") { const value = args.shift(); const at = value.indexOf("="); options.html.push([value.slice(0, at), value.slice(at + 1)]); }
  else if (arg === "--json") options.json = args.shift();
  else if (arg === "--tree") options.tree.push(args.shift());
  else selectors.push(arg);
}

// ------------------------------------------------------------------ the style sheets

/** The style sheet the bundler produces: `@import`s replaced by the files, in order. */
function bundle(file, seen = new Set()) {
  const path = resolve(file);
  if (seen.has(path)) return "";
  seen.add(path);
  return readFileSync(path, "utf8").replace(/@import\s+"([^"]+)";/g, (_, relative) => bundle(join(dirname(path), relative), seen));
}

/** The style sheet that `BattleOverlay` adds to the page from its source text. */
function hudCss() {
  const source = readFileSync(join(reference, "src/battle/render/battleOverlay.ts"), "utf8");
  const match = source.match(/const HUD_CSS = `([\s\S]*?)`;/);
  return match ? match[1] : "";
}

const INHERITED = new Set([
  "color", "cursor", "direction", "font", "font-family", "font-size", "font-style", "font-variant", "font-variant-numeric",
  "font-weight", "letter-spacing", "line-height", "list-style", "pointer-events", "text-align", "text-indent",
  "text-shadow", "text-transform", "visibility", "white-space", "word-spacing", "overflow-wrap", "word-break",
  "user-select", "-webkit-user-select", "-webkit-tap-highlight-color", "touch-action", "text-rendering",
  "-webkit-font-smoothing", "font-synthesis", "color-scheme", "accent-color", "overscroll-behavior"
]);

/** Splits a value at top-level spaces: `0 calc(1px + 2px)` is two parts. */
function parts(value) {
  const result = [];
  let depth = 0;
  let current = "";
  for (const character of value.trim()) {
    if (character === "(") depth += 1;
    if (character === ")") depth -= 1;
    if (/\s/.test(character) && depth === 0) {
      if (current) result.push(current);
      current = "";
    } else current += character;
  }
  if (current) result.push(current);
  return result;
}

const sides = (prefix, suffix, value) => {
  const [top, right = top, bottom = top, left = right] = parts(value);
  return { [`${prefix}top${suffix}`]: top, [`${prefix}right${suffix}`]: right, [`${prefix}bottom${suffix}`]: bottom, [`${prefix}left${suffix}`]: left };
};

/** One declaration as the longhands it sets. */
function longhands(property, value) {
  const important = /!important\s*$/.test(value);
  const bare = value.replace(/!important\s*$/, "").trim();
  let result;
  switch (property) {
    case "padding": result = sides("padding-", "", bare); break;
    case "margin": result = sides("margin-", "", bare); break;
    case "inset": result = sides("", "", bare); break;
    case "border-width": result = sides("border-", "-width", bare); break;
    case "border-color": result = { "border-color": bare }; break;
    case "gap": { const [row, column = row] = parts(bare); result = { "row-gap": row, "column-gap": column }; break; }
    case "border": case "border-top": case "border-right": case "border-bottom": case "border-left": {
      // width style colour, in any order; a colour may contain spaces inside brackets.
      const pieces = parts(bare);
      const width = pieces.find((piece) => /^(\d|\.\d|thin|medium|thick|calc|clamp|var)/.test(piece)) ?? (bare === "none" || bare === "0" ? "0" : "medium");
      const style = pieces.find((piece) => /^(none|solid|dashed|dotted|double|hidden)$/.test(piece)) ?? "none";
      const color = pieces.filter((piece) => piece !== width && piece !== style).join(" ") || "currentcolor";
      const zero = bare === "0" || bare === "none" || style === "none";
      const which = property === "border" ? ["top", "right", "bottom", "left"] : [property.slice(7)];
      result = {};
      for (const side of which) result[`border-${side}-width`] = zero ? "0" : width;
      if (property === "border") result["border-color"] = color;
      else result[`border-${which[0]}-color`] = color;
      break;
    }
    // One slot for whatever paints the background last.
    case "background": case "background-color": case "background-image":
      result = { background: bare };
      if (property !== "background") result[property] = bare;
      break;
    case "flex": {
      const pieces = parts(bare);
      if (bare === "none") result = { "flex-grow": "0", "flex-shrink": "0", "flex-basis": "auto" };
      else if (bare === "auto") result = { "flex-grow": "1", "flex-shrink": "1", "flex-basis": "auto" };
      else if (pieces.length === 1 && /^[\d.]+$/.test(pieces[0])) result = { "flex-grow": pieces[0], "flex-shrink": "1", "flex-basis": "0%" };
      else if (pieces.length === 1) result = { "flex-grow": "1", "flex-shrink": "1", "flex-basis": pieces[0] };
      else if (pieces.length === 2 && /^[\d.]+$/.test(pieces[1])) result = { "flex-grow": pieces[0], "flex-shrink": pieces[1], "flex-basis": "0%" };
      else if (pieces.length === 2) result = { "flex-grow": pieces[0], "flex-shrink": "1", "flex-basis": pieces[1] };
      else result = { "flex-grow": pieces[0], "flex-shrink": pieces[1], "flex-basis": pieces[2] };
      break;
    }
    case "overflow": { const [x, y = x] = parts(bare); result = { "overflow-x": x, "overflow-y": y }; break; }
    case "font": {
      // `[style] [weight] size[/line-height] family`; what is left out goes back to its initial value.
      const names = ["font-style", "font-weight", "font-size", "line-height", "font-family"];
      if (/^(inherit|initial|unset|revert)$/.test(bare)) { result = Object.fromEntries(names.map((name) => [name, bare])); break; }
      const pieces = parts(bare);
      const sizeAt = pieces.findIndex((piece) => /^(\.?\d[\d.]*(px|em|rem|%|vw|vh|pt)|calc\(|clamp\(|min\(|max\(|var\()/.test(piece));
      if (sizeAt < 0) { result = { font: bare }; break; }
      const [size, lineHeight = "normal"] = pieces[sizeAt].split("/");
      result = {
        "font-style": pieces.slice(0, sizeAt).find((piece) => /^(italic|oblique)$/.test(piece)) ?? "normal",
        "font-weight": pieces.slice(0, sizeAt).find((piece) => /^(bold|bolder|lighter|[1-9]00)$/.test(piece)) ?? "400",
        "font-size": size,
        "line-height": lineHeight,
        "font-family": pieces.slice(sizeAt + 1).join(" ")
      };
      break;
    }
    case "place-items": { const [align, justify = align] = parts(bare); result = { "align-items": align, "justify-items": justify }; break; }
    case "place-content": { const [align, justify = align] = parts(bare); result = { "align-content": align, "justify-content": justify }; break; }
    default: result = { [property]: bare };
  }
  if (important) for (const key of Object.keys(result)) result[key] += " !important";
  return result;
}

const seenProperties = new Set();

/** Rewrites every declaration to custom properties (see the top of the file). */
function rewrite(css) {
  const withoutComments = css.replace(/\/\*[\s\S]*?\*\//g, "");
  let output = "";
  let index = 0;
  // Walk the text; a block that contains no `{` is a declaration block.
  const blockPattern = /\{([^{}]*)\}/g;
  let match;
  while ((match = blockPattern.exec(withoutComments)) !== null) {
    const before = withoutComments.slice(index, match.index);
    index = match.index + match[0].length;
    output += before;
    const prelude = before.slice(Math.max(before.lastIndexOf("}"), before.lastIndexOf("{"), before.lastIndexOf(";")) + 1).trim();
    if (/^(from|to|[\d.]+%)(\s*,\s*(from|to|[\d.]+%))*$/.test(prelude) || prelude.startsWith("@font-face")) {
      output += match[0];
      continue;
    }
    const declarations = [];
    let depth = 0;
    let current = "";
    for (const character of match[1]) {
      if (character === "(") depth += 1;
      if (character === ")") depth -= 1;
      if (character === ";" && depth === 0) { declarations.push(current); current = ""; } else current += character;
    }
    declarations.push(current);
    let body = "";
    for (const declaration of declarations) {
      const colon = declaration.indexOf(":");
      if (colon < 0) continue;
      const property = declaration.slice(0, colon).trim().toLowerCase();
      const value = declaration.slice(colon + 1).trim();
      if (!property || !value) continue;
      if (property.startsWith("--")) { body += `${property}:${value};`; continue; }
      // `display` keeps its real name too: the engine needs it to answer nothing, but it is harmless.
      for (const [longhand, longhandValue] of Object.entries(longhands(property, value))) {
        seenProperties.add(longhand);
        body += `--p-${longhand}:${longhandValue};`;
      }
    }
    output += `{${body}}`;
  }
  output += withoutComments.slice(index);
  return output;
}

const sheet = rewrite(`${bundle(join(reference, "src/app/styles.css"))}\n${hudCss()}`);
// Every property gets a zero-specificity marker, so that what the engine
// answers for an element is what rules say about that element and nothing a
// parent passed down. Inheritance is done below, for the properties CSS inherits.
const reset = `*{${[...seenProperties].map((property) => `--p-${property}:\u0001`).join(";")}}`;

// ------------------------------------------------------------------ the page

const html = readFileSync(join(reference, "index.html"), "utf8")
  .replace(/<script[^>]*>[\s\S]*?<\/script>/g, "")
  .replace(/<link[^>]*>/g, "");
const window = new Window({ innerWidth: options.width, innerHeight: options.height, url: "http://localhost/" });
const document = window.document;
document.write(html);
const style = document.createElement("style");
style.textContent = `${reset}\n${sheet}`;
document.head.appendChild(style);
document.body.dataset.screen = options.screen;
document.body.dataset.mode = options.mode;
for (const [key, value] of Object.entries(options.set)) document.body.dataset[key] = value;
for (const id of options.show) document.getElementById(id)?.removeAttribute("hidden");
for (const [selector, markup] of options.html) {
  const target = document.querySelector(selector);
  if (!target) { console.error(`--html: nothing matches ${selector}`); process.exit(1); }
  target.innerHTML = markup;
}

// What `new BattleOverlay(host)` and one `update` put into #game.
const host = document.getElementById("game");
if (host) {
  host.innerHTML = `<div class="cr3d-hud"><div class="cr3d-elixir"><div class="cr3d-elixir-fill"></div></div>` +
    `<div class="cr3d-clock" data-mode="normal">03:00</div><div class="cr3d-mode"></div><div class="cr3d-hint"></div>` +
    `<div class="cr3d-hand"><div class="cr3d-next"><img><span class="cr3d-cost">3</span></div>` +
    [0, 1, 2, 3].map((index) => `<button class="cr3d-card" data-hand-index="${index}" data-selected="${index === 1}" data-affordable="true" data-just-ready="false"><img><span class="cr3d-cost">3</span></button>`).join("") +
    `</div><div class="cr3d-elixir-label">5.0</div><div class="cr3d-notice" data-visible="false"><strong></strong><span></span></div></div>`;
}

const styleCache = new Map();

/** The winning declarations of an element; inherited properties come from the parent when no rule sets them. */
function styleOf(element) {
  if (styleCache.has(element)) return styleCache.get(element);
  const computed = window.getComputedStyle(element);
  const parent = element.parentElement ? styleOf(element.parentElement) : {};
  const result = {};
  for (const property of [...seenProperties].sort()) {
    let value = computed.getPropertyValue(`--p-${property}`).trim().replace(/\s*!important$/, "");
    const unset = !value || value === "\u0001";
    if (value === "inherit" || (unset && INHERITED.has(property))) value = parent[property] ?? "";
    else if (unset) value = "";
    if (value) result[property] = value;
  }
  styleCache.set(element, result);
  return result;
}

/** `var(--name, fallback)` replaced by the custom property's value on the element. */
function resolveVariables(element, value, depth = 0) {
  if (depth > 8 || !value.includes("var(")) return value;
  const computed = window.getComputedStyle(element);
  return resolveVariables(element, value.replace(/var\(\s*(--[\w-]+)\s*(?:,\s*([^()]*(?:\([^()]*\)[^()]*)*))?\)/g, (whole, name, fallback) => {
    const found = computed.getPropertyValue(name).trim();
    return found || (fallback ?? whole).trim();
  }), depth + 1);
}

const label = (element) => {
  const id = element.id ? `#${element.id}` : "";
  const classes = typeof element.className === "string" && element.className ? `.${element.className.trim().split(/\s+/).join(".")}` : "";
  return `${element.tagName.toLowerCase()}${id}${classes}`;
};

function describe(element) {
  const raw = styleOf(element);
  const resolved = {};
  for (const [property, value] of Object.entries(raw)) resolved[property] = resolveVariables(element, value);
  return resolved;
}

if (options.json) {
  const all = {};
  for (const element of document.body.querySelectorAll("*")) {
    if (!element.id && !element.className) continue;
    const path = [];
    for (let node = element; node && node !== document.body; node = node.parentElement) path.unshift(label(node));
    all[path.join(" > ")] = describe(element);
  }
  writeFileSync(options.json, `${JSON.stringify({ options, elements: all }, null, 1)}\n`);
  console.log(`${Object.keys(all).length} elements -> ${options.json}`);
}

for (const selector of selectors) {
  const found = [...document.querySelectorAll(selector)];
  if (found.length === 0) console.log(`${selector}: no such element`);
  for (const element of found.slice(0, 6)) {
    const text = [...element.childNodes].filter((node) => node.nodeType === 3).map((node) => node.textContent.trim()).filter(Boolean).join(" ");
    console.log(`${selector}  <${label(element)}>${text ? `  "${text}"` : ""}${element.hasAttribute("hidden") ? "  [hidden]" : ""}`);
    for (const [property, value] of Object.entries(describe(element))) console.log(`    ${property}: ${value}`);
  }
}

// ------------------------------------------------------------------ --tree

const NOISE = new Set([
  "box-sizing", "cursor", "-webkit-tap-highlight-color", "touch-action", "user-select", "-webkit-user-select",
  "transition", "text-decoration", "appearance", "-webkit-appearance", "pointer-events", "overscroll-behavior",
  "font-variant-numeric", "outline", "outline-offset", "text-rendering", "-webkit-font-smoothing", "font-synthesis",
  "color-scheme", "visibility", "animation", "backdrop-filter", "-webkit-backdrop-filter", "isolation", "will-change", "content"
]);

/** One line for an element: the declarations that matter for drawing it. */
function folded(element) {
  const style = { ...describe(element) };
  for (const property of NOISE) delete style[property];
  const four = (name, key) => {
    const sides = ["top", "right", "bottom", "left"].map((side) => {
      const property = key(side);
      const value = style[property];
      delete style[property];
      return value;
    });
    if (sides.some((side) => side !== undefined)) style[name] = sides.map((side) => side ?? "-").join(" ");
  };
  four("padding", (side) => `padding-${side}`);
  four("margin", (side) => `margin-${side}`);
  four("border-width", (side) => `border-${side}-width`);
  // `gap` when both directions agree; otherwise each is printed under its own name.
  if (style["row-gap"] !== undefined && style["row-gap"] === style["column-gap"]) {
    style.gap = style["row-gap"];
    delete style["row-gap"];
    delete style["column-gap"];
  }
  const family = style["font-family"] ?? "";
  delete style["font-family"];
  const face = family.includes("Supercell") ? "Supercell Magic" : family.startsWith("Arial") ? "Arial" : "sans";
  style.font = `${face} ${style["font-size"] ?? "16px"} ${style["font-weight"] ?? "400"}`;
  delete style["font-size"];
  delete style["font-weight"];
  return Object.entries(style).sort(([a], [b]) => a.localeCompare(b)).map(([property, value]) => `${property}: ${String(value).split(/\s+/).join(" ")}`).join("; ");
}

function printTree(element, depth) {
  const text = [...element.childNodes].filter((node) => node.nodeType === 3).map((node) => node.textContent.trim()).filter(Boolean).join(" ");
  console.log(`${"  ".repeat(depth)}<${label(element)}>${text ? ` "${text}"` : ""}${element.hasAttribute("hidden") ? " [hidden]" : ""} :: ${folded(element)}`);
  for (const child of element.children) printTree(child, depth + 1);
}

for (const selector of options.tree) {
  const root = document.querySelector(selector);
  if (root) printTree(root, 0);
  else console.log(`${selector}: no such element`);
}
