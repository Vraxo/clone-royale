#!/usr/bin/env node
// Golden data for everything OUTSIDE the simulation core: audio, HUD text,
// presentation helpers and the battle controller.
//
// The original runs in a browser. This script loads the original modules in
// Node with small stand-ins for the browser facilities they touch (Audio
// elements, the DOM, localStorage, clocks, Math.random) and records what the
// original asks those facilities to do. tests/frontend.rs drives the Rust port
// through the same steps and requires the same requests.
//
//   (cd ref && npx tsc -p tsconfig.all.json)       # see tools/golden/README.md
//   node tools/golden/frontend.mjs ref/dist-all

import { createRequire } from "node:module";
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const distDir = resolve(process.argv[2] ?? "");
if (!process.argv[2] || !existsSync(join(distDir, "src/app/battleController.js"))) {
  console.error("usage: node tools/golden/frontend.mjs <path-to-reference>/dist-all");
  process.exit(1);
}
if (!existsSync(join(distDir, "package.json"))) writeFileSync(join(distDir, "package.json"), JSON.stringify({ type: "commonjs" }));

const require = createRequire(import.meta.url);
const load = (path) => require(join(distDir, "src", path + ".js"));
const here = dirname(fileURLToPath(import.meta.url));
const out = {};

// ------------------------------------------------------------ browser stand-ins

/** Every request made to an audio element, in order. */
let audioLog = [];
let audioElements = [];
class FakeAudio {
  constructor(src) {
    this.id = audioElements.length;
    audioElements.push(this);
    this._src = src ?? "";
    this._volume = 1; this._rate = 1; this._time = 0; this._loop = false;
    this.paused = true;
    this.duration = NaN;
    this.listeners = {};
    audioLog.push(["new", this.id, src ?? null]);
  }
  get src() { return this._src; }
  set src(value) { this._src = value; this.duration = NaN; audioLog.push(["src", this.id, value]); }
  get volume() { return this._volume; }
  set volume(value) { this._volume = value; audioLog.push(["volume", this.id, value]); }
  get playbackRate() { return this._rate; }
  set playbackRate(value) { this._rate = value; audioLog.push(["playbackRate", this.id, value]); }
  get currentTime() { return this._time; }
  set currentTime(value) { this._time = value; audioLog.push(["currentTime", this.id, value]); }
  get loop() { return this._loop; }
  set loop(value) { this._loop = value; audioLog.push(["loop", this.id, value]); }
  set preload(_value) { /* a loading hint; nothing to record */ }
  play() { this.paused = false; audioLog.push(["play", this.id]); return Promise.resolve(); }
  pause() { this.paused = true; audioLog.push(["pause", this.id]); }
  load() { audioLog.push(["load", this.id]); }
  cloneNode() {
    const copy = new FakeAudio(this._src);
    audioLog.pop();
    audioLog.push(["clone", copy.id, this.id]);
    return copy;
  }
  addEventListener(type, listener) { (this.listeners[type] ??= []).push(listener); }
  /** Test hook: the browser reporting that the file's length is known / that playback ended. */
  fire(type) { for (const listener of this.listeners[type] ?? []) listener(); if (type === "ended") this.paused = true; }
}
globalThis.Audio = FakeAudio;
function takeAudioLog() { const taken = audioLog; audioLog = []; return taken; }
function resetAudio() { audioLog = []; audioElements = []; }

let fakeNow = 1000;
let fakePerformanceNow = 0;
const realDateNow = Date.now;
Date.now = () => fakeNow;
globalThis.performance = { now: () => fakePerformanceNow };

/** A scripted Math.random: the Rust port is handed the same sequence. */
let randomQueue = [];
let randomUsed = [];
const realRandom = Math.random;
function scriptedRandom(seed) {
  let s = seed >>> 0;
  const replayIds = driver(seed ^ 0x1d5);
  Math.random = () => {
    // A replay's id takes one random number. Ids are not compared, and the port
    // has its own id source, so those draws must not disturb the sound sequence.
    if (new Error().stack.includes("game/replay.js")) return replayIds();
    s = (s + 0x9e3779b9) >>> 0;
    let z = s;
    z = Math.imul(z ^ (z >>> 16), 0x85ebca6b) >>> 0;
    z = Math.imul(z ^ (z >>> 13), 0xc2b2ae35) >>> 0;
    const value = ((z ^ (z >>> 16)) >>> 0) / 4294967296;
    randomUsed.push(value);
    return value;
  };
}
function takeRandom() { const taken = randomUsed; randomUsed = []; return taken; }

function driver(seed) {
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
const f64words = new BigUint64Array(f64.buffer);
/** The exact bits of a number, as 16 hex digits (JSON cannot carry NaN, infinities or -0). */
function bitsOf(value) { f64[0] = value; return f64words[0].toString(16).padStart(16, "0"); }

/** Reads module-private constants by evaluating the compiled module with an extra `return`. */
function privateConstants(path, names) {
  const source = readFileSync(join(distDir, "src", path + ".js"), "utf8");
  const body = `${source}\nreturn { ${names.join(", ")} };`;
  return new Function("exports", "require", body)({}, (request) => require(resolve(join(distDir, "src", dirname(path)), request)));
}

// ------------------------------------------------------------ the simulation, for realistic inputs

const { createGame, stepGame, SIMULATION_STEP } = load("game/simulation");
const { CARDS } = load("game/cards");

/** Every distinct simulation event and feed entry a few full matches produce. */
function collectEvents() {
  const simulation = new Map();
  const feed = new Map();
  for (const seed of [20261115, 7, 99991, 4242]) {
    const state = createGame(seed);
    for (const side of ["blue", "red"]) {
      const all = Object.keys(CARDS);
      state.sides[side].hand = all.slice(0, 4);
      state.sides[side].drawPile = all.slice(4);
    }
    for (let tick = 0; tick < 12000 && !state.gameOver; tick += 1) {
      stepGame(state, SIMULATION_STEP, null);
      for (const event of state.simulationEvents) {
        const { unitId: _u, targetId: _t, towerId: _w, x: _x, y: _y, ...shape } = event;
        simulation.set(JSON.stringify(shape), event);
      }
      for (const event of state.events) feed.set(JSON.stringify(event), event);
    }
  }
  return { simulation: [...simulation.values()], feed: [...feed.values()] };
}
const collected = collectEvents();

// ------------------------------------------------------------ audio tables and cue mapping

const { SOUND_SOURCES, SOUND_VOLUMES } = privateConstants("audio/soundEffects", ["SOUND_SOURCES", "SOUND_VOLUMES"]);
out.soundTable = Object.keys(SOUND_SOURCES).map((event) => ({ event, sources: SOUND_SOURCES[event], volume: SOUND_VOLUMES[event] }));

const { audioEventsForGameEvent, playGameEvents } = load("audio/gameAudio");
const UNIT_TYPES = ["giant", "archer", "mini-pekka", "baby-dragon", "skeleton", "cannon", "knight", "valkyrie"];
const synthetic = [];
for (const unitType of UNIT_TYPES) {
  for (const type of ["unit-deployed", "unit-attacked", "unit-attack-impact", "unit-died", "unit-stepped"]) {
    const event = { type, unitId: 7, unitType, side: "blue" };
    if (type === "unit-attack-impact") event.targetId = 9;
    synthetic.push(event);
  }
}
for (const side of ["blue", "red"]) {
  synthetic.push({ type: "tower-activated", towerId: 3, side });
  for (const towerKind of ["king", "princess"]) {
    synthetic.push({ type: "tower-destroyed", towerId: 1, towerKind, side });
    synthetic.push({ type: "tower-attacked", towerId: 1, towerKind, side });
  }
  for (const targetKind of ["unit", "tower"]) synthetic.push({ type: "projectile-hit", targetKind, side });
  for (const cardId of ["fireball", "zap", "arrows"]) synthetic.push({ type: "spell-cast", cardId, side });
  synthetic.push({ type: "spell-exploded", spell: "fireball", side });
  synthetic.push({ type: "spell-resolved", spell: "zap", side });
}
for (const volleyIndex of [0, 1, 2]) synthetic.push({ type: "projectile-volley-landed", spell: "arrows", volleyIndex });
for (const phase of ["overtime", "tiebreaker"]) synthetic.push({ type: "match-phase-changed", phase });
for (const seconds of [10, 9, 8, 7, 6, 5, 4, 3, 2, 1]) synthetic.push({ type: "countdown-started", seconds });
for (const multiplier of [2, 3]) synthetic.push({ type: "elixir-boost-started", multiplier });
for (const winner of ["blue", "red", "draw"]) {
  for (const reason of ["king-tower", "crowns", "overtime", "tiebreaker"]) synthetic.push({ type: "match-ended", winner, reason });
}
out.gameAudio = [...collected.simulation, ...synthetic].map((event) => ({ event, cues: audioEventsForGameEvent(event) }));
{
  const played = [];
  playGameEvents(collected.simulation.slice(0, 40), { play: (cue) => played.push(cue) });
  out.playGameEvents = { events: collected.simulation.slice(0, 40), played };
}

// ------------------------------------------------------------ battle feed text

const { formatBattleEvent } = load("battle/battleEventFeed");
const feedEvents = [...collected.feed];
for (const winner of ["blue", "red", "draw"]) {
  for (const reason of ["king-tower", "crowns", "overtime", "tiebreaker"]) feedEvents.push({ type: "match-ended", winner, reason });
}
for (const phase of ["overtime", "tiebreaker"]) feedEvents.push({ type: "match-phase-changed", phase });
for (const side of ["blue", "red"]) {
  for (const towerKind of ["king", "princess"]) feedEvents.push({ type: "tower-destroyed", side, towerKind });
  for (const cardId of Object.keys(CARDS)) feedEvents.push({ type: "card-played", side, cardId });
}
out.battleFeed = feedEvents.map((event) => ({ event, text: formatBattleEvent(event) }));

// ------------------------------------------------------------ presentation helpers

const { projectileVisualStyle, spellPreviewColor } = load("battle/render3d/projectilePresentation");
const projectileSources = [
  ...UNIT_TYPES.map((unitType) => ({ kind: "unit", unitType })),
  ...Object.keys(CARDS).map((cardId) => ({ kind: "spell", cardId })),
  { kind: "tower", towerKind: "king" }, { kind: "tower", towerKind: "princess" }
];
out.projectileStyles = projectileSources.map((source) => ({ source, style: projectileVisualStyle(source) }));
out.spellPreviewColors = Object.keys(CARDS).map((cardId) => ({ cardId, color: spellPreviewColor(cardId) }));

const identity = load("battle/render3d/renderIdentity");
out.renderIdentity = {
  units: UNIT_TYPES.flatMap((type) => ["blue", "red"].map((side) => {
    const unit = { kind: type === "cannon" ? "building" : "troop", type, side };
    return { unit, identity: identity.unitRenderIdentity(unit) };
  })),
  projectiles: projectileSources.flatMap((source) => ["blue", "red"].map((side) => ({ source, side, identity: identity.projectileRenderIdentity({ source, side }) }))),
  effects: [
    { style: "hit", side: "blue", radius: 25 }, { style: "death", side: "red", radius: 18.5 },
    { style: "explosion", radius: 92 }, { style: "zap", side: "blue", radius: 0.1 + 0.2 }, { style: "arrow-impact", radius: 1e21 }
  ].map((effect) => ({ effect, identity: identity.effectRenderIdentity(effect) }))
};

// ------------------------------------------------------------ unit animation state

{
  const { UnitAnimationState } = load("battle/render3d/unitAnimationState");
  const animation = new UnitAnimationState();
  const random = driver(77);
  const steps = [];
  const positions = new Map();
  let time = 0;
  for (let i = 0; i < 220; i += 1) {
    time += [1 / 30, 1 / 30, 0.05, 0.1, 0.12, 0.2][Math.floor(random() * 6)];
    const roll = random();
    if (roll < 0.3) {
      const events = [];
      for (let n = Math.floor(random() * 3); n >= 0; n -= 1) {
        events.push(random() < 0.8
          ? { type: "unit-attacked", unitId: 1 + Math.floor(random() * 8), unitType: "knight", side: "blue" }
          : { type: "unit-stepped", unitId: 1 + Math.floor(random() * 8), unitType: "knight", side: "blue" });
      }
      animation.consume(events, time);
      steps.push({ op: "consume", time, events });
    } else if (roll < 0.75) {
      for (let id = 1; id <= 8; id += 1) {
        if (!positions.has(id)) { if (random() < 0.15) positions.set(id, { x: Math.floor(random() * 500), y: Math.floor(random() * 900) }); continue; }
        if (random() < 0.05) { positions.delete(id); continue; }
        const point = positions.get(id);
        const move = [0, 0, 0.05, 0.1, 0.0999, 0.1001, 1, 3][Math.floor(random() * 8)];
        positions.set(id, random() < 0.5 ? { x: point.x + move, y: point.y } : { x: point.x + move * 0.6, y: point.y + move * 0.8 });
      }
      const units = [...positions].map(([id, point]) => ({ id, transform: { x: point.x, y: point.y } }));
      animation.sync(units, time);
      steps.push({ op: "sync", time, units });
    } else if (roll < 0.78) {
      animation.reset();
      steps.push({ op: "reset" });
    }
    const probe = [];
    for (let id = 1; id <= 8; id += 1) {
      const point = positions.get(id) ?? { x: 0, y: 0 };
      probe.push([animation.attackRemaining(id, time), animation.isMoving({ id, transform: point }, time)]);
    }
    steps.push({ op: "probe", time, probe });
  }
  out.unitAnimation = {
    steps,
    offsets: [0, 1, 2, 3, 12, 42, 43, 255, 65535, 1000000, 2147483647, 4294967295].map((id) => ({ id, offset: animation.animationOffset(id) }))
  };
}

// ------------------------------------------------------------ simulation clock, runtime and frame loop

{
  const { BattleSimulationClock } = load("battle/battleSimulation");
  const random = driver(31);
  const clock = new BattleSimulationClock();
  const steps = [];
  let remainingUntilComplete = 40;
  for (let i = 0; i < 300; i += 1) {
    const roll = random();
    if (roll < 0.1) {
      const speed = [0.5, 1, 2, 4, 8][Math.floor(random() * 5)];
      clock.setSpeed(speed);
      steps.push({ op: "setSpeed", speed });
    } else if (roll < 0.14) {
      clock.reset();
      steps.push({ op: "reset" });
    } else {
      const elapsed = [0, 1 / 60, 1 / 30, 0.016, 0.1, 0.25, 1 / 144, 0.0333][Math.floor(random() * 8)];
      const shouldAdvance = random() < 0.9;
      if (random() < 0.05) remainingUntilComplete = 3;
      let ran = 0;
      const completeAfter = remainingUntilComplete;
      clock.advance(elapsed, shouldAdvance, () => { ran += 1; remainingUntilComplete -= 1; }, () => remainingUntilComplete <= 0);
      if (remainingUntilComplete <= 0) remainingUntilComplete = 1000000;
      steps.push({ op: "advance", elapsed, shouldAdvance, completeAfter, ran });
    }
  }
  out.simulationClock = steps;
}
{
  const { SimulationRuntime } = load("battle/simulationRuntime");
  out.simulationRuntime = [undefined, 1, 99991].map((seed) => {
    const runtime = seed === undefined ? new SimulationRuntime() : new SimulationRuntime(seed);
    const steps = runtime.runToCompletion(null);
    const capped = new SimulationRuntime(seed ?? 20261116);
    const cappedSteps = capped.runToCompletion("red", 500);
    capped.reset(5);
    capped.step(SIMULATION_STEP);
    return {
      seed: seed ?? null, steps, time: runtime.state.time, winner: runtime.state.winner, nextId: runtime.state.nextId,
      cappedSteps, cappedTimeAfterReset: capped.state.time
    };
  });
}
{
  const { startBattleLoop } = load("battle/battleLoop");
  const frames = [];
  let pending = null;
  let nextHandle = 1;
  globalThis.requestAnimationFrame = (callback) => { pending = callback; nextHandle += 1; return nextHandle; };
  globalThis.cancelAnimationFrame = () => { pending = null; };
  const updates = [];
  const setActive = startBattleLoop({ update: (elapsed) => updates.push(elapsed) });
  const random = driver(5);
  let timestamp = 5000;
  for (let i = 0; i < 120; i += 1) {
    const roll = random();
    if (roll < 0.12) {
      const active = random() < 0.6;
      setActive(active);
      frames.push({ op: "setActive", active });
    } else {
      timestamp += [16.7, 33.4, 8, 100, 250, 1000, 0][Math.floor(random() * 7)];
      const before = updates.length;
      const callback = pending;
      pending = null;
      if (callback) callback(timestamp);
      frames.push({ op: "frame", timestamp, scheduled: callback !== null, elapsed: updates.length > before ? updates[updates.length - 1] : null });
    }
  }
  out.battleLoop = frames;
}

// ------------------------------------------------------------ sound effects

{
  resetAudio();
  scriptedRandom(2024);
  const { createSoundEffects } = load("audio/soundEffects");
  const sounds = createSoundEffects();
  const created = takeAudioLog();
  const events = Object.keys(SOUND_SOURCES);
  const random = driver(99);
  const steps = [];
  const record = (step) => { steps.push({ ...step, audio: takeAudioLog(), random: takeRandom() }); };
  sounds.play("ui-click");
  record({ op: "play", event: "ui-click", now: fakeNow });           // still locked: nothing may happen
  sounds.unlock();
  record({ op: "unlock" });
  const busy = ["knight-step", "skeleton-hit", "giant-hit", "mini-pekka-hit", "tower-hit", "archer-attack", "knight-attack", "valkyrie-attack", "ui-click"];
  for (let i = 0; i < 600; i += 1) {
    const roll = random();
    if (roll < 0.74) {
      fakeNow += [0, 0, 5, 30, 60, 89, 90, 91, 114, 115, 116, 124, 125, 126, 149, 150, 151, 179, 180, 181, 400][Math.floor(random() * 21)];
      const event = random() < 0.6 ? busy[Math.floor(random() * busy.length)] : events[Math.floor(random() * events.length)];
      sounds.play(event);
      record({ op: "play", event, now: fakeNow });
    } else if (roll < 0.8) {
      const value = [0, 0.5, 1, 1.5, -1, 0.25][Math.floor(random() * 6)];
      sounds.setVolume(value);
      record({ op: "setVolume", value });
    } else if (roll < 0.85) {
      const value = [0.5, 1, 2, 4, 8][Math.floor(random() * 5)];
      sounds.setSpeed(value);
      record({ op: "setSpeed", value });
    } else if (roll < 0.87) {
      sounds.stopAll();
      record({ op: "stopAll" });
    } else if (roll < 0.89) {
      const value = random() < 0.5;
      sounds.setEnabled(value);
      record({ op: "setEnabled", value });
    } else {
      // A voice finishes playing.
      const playing = audioElements.filter((element) => !element.paused && (element.listeners.ended ?? []).length > 0);
      if (playing.length > 0) {
        const element = playing[Math.floor(random() * playing.length)];
        element.fire("ended");
        record({ op: "ended", id: element.id });
      }
    }
  }
  out.soundEffects = { created, steps };
}

// ------------------------------------------------------------ battle music

{
  resetAudio();
  const { createBattleMusic } = load("audio/battleMusic");
  const music = createBattleMusic();
  const created = takeAudioLog();
  const random = driver(11);
  const steps = [];
  const record = (step) => { steps.push({ ...step, audio: takeAudioLog() }); };
  const phases = ["regulation", "regulation", "regulation", "overtime", "tiebreaker", "finished"];
  let time = 0;
  for (let i = 0; i < 500; i += 1) {
    const roll = random();
    const phase = phases[Math.floor(random() * phases.length)];
    const gameTime = [0, 30, 119.9, 120, 149.99, 150, 179, 180, 200, 299, time][Math.floor(random() * 11)];
    time += 1 / 30;
    if (roll < 0.1) { music.start(gameTime, phase); record({ op: "start", gameTime, phase }); }
    else if (roll < 0.55) { music.update(gameTime, phase); record({ op: "update", gameTime, phase }); }
    else if (roll < 0.63) { music.seek(gameTime, phase); record({ op: "seek", gameTime, phase }); }
    else if (roll < 0.7) { const value = random() < 0.5; music.setPaused(value); record({ op: "setPaused", value }); }
    else if (roll < 0.76) { const value = [0.1, 0.5, 1, 2, 4, 8, 16][Math.floor(random() * 7)]; music.setSpeed(value); record({ op: "setSpeed", value }); }
    else if (roll < 0.82) { const value = [0, 0.4, 1, 1.4, -0.2][Math.floor(random() * 5)]; music.setVolume(value); record({ op: "setVolume", value }); }
    else if (roll < 0.86) { const value = random() < 0.6; music.setEnabled(value); record({ op: "setEnabled", value }); }
    else if (roll < 0.9) { music.stop(); record({ op: "stop" }); }
    else {
      // The browser reports the length of the loaded track.
      const duration = [61.5, 30.25, 124][Math.floor(random() * 3)];
      audioElements[0].duration = duration;
      audioElements[0].fire("loadedmetadata");
      record({ op: "loadedmetadata", duration });
    }
  }
  out.battleMusic = { created, steps };
}

// ------------------------------------------------------------ menu audio

{
  resetAudio();
  const { createMenuAudio } = load("audio/menuAudio");
  const menu = createMenuAudio();
  const created = takeAudioLog();
  const random = driver(3);
  const steps = [];
  const record = (step) => { steps.push({ ...step, audio: takeAudioLog() }); };
  for (let i = 0; i < 160; i += 1) {
    const roll = random();
    if (roll < 0.08) { menu.unlock(); record({ op: "unlock" }); }
    else if (roll < 0.25) { menu.playButton(); record({ op: "playButton" }); }
    else if (roll < 0.4) { menu.playTransition(); record({ op: "playTransition" }); }
    else if (roll < 0.52) { menu.playLaunch(); record({ op: "playLaunch" }); }
    else if (roll < 0.68) { menu.startMusic(); record({ op: "startMusic" }); }
    else if (roll < 0.8) { menu.stopMusic(); record({ op: "stopMusic" }); }
    else {
      const soundEffects = [0, 0.3, 1, 1.7, -1][Math.floor(random() * 5)];
      const musicLevel = [0, 0.5, 1, 2][Math.floor(random() * 4)];
      menu.setVolumes(soundEffects, musicLevel);
      record({ op: "setVolumes", soundEffects, music: musicLevel });
    }
  }
  out.menuAudio = { created, steps };
}

// ------------------------------------------------------------ the battle controller, HUD and overlay
//
// The original controller is driven through a scripted session (a full battle,
// pausing, stepping, card play, the replay of the finished battle) against a
// minimal page. After every step the page's readouts, the controller's state
// and everything asked of the renderer and the audio elements are recorded.

class FakeElement {
  constructor(tagName = "div") {
    this.tagName = tagName; this.children = []; this.parent = null; this.dataset = {}; this.attributes = {};
    this._text = ""; this.className = ""; this.hidden = false; this.disabled = false;
    this.classes = new Set(); this.listeners = {};
    const element = this;
    this.style = { props: {}, setProperty(name, value) { this.props[name] = value; } };
    this.classList = {
      toggle(name, force) { if (force) element.classes.add(name); else element.classes.delete(name); },
      add(name) { element.classes.add(name); }, remove(name) { element.classes.delete(name); },
      contains(name) { return element.classes.has(name); }
    };
  }
  get textContent() { return this.children.length > 0 ? this.children.map((child) => child.textContent).join("") : this._text; }
  set textContent(value) { this.children = []; this._text = String(value); }
  get innerHTML() { return this._text; }
  set innerHTML(value) { this.children = []; this._text = String(value).replaceAll("&nbsp;", "\u00a0"); }
  append(...nodes) { for (const node of nodes) { node.parent = this; this.children.push(node); } }
  replaceChildren(...nodes) { this.children = []; this._text = ""; this.append(...nodes); }
  remove() { if (this.parent) this.parent.children = this.parent.children.filter((child) => child !== this); this.parent = null; }
  setAttribute(name, value) { this.attributes[name] = String(value); }
  getAttribute(name) { return this.attributes[name] ?? null; }
  removeAttribute(name) { delete this.attributes[name]; }
  addEventListener(type, listener) { (this.listeners[type] ??= []).push(listener); }
  contains(node) { for (let current = node; current; current = current.parent) if (current === this) return true; return false; }
  descendants() { return this.children.flatMap((child) => [child, ...child.descendants()]); }
  querySelector(selector) { return this.descendants().find((node) => node.tagName === selector) ?? null; }
  byClass(name) { return this.descendants().find((node) => node.className === name) ?? null; }
}
class FakeInputElement extends FakeElement {}
globalThis.HTMLElement = FakeElement; globalThis.Element = FakeElement; globalThis.Node = FakeElement;
globalThis.HTMLButtonElement = FakeElement; globalThis.HTMLInputElement = FakeInputElement;

const HUD_IDS = [
  "pause", "step-back", "match-status", "blue-units", "red-units", "blue-towers", "red-towers", "blue-played", "red-played",
  "event-feed", "match-result", "result-title", "result-summary", "play-again", "leave-result", "watch-replay",
  "replay-time", "replay-play", "replay-timeline", "your-side-label", "opponent-side-label"
];

/** A page holding the elements the HUD writes to, with the content index.html gives them. */
function createPage(indexHtml) {
  const elements = new Map();
  for (const id of HUD_IDS) {
    const match = indexHtml.match(new RegExp(`<(\\w+)([^>]*\\bid="${id}"[^>]*)>([^<]*)`));
    if (!match) throw new Error("index.html has no #" + id);
    const element = id === "replay-timeline" ? new FakeInputElement("input") : new FakeElement(match[1]);
    const attributes = match[2];
    element.hidden = /\shidden(\s|$)/.test(attributes);
    element.disabled = /\sdisabled(\s|$)/.test(attributes);
    for (const name of ["max", "value"]) { const found = attributes.match(new RegExp(`\\b${name}="([^"]*)"`)); if (found) element[name] = found[1]; }
    for (const name of (attributes.match(/\bclass="([^"]*)"/)?.[1] ?? "").split(/\s+/)) if (name) element.classes.add(name);
    element.innerHTML = match[3].trim();
    if (id === "event-feed") {
      const item = new FakeElement("li");
      item.textContent = indexHtml.match(/id="event-feed"[^>]*>\s*<li>([^<]*)<\/li>/)[1];
      element.append(item);
    }
    elements.set(id, element);
  }
  const documentListeners = {};
  const timers = [];
  const storage = new Map();
  const body = new FakeElement("body");
  globalThis.document = {
    body, head: new FakeElement("head"),
    getElementById: (id) => elements.get(id) ?? null,
    createElement: (tag) => new FakeElement(tag),
    addEventListener: (type, listener) => { (documentListeners[type] ??= []).push(listener); }
  };
  globalThis.window = {
    setTimeout: (callback) => { timers.push(callback); return timers.length; },
    clearTimeout: (handle) => { if (handle > 0) timers[handle - 1] = null; }
  };
  globalThis.localStorage = { getItem: (key) => storage.get(key) ?? null, setItem: (key, value) => { storage.set(key, String(value)); } };
  return { elements, documentListeners, timers, storage, body };
}

function hudSnapshot(page, host) {
  const get = (id) => page.elements.get(id);
  const flat = {};
  flat["hud.pause"] = get("pause").textContent;
  flat["hud.stepBackDisabled"] = get("step-back").disabled;
  for (const id of ["match-status", "blue-units", "red-units", "blue-towers", "red-towers", "blue-played", "red-played",
    "result-title", "result-summary", "play-again", "replay-time", "replay-play"]) flat["hud." + id] = get(id).textContent;
  for (const id of ["match-result", "leave-result", "watch-replay"]) flat["hud." + id + ".hidden"] = get(id).hidden;
  flat["hud.feed"] = get("event-feed").children.map((item) => item.textContent).join(" | ");
  flat["hud.timeline"] = get("replay-timeline").max + "/" + get("replay-timeline").value;
  for (const id of ["your-side-label", "opponent-side-label"]) {
    flat["hud." + id] = get(id).textContent + (get(id).classes.has("blue-text") ? " [blue]" : "") + (get(id).classes.has("red-text") ? " [red]" : "");
  }
  const overlay = host.byClass("cr3d-hud");
  if (overlay) {
    flat["ov.clock"] = overlay.byClass("cr3d-clock").textContent + " [" + (overlay.byClass("cr3d-clock").dataset.mode ?? "") + "]";
    flat["ov.mode"] = overlay.byClass("cr3d-mode").textContent;
    flat["ov.hint"] = overlay.byClass("cr3d-hint").textContent;
    flat["ov.elixir"] = (overlay.byClass("cr3d-elixir-fill").style.width ?? "") + " " + overlay.byClass("cr3d-elixir-label").textContent;
    const next = overlay.byClass("cr3d-next");
    flat["ov.next"] = next && next.children.length > 0 ? next.children[0].src + " " + next.children[1].textContent : "";
    const notice = overlay.byClass("cr3d-notice");
    flat["ov.notice"] = notice.querySelector("strong").textContent + " / " + notice.querySelector("span").textContent + " [" + (notice.dataset.visible ?? "") + "]";
    const hand = overlay.byClass("cr3d-hand");
    const cards = hand.children.filter((child) => child.className === "cr3d-card");
    cards.forEach((card, index) => {
      const image = card.children.find((child) => child.tagName === "img");
      flat["ov.hand." + index] = [
        card.dataset.handIndex, card.dataset.selected, card.dataset.affordable, card.dataset.justReady,
        card.style.props["--charge-progress"] ?? "", card.attributes["aria-label"], image ? image.src + " (" + image.alt + ")" : "",
        card.children.find((child) => child.className === "cr3d-cost").textContent
      ].join(" ; ");
    });
    flat["ov.handCount"] = cards.length;
  }
  return flat;
}

const FULL_LOG_STEPS = 60;
const digestBytes = new Uint8Array(f64.buffer);
/** An order-sensitive digest of a request log; tests/frontend.rs computes the same. */
function logDigest(log) {
  let a = 0x811c9dc5; let b = 0x9747b28c;
  const byte = (value) => {
    a = Math.imul(a ^ value, 0x01000193) >>> 0;
    b = Math.imul(b ^ value, 0x85ebca6b) >>> 0;
    b = (b ^ (b >>> 13)) >>> 0;
  };
  const text = (value) => { for (let i = 0; i < value.length; i += 1) { const code = value.charCodeAt(i); byte(code & 0xff); byte(code >>> 8); } byte(0xff); };
  for (const entry of log) {
    for (const value of entry) {
      if (typeof value === "string") { byte(1); text(value); }
      else if (typeof value === "number") { byte(2); f64[0] = value; for (let i = 0; i < 8; i += 1) byte(digestBytes[i]); }
      else if (typeof value === "boolean") { byte(3); byte(value ? 1 : 0); }
      else byte(4);
    }
    byte(0xfe);
  }
  return a.toString(16).padStart(8, "0") + b.toString(16).padStart(8, "0");
}

function runControllerSession(sessionSeed, enableDebugTools) {
  resetAudio();
  scriptedRandom(sessionSeed);
  takeRandom();
  fakeNow = 1700000000000 + sessionSeed * 1000;
  fakePerformanceNow = 100;
  const page = createPage(readFileSync(join(distDir, "..", "index.html"), "utf8"));
  const { BattleOverlay } = load("battle/render/battleOverlay");
  const { createBattleHud } = load("battle/battleHud");
  const { BattleController } = load("app/battleController");

  let rendererLog = [];
  const renderer = {
    canvas: new FakeElement("canvas"),
    screenToWorld: (x, y) => (x < 0 ? null : { x, y }),
    setUnitPreview: (cardId, point, side) => { rendererLog.push(cardId && point ? ["setUnitPreview", cardId, point.x, point.y, side] : ["clearUnitPreview"]); },
    clearUnitPreview: () => { rendererLog.push(["clearUnitPreview"]); },
    consumeEvents: (events, time) => { rendererLog.push(["consumeEvents", events.length, time]); },
    resetAnimations: () => { rendererLog.push(["resetAnimations"]); },
    render: () => { rendererLog.push(["render"]); },
    destroy: () => { rendererLog.push(["destroy"]); },
    setActive: (active) => { rendererLog.push(["setActive", active]); }
  };

  const host = new FakeElement("div");
  const overlay = new BattleOverlay(host);
  const hud = createBattleHud(overlay);
  const initialPage = hudSnapshot(page, host);
  const controller = new BattleController(renderer, hud, enableDebugTools);
  const created = takeAudioLog();
  const MUSIC_ELEMENTS = 2;

  const random = driver(sessionSeed ^ 0x5eed);
  const pick = (list) => list[Math.floor(random() * list.length)];
  const steps = [];
  let previous = {};
  const snapshot = (step) => {
    const state = controller.state;
    const flat = hudSnapshot(page, host);
    flat["state"] = [state.time, state.phase, state.winner ?? "none", state.units.length, state.projectiles.length, state.nextId, state.seed,
      state.sides.blue.elixir, state.sides.red.elixir, state.sides.blue.cardsPlayed, state.sides.red.cardsPlayed,
      state.towers.reduce((sum, tower) => sum + tower.hp, 0), state.sides.blue.hand.join("+"), state.simulationEvents.length].join(" ; ");
    flat["ctl"] = [controller.isPaused, controller.isGameOver, controller.canStepBack, controller.isReplaying, controller.replayTick,
      controller.replayDurationTicks, controller.currentSelectedCard ?? "none", controller.completedReplay ? controller.completedReplay.actions.length : "none",
      controller.side, controller.isOnline].join(" ; ");
    flat["body"] = [document.body.dataset.replayAvailable === "true", document.body.dataset.replaying === "true"].join(" ; ");
    const saved = JSON.parse(page.storage.get("cloneroyale.replays") ?? "[]");
    flat["storage"] = saved.length + " ; " + saved.map((replay) => replay.durationTicks + ":" + replay.actions.length).join(",");
    const changed = {};
    for (const [key, value] of Object.entries(flat)) if (previous[key] !== value) changed[key] = value;
    previous = flat;
    const audio = takeAudioLog();
    const record = { ...step, changed };
    const music = audio.filter((entry) => entry[1] < MUSIC_ELEMENTS);
    const sfx = audio.filter((entry) => entry[1] >= MUSIC_ELEMENTS).map((entry) => {
      const copy = entry.slice();
      copy[1] -= MUSIC_ELEMENTS;
      if (copy[0] === "clone") copy[2] -= MUSIC_ELEMENTS;
      return copy;
    });
    // Every request is folded into a digest; the first steps also keep the requests themselves.
    const verbose = steps.length < FULL_LOG_STEPS;
    for (const [name, log] of [["music", music], ["sfx", sfx], ["renderer", rendererLog]]) {
      if (log.length === 0) continue;
      record[name] = [log.length, logDigest(log)];
      if (verbose) record[name + "Log"] = log;
    }
    rendererLog = [];
    steps.push(record);
  };
  const frame = (elapsed) => { fakePerformanceNow += elapsed * 1000; fakeNow += Math.round(elapsed * 1000); controller.update(elapsed); snapshot({ op: "update", elapsed, now: fakeNow, performanceNow: fakePerformanceNow }); };
  const act = (op, extra, run) => { fakeNow += 37; fakePerformanceNow += 37.5; run(); snapshot({ op, ...extra, now: fakeNow, performanceNow: fakePerformanceNow }); };

  // Start-up, as gameMain.ts does it.
  act("initialize", {}, () => controller.initialize());
  act("setPaused", { value: true }, () => controller.setPaused(true));
  act("selectCard", { cardId: "giant" }, () => controller.selectCard("giant"));            // paused: ignored
  act("startNewBattle", {}, () => controller.startNewBattle());
  act("selectCard", { cardId: "giant" }, () => controller.selectCard("giant"));            // audio still locked
  act("unlock", {}, () => { for (const listener of page.documentListeners.pointerdown ?? []) listener(); });

  const allCards = Object.keys(CARDS);
  const playSomething = () => {
    const hand = controller.state.sides.blue.hand;
    const cardId = random() < 0.85 ? pick(hand) : pick(allCards);
    act("selectCard", { cardId }, () => controller.selectCard(cardId));
    if (random() < 0.6) {
      const x = pick([15 + 30 * Math.floor(random() * 18), random() * 540, -5]);
      const y = pick([495 + 30 * Math.floor(random() * 15), random() * 960, 200]);
      act("updatePlacementPreview", { x, y }, () => controller.updatePlacementPreview({ clientX: x, clientY: y }));
      if (random() < 0.2) act("clearPointerPreview", {}, () => controller.clearPointerPreview());
      act("playSelectedCardAt", { x, y }, () => controller.playSelectedCardAt(x, y));
    }
  };

  // The interactive part of the battle.
  for (let i = 0; i < 230; i += 1) {
    const roll = random();
    if (roll < 0.5) frame(pick([1 / 60, 1 / 30, 0.05, 0.1, 0.25]));
    else if (roll < 0.68) playSomething();
    else if (roll < 0.72) act("togglePaused", {}, () => controller.togglePaused());
    else if (roll < 0.76) { const value = pick([0.5, 1, 2, 4, 8]); act("setSpeed", { value }, () => controller.setSpeed(value)); }
    else if (roll < 0.81) act("stepForward", {}, () => controller.stepForward());
    else if (roll < 0.86) act("stepBackward", {}, () => controller.stepBackward());
    else if (roll < 0.88) act("enableDebugTools", {}, () => controller.enableDebugTools());
    else if (roll < 0.91) {
      const deck = random() < 0.6 ? allCards.slice().sort(() => random() - 0.5).slice(0, 8) : pick([allCards.slice(0, 7), [...allCards.slice(0, 7), allCards[0]], allCards.slice(0, 9)]);
      act("setPlayerDeck", { deck }, () => controller.setPlayerDeck(deck));
    }
    else if (roll < 0.93) act("playSelectedCardAt", { x: 105, y: 735 }, () => controller.playSelectedCardAt(105, 735));
    else if (roll < 0.95) act("setPaused", { value: false }, () => controller.setPaused(false));
    else if (roll < 0.96) act("setOnlineNotice", {}, () => controller.setOnlineNotice("ignored outside online play"));
    else frame(0);
  }

  // Play on to the end at eight times speed, still deploying now and then.
  act("setPaused", { value: false }, () => controller.setPaused(false));
  act("setSpeed", { value: 8 }, () => controller.setSpeed(8));
  for (let i = 0; i < 700 && !controller.isGameOver; i += 1) {
    frame(0.1);
    if (i % 9 === 4) playSomething();
    if (i % 53 === 20 && page.timers.some(Boolean)) {
      act("noticeTimeout", {}, () => { const index = page.timers.findLastIndex(Boolean); const callback = page.timers[index]; page.timers[index] = null; callback(); });
    }
  }
  frame(0.1);
  act("selectCard", { cardId: "giant" }, () => controller.selectCard("giant"));            // game over: ignored
  act("stepForward", {}, () => controller.stepForward());
  act("togglePaused", {}, () => controller.togglePaused());

  // Watch the replay of the finished battle.
  const replay = structuredClone(controller.completedReplay);
  act("startReplay", { replay: { broken: true } }, () => controller.startReplay({ broken: true }));
  act("startReplay", { replay }, () => controller.startReplay(replay));
  act("startReplay", { replay }, () => controller.startReplay(replay));                    // already playing
  for (let i = 0; i < 60; i += 1) {
    const roll = random();
    if (roll < 0.55) frame(pick([1 / 30, 0.1]));
    else if (roll < 0.7) { const tick = pick([0, 30, 900, replay.durationTicks, replay.durationTicks + 50, -4, 451.6, Math.floor(random() * replay.durationTicks)]); act("seekReplay", { tick }, () => controller.seekReplay(tick)); }
    else if (roll < 0.78) act("togglePaused", {}, () => controller.togglePaused());
    else if (roll < 0.86) { const value = pick([0.5, 1, 2, 4]); act("setSpeed", { value }, () => controller.setSpeed(value)); }
    else if (roll < 0.92) act("selectCard", { cardId: "giant" }, () => controller.selectCard("giant"));
    else act("stepForward", {}, () => controller.stepForward());
  }
  act("seekReplay", { tick: replay.durationTicks - 3 }, () => controller.seekReplay(replay.durationTicks - 3));
  act("setPaused", { value: false }, () => controller.setPaused(false));
  for (let i = 0; i < 4; i += 1) frame(0.1);
  act("exitReplay", {}, () => controller.exitReplay());
  act("exitReplay", {}, () => controller.exitReplay());
  act("seekReplay", { tick: 10 }, () => controller.seekReplay(10));

  // And another battle.
  act("startNewBattle", {}, () => controller.startNewBattle());
  for (let i = 0; i < 12; i += 1) frame(0.1);
  playSomething();
  act("destroy", {}, () => controller.destroy());

  return { sessionSeed, enableDebugTools, initialPage, created, steps };
}

out.controller = [runControllerSession(41, false), runControllerSession(7, true)];

// ------------------------------------------------------------ HUD and overlay on crafted states
//
// The sessions above only reach what a solo battle reaches. These cases put the
// HUD in front of states built by hand: the clock exactly on its thresholds,
// either side as the player, draws, online and replay flags, empty hands.

{
  const { playCard } = load("game/deployment");
  const { laneForPoint } = load("game/state");
  const { BattleOverlay } = load("battle/render/battleOverlay");
  const { createBattleHud } = load("battle/battleHud");
  const indexHtml = readFileSync(join(distDir, "..", "index.html"), "utf8");
  const random = driver(0x40d);
  const pick = (list) => list[Math.floor(random() * list.length)];
  const chance = (p) => random() < p;
  const allCards = Object.keys(CARDS);
  const setPath = (root, path, value) => {
    const keys = path.split(".").map((key) => (/^\d+$/.test(key) ? Number(key) : key));
    let node = root;
    for (let i = 0; i < keys.length - 1; i += 1) node = node[keys[i]];
    node[keys[keys.length - 1]] = structuredClone(value);
  };
  const applyOps = (state, ops) => {
    for (const [name, ...args] of ops) {
      if (name === "set") setPath(state, args[0], args[1]);
      else if (name === "play") {
        const [side, cardId, x, y] = args;
        state.sides[side].elixir = 10;
        state.sides[side].hand[0] = cardId;
        playCard(state, side, cardId, laneForPoint(x), x, y, { x, y });
      }
    }
  };
  const craft = () => {
    const ops = [];
    const phase = pick(["regulation", "regulation", "overtime", "overtime", "tiebreaker", "finished"]);
    for (let i = Math.floor(random() * 4); i > 0; i -= 1) {
      const side = pick(["blue", "red"]);
      ops.push(["play", side, pick(["giant", "archers", "skeleton-army", "cannon", "knight"]), 15 + 30 * Math.floor(random() * 18), side === "blue" ? 735 : 225]);
    }
    const times = { regulation: [0, 59.5, 119.99, 120, 169.99, 170, 170.01, 179.2, 180], overtime: [180, 239.99, 240, 289.99, 290, 290.5, 299.99, 300], tiebreaker: [300, 305.5], finished: [180, 300, 312.4] };
    ops.push(["set", "phase", phase]);
    ops.push(["set", "time", pick(times[phase])]);
    for (const side of ["blue", "red"]) {
      ops.push(["set", `sides.${side}.elixir`, pick([0, 2.999, 3, 3.25, 4.75, 5, 9.95, 9.949, 10, 0.05, 6.25])]);
      if (chance(0.3)) ops.push(["set", `sides.${side}.hand`, pick([[], allCards.slice(0, 2), allCards.slice(3, 7), [allCards[10], allCards[9], allCards[8], allCards[7]]])]);
      if (chance(0.3)) ops.push(["set", `sides.${side}.drawPile`, pick([[], [allCards[5]], allCards.slice(6, 10)])]);
      if (chance(0.4)) ops.push(["set", `sides.${side}.cardsPlayed`, Math.floor(random() * 40)]);
    }
    for (let index = 0; index < 6; index += 1) if (chance(0.3)) ops.push(["set", `towers.${index}.hp`, pick([0, 0, 1, 500])]);
    if (phase === "finished") {
      ops.push(["set", "gameOver", true]);
      ops.push(["set", "winner", pick(["blue", "red", "draw"])]);
    }
    if (chance(0.5)) {
      ops.push(["set", "events", pick([
        [], [{ type: "battle-started" }],
        [{ type: "card-played", side: "red", cardId: "giant" }, { type: "tower-destroyed", side: "blue", towerKind: "princess" }],
        [{ type: "match-phase-changed", phase: "overtime" }, { type: "match-ended", winner: "draw", reason: "tiebreaker" }, { type: "match-ended", winner: "red", reason: "crowns" }]
      ])]);
    }
    return ops;
  };

  const cases = [];
  for (let i = 0; i < 40; i += 1) {
    const page = createPage(indexHtml);
    const host = new FakeElement("div");
    const hud = createBattleHud(new BattleOverlay(host));
    const seed = 1 + Math.floor(random() * 1000);
    const body = { online: chance(0.25), replaying: chance(0.25), replayAvailable: chance(0.5) };
    for (const [key, value] of Object.entries(body)) document.body.dataset[key] = String(value);
    const updates = [];
    const state = createGame(seed);
    let previousPage = hudSnapshot(page, host);
    for (let round = 0; round < 3; round += 1) {
      const ops = craft();
      applyOps(state, ops);
      const call = {
        ops,
        setPaused: chance(0.4) ? chance(0.5) : null,
        selectedCard: chance(0.5) ? pick(allCards) : null,
        paused: chance(0.3),
        message: pick(["Choose a card, then deploy on your side.", "Giant deployed.", ""]),
        canStepBack: chance(0.5),
        side: pick(["blue", "blue", "red"]),
        replayTick: Math.floor(random() * 9000),
        replayDuration: pick([0, 1, 5400, 9015])
      };
      if (call.setPaused !== null) hud.setPaused(call.setPaused, state);
      hud.update(state, call.selectedCard, call.paused, call.message, call.canStepBack, call.side, call.replayTick, call.replayDuration);
      const pageNow = hudSnapshot(page, host);
      const changed = {};
      for (const [key, value] of Object.entries(pageNow)) if (previousPage[key] !== value) changed[key] = value;
      previousPage = pageNow;
      updates.push({ ...call, changed });
    }
    cases.push({ seed, body, updates });
  }
  out.hudStates = cases;
}

// ------------------------------------------------------------ picking: screen position to arena point
//
// BattleScene.screenToWorld, run with the real three.js camera, raycaster and
// ground plane (three.js is a dependency of the original; its math needs no GPU).

{
  const THREE = createRequire(join(distDir, "..", "package.json"))("three");
  const FIELD_WIDTH = 540; const FIELD_HEIGHT = 960;
  const CAMERA_DISTANCE = 1680;
  const CAMERA_TILT = THREE.MathUtils.degToRad(80);
  const camera = new THREE.PerspectiveCamera(34, FIELD_WIDTH / FIELD_HEIGHT, 1, 2600);
  camera.position.set(0, Math.sin(CAMERA_TILT) * CAMERA_DISTANCE, Math.cos(CAMERA_TILT) * CAMERA_DISTANCE);
  camera.lookAt(0, 0, 0);
  const raycaster = new THREE.Raycaster();
  const groundPlane = new THREE.Plane(new THREE.Vector3(0, 1, 0), -8);
  const screenToWorld = (rect, clientX, clientY) => {
    if (rect.width <= 0 || rect.height <= 0) return null;
    camera.aspect = rect.width / rect.height;
    camera.updateProjectionMatrix();
    camera.updateMatrixWorld();
    const pointer = new THREE.Vector2(((clientX - rect.left) / rect.width) * 2 - 1, -((clientY - rect.top) / rect.height) * 2 + 1);
    raycaster.setFromCamera(pointer, camera);
    const intersection = new THREE.Vector3();
    if (!raycaster.ray.intersectPlane(groundPlane, intersection)) return null;
    const x = intersection.x + FIELD_WIDTH / 2;
    const y = intersection.z + FIELD_HEIGHT / 2;
    if (x < 0 || x > FIELD_WIDTH || y < 0 || y > FIELD_HEIGHT) return null;
    return { x, y };
  };
  const random = driver(0x51c);
  const rects = [
    { left: 0, top: 0, width: 540, height: 960 }, { left: 0, top: 0, width: 1080, height: 1920 }, { left: 120, top: 40, width: 400, height: 900 },
    { left: 0, top: 0, width: 800, height: 600 }, { left: 10, top: 10, width: 300, height: 300 }, { left: 0, top: 0, width: 0, height: 100 }
  ];
  const samples = [];
  for (const rect of rects) {
    for (let i = 0; i < 40; i += 1) {
      const clientX = rect.left + (random() * 1.3 - 0.15) * rect.width;
      const clientY = rect.top + (random() * 1.3 - 0.15) * rect.height;
      samples.push({ rect, clientX, clientY, point: screenToWorld(rect, clientX, clientY) });
    }
    for (const [fx, fy] of [[0.5, 0.5], [0, 0], [1, 1], [0.5, 0], [0.5, 1]]) {
      const clientX = rect.left + fx * rect.width; const clientY = rect.top + fy * rect.height;
      samples.push({ rect, clientX, clientY, point: screenToWorld(rect, clientX, clientY) });
    }
  }
  out.screenToWorld = samples;
  out.camera = { position: camera.position.toArray(), fov: camera.fov, near: camera.near, far: camera.far };
}

// ------------------------------------------------------------ number formatting

{
  const values = [
    0, -0, 1, -1, 25, 18.5, 0.1 + 0.2, 92, 132, 1 / 3, 2 / 3, 1e21, 1e20, 123456789012345680000, 1.5e-7, 1e-6, 0.000001234,
    -1e-7, 4294967295, 0.5, 1e300, 5e-324, NaN, Infinity, -Infinity, 100, 1e-5, 12345.678, -42.25
  ];
  const fixed = [
    0, 0.25, 0.75, 5.25, 5.75, 2.5, 9.95, 9.949999, 9.96, 10, 0.05, 0.04, 0.06, 0.15, 0.35, 1.45, 1.55, 3.3333333333, 6.6666666667,
    7.05, 7.049999999999999, 9.999, 9.99, 0.999, -0.25, -0.04, -0.05, -1.25, 1e21, 123456.789, 4.35, 4.45, 8.85, 2.675, 1.005
  ];
  const elixir = [];
  let level = 5;
  for (let i = 0; i < 400; i += 1) { level = Math.min(10, level + (1 / 30) / 2.8); if (i % 7 === 0) elixir.push(level); if (i % 90 === 89) level -= 3; }
  out.numberFormatting = {
    string: values.map((value) => ({ bits: bitsOf(value), text: String(value) })),
    fixed1: [...fixed, ...elixir].map((value) => ({ bits: bitsOf(value), text: value.toFixed(1) })),
    fixed0: fixed.map((value) => ({ bits: bitsOf(value), text: value.toFixed(0) })),
    fixed2: fixed.map((value) => ({ bits: bitsOf(value), text: value.toFixed(2) }))
  };
}

Math.random = realRandom;
Date.now = realDateNow;

const outPath = resolve(here, "../../tests/golden/frontend.json");
writeFileSync(outPath, JSON.stringify(out) + "\n");
console.log(`frontend.json: ${(readFileSync(outPath).length / 1024).toFixed(1)} KB`);
for (const [key, value] of Object.entries(out)) console.log(`  ${key}: ${JSON.stringify(value).length} bytes`);
