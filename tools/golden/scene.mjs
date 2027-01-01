#!/usr/bin/env node
// The original's 3D scene, without a GPU.
//
// The original builds its scene with three.js. Everything except the final
// drawing (object trees, geometry, materials, per-frame poses) is ordinary
// JavaScript, so this script constructs the real `BattleScene` in Node with a
// do-nothing WebGL renderer and writes down what it contains:
//
//   assets/arena/environment.json   the static arena (ground, river, bridges, scenery)
//   assets/arena/unit-models.json   one model per unit type and side
//   tests/golden/scene.json         lights, camera, materials, towers and animated poses,
//                                   for tests/scene.rs
//
//   node tools/golden/scene.mjs <path-to-reference>/dist-all

import { createRequire } from "node:module";
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const distDir = resolve(process.argv[2] ?? "");
if (!process.argv[2] || !existsSync(join(distDir, "src/battle/render3d/battleScene.js"))) {
  console.error("usage: node tools/golden/scene.mjs <path-to-reference>/dist-all");
  process.exit(1);
}
if (!existsSync(join(distDir, "package.json"))) writeFileSync(join(distDir, "package.json"), JSON.stringify({ type: "commonjs" }));
const here = dirname(fileURLToPath(import.meta.url));
const require = createRequire(join(distDir, "..", "package.json"));
const load = (path) => require(join(distDir, "src", path + ".js"));

// ------------------------------------------------------------ a browser with no screen

const THREE = require("three");
class NoRenderer {
  constructor() { this.shadowMap = {}; this.domElement = null; }
  setPixelRatio() {} setSize() {} render() {} dispose() {}
  compileAsync() { return Promise.resolve(); }
}
THREE.WebGLRenderer = NoRenderer;

const element = () => ({
  style: {}, className: "", setAttribute() {}, remove() {}, replaceChildren() {}, append() {},
  getBoundingClientRect: () => ({ left: 0, top: 0, width: 540, height: 960 }), clientWidth: 540, clientHeight: 960
});
globalThis.document = { createElement: element };
globalThis.window = { matchMedia: () => ({ matches: false }), innerWidth: 1280, devicePixelRatio: 1 };
Object.defineProperty(globalThis, "navigator", { value: { hardwareConcurrency: 8 }, configurable: true });
globalThis.ResizeObserver = class { observe() {} disconnect() {} };
globalThis.requestAnimationFrame = () => 1;
globalThis.cancelAnimationFrame = () => {};

const { BattleScene } = load("battle/render3d/battleScene");
const { createGame, stepGame, SIMULATION_STEP } = load("game/simulation");
const { playCard } = load("game/deployment");
const { laneForPoint } = load("game/state");
const { CARDS } = load("game/cards");

const battleScene = new BattleScene(element());
const scene = battleScene.scene;
const palette = battleScene.materials;
const paletteNames = new Map(Object.entries(palette).map(([name, material]) => [material, name]));

// ------------------------------------------------------------ writing the scene down

const round = (value) => (Object.is(value, -0) ? 0 : Math.round(value * 1e6) / 1e6);
const vector = (v) => [round(v.x), round(v.y), round(v.z)];
const hex = (color) => "#" + color.getHexString();

function describeMaterial(material) {
  const shared = paletteNames.get(material);
  if (shared) return shared;
  const out = { type: material.type.replace("Mesh", "").replace("Material", "") };
  if (material.color) out.color = hex(material.color);
  if (material.transparent) out.transparent = true;
  if (material.opacity !== 1) out.opacity = round(material.opacity);
  if (material.roughness !== undefined && material.roughness !== 1) out.roughness = round(material.roughness);
  if (material.metalness) out.metalness = round(material.metalness);
  if (material.emissive && material.emissive.getHex() !== 0) { out.emissive = hex(material.emissive); out.emissiveIntensity = round(material.emissiveIntensity); }
  if (material.side === THREE.DoubleSide) out.doubleSide = true;
  if (material.depthWrite === false) out.depthWrite = false;
  if (material.blending === THREE.AdditiveBlending) out.additive = true;
  if (material.flatShading) out.flatShading = true;
  if (material.clearcoat) { out.clearcoat = round(material.clearcoat); out.clearcoatRoughness = round(material.clearcoatRoughness); }
  if (material.vertexColors) out.vertexColors = true;
  if (material.transmission) out.transmission = round(material.transmission);
  if (material.map) out.map = true;
  return out;
}

const geometryStats = {};
function describeGeometry(geometry) {
  const type = geometry.type.replace("Geometry", "");
  geometryStats[type] = (geometryStats[type] ?? 0) + 1;
  const parameters = geometry.parameters;
  if (!parameters || !["Box", "Cylinder", "Cone", "Sphere", "Capsule", "Plane", "Circle"].includes(type)) {
    // Not one of the primitives the port builds itself: keep the triangles.
    const round4 = (value) => (Object.is(value, -0) ? 0 : Math.round(value * 1e4) / 1e4);
    const position = geometry.getAttribute("position");
    const normal = geometry.getAttribute("normal");
    const out = { type: "Triangles", positions: Array.from(position.array, round4) };
    if (normal) out.normals = Array.from(normal.array, round4);
    // Per-vertex colours, in three.js's working (linear) colour space.
    const color = geometry.getAttribute("color");
    if (color) out.colors = Array.from(color.array, (value) => Math.round(value * 1e5) / 1e5);
    if (geometry.index) out.indices = Array.from(geometry.index.array);
    return out;
  }
  const out = { type };
  for (const [key, value] of Object.entries(parameters)) {
    if (typeof value === "number") out[key] = round(value);
    else if (typeof value === "boolean") out[key] = value;
  }
  return out;
}

const RIG_PARTS = ["leftLeg", "rightLeg", "leftArm", "rightArm", "weapon", "muzzleFlash"];
function describe(object, rigRoles) {
  const out = {};
  if (object.name) out.name = object.name;
  const role = rigRoles?.get(object);
  if (role) out.rig = role;
  const p = vector(object.position); if (p.some((value) => value !== 0)) out.p = p;
  const r = vector(object.rotation); if (r.some((value) => value !== 0)) out.r = r;
  if (object.rotation.order !== "XYZ") out.order = object.rotation.order;
  const s = vector(object.scale); if (s.some((value) => value !== 1)) out.s = s;
  if (!object.visible) out.visible = false;
  if (object.renderOrder) out.renderOrder = object.renderOrder;
  if (object.isMesh) {
    out.mesh = { g: describeGeometry(object.geometry), m: describeMaterial(object.material) };
    if (object.castShadow) out.mesh.cast = true;
    if (object.receiveShadow) out.mesh.receive = true;
    if (object.isInstancedMesh) {
      const matrix = new THREE.Matrix4(); const position = new THREE.Vector3(); const quaternion = new THREE.Quaternion(); const scale = new THREE.Vector3();
      const euler = new THREE.Euler();
      out.mesh.instances = [];
      for (let i = 0; i < object.count; i += 1) {
        object.getMatrixAt(i, matrix); matrix.decompose(position, quaternion, scale); euler.setFromQuaternion(quaternion);
        out.mesh.instances.push([...vector(position), ...vector(euler), ...vector(scale)]);
      }
    }
  } else if (object.isLight) {
    out.light = { type: object.type, color: hex(object.color), intensity: round(object.intensity) };
    if (object.groundColor) out.light.groundColor = hex(object.groundColor);
    if (object.castShadow) {
      const camera = object.shadow.camera;
      out.light.shadow = { mapSize: object.shadow.mapSize.x, left: camera.left, right: camera.right, top: camera.top, bottom: camera.bottom, normalBias: object.shadow.normalBias, bias: object.shadow.bias, radius: object.shadow.radius };
    }
  } else if (!object.isGroup && !object.isScene && object.type !== "Object3D") {
    out.type = object.type;
  }
  if (object.children.length > 0) out.children = object.children.map((child) => describe(child, rigRoles));
  return out;
}

function rigRoles(rig) {
  const roles = new Map();
  for (const part of RIG_PARTS) if (rig[part]) roles.set(rig[part], part);
  (rig.wings ?? []).forEach((wing, index) => roles.set(wing, "wing" + index));
  return roles;
}

function countMeshes(node) { return (node.mesh ? 1 : 0) + (node.children ?? []).reduce((sum, child) => sum + countMeshes(child), 0); }

function write(path, value) {
  mkdirSync(dirname(path), { recursive: true });
  writeFileSync(path, JSON.stringify(value) + "\n");
  console.log(`${path.replace(resolve(here, "../..") + "/", "")}: ${(readFileSync(path).length / 1024).toFixed(1)} KB`);
}

// ------------------------------------------------------------ the static scene

const golden = {};
golden.background = hex(scene.background);
golden.fog = { color: hex(scene.fog.color), near: scene.fog.near, far: scene.fog.far };
golden.camera = { fov: battleScene.camera.fov, near: battleScene.camera.near, far: battleScene.camera.far, position: battleScene.camera.position.toArray() };
golden.toneMapping = { exposure: battleScene.renderer.toneMappingExposure };
golden.materials = Object.fromEntries(Object.entries(palette).map(([name, material]) => {
  paletteNames.delete(material);
  const described = describeMaterial(material);
  paletteNames.set(material, name);
  return [name, described];
}));
golden.lights = scene.children.filter((child) => child.isLight).map((light) => describe(light));

const environmentRoot = scene.children.find((child) => child.name === "battle-arena-environment");
const environment = describe(environmentRoot);
console.log("environment meshes:", countMeshes(environment), "geometry kinds:", JSON.stringify(geometryStats));
write(resolve(here, "../../assets/arena/environment.json"), environment);

// ------------------------------------------------------------ unit models

for (const key of Object.keys(geometryStats)) delete geometryStats[key];
const SCENARIO = { seed: 20261115, spawns: [], ticks: 480 };
const cards = Object.values(CARDS).filter((card) => card.category !== "spell").map((card) => card.id);
cards.forEach((cardId, index) => {
  const x = [105, 435][index % 2] + (index - 4) * 6;
  SCENARIO.spawns.push(["blue", cardId, x, 585]);
  if (cardId !== "skeleton-army") SCENARIO.spawns.push(["red", cardId, x, 375]);
});
SCENARIO.spawns.push(["red", "skeleton-army", 270, 225]);

const state = createGame(SCENARIO.seed);
for (const [side, cardId, x, y] of SCENARIO.spawns) {
  state.sides[side].elixir = 10;
  state.sides[side].hand[0] = cardId;
  playCard(state, side, cardId, laneForPoint(x), x, y, { x, y });
}
const identityOf = (unit) => unit.kind + ":" + unit.type + ":" + unit.side;

const unitModels = {};
for (const unit of state.units) {
  if (unitModels[identityOf(unit)]) continue;
  const rig = battleScene.unitFactory.create(unit);
  unitModels[identityOf(unit)] = { isBuilding: rig.isBuilding === true, root: describe(rig.root, rigRoles(rig)) };
}
console.log("unit models:", Object.keys(unitModels).length, "meshes:", Object.values(unitModels).reduce((sum, model) => sum + countMeshes(model.root), 0), "geometry kinds:", JSON.stringify(geometryStats));
write(resolve(here, "../../assets/arena/unit-models.json"), unitModels);

// ------------------------------------------------------------ towers, and poses over time

const towersAt = (label) => {
  battleScene.arena.syncTowers(state);
  return { label, time: state.time, towers: state.towers.map((tower) => ({ tower: structuredClone(tower), model: describe(battleScene.arena.towerModels.get(tower.id)) })) };
};
golden.towers = [towersAt("fresh")];
{
  const saved = structuredClone(state.towers);
  state.towers[0].hp = 0; state.towers[1].hp = 412.5; state.towers[2].activated = true; state.towers[5].hp = 1; state.time = 12.7;
  const damaged = towersAt("damaged");
  // Only what differs from a fresh tower is worth keeping: visibility and the root transform.
  damaged.towers = damaged.towers.map(({ tower, model }) => ({ tower, model: { p: model.p, r: model.r ?? [0, 0, 0], s: model.s ?? [1, 1, 1], visible: model.visible !== false } }));
  golden.towers.push(damaged);
  state.towers = saved; state.time = 0;
}

/**
 * The pose of one unit of every kind after the original's renderer has run for
 * this frame. The Rust test replays the same battle (the simulation is exact)
 * and computes the poses itself.
 */
function poses() {
  const renderer = battleScene.unitRenderer;
  const seen = new Set();
  const out = [];
  for (const unit of state.units) {
    if (seen.has(identityOf(unit))) continue;
    seen.add(identityOf(unit));
    const rig = renderer.unitModels.get(unit.id);
    const part = (object) => [...vector(object.position), ...vector(object.rotation), ...vector(object.scale), object.visible ? 1 : 0];
    const pose = { id: unit.id, root: part(rig.root) };
    for (const name of RIG_PARTS) if (rig[name]) pose[name] = part(rig[name]);
    (rig.wings ?? []).forEach((wing, index) => { pose["wing" + index] = part(wing); });
    out.push(pose);
  }
  return out;
}
// three.js's own cylinders and cones, for the port's builder of the same shapes.
golden.cylinders = [[34, 38, 10, 10], [2.1, 2.1, 13, 7], [0, 32, 35, 8], [47, 53, 13, 12], [5, 5, 20, 3], [0, 39, 43, 8], [10, 0, 6, 5]].map(([radiusTop, radiusBottom, height, radialSegments]) => {
  const geometry = new THREE.CylinderGeometry(radiusTop, radiusBottom, height, radialSegments);
  return {
    radiusTop, radiusBottom, height, radialSegments,
    positions: Array.from(geometry.getAttribute("position").array), normals: Array.from(geometry.getAttribute("normal").array),
    indices: Array.from(geometry.index.array)
  };
});
golden.scenario = SCENARIO;
golden.frames = [];
let attackFrames = 0;
for (let tick = 1; tick <= SCENARIO.ticks; tick += 1) {
  stepGame(state, SIMULATION_STEP, null, true);
  battleScene.consumeEvents(state.simulationEvents, state.time);
  const attacked = state.simulationEvents.some((event) => event.type === "unit-attacked");
  battleScene.render(state);
  if (tick % 24 === 7 || (attacked && attackFrames < 14) || (tick > 300 && tick < 306)) {
    if (attacked) attackFrames += 1;
    golden.frames.push({ tick, poses: poses() });
  }
}
console.log("frames with poses:", golden.frames.length, "units at the end:", state.units.length);
write(resolve(here, "../../tests/golden/scene.json"), golden);
