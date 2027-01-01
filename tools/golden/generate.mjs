#!/usr/bin/env node
// Generates the golden data in tests/golden/ from the ORIGINAL TypeScript game.
//
//   git clone https://github.com/Vraxo/cloneroyale.git ref
//   (cd ref && npm install && npx tsc -p tsconfig.tests.json)
//   node tools/golden/generate.mjs ref/dist-tests
//
// The Rust test suite (tests/golden.rs) replays exactly the same scenarios
// against the Rust core and requires bit-identical results.

import { createRequire } from "node:module";
import { mkdirSync, writeFileSync, readFileSync, existsSync } from "node:fs";
import { resolve, dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { execSync } from "node:child_process";

const distDir = resolve(process.argv[2] ?? "");
if (!process.argv[2] || !existsSync(join(distDir, "src/game/simulation.js"))) {
  console.error("usage: node tools/golden/generate.mjs <path-to-reference>/dist-tests");
  process.exit(1);
}
if (!existsSync(join(distDir, "package.json"))) {
  writeFileSync(join(distDir, "package.json"), JSON.stringify({ type: "commonjs" }));
}

const require = createRequire(import.meta.url);
const game = (name) => require(join(distDir, "src/game", name + ".js"));
const { createGame, stepGame, SIMULATION_STEP } = game("simulation");
const { playCard } = game("deployment");
const { CARDS, STARTER_DECK, OPENING_HAND_SIZE, dealOpeningHand, cardById } = game("cards");
const state_ = game("state");
const { nextRandom, laneForPoint, otherSide, directionFor, ticksToSeconds, addEvent } = state_;
const { canPlaceCard, getGroundDeploymentZones, snapToArenaTile } = game("placement");
const { chooseBotAction } = game("bot");
const { getFormationOffsets } = game("formation");
const { MATCH_RULES } = game("matchRules");
const { ReplayRecorder, ReplayPlayer, isBattleReplay } = game("replay");
const { ReplayPlaybackSession } = game("replayPlayback");
const { createGameHistory } = game("history");

const outDir = resolve(dirname(fileURLToPath(import.meta.url)), "../../tests/golden");
mkdirSync(outDir, { recursive: true });

// ---------------------------------------------------------------- utilities

/** A small deterministic generator for the *test driver* (not the game's RNG). */
function driverRandom(seed) {
  let s = seed >>> 0;
  return () => {
    s = (s + 0x9e3779b9) >>> 0;
    let z = s;
    z = Math.imul(z ^ (z >>> 16), 0x85ebca6b) >>> 0;
    z = Math.imul(z ^ (z >>> 13), 0xc2b2ae35) >>> 0;
    return ((z ^ (z >>> 16)) >>> 0) / 4294967296;
  };
}

const f64 = new Float64Array(1);
const f64bytes = new Uint8Array(f64.buffer);
const f64words = new BigUint64Array(f64.buffer);
function bitsOf(value) {
  f64[0] = value;
  return f64words[0].toString(16).padStart(16, "0");
}

/**
 * Order-sensitive digest over a canonical byte stream. Two independent 32-bit
 * lanes; the Rust test implements the identical function.
 */
class Digest {
  constructor() { this.a = 0x811c9dc5; this.b = 0x9747b28c; }
  byte(value) {
    this.a = Math.imul(this.a ^ value, 0x01000193) >>> 0;
    this.b = Math.imul(this.b ^ value, 0x85ebca6b) >>> 0;
    this.b = (this.b ^ (this.b >>> 13)) >>> 0;
  }
  num(value) {
    f64[0] = value;
    for (let i = 0; i < 8; i += 1) this.byte(f64bytes[i]);
  }
  bool(value) { this.byte(value ? 1 : 0); }
  str(value) {
    for (let i = 0; i < value.length; i += 1) {
      const code = value.charCodeAt(i);
      this.byte(code & 0xff);
      this.byte(code >>> 8);
    }
    this.byte(0xff);
  }
  optNum(value) {
    if (value === undefined || value === null) { this.byte(0); return; }
    this.byte(1);
    this.num(value);
  }
  optStr(value) {
    if (value === undefined || value === null) { this.byte(0); return; }
    this.byte(1);
    this.str(value);
  }
  hex() { return this.a.toString(16).padStart(8, "0") + this.b.toString(16).padStart(8, "0"); }
}

/** Events are flat records of strings and small integers: `key=value` pairs, keys sorted. */
function eventText(event) {
  return Object.keys(event).sort().map((key) => `${key}=${String(event[key])}`).join(",");
}

/** Everything in the state except `transform.facing` (see tests/golden.rs). */
function digestState(d, state) {
  d.num(state.time);
  d.str(state.phase);
  d.bool(state.gameOver);
  d.optStr(state.winner);
  d.num(state.nextId);
  d.num(state.seed);
  if (state.overtimeStartCrowns) {
    d.byte(1); d.num(state.overtimeStartCrowns.blue); d.num(state.overtimeStartCrowns.red);
  } else {
    d.byte(0);
  }
  for (const side of ["blue", "red"]) {
    const runtime = state.sides[side];
    d.num(runtime.elixir);
    d.num(runtime.thinkIn);
    d.num(runtime.cardsPlayed);
    d.num(runtime.hand.length);
    for (const card of runtime.hand) d.str(card);
    d.num(runtime.drawPile.length);
    for (const card of runtime.drawPile) d.str(card);
  }
  d.num(state.towers.length);
  for (const tower of state.towers) {
    d.num(tower.id); d.str(tower.side); d.str(tower.kind); d.str(tower.lane);
    d.num(tower.x); d.num(tower.y); d.num(tower.hp); d.num(tower.maxHp);
    d.num(tower.radius); d.num(tower.damage); d.num(tower.range);
    d.num(tower.attackInterval); d.num(tower.attackCooldown);
    d.optNum(tower.stunRemaining);
    d.bool(tower.activated === true);
  }
  d.num(state.units.length);
  for (const unit of state.units) {
    d.num(unit.id); d.str(unit.side); d.str(unit.cardId); d.str(unit.type); d.str(unit.lane);
    d.num(unit.transform.x); d.num(unit.transform.y);
    d.num(unit.health.hp); d.num(unit.health.maxHp);
    d.num(unit.collision.radius); d.optNum(unit.collision.mass);
    d.num(unit.combat.damage); d.num(unit.combat.range);
    d.num(unit.combat.attackInterval); d.num(unit.combat.attackCooldown);
    d.str(unit.combat.attack.type); d.optNum(unit.combat.attack.speed);
    d.num(unit.combat.splashRadius);
    d.bool(unit.targeting.canTargetAir); d.bool(unit.targeting.targetsBuildingsOnly);
    if (unit.lifetime) { d.byte(1); d.num(unit.lifetime.duration); d.num(unit.lifetime.elapsed); } else { d.byte(0); }
    d.num(unit.deployment.appearanceDelay); d.num(unit.deployment.duration); d.num(unit.deployment.remaining);
    d.optNum(unit.stunRemaining);
    d.str(unit.kind);
    if (unit.movement) {
      d.byte(1); d.num(unit.movement.speed); d.bool(unit.movement.isAir);
      d.optNum(unit.movement.formationSlot); d.optNum(unit.movement.stepCooldown);
    } else {
      d.byte(0);
    }
  }
  d.num(state.projectiles.length);
  for (const projectile of state.projectiles) {
    d.num(projectile.id); d.str(projectile.side);
    d.str(projectile.source.kind);
    d.str(projectile.source.unitType ?? projectile.source.cardId ?? projectile.source.towerKind);
    d.num(projectile.startX); d.num(projectile.startY);
    d.optNum(projectile.targetId);
    d.num(projectile.targetX); d.num(projectile.targetY);
    d.num(projectile.age); d.num(projectile.duration); d.num(projectile.damage);
    d.num(projectile.splashRadius); d.num(projectile.towerDamageMultiplier);
  }
  d.num(state.effects.length);
  for (const effect of state.effects) {
    d.num(effect.id); d.num(effect.x); d.num(effect.y); d.num(effect.age);
    d.num(effect.lifetime); d.num(effect.radius); d.str(effect.style); d.optStr(effect.side);
  }
  d.num(state.scheduledEvents.length);
  for (const scheduled of state.scheduledEvents) {
    d.num(scheduled.time); d.str(eventText(scheduled.event));
  }
  d.num(state.events.length);
  for (const event of state.events) d.str(eventText(event));
  d.num(state.simulationEvents.length);
  for (const event of state.simulationEvents) d.str(eventText(event));
}

const PROBE_POINTS = [
  { x: 105, y: 735 }, { x: 435, y: 225 }, { x: 270, y: 480 }, { x: 105, y: 405 },
  { x: 435, y: 555 }, { x: 20, y: 20 }, { x: 520, y: 940 }, { x: 5, y: 480 }
];

/** Pure queries (bot, placement) folded into the digest so they are covered on every side. */
function digestQueries(d, state) {
  for (const side of ["blue", "red"]) {
    const decision = chooseBotAction(state, side);
    if (decision) {
      d.byte(1); d.str(decision.cardId); d.str(decision.lane);
      d.optNum(decision.targetX); d.optNum(decision.targetY);
    } else {
      d.byte(0);
    }
    for (const radius of [10, 24, 45]) {
      const zones = getGroundDeploymentZones(state, side, radius);
      d.num(zones.length);
      for (const zone of zones) { d.num(zone.minX); d.num(zone.maxX); d.num(zone.minY); d.num(zone.maxY); }
    }
    for (const cardId of state.sides[side].hand) {
      for (const point of PROBE_POINTS) d.bool(canPlaceCard(state, side, cardId, point.x, point.y));
    }
  }
}

const ALL_CARDS = Object.keys(CARDS);
function shuffledDeck(random) {
  const pool = ALL_CARDS.slice();
  for (let i = pool.length - 1; i > 0; i -= 1) {
    const j = Math.floor(random() * (i + 1));
    [pool[i], pool[j]] = [pool[j], pool[i]];
  }
  return pool.slice(0, 8);
}

function setDeck(state, side, deck) {
  const { hand, drawPile } = dealOpeningHand(deck);
  state.sides[side].hand = hand;
  state.sides[side].drawPile = drawPile;
}

function applyAction(state, action) {
  return playCard(
    state, action.side, action.cardId, action.lane,
    action.targetX ?? undefined, action.targetY ?? undefined,
    action.placement ?? undefined
  );
}

/**
 * Runs a scenario. When `plan` is given, new actions are invented on the fly from
 * the live state (and recorded); the Rust side later replays the recorded list.
 */
function runScenario(spec, plan) {
  const state = createGame(spec.seed);
  if (spec.blueDeck) setDeck(state, "blue", spec.blueDeck);
  if (spec.redDeck) setDeck(state, "red", spec.redDeck);

  const actions = spec.actions ?? [];
  const digest = new Digest();
  const digests = [];
  const checkpoints = {};
  const eventCounts = {};
  let actionIndex = 0;
  let tick = 0;
  let exactStateJson = null;

  digestState(digest, state);
  digestQueries(digest, state);
  if (spec.checkpoints.includes(0)) checkpoints[0] = structuredClone(state);

  while (tick < spec.maxTicks && !state.gameOver) {
    if (plan) {
      for (const action of plan(state, tick)) actions.push({ tick, ...action });
    }
    while (actionIndex < actions.length && actions[actionIndex].tick <= tick) {
      const action = actions[actionIndex];
      actionIndex += 1;
      digest.bool(applyAction(state, action));
    }
    stepGame(state, SIMULATION_STEP, spec.botSide ?? null, spec.disableBots === true);
    tick += 1;

    digestState(digest, state);
    if (tick % spec.queryEvery === 0) digestQueries(digest, state);
    for (const event of state.simulationEvents) eventCounts[event.type] = (eventCounts[event.type] ?? 0) + 1;
    if (tick % spec.digestEvery === 0) digests.push(digest.hex());
    if (spec.checkpoints.includes(tick)) checkpoints[tick] = structuredClone(state);
  }

  exactStateJson = spec.keepFinalState ? structuredClone(state) : null;
  return {
    ...spec,
    actions,
    result: {
      ticks: tick,
      digests,
      finalDigest: digest.hex(),
      winner: state.winner,
      phase: state.phase,
      eventCounts,
      checkpoints,
      finalState: exactStateJson
    }
  };
}

/** Invents plausible (and some deliberately invalid) deployments for the given sides. */
function randomPlanner(random, sides, rate) {
  return (state, _tick) => {
    const planned = [];
    for (const side of sides) {
      if (random() >= rate) continue;
      const runtime = state.sides[side];
      if (runtime.hand.length === 0) continue;
      const cardId = random() < 0.06
        ? ALL_CARDS[Math.floor(random() * ALL_CARDS.length)]            // may not be in hand
        : runtime.hand[Math.floor(random() * runtime.hand.length)];
      if (CARDS[cardId].cost > runtime.elixir && random() < 0.85) continue;   // mostly wait for elixir
      const shape = random();
      let point = { x: 20 + random() * 500, y: 20 + random() * 920 };
      if (shape < 0.7) {
        // Aim at a legal tile the way the client does.
        for (let attempt = 0; attempt < 12 && !canPlaceCard(state, side, cardId, point.x, point.y); attempt += 1) {
          point = { x: 20 + random() * 500, y: 20 + random() * 920 };
        }
        point = random() < 0.6 ? snapToArenaTile(point) : point;
        planned.push({ side, cardId, lane: laneForPoint(point.x), targetX: point.x, targetY: point.y, placement: point });
      } else if (shape < 0.85) {
        // Lane-only deployment, exactly like the built-in bot issues it.
        planned.push({ side, cardId, lane: random() < 0.5 ? "left" : "right" });
      } else if (shape < 0.95) {
        planned.push({ side, cardId, lane: laneForPoint(point.x), targetX: point.x, targetY: point.y });
      } else {
        planned.push({ side, cardId, lane: random() < 0.5 ? "left" : "right", placement: point });
      }
    }
    return planned;
  };
}

function write(name, value) {
  const path = join(outDir, name);
  writeFileSync(path, JSON.stringify(value) + "\n");
  console.log(`${name}: ${(readFileSync(path).length / 1024).toFixed(1)} KB`);
}

// ---------------------------------------------------------------- boundary cases
//
// Short crafted situations in which the numbers sit EXACTLY on the thresholds the
// rules compare against: a target at precisely attack range, a hit that leaves
// precisely zero hit points, elixir precisely equal to a card's cost, the clock
// precisely on a phase change, a unit precisely on a deployment-zone edge.
// Full matches almost never land on those values, so `<` versus `<=` would go
// unnoticed there. Each case is a seed plus a list of small operations; the
// Rust test (tests/boundary.rs) applies the same operations and compares a
// digest of the whole state after every one of them.

const { updateUnits } = game("combat");
const { updateTowers } = game("towerCombat");
const { updateProjectiles } = game("projectiles");
const { resolveUnitCollisions } = game("collision");
const { updateEffects } = game("effects");
const { updateScheduledGameEvents } = game("scheduledGameEvents");
const { damageTarget } = game("health");
const { findEnemyUnit, findEnemyTower, findTowerTarget } = game("targeting");

/** `path` is dotted: "units.3.health.hp". */
function setPath(root, path, value) {
  const keys = path.split(".").map((key) => (/^\d+$/.test(key) ? Number(key) : key));
  let node = root;
  for (let i = 0; i < keys.length - 1; i += 1) node = node[keys[i]];
  node[keys[keys.length - 1]] = value;
}

/** Operations that only edit the state; no digest is recorded after them. */
const EDIT_OPS = new Set(["set", "move", "ready"]);

/** Applies one operation and folds everything observable into the digest. */
function applyBoundaryOp(state, op, d) {
  const [name, ...args] = op;
  switch (name) {
    case "play": {
      const [side, cardId, x, y] = args;
      state.sides[side].elixir = 10;
      if (!state.sides[side].hand.includes(cardId)) state.sides[side].hand[0] = cardId;
      d.bool(playCard(state, side, cardId, laneForPoint(x), x, y, { x, y }));
      break;
    }
    case "set": setPath(state, args[0], structuredClone(args[1])); return;   // never alias the recorded value
    case "move": state.units[args[0]].transform.x = args[1]; state.units[args[0]].transform.y = args[2]; return;
    case "ready":
      for (const unit of state.units) { unit.deployment.remaining = 0; unit.deployment.appearanceDelay = 0; }
      return;
    case "units": updateUnits(state, args[0]); break;
    case "towers": updateTowers(state, args[0]); break;
    case "projectiles": updateProjectiles(state, args[0]); break;
    case "collide": resolveUnitCollisions(state); break;
    case "effects": updateEffects(state, args[0]); break;
    case "scheduled": updateScheduledGameEvents(state); break;
    case "damage": damageTarget(state, args[0], args[1]); break;
    case "step":
      for (let i = 0; i < args[0]; i += 1) {
        stepGame(state, SIMULATION_STEP, args[1], args[2]);
        digestState(d, state);
      }
      break;
    case "queries": digestQueries(d, state); break;
    case "place": d.bool(canPlaceCard(state, args[0], args[1], args[2], args[3])); break;
    case "find": {
      const found = findEnemyUnit(state, state.units[args[0]], args[1], args[2], args[3]);
      d.optNum(found ? found.id : null);
      break;
    }
    case "findTower": {
      const found = findEnemyTower(state, state.units[args[0]]);
      d.optNum(found ? found.id : null);
      break;
    }
    case "towerTarget": {
      const found = findTowerTarget(state.towers[args[0]], state.units);
      d.optNum(found ? found.id : null);
      break;
    }
    default: throw new Error("unknown boundary op " + name);
  }
  digestState(d, state);
}

function runBoundaryOps(seed, ops) {
  const state = createGame(seed);
  const d = new Digest();
  let trail = "";
  for (const op of ops) {
    applyBoundaryOp(state, op, d);
    if (!EDIT_OPS.has(op[0])) trail += d.hex().slice(0, 4);
  }
  return { trail, digest: d.hex() };
}

const TROOPS = ["giant", "archers", "mini-pekka", "baby-dragon", "skeleton-army", "knight", "valkyrie"];
const SPELLS = ["fireball", "arrows", "zap"];
const STEP = SIMULATION_STEP;

function buildBoundaryCase(random, template) {
  const seed = 1 + Math.floor(random() * 1000000);
  const state = createGame(seed);
  const scratch = new Digest();
  const ops = [];
  const pick = (list) => list[Math.floor(random() * list.length)];
  const int = (lo, hi) => lo + Math.floor(random() * (hi - lo + 1));
  const chance = (p) => random() < p;
  const jitter = () => pick([0, 0, 0, 0, 1, -1, 0.5, -0.5, 1e-9, -1e-9]);
  const run = (...op) => { ops.push(op); applyBoundaryOp(state, op, scratch); };
  const set = (path, value) => run("set", path.join("."), value);
  const other = (side) => (side === "blue" ? "red" : "blue");
  const homeY = (side) => (side === "blue" ? 15 + 30 * int(18, 28) : 15 + 30 * int(3, 13));
  const tileX = () => 15 + 30 * int(1, 16);

  /** Plays a card on its own half and returns the indices of the units it created. */
  const spawn = (side, cardId) => {
    const before = state.units.length;
    run("play", side, cardId, tileX(), homeY(side));
    return Array.from({ length: state.units.length - before }, (_, i) => before + i);
  };
  const moveUnit = (index, x, y) => run("move", index, x, y);
  /** A point at exactly `distance` from (x, y): along an axis, or along a 3-4-5 diagonal. */
  const pointAt = (x, y, distance) => {
    const shape = pick(["up", "down", "left", "right", "diag", "diag"]);
    if (shape === "up") return [x, y - distance];
    if (shape === "down") return [x, y + distance];
    if (shape === "left") return [x - distance, y];
    if (shape === "right") return [x + distance, y];
    const sx = pick([1, -1]); const sy = pick([1, -1]);
    return [x + sx * 0.6 * distance, y + sy * 0.8 * distance];
  };
  const sums = (...parts) => {
    const out = new Set([0]);
    for (const part of parts) for (const value of [...out]) out.add(value + part);
    return [...out].filter((value) => value > 0);
  };

  if (template === "duel") {
    const side = pick(["blue", "red"]);
    const attackers = spawn(side, pick([...TROOPS, "cannon"]));
    const targets = spawn(other(side), pick([...TROOPS, "cannon"]));
    run("ready");
    const a = state.units[attackers[0]]; const b = state.units[targets[0]];
    const distance = pick(sums(a.combat.range, a.collision.radius, b.collision.radius, b.combat.range, 65, 105)) + jitter();
    const ax = int(60, 480); const ay = int(200, 760);
    const [bx, by] = pointAt(ax, ay, distance);
    moveUnit(attackers[0], ax, ay); moveUnit(targets[0], bx, by);
    if (chance(0.5)) set(["units", targets[0], "health", "hp"], pick([1, a.combat.damage, a.combat.damage + 1, a.combat.damage - 1, 2 * a.combat.damage]));
    if (chance(0.5)) set(["units", attackers[0], "combat", "attackCooldown"], pick([0, STEP, 2 * STEP, STEP / 2, 1e-9]));
    if (chance(0.3)) set(["units", attackers[0], "stunRemaining"], pick([STEP, 2 * STEP, STEP / 2, 0]));
    if (chance(0.5)) run("find", attackers[0], pick([distance, distance - b.collision.radius, Math.max(105, a.combat.range + 65)]), chance(0.3), chance(0.5));
    for (let i = int(1, 3); i > 0; i -= 1) run("units", STEP);
    if (chance(0.5)) run("projectiles", STEP);
    run("step", int(4, 30), null, true);
  } else if (template === "tower") {
    const side = pick(["blue", "red"]);
    const attackers = spawn(side, pick(TROOPS));
    run("ready");
    const a = state.units[attackers[0]];
    const towerIndex = pick(state.towers.map((tower, index) => [tower, index]).filter(([tower]) => tower.side !== side))[1];
    const tower = state.towers[towerIndex];
    const distance = pick(sums(a.combat.range, a.collision.radius, tower.radius, tower.range)) + jitter();
    const [x, y] = pointAt(tower.x, tower.y, distance);
    moveUnit(attackers[0], x, y);
    if (chance(0.4)) set(["towers", towerIndex, "hp"], pick([1, a.combat.damage, a.combat.damage + 1, tower.maxHp - 1]));
    if (chance(0.4)) set(["towers", towerIndex, "attackCooldown"], pick([0, STEP, STEP / 2, 2 * STEP]));
    if (chance(0.3)) set(["towers", towerIndex, "stunRemaining"], pick([STEP, 2 * STEP, 0]));
    if (chance(0.3)) set(["units", attackers[0], "health", "hp"], pick([tower.damage, tower.damage + 1, tower.damage - 1]));
    if (chance(0.3)) {
      const princess = state.towers.findIndex((candidate) => candidate.side === tower.side && candidate.kind === "princess");
      set(["towers", princess, "hp"], 0);
    }
    run("towerTarget", towerIndex);
    run("findTower", attackers[0]);
    for (let i = int(1, 3); i > 0; i -= 1) { run("towers", STEP); run("units", STEP); }
    run("projectiles", STEP);
    run("step", int(10, 45), null, true);
  } else if (template === "spell") {
    const side = pick(["blue", "red"]);
    const spell = pick(SPELLS);
    const radius = cardById(spell).effect.radius;
    const victims = [...spawn(other(side), pick(TROOPS)), ...spawn(other(side), pick([...TROOPS, "cannon"]))];
    run("ready");
    let px = int(80, 460); let py = int(120, 840);
    if (chance(0.5)) {
      const tower = pick(state.towers.filter((candidate) => candidate.side !== side));
      [px, py] = pointAt(tower.x, tower.y, radius + tower.radius + jitter());
      if (chance(0.3)) set(["towers", state.towers.indexOf(tower), "hp"], pick([0, 1, Math.round(cardById(spell).effect.damage * 0.28), 28, 37]));
    }
    for (const index of victims.slice(0, 4)) {
      const unit = state.units[index];
      const [x, y] = pointAt(px, py, radius + unit.collision.radius + jitter());
      moveUnit(index, x, y);
      if (chance(0.4)) set(["units", index, "health", "hp"], pick([cardById(spell).effect.damage, cardById(spell).effect.damage + 1, 1]));
    }
    run("play", side, spell, px, py);
    run("step", int(12, 40), null, true);
  } else if (template === "bot") {
    const side = pick(["blue", "red"]);
    const hand = [];
    const pool = Object.keys(CARDS);
    while (hand.length < 4) { const card = pick(pool); if (!hand.includes(card)) hand.push(card); }
    for (let i = int(1, 4); i > 0; i -= 1) {
      const units = spawn(other(side), pick([...TROOPS, "skeleton-army", "giant"]));
      const lane = pick(["left", "right"]);
      const x = (lane === "left" ? 105 : 435) + int(-40, 40);
      const y = side === "blue" ? int(470, 800) : int(160, 490);
      for (const index of units) {
        if (chance(0.7)) { moveUnit(index, x + int(-30, 30), pick([y, 480, 479, 481])); set(["units", index, "lane"], lane); }
        if (chance(0.4)) set(["units", index, "health", "hp"], pick([650, 651, 649, 600, 700]));
      }
    }
    if (chance(0.5)) spawn(side, pick(TROOPS));
    if (chance(0.7)) run("ready");
    set(["sides", side, "hand"], hand);
    const cost = cardById(pick(hand)).cost;
    set(["sides", side, "elixir"], pick([cost, cost - 0.001, cost + 0.001, 10, 9.999, 0, 6, 7, 8]));
    set(["sides", side, "thinkIn"], pick([0, STEP, STEP / 2, 2 * STEP, 0.5]));
    if (chance(0.5)) set(["time"], pick([5, 10, 4.999, 9.999, 15, 0, 20]));
    run("queries");
    run("step", int(1, 4), side, false);
    run("queries");
  } else if (template === "clock") {
    const boundaryTime = pick([120, 170, 171, 175, 179, 180, 240, 290, 291, 299, 300, 60, 110, 111]);
    if (boundaryTime > 180) {
      set(["phase"], "overtime");
      set(["overtimeStartCrowns"], pick([{ blue: 0, red: 0 }, { blue: 1, red: 1 }, { blue: 1, red: 0 }]));
    }
    if (chance(0.6)) {
      for (let i = int(1, 3); i > 0; i -= 1) {
        const index = int(0, 5);
        const tower = state.towers[index];
        set(["towers", index, "hp"], pick([0, 1, 40, tower.maxHp - 1, 1200 * STEP, 2400 * STEP, tower.maxHp / 2]));
      }
    }
    set(["time"], boundaryTime - STEP * pick([0, 1, 2, 3, 0.5, 1.5]));
    if (chance(0.5)) set(["sides", pick(["blue", "red"]), "elixir"], pick([10, 9.999, 9.99, 0, 10 - STEP / 2.8]));
    run("step", int(2, 8), null, chance(0.7));
    if (chance(0.3)) { set(["phase"], "tiebreaker"); run("step", int(2, 40), null, true); }
  } else if (template === "placement") {
    for (const index of [0, 1, 3, 4]) if (chance(0.4)) set(["towers", index, "hp"], 0);
    if (chance(0.2)) set(["towers", pick([2, 5]), "hp"], 0);
    const side = pick(["blue", "red"]);
    const cardId = pick(Object.keys(CARDS));
    set(["sides", side, "hand"], [cardId, ...Object.keys(CARDS).filter((id) => id !== cardId).slice(0, 3)]);
    const cost = cardById(cardId).cost;
    set(["sides", side, "elixir"], pick([10, cost, cost - 0.001]));
    const radius = pick([10, 12, 24, 14, 18]);
    const zones = getGroundDeploymentZones(state, side, radius);
    const edges = [0, -1, 540, 541, 960, 961, 15, 525, 945, 270, 480, 450, 510];
    for (const zone of zones) edges.push(zone.minX, zone.maxX, zone.minY, zone.maxY);
    for (let i = 0; i < 10; i += 1) {
      run("place", side, cardId, pick(edges) + jitter(), pick(edges) + jitter());
    }
    run("queries");
    const zone = pick(zones);
    run("play", side, cardId, pick([zone.minX, zone.maxX]) + pick([0, 0, -1, 1]), pick([zone.minY, zone.maxY]) + pick([0, 0, -1, 1]));
    run("step", 3, null, true);
  } else if (template === "collision") {
    const members = [];
    for (let i = int(2, 4); i > 0; i -= 1) members.push(...spawn(pick(["blue", "red"]), pick([...TROOPS, "cannon", "knight", "giant"])).slice(0, 3));
    run("ready");
    const cx = pick([105, 435, 270, 15, 525, int(40, 500)]); const cy = pick([450, 510, 480, 449, 511, int(60, 900)]);
    const first = state.units[members[0]];
    moveUnit(members[0], cx, cy);
    for (const index of members.slice(1)) {
      const unit = state.units[index];
      const distance = pick([0, 0, first.collision.radius + unit.collision.radius, first.collision.radius + unit.collision.radius + jitter(), 0.001, 0.0005, 1]);
      const [x, y] = pointAt(cx, cy, distance);
      moveUnit(index, x, y);
    }
    run("collide");
    if (chance(0.5)) run("collide");
    run("units", STEP);
    run("step", int(3, 12), null, true);
  } else if (template === "lifecycle") {
    const side = pick(["blue", "red"]);
    const mine = spawn(side, pick([...TROOPS, "cannon", "cannon"]));
    const theirs = spawn(other(side), pick(["archers", "baby-dragon", "cannon", "knight"]));
    const k = pick([1, 2, 3, 0.5, 1.5]);
    for (const index of mine) {
      const unit = state.units[index];
      if (chance(0.6)) set(["units", index, "deployment", "remaining"], STEP * k);
      if (chance(0.4)) set(["units", index, "deployment", "appearanceDelay"], STEP * pick([1, 2, 0.5]));
      if (unit.lifetime && chance(0.8)) set(["units", index, "lifetime", "elapsed"], unit.lifetime.duration - STEP * k);
      if (unit.movement && chance(0.5)) set(["units", index, "movement", "stepCooldown"], STEP * pick([1, 2, 0.5]));
    }
    if (chance(0.5)) {
      run("ready");
      const a = state.units[mine[0]]; const b = state.units[theirs[0]];
      moveUnit(theirs[0], a.transform.x, a.transform.y + pick([1, -1]) * (b.combat.range + a.collision.radius - 2));
      run("step", int(20, 50), null, true);
      state.projectiles.forEach((projectile, index) => {
        if (chance(0.7)) set(["projectiles", index, "age"], projectile.duration - STEP * pick([1, 2, 0.5]));
        const target = state.units.findIndex((unit) => unit.id === projectile.targetId);
        if (target >= 0 && chance(0.7)) set(["units", target, "health", "hp"], pick([projectile.damage, projectile.damage + 1, projectile.damage - 1]));
      });
      run("projectiles", STEP);
    }
    if (state.units.length > 0 && chance(0.5)) {
      const index = int(0, state.units.length - 1);
      run("damage", state.units[index].id, pick([state.units[index].health.hp, state.units[index].health.hp - 1, state.units[index].health.hp + 1, 0]));
    }
    if (chance(0.5)) { const tower = pick(state.towers); run("damage", tower.id, pick([tower.hp, tower.hp - 1, 1, 0])); }
    run("units", STEP);
    run("effects", STEP);
    run("scheduled");
    run("step", int(3, 10), null, true);
  }

  const replayed = runBoundaryOps(seed, ops);
  return { t: template, seed, ops, trail: replayed.trail, digest: replayed.digest };
}

const boundaryRandom = driverRandom(0xb0d1e5);
const BOUNDARY_TEMPLATES = { duel: 340, tower: 200, spell: 200, bot: 240, clock: 130, placement: 100, collision: 160, lifecycle: 160 };
const boundaryCases = [];
for (const [template, count] of Object.entries(BOUNDARY_TEMPLATES)) {
  for (let i = 0; i < count; i += 1) boundaryCases.push(buildBoundaryCase(boundaryRandom, template));
}
write("boundary.json", { cases: boundaryCases });
if (process.argv.includes("--only-boundary")) process.exit(0);


// ---------------------------------------------------------------- scenarios

const scenarios = [];
const base = { digestEvery: 30, queryEvery: 15, maxTicks: 12000, checkpoints: [] };

// The bot plays both sides: the default seed plus a spread of others.
for (const seed of [20261115, 1, 7, 42, 2024, 99991, 123456789, 4294967295, 0]) {
  scenarios.push(runScenario({
    ...base, name: `bot-vs-bot-seed-${seed}`, seed, botSide: null, disableBots: false,
    checkpoints: seed === 20261115 ? [0, 1, 900, 2700] : [],
    keepFinalState: seed === 20261115 || seed === 42
  }));
}

// The bot plays one side while the other sits idle.
scenarios.push(runScenario({ ...base, name: "red-bot-vs-idle-blue", seed: 31337, botSide: "red", disableBots: false, checkpoints: [600] }));
scenarios.push(runScenario({ ...base, name: "blue-bot-vs-idle-red", seed: 271828, botSide: "blue", disableBots: false }));

// Nobody plays: regulation, overtime and the tiebreaker run their course.
scenarios.push(runScenario({ ...base, name: "idle-match-to-tiebreaker", seed: 5, botSide: null, disableBots: true, checkpoints: [5400, 9000], keepFinalState: true }));

// Bots with every card available (the starter deck lacks knight, zap and valkyrie).
for (const seed of [11, 12, 13, 14, 15, 16]) {
  const random = driverRandom(seed * 7919);
  scenarios.push(runScenario({
    ...base, name: `bot-vs-bot-shuffled-decks-${seed}`, seed: seed * 1000003, botSide: null, disableBots: false,
    blueDeck: shuffledDeck(random), redDeck: shuffledDeck(random)
  }));
}

// A scripted player against the red bot.
for (const seed of [101, 102, 103, 104]) {
  const random = driverRandom(seed);
  scenarios.push(runScenario({
    ...base, name: `scripted-blue-vs-red-bot-${seed}`, seed: seed * 65537, botSide: "red", disableBots: false,
    blueDeck: shuffledDeck(random), redDeck: shuffledDeck(random), actions: [],
    checkpoints: seed === 101 ? [1200] : [], keepFinalState: seed === 101
  }, randomPlanner(random, ["blue"], 0.03)));
}

// Two scripted players, bots off (the shape of an online match).
for (const seed of [201, 202, 203, 204, 205, 206]) {
  const random = driverRandom(seed);
  scenarios.push(runScenario({
    ...base, name: `scripted-both-sides-${seed}`, seed: seed * 2654435761 % 4294967296, botSide: null, disableBots: true,
    blueDeck: shuffledDeck(random), redDeck: shuffledDeck(random), actions: [],
    checkpoints: seed === 201 ? [1500] : [], keepFinalState: seed === 201
  }, randomPlanner(random, ["blue", "red"], seed % 2 === 0 ? 0.05 : 0.025)));
}

// One-sided pressure so that matches end by King Tower and by crowns.
for (const seed of [301, 302, 303]) {
  const random = driverRandom(seed);
  scenarios.push(runScenario({
    ...base, name: `scripted-blue-rush-${seed}`, seed: seed * 48271, botSide: null, disableBots: true,
    blueDeck: shuffledDeck(random), redDeck: shuffledDeck(random), actions: [],
    keepFinalState: seed === 301
  }, randomPlanner(random, ["blue"], 0.08)));
}

const summary = {};
for (const scenario of scenarios) {
  const { result } = scenario;
  summary[scenario.name] = `${result.ticks} ticks, ${result.phase}, winner ${result.winner}, ${scenario.actions.length} actions`;
}
console.table(summary);
write("scenarios.json", scenarios);

// ---------------------------------------------------------------- replays

function recordReplay(seed, mode, driverSeed, maxTicks) {
  const random = driverRandom(driverSeed);
  const deck = shuffledDeck(random);
  const state = createGame(seed);
  setDeck(state, "blue", deck);
  const recorder = new ReplayRecorder(seed, deck, `golden-${mode}-${seed}`, mode);
  const plan = randomPlanner(random, mode === "online" ? ["blue", "red"] : ["blue"], 0.04);
  let tick = 0;
  while (tick < maxTicks && !state.gameOver) {
    for (const action of plan(state, tick)) {
      if (!action.placement) continue;
      const { x, y } = action.placement;
      // Mirrors src/battle/battleActions.ts: validate, play, then record.
      if (!canPlaceCard(state, action.side, action.cardId, x, y)) continue;
      if (!playCard(state, action.side, action.cardId, laneForPoint(x), x, y, { x, y })) continue;
      recorder.record(state, action.side, action.cardId, x, y);
    }
    stepGame(state, SIMULATION_STEP, mode === "online" ? null : "red", mode === "online");
    tick += 1;
  }
  const replay = recorder.finish(state);
  replay.createdAt = 1767139200000;       // fixed: keeps the golden file stable
  const live = new Digest();
  digestState(live, state);
  return { replay, liveFinalDigest: live.hex(), liveWinner: state.winner };
}

function playReplay(replay) {
  const player = new ReplayPlayer(structuredClone(replay));
  const digest = new Digest();
  const digests = [];
  digestState(digest, player.state);
  let guard = 0;
  while (!player.isFinished && guard < 20000) {
    player.step();
    digestState(digest, player.state);
    if (player.tick % 30 === 0) digests.push(digest.hex());
    guard += 1;
  }
  const final = new Digest();
  digestState(final, player.state);

  const seeks = [];
  for (const target of [0, 1, 37.9, Math.floor(replay.durationTicks / 3), replay.durationTicks - 1, replay.durationTicks, replay.durationTicks + 50, -4]) {
    const seeker = new ReplayPlayer(structuredClone(replay));
    seeker.step(); seeker.step();
    const state = seeker.seek(target);
    const d = new Digest();
    digestState(d, state);
    seeks.push({ target, tick: seeker.tick, isFinished: seeker.isFinished, digest: d.hex() });
  }
  return {
    ticks: player.tick, isFinished: player.isFinished, digests, runningDigest: digest.hex(),
    finalStateDigest: final.hex(), winner: player.state.winner, seeks
  };
}

const replays = [];
for (const [seed, mode, driverSeed, maxTicks] of [
  [424242, "solo", 1, 12000], [777, "solo", 2, 12000], [20261115, "solo", 3, 2400],
  [31415926, "online", 4, 12000], [65536, "online", 5, 12000], [2718281828, "online", 6, 3000]
]) {
  const recorded = recordReplay(seed, mode, driverSeed, maxTicks);
  const entry = { name: `${mode}-${seed}`, ...recorded, playback: playReplay(recorded.replay) };
  replays.push(entry);
  // The same match read as a version-1 file (legacy lane split at x=360) and
  // with the optional fields in their other shapes.
  const legacy = { ...structuredClone(recorded.replay), version: 1, id: `${recorded.replay.id}-v1` };
  replays.push({ name: `${entry.name}-as-version-1`, replay: legacy, playback: playReplay(legacy) });
}
const noMode = structuredClone(replays[0].replay);
delete noMode.mode;
noMode.players = { blue: "Ada", red: "Grace" };
replays.push({ name: "solo-without-mode-with-players", replay: noMode, playback: playReplay(noMode) });
const oddSeed = { ...structuredClone(replays[0].replay), seed: 4294967296 * 3 + 12345.75, id: "odd-seed" };
replays.push({ name: "fractional-seed-beyond-32-bits", replay: oddSeed, playback: playReplay(oddSeed) });
const zeroSeed = { ...structuredClone(replays[0].replay), seed: 0, id: "zero-seed" };
replays.push({ name: "zero-seed", replay: zeroSeed, playback: playReplay(zeroSeed) });
write("replays.json", replays);

// Replay validation: every value below with the original type guard's verdict.
const valid = structuredClone(replays[0].replay);
valid.actions = valid.actions.slice(0, 3);
valid.durationTicks = valid.actions[valid.actions.length - 1].tick + 30;
const mutate = (change) => { const copy = structuredClone(valid); change(copy); return copy; };
const validationCases = [
  valid, replays[0].replay, replays[1].replay, noMode, oddSeed,
  null, 42, "replay", [], {}, [valid],
  mutate((r) => { r.version = 3; }), mutate((r) => { r.version = "2"; }), mutate((r) => { delete r.version; }),
  mutate((r) => { r.version = 1; }), mutate((r) => { r.mode = "ranked"; }), mutate((r) => { r.mode = null; }),
  mutate((r) => { delete r.mode; }), mutate((r) => { r.players = { blue: "a" }; }),
  mutate((r) => { r.players = { blue: "a", red: 5 }; }), mutate((r) => { r.players = null; }),
  mutate((r) => { r.players = { blue: "a", red: "b" }; }), mutate((r) => { r.players = "ab"; }),
  mutate((r) => { r.id = 7; }), mutate((r) => { delete r.id; }), mutate((r) => { r.id = ""; }),
  mutate((r) => { r.seed = "5"; }), mutate((r) => { r.seed = null; }), mutate((r) => { r.seed = -3.5; }),
  mutate((r) => { r.seed = 1e300; }),
  mutate((r) => { r.deck = r.deck.slice(0, 7); }), mutate((r) => { r.deck = [...r.deck, "zap"]; }),
  mutate((r) => { r.deck[1] = r.deck[0]; }), mutate((r) => { r.deck[2] = "wizard"; }),
  mutate((r) => { r.deck[2] = 4; }), mutate((r) => { r.deck = "giant"; }), mutate((r) => { delete r.deck; }),
  mutate((r) => { r.deck[3] = "toString"; }), mutate((r) => { r.deck[3] = "__proto__"; }),
  mutate((r) => { r.durationTicks = -1; }), mutate((r) => { r.durationTicks = 10.5; }),
  mutate((r) => { r.durationTicks = "10"; }), mutate((r) => { delete r.durationTicks; }),
  mutate((r) => { r.durationTicks = 0; r.actions = []; }), mutate((r) => { r.durationTicks = 0; }),
  mutate((r) => { r.actions = {}; }), mutate((r) => { delete r.actions; }), mutate((r) => { r.actions = []; }),
  mutate((r) => { r.actions[0].tick = -1; }), mutate((r) => { r.actions[0].tick = 1.5; }),
  mutate((r) => { r.actions[0].tick = r.durationTicks + 1; }), mutate((r) => { r.actions[0].tick = r.durationTicks; }),
  mutate((r) => { r.actions[0].tick = "3"; }),
  mutate((r) => { r.actions[0].side = "green"; }), mutate((r) => { delete r.actions[0].side; }),
  mutate((r) => { r.actions[0].cardId = "wizard"; }), mutate((r) => { r.actions[0].cardId = 3; }),
  mutate((r) => { r.actions[0].cardId = "constructor"; }),
  mutate((r) => { r.actions[0].x = "1"; }), mutate((r) => { r.actions[0].y = null; }),
  mutate((r) => { delete r.actions[0].x; }), mutate((r) => { r.actions[0].extra = true; }),
  mutate((r) => { r.winner = "nobody"; }), mutate((r) => { delete r.winner; }), mutate((r) => { delete r.createdAt; }),
  mutate((r) => { r.createdAt = "yesterday"; }), mutate((r) => { r.unknownField = { nested: [1, 2, 3] }; })
].map((value) => {
  let expected;
  try { expected = isBattleReplay(value); } catch { expected = "throws"; }
  return { value, expected };
});
write("replay-validation.json", validationCases);

// ---------------------------------------------------------------- pure functions

const reference = {
  source: (() => {
    try {
      const root = resolve(distDir, "..");
      return {
        repository: execSync("git config --get remote.origin.url", { cwd: root }).toString().trim(),
        commit: execSync("git rev-parse HEAD", { cwd: root }).toString().trim()
      };
    } catch { return null; }
  })(),
  node: process.version,
  constants: {
    FIELD_WIDTH: state_.FIELD_WIDTH, FIELD_HEIGHT: state_.FIELD_HEIGHT, ARENA_TILE_SIZE: state_.ARENA_TILE_SIZE,
    RIVER_TOP: state_.RIVER_TOP, RIVER_BOTTOM: state_.RIVER_BOTTOM, KING_TOWER_Y: state_.KING_TOWER_Y,
    PRINCESS_TOWER_Y: state_.PRINCESS_TOWER_Y, LANE_X: state_.LANE_X, LANE_SPLIT_X: state_.LANE_SPLIT_X,
    MAX_ELIXIR: state_.MAX_ELIXIR, MATCH_LENGTH: state_.MATCH_LENGTH, SIMULATION_RATE: state_.SIMULATION_RATE,
    SIMULATION_STEP: state_.SIMULATION_STEP, OPENING_HAND_SIZE
  },
  constantBits: { LANE_X_left: bitsOf(state_.LANE_X.left), LANE_X_right: bitsOf(state_.LANE_X.right), LANE_SPLIT_X: bitsOf(state_.LANE_SPLIT_X), SIMULATION_STEP: bitsOf(SIMULATION_STEP) },
  MATCH_RULES,
  STARTER_DECK,
  CARDS,
  cardOrder: Object.keys(CARDS),
  initialState: createGame(),
  initialStateSeedZero: createGame(0)
};

// nextRandom: the seed grows as a double, so long runs exercise the low-32-bit extraction.
reference.nextRandom = [1, 20261115, 4294967295, 123456789].map((seed) => {
  const state = createGame(seed);
  const values = [];
  for (let i = 0; i < 400; i += 1) values.push(bitsOf(nextRandom(state)));
  // Jump far ahead: past 2^53 the additions themselves round.
  state.seed = 9007199254740000;
  const far = [];
  for (let i = 0; i < 200; i += 1) far.push(bitsOf(nextRandom(state)));
  return { seed, values, far, finalSeed: bitsOf(state.seed) };
});

// Math.hypot and Math.round have no bit-identical counterpart in Rust's std.
{
  const random = driverRandom(2026);
  const hypot = [];
  const pick = () => {
    const kind = random();
    if (kind < 0.55) return (random() - 0.5) * 2000;
    if (kind < 0.7) return Math.round((random() - 0.5) * 1000);
    if (kind < 0.8) return (random() - 0.5) * 1e-3;
    if (kind < 0.9) return (random() - 0.5) * 1e9;
    if (kind < 0.95) return 0;
    return (random() - 0.5) * 60;
  };
  for (let i = 0; i < 2000; i += 1) {
    const x = pick(); const y = pick();
    hypot.push([bitsOf(x), bitsOf(y), bitsOf(Math.hypot(x, y))]);
  }
  for (const [x, y] of [[0, 0], [-0, 0], [3, 4], [-3, -4], [1e-320, 1e-320], [1e308, 1e308], [1e200, 1e-200], [0, -7.5], [5e-324, 0], [1.7976931348623157e308, 0]]) {
    hypot.push([bitsOf(x), bitsOf(y), bitsOf(Math.hypot(x, y))]);
  }
  reference.hypot = hypot;

  const round = [];
  for (let i = 0; i < 600; i += 1) {
    const value = random() < 0.5 ? (random() - 0.5) * 4000 : Math.round((random() - 0.5) * 2000) + (random() < 0.5 ? 0.5 : 0);
    round.push([bitsOf(value), bitsOf(Math.round(value))]);
  }
  for (const value of [0.5, -0.5, 1.5, 2.5, -1.5, -2.5, 0.49999999999999994, -0.49999999999999994, 4503599627370495.5, 4503599627370497, -4503599627370495.5, 0, 36.96, 83.6, 1e21]) {
    round.push([bitsOf(value), bitsOf(Math.round(value))]);
  }
  reference.round = round;

  const toUint32 = [];
  for (const value of [0, 1, -1, 4294967295, 4294967296, 4294967297, -4294967296, 20261115.9, -20261115.9, 1e15, 9007199254740991, 1.8e19, -1.5, 0.99, 2147483648, -2147483648, 12884914233.75]) {
    toUint32.push([bitsOf(value), value >>> 0]);
  }
  reference.toUint32 = toUint32;
}

reference.formation = [];
for (const count of [0, 1, 2, 3, 4, 5, 6, 7, 10, 11, 14, 15, 16]) {
  for (const radius of [4, 5, 9, 12, 18.5, 24]) {
    for (const direction of [1, -1]) {
      reference.formation.push({ count, radius, direction, offsets: getFormationOffsets(count, radius, direction) });
    }
  }
}
reference.snap = [];
{
  const random = driverRandom(77);
  for (let i = 0; i < 200; i += 1) {
    const point = { x: -80 + random() * 700, y: -80 + random() * 1120 };
    reference.snap.push({ point, snapped: snapToArenaTile(point) });
  }
  for (const point of [{ x: 0, y: 0 }, { x: 30, y: 30 }, { x: 539.999, y: 959.999 }, { x: 540, y: 960 }, { x: 29.999999, y: 60 }]) {
    reference.snap.push({ point, snapped: snapToArenaTile(point) });
  }
}
reference.lanes = [-10, 0, 104.99, 105, 269.99, 270, 270.01, 359.99, 360, 435, 540, 9999].map((x) => ({ x, lane: laneForPoint(x) }));
reference.sides = ["blue", "red"].map((side) => ({ side, other: otherSide(side), direction: directionFor(side) }));
reference.ticksToSeconds = [0, 1, 29, 30, 45, 5400, 9000].map((ticks) => ({ ticks, seconds: ticksToSeconds(ticks) }));

// formatClock lives outside src/game; evaluate the original source directly.
{
  const sourcePath = resolve(distDir, "../src/formatClock.ts");
  if (existsSync(sourcePath)) {
    const source = readFileSync(sourcePath, "utf8")
      .replace(/export function formatClock\(seconds: number\): string/, "function formatClock(seconds)");
    const formatClock = new Function(`${source}; return formatClock;`)();
    reference.formatClock = [0, 0.4, 1, 59, 59.99, 60, 61, 125, 180, 185, 599, 600, 3599, 3600, 6000, -1, -0.5, 7.999]
      .map((seconds) => ({ seconds, text: formatClock(seconds) }));
  }
}

// Battle-feed bookkeeping and rolling history.
{
  const state = createGame(9);
  const log = [];
  for (let i = 0; i < 8; i += 1) {
    addEvent(state, { type: "card-played", side: i % 2 === 0 ? "blue" : "red", cardId: ALL_CARDS[i] });
    log.push(structuredClone(state.events));
  }
  reference.addEvent = log;

  const history = createGameHistory(state);
  const trace = [];
  for (let i = 0; i < 950; i += 1) {
    stepGame(state, SIMULATION_STEP);
    history.record(state);
  }
  let steps = 0;
  let last = null;
  while (history.canStepBack()) { last = history.stepBack(); steps += 1; }
  trace.push({ stepsBack: steps, oldestTime: bitsOf(last.time), afterExhaustion: history.stepBack() });
  history.reset(state);
  trace.push({ canStepBackAfterReset: history.canStepBack() });
  reference.history = trace;
}

// ReplayPlaybackSession: the contract around entering and leaving a replay.
{
  const session = new ReplaySessionProbe();
  reference.playbackSession = session.run();
}
function ReplaySessionProbe() {
  this.run = () => {
    const out = [];
    const session = new ReplayPlaybackSession();
    const live = createGame(3);
    stepGame(live, SIMULATION_STEP);
    const snapshot = () => ({ isActive: session.isActive, tick: session.tick, durationTicks: session.durationTicks, isFinished: session.isFinished });
    out.push({ step: "fresh", ...snapshot(), stepResult: session.step(), seekResult: session.seek(5), exitResult: session.exit() });
    out.push({ step: "start-invalid", started: session.start(live, { nope: true }) !== null, ...snapshot() });
    const replay = structuredClone(replays[0].replay);
    const first = session.start(live, replay);
    out.push({ step: "start", started: first !== null, time: first.time, ...snapshot() });
    out.push({ step: "start-again", started: session.start(live, replay) !== null, ...snapshot() });
    session.step(); session.step(); session.step();
    out.push({ step: "after-3-steps", ...snapshot() });
    const sought = session.seek(120);
    const d = new Digest(); digestState(d, sought);
    out.push({ step: "seek-120", digest: d.hex(), ...snapshot() });
    session.seek(replay.durationTicks);
    out.push({ step: "seek-end", ...snapshot() });
    const restored = session.exit();
    out.push({ step: "exit", restoredLive: restored === live, restoredTime: restored.time, ...snapshot() });
    out.push({ step: "exit-again", result: session.exit(), ...snapshot() });
    return out;
  };
}

write("reference.json", reference);
