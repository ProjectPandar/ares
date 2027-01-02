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

const commit = execFileSync("git", ["rev-parse", "HEAD"], {
  cwd: orca,
  encoding: "utf8",
}).trim();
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
const allDocuments = new Map();
const summaries = ids.map((id) => {
  const index = readJson(`${profiles}/${id}.json`);
  const files = {};
  for (const list of LISTS) {
    for (const { sub_path: subPath } of index[list] ?? []) files[subPath] = readJson(`${profiles}/${id}/${subPath}`);
  }
  for (const [subPath, value] of Object.entries(files)) {
    allDocuments.set(value?.name ?? `${id}:${subPath}`, value);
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
    models.push({
      id,
      index: { name: index.name, machine_model_list: modelList },
      files: modelFiles,
    });
  }
  return {
    id,
    name: index.name,
    version: index.version,
    description: index.description,
  };
});
writeFileSync(`${dist}models.js`, jsonModule(models));
const effectiveFilamentId = (name, depth = 0) => {
  if (depth > 20) return "";
  const document = allDocuments.get(name);
  if (!document) return "";
  const own = typeof document.filament_id === "string" ? document.filament_id : "";
  if (own && own !== "null") return own;
  return typeof document.inherits === "string" && document.inherits
    ? effectiveFilamentId(document.inherits, depth + 1)
    : "";
};
const filamentIdTable = [];
const seen = new Set();
for (const [name, document] of allDocuments) {
  if (document?.type !== "filament" || document.instantiation !== "true") continue;
  const at = name.indexOf("@");
  if (at < 0) continue;
  const filamentId = effectiveFilamentId(name);
  if (!filamentId || filamentId === "null") continue;
  const prefix = name.slice(0, Math.max(0, at - 1));
  const key = prefix + "\0" + filamentId;
  if (seen.has(key)) continue;
  seen.add(key);
  filamentIdTable.push({ name: prefix, filament_id: filamentId });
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

const templateRoot = `${orca}/resources/profiles_template`;
const templateIndex = readJson(`${templateRoot}/Template.json`);
const templateFiles = {};
for (const list of LISTS) {
  for (const { sub_path: subPath } of templateIndex[list] ?? []) {
    templateFiles[subPath] = readJson(`${templateRoot}/Template/${subPath}`);
  }
}
writeFileSync(
  `${dist}vendors/Template.js`,
  `export const json = ${JSON.stringify(JSON.stringify({ id: "Template", index: templateIndex, files: templateFiles }))};
let parsed;
export function profiles() {
  return parsed ??= JSON.parse(json);
}
`,
);
const loaders = [...ids, "Template"]
  .map((id) => `  ${JSON.stringify(id)}: () => import("./vendors/${moduleName(id)}.js"),`)
  .join("\n");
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
`,
);
copyFileSync(fileURLToPath(new URL("../src/index.d.ts", import.meta.url)), `${dist}index.d.ts`);
console.log(`@ares-slicer/profiles: ${ids.length} vendors from OrcaSlicer ${commit.slice(0, 10)}`);
