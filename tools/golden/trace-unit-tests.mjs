#!/usr/bin/env node
// Runs the ORIGINAL TypeScript unit tests and records every call they make into
// the game core (see trace-hook.cjs). The result, tests/golden/unit-test-calls.json,
// lets the Rust test suite replay the original test suite's exact inputs.
//
//   node tools/golden/trace-unit-tests.mjs <path-to-reference>/dist-tests

import { spawnSync } from "node:child_process";
import { existsSync, mkdtempSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const distDir = resolve(process.argv[2] ?? "");
const testDir = join(distDir, "tests/unit/battle");
if (!process.argv[2] || !existsSync(testDir)) {
  console.error("usage: node tools/golden/trace-unit-tests.mjs <path-to-reference>/dist-tests");
  process.exit(1);
}
if (!existsSync(join(distDir, "package.json"))) {
  writeFileSync(join(distDir, "package.json"), JSON.stringify({ type: "commonjs" }));
}

const scratch = mkdtempSync(join(tmpdir(), "trace-"));
const files = [];
const seen = new Map();
const calls = [];

for (const file of readdirSync(testDir).filter((name) => name.endsWith(".test.js")).sort()) {
  const out = join(scratch, `${file}.json`);
  const run = spawnSync(process.execPath, ["--require", join(here, "trace-hook.cjs"), join(testDir, file)], {
    env: { ...process.env, TRACE_DIST: distDir, TRACE_OUT: out },
    encoding: "utf8"
  });
  const count = (label) => Number((run.stdout.match(new RegExp(`^# ${label} (\\d+)`, "m")) ?? [0, 0])[1]);
  const records = existsSync(out) ? JSON.parse(readFileSync(out, "utf8")) : [];
  const name = file.replace(/\.test\.js$/, "");
  files.push({ file: name, tests: count("tests"), passed: count("pass"), failed: count("fail"), calls: records.length });

  for (const record of records) {
    const key = JSON.stringify(record);
    const existing = seen.get(key);
    if (existing) {
      existing.count += 1;
      if (!existing.tests.includes(name)) existing.tests.push(name);
      continue;
    }
    const entry = { tests: [name], count: 1, ...record };
    seen.set(key, entry);
    calls.push(entry);
  }
}

console.table(files);
const functions = {};
for (const call of calls) functions[call.fn] = (functions[call.fn] ?? 0) + call.count;
console.table(functions);

const outPath = resolve(here, "../../tests/golden/unit-test-calls.json");
writeFileSync(outPath, JSON.stringify({ files, calls }) + "\n");
console.log(`unit-test-calls.json: ${calls.length} distinct calls, ${(readFileSync(outPath).length / 1024).toFixed(1)} KB`);
