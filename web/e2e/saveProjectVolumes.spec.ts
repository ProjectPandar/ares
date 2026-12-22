import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { resolve } from "node:path";
import { expect } from "@playwright/test";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";
import { expectNativeSlice, sliceAndExport, triangles } from "./colourPaintingProject";
import { combinedVolumesFixture } from "./combinedVolumesFixture";
import { test } from "./failureDiagnostics";
import { nativeSelection, presetSelectProbe } from "./presetSelectOracle";
import { projectConfig } from "./saveProjectFixture";
import {
  comparedMembers,
  downloadProject,
  geometry,
  installPrinters,
  nativeExport,
  openProject,
} from "./saveProjectSupport";

test("Save Project round-trips modifier, negative, support volumes and painted facets like OrcaSlicer", async ({
  page,
  context,
}, info) => {
  test.setTimeout(600_000);
  const probe = presetSelectProbe();
  if (probe === null) throw new Error("Requires the OrcaSlicer preset-select probe");
  const opened = info.outputPath("opened", "Brackets.3mf");
  mkdirSync(resolve(opened, ".."), { recursive: true });
  writeFileSync(opened, combinedVolumesFixture());
  const { full_fff_config: config } = nativeSelection(probe, `${info.outputPath("native-opened")}/`, opened, [
    "Creality",
  ]);
  await installPrinters(page, "All Creality models");
  await openProject(page, opened);
  const before = await geometry(page);
  expect(before.objects.map(({ name, instances }) => [name, instances.length])).toEqual([["combined-volumes", 1]]);

  const downloaded = info.outputPath("Brackets.3mf");
  await downloadProject(page, "Save Project as…", downloaded);
  const archive = unzipSync(readFileSync(downloaded));
  const settings = strFromU8(archive["Metadata/model_settings.config"]);
  for (const expected of [
    '<part id="1" subtype="normal_part">',
    '<part id="2" subtype="modifier_part">',
    '<part id="3" subtype="negative_part">',
    '<part id="4" subtype="support_enforcer">',
    '<part id="5" subtype="support_blocker">',
    '<metadata key="precise_seam_type" value="precise_seam_left"/>',
    '<metadata key="precise_seam_config:bridge_flow" value="1"/>',
    '<metadata key="precise_seam_config:enable_overhang_speed" value="1,0"/>',
    '<metadata key="precise_seam_config:sparse_infill_density" value="20%"/>',
    '<metadata key="precise_seam_config:wall_loops" value="3"/>',
    '<metadata key="bridge_flow" value="1"/>',
    '<metadata key="print_extruder_id" value="1,2"/>',
    '<metadata key="sparse_infill_density" value="20%"/>',
    '<metadata key="wall_loops" value="3"/>',
  ]) {
    expect(settings, expected).toContain(expected);
  }
  const paintedTriangles = triangles(downloaded);
  for (const [attribute, value] of [
    ["paint_supports", "4"],
    ["paint_seam", "8"],
    ["paint_color", "8"],
    ["paint_fuzzy_skin", "4"],
  ] as const) {
    expect(
      paintedTriangles.filter((triangle) => triangle.includes(`${attribute}="${value}"`)),
      attribute,
    ).toHaveLength(5);
  }

  const reference = info.outputPath("reference", "Brackets.3mf");
  mkdirSync(resolve(reference, ".."), { recursive: true });
  const referenceArchive = unzipSync(readFileSync(opened));
  referenceArchive[projectConfig] = strToU8(config);
  writeFileSync(reference, zipSync(referenceArchive));
  // Native composes the source transform into part matrices when it exports a saved project. Export the
  // reference a second time so both compared archives are the same export generation.
  for (const leg of ["official", "seeded"] as const) {
    const fromWeb = info.outputPath(leg, "download", "exported.3mf");
    const referenceSave = info.outputPath(leg, "reference-save", "exported.3mf");
    const fromReference = info.outputPath(leg, "reference", "exported.3mf");
    if (!nativeExport(downloaded, fromWeb, leg)) continue;
    nativeExport(reference, referenceSave, leg);
    nativeExport(referenceSave, fromReference, leg);
    expect(comparedMembers(fromWeb, true), `${leg} OrcaSlicer re-export`).toEqual(comparedMembers(fromReference, true));
  }

  const reopened = await context.newPage();
  await openProject(reopened, downloaded);
  const after = await geometry(reopened);
  expect(after.plates).toEqual(before.plates);
  expect(after.objects.map(({ name, instances }) => [name, instances.length])).toEqual([["combined-volumes", 1]]);
  for (const [at, model] of after.objects.entries()) {
    for (const [index, item] of model.instances.entries()) {
      const expected = before.objects[at].instances[index];
      expect(item.printable).toBe(expected.printable);
      item.matrix.forEach((value, i) => expect(value).toBeCloseTo(expected.matrix[i], 9));
    }
  }
  const capture = info.outputPath("browser.gcode");
  await sliceAndExport(reopened, capture);
  expectNativeSlice(capture, downloaded);
  await reopened.close();
});
