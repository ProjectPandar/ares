import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath, pathToFileURL } from "node:url";

const artifacts = process.env.ARES_PROFILE_TEST_ARTIFACTS;
assert.ok(artifacts, "set ARES_PROFILE_TEST_ARTIFACTS to a fresh artifact directory");
const fixtureRoot = fileURLToPath(new URL("../../../../tests/parity/profile-json-bom/", import.meta.url));
const provenance = JSON.parse(readFileSync(join(fixtureRoot, "provenance.json"), "utf8"));
const bom = Buffer.from([0xef, 0xbb, 0xbf]);
const sha256 = (bytes) => createHash("sha256").update(bytes).digest("hex");
const save = (path, value) => writeFileSync(path, JSON.stringify(value, null, 2) + "\n", { flag: "wx" });

function workspace(name) {
  const root = mkdtempSync(join(artifacts, name + "-"));
  mkdirSync(join(root, "package/scripts"), { recursive: true });
  mkdirSync(join(root, "package/src"));
  copyFileSync(new URL("./build-profiles.mjs", import.meta.url), join(root, "package/scripts/build-profiles.mjs"));
  copyFileSync(new URL("../src/index.d.ts", import.meta.url), join(root, "package/src/index.d.ts"));
  save(join(root, "package/package.json"), { type: "module" });
  return root;
}

function build(root, source, sourceKind) {
  const script = join(root, "package/scripts/build-profiles.mjs");
  assert.equal(sha256(readFileSync(script)), sha256(readFileSync(new URL("./build-profiles.mjs", import.meta.url))));
  const result = spawnSync(process.execPath, [script], {
    env: { ...process.env, ORCA_SLICER_DIR: source },
    maxBuffer: 64 * 1024 * 1024,
  });
  writeFileSync(join(root, "stdout"), result.stdout, { flag: "wx" });
  writeFileSync(join(root, "stderr"), result.stderr, { flag: "wx" });
  save(join(root, "RESULT.json"), {
    source,
    sourceKind,
    status: result.status,
    signal: result.signal,
    builderSha256: sha256(readFileSync(script)),
  });
  return result;
}

test("unchanged release resources build and expose Snapmaker U1 multi-bed support", async () => {
  const source = process.env.ORCA_SLICER_DIR;
  assert.ok(source, "set ORCA_SLICER_DIR to the release source checkout");
  const commit = execFileSync("git", ["rev-parse", "HEAD"], { cwd: source, encoding: "utf8" });
  assert.equal(commit, provenance.commit + "\n");
  for (const input of provenance.inputs) {
    assert.equal(sha256(readFileSync(join(fixtureRoot, input.file))), input.sha256);
    const bytes = readFileSync(join(source, input.upstream));
    assert.equal(bytes.length, input.bytes);
    assert.equal(sha256(bytes), input.sha256);
  }
  const root = workspace("release-original");
  save(join(root, "INPUTS.json"), provenance);
  const result = build(root, source, "unchanged upstream release resource checkout");
  assert.equal(result.status, 0, result.stderr.toString("utf8"));
  const catalog = await import(pathToFileURL(join(root, "package/dist/index.js")));
  assert.equal(catalog.ORCA_SLICER_COMMIT, provenance.commit);
  const benfab = await catalog.loadVendor("BenFab");
  for (const input of provenance.inputs) {
    const bytes = readFileSync(join(fixtureRoot, input.file));
    const document = JSON.parse(bytes.subarray(3).toString("utf8"));
    assert.deepEqual(benfab.files["process/" + input.file], document);
    assert.equal(sha256(readFileSync(join(source, input.upstream))), input.sha256);
  }
  const snapmaker = await catalog.loadVendor("Snapmaker");
  assert.equal(snapmaker.files["machine/fdm_U1.json"].support_multi_bed_types, "1");
  save(join(root, "CATALOG-ASSERTIONS.json"), {
    commit: catalog.ORCA_SLICER_COMMIT,
    vendors: catalog.vendors.length,
    originalBenFabDocuments: provenance.inputs.length,
    supportMultiBedTypes: "1",
    benfab,
    snapmaker,
  });
});

async function controlled(name, prefix, succeeds) {
  const root = workspace(name);
  const source = join(root, "source");
  mkdirSync(join(source, "resources/profiles/Fixture/process"), { recursive: true });
  const index = { name: "Fixture", process_list: [{ sub_path: "process/fixture.json" }] };
  const document = {
    type: "process",
    name: "Fixture",
    version: "2.5.0",
    instantiation: "true",
    layer_height: "0.27",
    description: "\uFEFFkeep",
    inherits: "parent",
  };
  const bytes = Buffer.concat([prefix, Buffer.from(JSON.stringify(document))]);
  writeFileSync(
    join(source, "resources/profiles/Fixture.json"),
    Buffer.concat([prefix.equals(bom) ? bom : Buffer.alloc(0), Buffer.from(JSON.stringify(index))]),
    { flag: "wx" },
  );
  writeFileSync(join(source, "resources/profiles/Fixture/process/fixture.json"), bytes, { flag: "wx" });
  execFileSync("git", ["init", "--quiet"], { cwd: source });
  execFileSync("git", ["add", "resources"], { cwd: source });
  execFileSync(
    "git",
    [
      "-c",
      "core.hooksPath=/dev/null",
      "-c",
      "user.name=Profile fixture",
      "-c",
      "user.email=fixture@example.invalid",
      "commit",
      "--quiet",
      "--no-gpg-sign",
      "-m",
      "test: record JSON byte fixture",
      "-m",
      "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>",
    ],
    { cwd: source },
  );
  const commit = execFileSync("git", ["rev-parse", "HEAD"], { cwd: source, encoding: "utf8" });
  save(join(root, "INPUTS.json"), {
    sourceKind: "synthetic controlled JSON fixture, not an upstream release producer",
    commit,
    prefixHex: prefix.toString("hex"),
    profileSha256: sha256(bytes),
  });
  const result = build(root, source, "synthetic controlled JSON fixture");
  assert.equal(sha256(readFileSync(join(source, "resources/profiles/Fixture/process/fixture.json"))), sha256(bytes));
  if (!succeeds) {
    assert.notEqual(result.status, 0, "invalid initial bytes must not be normalized into JSON");
    assert.match(result.stderr.toString("utf8"), /SyntaxError/);
    return;
  }
  assert.equal(result.status, 0, result.stderr.toString("utf8"));
  const catalog = await import(pathToFileURL(join(root, "package/dist/index.js")));
  assert.equal(catalog.ORCA_SLICER_COMMIT + "\n", commit);
  const vendor = await catalog.loadVendor("Fixture");
  assert.deepEqual(vendor.index, index);
  assert.deepEqual(vendor.files["process/fixture.json"], document);
  save(join(root, "PARSED-VENDOR.json"), vendor);
}

test("one initial BOM preserves strings, typed values and inheritance", () => controlled("single-bom", bom, true));
test("non-BOM profile remains unchanged", () => controlled("no-bom", Buffer.alloc(0), true));
for (const [name, prefix] of [
  ["repeated", Buffer.concat([bom, bom])],
  ["after-whitespace", Buffer.concat([Buffer.from(" "), bom])],
  ["truncated-one-byte", Buffer.from([0xef])],
  ["truncated-two-bytes", Buffer.from([0xef, 0xbb])],
  ["invalid-third-byte", Buffer.from([0xef, 0xbb, 0xbe])],
  ["utf16-le", Buffer.from([0xff, 0xfe])],
  ["utf16-be", Buffer.from([0xfe, 0xff])],
]) {
  test(name + " prefix is rejected", () => controlled(name, prefix, false));
}

test("referenced bed files and bed-type SVG parts are copied, missing references skipped", async () => {
  const root = workspace("bed-assets");
  const source = join(root, "source");
  const vendor = join(source, "resources/profiles/Fixture");
  mkdirSync(join(vendor, "machine"), { recursive: true });
  mkdirSync(join(source, "resources/images"), { recursive: true });
  const index = {
    name: "Fixture",
    machine_model_list: [{ name: "Model", sub_path: "machine/model.json" }],
    machine_list: [{ sub_path: "machine/fdm.json" }],
  };
  writeFileSync(join(source, "resources/profiles/Fixture.json"), JSON.stringify(index));
  writeFileSync(
    join(vendor, "machine/model.json"),
    JSON.stringify({ name: "Model", nozzle_diameter: "0.4", bed_model: "bed.stl", bed_texture: "logo.svg" }),
  );
  writeFileSync(
    join(vendor, "machine/fdm.json"),
    JSON.stringify({ type: "machine", name: "fdm", bed_model: "bed.stl", bed_texture: "missing.svg" }),
  );
  writeFileSync(join(vendor, "bed.stl"), "solid bed\nendsolid bed\n");
  writeFileSync(join(vendor, "logo.svg"), '<svg xmlns="http://www.w3.org/2000/svg"/>');
  writeFileSync(join(source, "resources/images/bbl_bed_test.svg"), "<svg/>");
  writeFileSync(join(source, "resources/images/orca_bed_pct_left.svg"), "<svg/>");
  writeFileSync(join(source, "resources/images/other.svg"), "<svg/>");
  execFileSync("git", ["init", "--quiet"], { cwd: source });
  execFileSync("git", ["add", "resources"], { cwd: source });
  execFileSync(
    "git",
    [
      "-c",
      "core.hooksPath=/dev/null",
      "-c",
      "user.name=Profile fixture",
      "-c",
      "user.email=fixture@example.invalid",
      "commit",
      "--quiet",
      "--no-gpg-sign",
      "-m",
      "test: bed assets",
    ],
    { cwd: source },
  );
  const result = build(root, source, "synthetic bed asset fixture");
  assert.equal(result.status, 0, result.stderr.toString("utf8"));
  const dist = join(root, "package/dist");
  assert.equal(readFileSync(join(dist, "files/Fixture/bed.stl"), "utf8"), "solid bed\nendsolid bed\n");
  assert.equal(readFileSync(join(dist, "files/Fixture/logo.svg"), "utf8"), '<svg xmlns="http://www.w3.org/2000/svg"/>');
  assert.equal(readFileSync(join(dist, "files/images/bbl_bed_test.svg"), "utf8"), "<svg/>");
  assert.equal(readFileSync(join(dist, "files/images/orca_bed_pct_left.svg"), "utf8"), "<svg/>");
  assert.equal(existsSync(join(dist, "files/Fixture/missing.svg")), false);
  assert.equal(existsSync(join(dist, "files/images/other.svg")), false);
  const catalog = await import(pathToFileURL(join(dist, "index.js")));
  assert.equal(typeof catalog.loadVendorAsset, "function");
  assert.equal(typeof catalog.loadBedTypeAsset, "function");
});

test("filament colour code and Bambu id files are copied as lazy assets", async () => {
  const root = workspace("filament-colours");
  const source = join(root, "source");
  const filament = join(source, "resources/profiles/BBL/filament");
  const printers = join(source, "resources/printers");
  mkdirSync(filament, { recursive: true });
  mkdirSync(printers, { recursive: true });
  writeFileSync(join(source, "resources/profiles/BBL.json"), JSON.stringify({ name: "BBL" }));
  const codes = JSON.stringify({ marker: "PROBE_COLOUR_CODES_MARKER", data: [] });
  const ids = JSON.stringify({ marker: "PROBE_BAMBU_IDS_MARKER", filaments: {} });
  writeFileSync(join(filament, "filaments_color_codes.json"), codes);
  writeFileSync(join(printers, "bambu_filament_ids.json"), ids);
  execFileSync("git", ["init", "--quiet"], { cwd: source });
  execFileSync("git", ["add", "resources"], { cwd: source });
  execFileSync(
    "git",
    [
      "-c",
      "core.hooksPath=/dev/null",
      "-c",
      "user.name=Profile fixture",
      "-c",
      "user.email=fixture@example.invalid",
      "commit",
      "--quiet",
      "--no-gpg-sign",
      "-m",
      "test: filament colour assets",
    ],
    { cwd: source },
  );
  const result = build(root, source, "synthetic filament colour asset fixture");
  assert.equal(result.status, 0, result.stderr.toString("utf8"));
  const dist = join(root, "package/dist");
  assert.equal(readFileSync(join(dist, "files/filament_colours/filaments_color_codes.json"), "utf8"), codes);
  assert.equal(readFileSync(join(dist, "files/filament_colours/bambu_filament_ids.json"), "utf8"), ids);
  const index = readFileSync(join(dist, "index.js"), "utf8");
  assert.equal(index.includes("PROBE_COLOUR_CODES_MARKER"), false);
  assert.equal(index.includes("PROBE_BAMBU_IDS_MARKER"), false);
  const catalog = await import(pathToFileURL(join(dist, "index.js")));
  assert.equal(typeof catalog.loadFilamentColourCodes, "function");
  assert.equal(typeof catalog.loadBambuFilamentIds, "function");
});
