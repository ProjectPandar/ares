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
const CUT = "Metadata/cut_information.xml";
const INPUT_CUT =
  '<?xml version="1.0" encoding="utf-8"?>\n' +
  "<objects>\n" +
  ' <object id="1">\n' +
  '  <cut_id id="35" check_sum="3" connectors_cnt="4"/>\n' +
  "  <connectors>\n" +
  '   <connector volume_id="0" type="1" r_tolerance="0.25" h_tolerance="0.5"/>\n' +
  "  </connectors>\n" +
  " </object>\n" +
  "</objects>";
const SAVED_CUT = INPUT_CUT;

function cutFamilyFixture(): Buffer {
  const archive = unzipSync(readFileSync(new URL(`../../${PAINTED}`, import.meta.url)));
  archive[CUT] = strToU8(INPUT_CUT);
  return Buffer.from(zipSync(archive));
}

test("Save Project retains active damaged cut information and slices like OrcaSlicer", async ({
  page,
  context,
}, info) => {
  test.setTimeout(600_000);
  const probe = presetSelectProbe();
  if (probe === null) throw new Error("Requires the OrcaSlicer preset-select probe");
  const opened = info.outputPath("opened", "Brackets.3mf");
  mkdirSync(resolve(opened, ".."), { recursive: true });
  writeFileSync(opened, cutFamilyFixture());
  const { full_fff_config: config } = nativeSelection(probe, `${info.outputPath("native-opened")}/`, opened, [
    "Creality",
  ]);
  await installPrinters(page, "All Creality models");
  await openProject(page, opened);

  const downloaded = info.outputPath("Brackets.3mf");
  await downloadProject(page, "Save Project as…", downloaded);
  const archive = unzipSync(readFileSync(downloaded));
  expect(strFromU8(archive[CUT])).toBe(SAVED_CUT);
  const names = Object.keys(archive);
  const settingsAt = names.indexOf("Metadata/model_settings.config");
  expect(names.indexOf(CUT)).toBe(settingsAt + 1);
  expect(names.indexOf("Metadata/slice_info.config")).toBe(settingsAt + 2);

  const reference = info.outputPath("reference", "Brackets.3mf");
  mkdirSync(resolve(reference, ".."), { recursive: true });
  const referenceArchive = unzipSync(readFileSync(opened));
  referenceArchive[projectConfig] = strToU8(config);
  writeFileSync(reference, zipSync(referenceArchive));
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
