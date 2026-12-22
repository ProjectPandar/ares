import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { resolve } from "node:path";
import { expect } from "@playwright/test";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";
import { expectNativeSlice, sliceAndExport } from "./colourPaintingProject";
import { test } from "./failureDiagnostics";
import { nativeSelection, presetSelectProbe } from "./presetSelectOracle";
import { projectConfig } from "./saveProjectFixture";
import { comparedMembers, downloadProject, installPrinters, nativeExport, openProject } from "./saveProjectSupport";

const PAINTED = "tests/parity/validation/brim_support_and_painted_ears/painted.3mf";
const RANGES = "Metadata/layer_config_ranges.xml";
const BRIM = "Metadata/brim_ear_points.txt";
const INPUT_RANGES =
  '<?xml version="1.0" encoding="utf-8"?>\n' +
  '<objects><object id="1"><range min_z="0.3" max_z="0.6">' +
  '<option opt_key="layer_height">0.2</option>' +
  '<option opt_key="outer_wall_speed">35</option>' +
  "</range></object></objects>";
const SAVED_RANGES =
  '<?xml version="1.0" encoding="utf-8"?>\n' +
  "<objects>\n" +
  ' <object id="1">\n' +
  '  <range min_z="0.29999999999999999" max_z="0.59999999999999998">\n' +
  '   <option opt_key="layer_height">0.2</option>\n' +
  '   <option opt_key="outer_wall_speed">35</option>\n' +
  "  </range>\n" +
  " </object>\n" +
  "</objects>";
const SAVED_BRIM = "brim_points_format_version=0\nobject_id=1|-5.000000 -5.000000 -7.500000 5.000000\n";

function layerRangesBrimFixture(): Buffer {
  const archive = unzipSync(readFileSync(new URL(`../../${PAINTED}`, import.meta.url)));
  archive[RANGES] = strToU8(INPUT_RANGES);
  return Buffer.from(zipSync(archive));
}

test("Save Project round-trips layer config ranges and brim ear points like OrcaSlicer", async ({
  page,
  context,
}, info) => {
  test.setTimeout(600_000);
  const probe = presetSelectProbe();
  if (probe === null) throw new Error("Requires the OrcaSlicer preset-select probe");
  const opened = info.outputPath("opened", "Brackets.3mf");
  mkdirSync(resolve(opened, ".."), { recursive: true });
  writeFileSync(opened, layerRangesBrimFixture());
  const { full_fff_config: config } = nativeSelection(probe, `${info.outputPath("native-opened")}/`, opened, [
    "Creality",
  ]);
  await installPrinters(page, "All Creality models");
  await openProject(page, opened);

  const downloaded = info.outputPath("Brackets.3mf");
  await downloadProject(page, "Save Project as…", downloaded);
  const archive = unzipSync(readFileSync(downloaded));
  expect(strFromU8(archive[RANGES])).toBe(SAVED_RANGES);
  expect(strFromU8(archive[BRIM])).toBe(SAVED_BRIM);
  const names = Object.keys(archive);
  const rangesAt = names.indexOf(RANGES);
  expect(rangesAt).toBeGreaterThan(names.indexOf("3D/Objects/overhang.stl_1.model"));
  expect(names.indexOf(BRIM)).toBe(rangesAt + 1);
  expect(names.indexOf(projectConfig)).toBeGreaterThan(rangesAt + 1);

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
  const capture = info.outputPath("browser.gcode");
  await sliceAndExport(reopened, capture);
  expectNativeSlice(capture, downloaded);
  await reopened.close();
});
