// Preloaded (`node --require`) into each ORIGINAL unit test file by
// trace-unit-tests.mjs. It wraps every function exported from the original
// `src/game/*` modules and records each call a test makes directly: the
// arguments before, the arguments after, and the return value.
//
// tests/unit_test_calls.rs replays those calls against the Rust core.

const Module = require("node:module");
const path = require("node:path");
const fs = require("node:fs");

const gameDir = path.resolve(process.env.TRACE_DIST, "src/game") + path.sep;
const records = [];
const wrapped = new WeakSet();
let depth = 0;

function encode(value) {
  if (value === undefined) return { $: "undefined" };
  if (value === null || typeof value === "string" || typeof value === "boolean") return value;
  if (typeof value === "number") {
    if (Number.isFinite(value)) return value;
    return { $: String(value) };            // "NaN", "Infinity", "-Infinity"
  }
  if (typeof value === "function") return { $: "function" };
  if (Array.isArray(value)) return value.map(encode);
  if (value instanceof Set) return { $set: [...value].map(encode) };
  const out = {};
  for (const key of Object.keys(value)) {
    if (value[key] === undefined) continue;   // optional property left unset
    out[key] = encode(value[key]);
  }
  return out;
}

const isState = (value) => value !== null && typeof value === "object" && Array.isArray(value.units) && "sides" in value;

function wrap(moduleName, name, fn) {
  return function traced(...args) {
    if (depth > 0) return fn.apply(this, args);

    const before = args.map(encode);
    const beforeText = before.map((value) => JSON.stringify(value));
    // A unit argument that is the same object as an entry of a state argument's
    // `units` (the original mutates it in place through either reference).
    const aliases = [];
    args.forEach((arg, argIndex) => {
      if (arg === null || typeof arg !== "object" || isState(arg)) return;
      args.forEach((other, stateIndex) => {
        if (!isState(other)) return;
        const unitIndex = other.units.indexOf(arg);
        if (unitIndex >= 0) aliases.push({ arg: argIndex, state: stateIndex, unitIndex });
      });
    });

    depth += 1;
    let result;
    let threw = null;
    try {
      result = fn.apply(this, args);
    } catch (error) {
      threw = String(error && error.message ? error.message : error);
    } finally {
      depth -= 1;
    }

    const after = args.map((arg, index) => {
      const encoded = encode(arg);
      if (JSON.stringify(encoded) === beforeText[index]) return { $: "same" };
      if (isState(arg)) {
        const changed = {};
        for (const key of Object.keys(encoded)) {
          if (JSON.stringify(encoded[key]) !== JSON.stringify(before[index][key])) changed[key] = encoded[key];
        }
        const removed = Object.keys(before[index]).filter((key) => !(key in encoded));
        return removed.length > 0 ? { $changed: changed, $removed: removed } : { $changed: changed };
      }
      return encoded;
    });

    const record = { fn: `${moduleName}.${name}`, args: before, after };
    if (aliases.length > 0) record.aliases = aliases;
    if (threw !== null) record.threw = threw; else record.result = encode(result);
    records.push(record);

    if (threw !== null) throw new Error(threw);
    return result;
  };
}

const originalLoad = Module._load;
Module._load = function load(request, parent, isMain) {
  const exports = originalLoad.apply(this, arguments);
  let filename;
  try {
    filename = Module._resolveFilename(request, parent, isMain);
  } catch {
    return exports;
  }
  if (!filename.startsWith(gameDir) || wrapped.has(exports)) return exports;
  wrapped.add(exports);
  const moduleName = path.basename(filename, ".js");
  for (const name of Object.keys(exports)) {
    const descriptor = Object.getOwnPropertyDescriptor(exports, name);
    if (!descriptor || !("value" in descriptor) || typeof descriptor.value !== "function") continue;
    if (/^class\s/.test(Function.prototype.toString.call(descriptor.value))) continue;
    exports[name] = wrap(moduleName, name, descriptor.value);
  }
  return exports;
};

process.on("exit", () => {
  fs.writeFileSync(process.env.TRACE_OUT, JSON.stringify(records));
});
