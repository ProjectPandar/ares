import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect } from "@playwright/test";
import { strFromU8, unzipSync } from "fflate";
import { test } from "./failureDiagnostics";
import { downloadProjectFile } from "./projectDownload";
import { openProject } from "./saveProjectSupport";

const fixture = fileURLToPath(new URL("../../tests/parity/saved-texture-displacement/tex-ref.3mf", import.meta.url));

test("Save Project keeps texture displacement paint, layers, JSON and PNG", async ({ page }, info) => {
  const saved = info.outputPath("saved.3mf");
  await openProject(page, fixture);
  await downloadProjectFile(page, saved);
  const archive = unzipSync(readFileSync(saved));
  const jsonNames = Object.keys(archive).filter((name) => /^Metadata\/texture_displacement\/\d+\.json$/.test(name));
  const pngNames = Object.keys(archive).filter((name) => /^Metadata\/texture_displacement\/\d+_\d+\.png$/.test(name));
  expect(jsonNames).toHaveLength(1);
  expect(pngNames).toHaveLength(1);
  const id = /\/(\d+)\.json$/.exec(jsonNames[0])![1];
  const input = unzipSync(readFileSync(fixture));
  const inputJsonName = Object.keys(input).find((name) => /^Metadata\/texture_displacement\/\d+\.json$/.test(name))!;
  const inputPngName = Object.keys(input).find((name) => /^Metadata\/texture_displacement\/\d+_\d+\.png$/.test(name))!;
  expect(Buffer.from(archive[pngNames[0]!])).toEqual(Buffer.from(input[inputPngName!]!));
  const savedJson = JSON.parse(strFromU8(archive[jsonNames[0]!])) as { layers: { path_in_3mf: string }[] };
  const inputJson = JSON.parse(strFromU8(input[inputJsonName!])) as { layers: { path_in_3mf: string }[] };
  savedJson.layers[0]!.path_in_3mf = inputJson.layers[0]!.path_in_3mf;
  expect(savedJson).toEqual(inputJson);
  expect(strFromU8(archive["Metadata/model_settings.config"])).toContain(
    `key="texture_displacement" value="Metadata/texture_displacement/${id}.json"`,
  );
  expect(
    Object.entries(archive)
      .filter(([name]) => name.startsWith("3D/Objects/"))
      .map(([, bytes]) => strFromU8(bytes))
      .join(""),
  ).toContain('paint_texture_0="4"');
});
