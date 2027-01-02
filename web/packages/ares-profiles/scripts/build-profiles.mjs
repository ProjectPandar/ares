// Generates dist/ from an OrcaSlicer checkout's resources/profiles: one ES
// module per vendor holding its index file and every sub_path file the index
// lists (PresetBundle::load_vendor_configs_from_json, BBL_JSON_KEY_*_LIST in
// Preset.hpp), one module with every vendor's machine_model_list files for the
// setup guide, plus an index module with vendor summaries and lazy loaders.
// Usage: ORCA_SLICER_DIR=<OrcaSlicer dir> node scripts/build-profiles.mjs
// (defaults to the repository's OrcaSlicer/ checkout).
import { execFileSync } from "node:child_process";
import { copyFileSync, existsSync, mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

const orca = process.env.ORCA_SLICER_DIR ?? fileURLToPath(new URL("../../../../OrcaSlicer/", import.meta.url));
const profiles = `${orca}/resources/profiles`;
const images = `${orca}/resources/images`;
const dist = fileURLToPath(new URL("../dist/", import.meta.url));
const LISTS = ["machine_model_list", "process_list", "filament_list", "machine_list"];

const readJson = (path) => JSON.parse(readFileSync(path, "utf8").replace(/^\uFEFF/u, ""));
const moduleName = (id) => id.replace(/[^\w.-]/g, "_");

const commit = execFileSync("git", ["rev-parse", "HEAD"], { cwd: orca, encoding: "utf8" }).trim();
const ids = readdirSync(profiles)
  .filter((file) => file.endsWith(".json"))
  .map((file) => file.slice(0, -5))
  .sort();

rmSync(dist, { recursive: true, force: true });
mkdirSync(`${dist}vendors`, { recursive: true });
const bedFiles = new Set();
const copyBedFile = (vendor, file) => {
  const source = `${profiles}/${vendor}/${file}`;
  const relative = `files/${vendor}/${file}`;
  if (bedFiles.has(relative)) return;
  if (!existsSync(source)) return;
  mkdirSync(`${dist}files/${vendor}/${file.slice(0, Math.max(0, file.lastIndexOf("/")))}`, { recursive: true });
  copyFileSync(source, `${dist}${relative}`);
  bedFiles.add(relative);
};
// JSON.parse of a string literal parses faster than the equivalent object literal.
const jsonModule = (value) => `export default JSON.parse(${JSON.stringify(JSON.stringify(value))});\n`;
const models = [];
const summaries = ids.map((id) => {
  const index = readJson(`${profiles}/${id}.json`);
  const files = {};
  for (const list of LISTS) {
    for (const { sub_path: subPath } of index[list] ?? []) files[subPath] = readJson(`${profiles}/${id}/${subPath}`);
  }
  for (const document of Object.values(files)) {
    if (!document || typeof document !== "object") continue;
    for (const key of ["bed_model", "bed_texture"]) {
      const file = document[key];
      if (typeof file === "string" && file) copyBedFile(id, file);
    }
  }
  writeFileSync(
    `${dist}vendors/${moduleName(id)}.js`,
    `export const json = ${JSON.stringify(JSON.stringify({ id, index, files }))};
let parsed;
export function profiles() {
  return parsed ??= JSON.parse(json);
}
`,
  );
  const modelList = index.machine_model_list ?? [];
  if (modelList.length > 0) {
    const modelFiles = Object.fromEntries(modelList.map(({ sub_path: subPath }) => [subPath, files[subPath]]));
    models.push({ id, index: { name: index.name, machine_model_list: modelList }, files: modelFiles });
  }
  return { id, name: index.name, version: index.version, description: index.description };
});
writeFileSync(`${dist}models.js`, jsonModule(models));
const filamentIdTable = [];
const seen = new Set();
for (const id of ids) {
  const index = readJson(`${profiles}/${id}.json`);
  for (const { sub_path: subPath } of index.filament_list ?? []) {
    const value = readJson(`${profiles}/${id}/${subPath}`);
    const name = typeof value.name === "string" ? value.name : "";
    const filamentId = typeof value.filament_id === "string" ? value.filament_id : "";
    const at = name.indexOf("@");
    if (at < 0 || !filamentId || filamentId === "null") continue;
    const prefix = name.slice(0, Math.max(0, at - 1));
    const key = prefix + "\0" + filamentId;
    if (seen.has(key)) continue;
    seen.add(key);
    filamentIdTable.push({ name: prefix, filament_id: filamentId });
  }
}
filamentIdTable.sort((a, b) => a.name.localeCompare(b.name) || a.filament_id.localeCompare(b.filament_id));
if (existsSync(images)) {
  for (const file of readdirSync(images)
    .filter((name) =>
      /^(?:(?:bbl_bed_|orca_bed_).*\.svg|bbl_cali_lines\.svg|(?:left|right)_extruder_only_area(?:_ch)?\.svg|(?:plate_(?:close|orient|arrange|locked|unlocked|settings|settings_changed|set_filament_map|move_front|name_edit|imex_(?:normal|copy|mirror|custom)_mode)(?:_hover)?(?:_dark)?\.svg|obj_warning\.svg))$/.test(
        name,
      ),
    )
    .sort()) {
    mkdirSync(`${dist}files/images`, { recursive: true });
    copyFileSync(`${images}/${file}`, `${dist}files/images/${file}`);
  }
}

// Official filament colour assets, copied lazily (not imported into the initial bundle).
for (const [relative, source] of [
  ["filament_colours/filaments_color_codes.json", `${profiles}/BBL/filament/filaments_color_codes.json`],
  ["filament_colours/bambu_filament_ids.json", `${orca}/resources/printers/bambu_filament_ids.json`],
]) {
  if (!existsSync(source)) continue;
  mkdirSync(`${dist}files/filament_colours`, { recursive: true });
  copyFileSync(source, `${dist}files/${relative}`);
}

const loaders = ids.map((id) => `  ${JSON.stringify(id)}: () => import("./vendors/${moduleName(id)}.js"),`).join("\n");
writeFileSync(
  `${dist}index.js`,
  `export const ORCA_SLICER_COMMIT = ${JSON.stringify(commit)};

export const vendors = ${JSON.stringify(summaries, null, 2)};

export const FILAMENT_ID_TABLE = ${JSON.stringify(filamentIdTable)};

const loaders = {
${loaders}
};

export async function loadPrinterModels() {
  return (await import("./models.js")).default;
}

async function loadVendorModule(id) {
  const load = loaders[id];
  if (!load) throw new Error("Unknown OrcaSlicer vendor: " + id);
  return load();
}

export async function loadVendor(id) {
  return (await loadVendorModule(id)).profiles();
}

export async function loadVendorJson(id) {
  return (await loadVendorModule(id)).json;
}

const assetBase = () =>
  typeof document !== "undefined" ? document.baseURI : globalThis.location?.href ?? import.meta.url;

async function loadAsset(path) {
  const response = await fetch(new URL(\`files/\${path}\`, assetBase()));
  if (!response.ok) throw new Error(\`Bed asset files/\${path} could not be loaded: \${response.status}\`);
  return new Uint8Array(await response.arrayBuffer());
}

const encodePath = (path) => path.split("/").map(encodeURIComponent).join("/");

export function loadVendorAsset(vendor, file) {
  return loadAsset(\`\${encodeURIComponent(vendor)}/\${encodePath(file)}\`);
}

export function loadBedTypeAsset(file) {
  return loadAsset(\`images/\${encodeURIComponent(file)}\`);
}

export function loadFilamentColourCodes() {
  return loadAsset("filament_colours/filaments_color_codes.json");
}

export function loadBambuFilamentIds() {
  return loadAsset("filament_colours/bambu_filament_ids.json");
}
`,
);
copyFileSync(fileURLToPath(new URL("../src/index.d.ts", import.meta.url)), `${dist}index.d.ts`);
console.log(`@ares-slicer/profiles: ${ids.length} vendors from OrcaSlicer ${commit.slice(0, 10)}`);
