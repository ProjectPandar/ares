import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { expect, type Page } from "@playwright/test";
import type { CloseoutRequest, exerciseHotReloadCloseout } from "./plugin-attachment-page/hotReloadCloseout.js";

interface Fixture {
  artifacts: string;
  consumer: string;
  project: number[];
  scopedOverrides: CloseoutRequest["overrides"]["modeSeven"] & { print_plugin_config_overrides: string };
  declarationJson: string;
}

export async function verifyHotReloadCloseout(page: Page, fixture: Fixture) {
  const { artifacts, consumer, project, scopedOverrides, declarationJson } = fixture;
  const scoped = readFileSync(join(consumer, "prefix-scoped-mode.wasm"));
  const config = JSON.parse(scopedOverrides.print_plugin_config_overrides);
  config[0].cap_config.mode = 8;
  const modeEight = { ...scopedOverrides, print_plugin_config_overrides: JSON.stringify(config) };
  const result = await page.evaluate(
    (request: CloseoutRequest) =>
      (
        window as unknown as {
          exerciseHotReloadCloseout: (request: CloseoutRequest) => ReturnType<typeof exerciseHotReloadCloseout>;
        }
      ).exerciseHotReloadCloseout(request),
    {
      project,
      overrides: {
        modeSeven: scopedOverrides,
        modeEight,
        height: { ...modeEight, layer_height: "0.24" },
        cleared: { ...modeEight, layer_height: "0.24", slicing_pipeline_plugin: [] },
      },
      declarationJson,
      guests: { scoped: Array.from(scoped), trap: Array.from(readFileSync(join(consumer, "hook-fuel.wasm"))) },
    },
  );

  const persist = (label: string, gcode: number[]) => {
    const bytes = Buffer.from(gcode);
    writeFileSync(join(artifacts, `closeout-${label}.gcode`), bytes);
    return createHash("sha256").update(bytes).digest("hex");
  };
  const { refs, initial, detached, trapped, viewers, ...slices } = result;
  const evidence = {
    initial,
    detached,
    trapped,
    viewers,
    references: Object.fromEntries(
      Object.entries(refs).map(([key, gcode]) => [key, persist(`reference-${key}`, gcode)]),
    ),
    slices: Object.fromEntries(
      Object.entries(slices).map(([key, { gcode, ...metadata }]) => [
        key,
        { ...metadata, sha256: persist(key, gcode) },
      ]),
    ),
  };
  writeFileSync(join(artifacts, "closeout.json"), `${JSON.stringify(evidence, null, 2)}\n`);

  const revision = initial.pluginRevision;
  expect(revision).toMatch(/^[a-f0-9]{64}$/);
  for (const [name, mode] of [
    ["modeSeven", 7],
    ["modeEight", 8],
    ["height", 8],
  ] as const) {
    const slice = slices[name];
    const expected = Buffer.concat([Buffer.from(`; scoped mode ${mode}\n`), Buffer.from(refs[name])]);
    expect(slice).toMatchObject({ pluginRevision: revision, pristineExport: "built" });
    expect(Buffer.from(slice.gcode).equals(expected), `${name} must prefix only the resolved mode`).toBe(true);
  }
  expect(viewers.editedViewer.layerZs).not.toEqual(viewers.modeEightLayerZs);
  expect(trapped).toContain("WASM plugin fuel exhausted");
  expect(viewers.beforeTrap.count).toBeGreaterThan(0);
  expect(viewers.beforeTrap).not.toEqual(viewers.uneditedHeightLines);
  expect(viewers.afterTrap).toEqual(viewers.beforeTrap);

  expect(detached.pluginRevision).toBeNull();
  expect(slices.restored).toMatchObject({ pluginRevision: null, pristineExport: "built" });
  expect(slices.unselected).toMatchObject({ pluginRevision: revision, pristineExport: "reused" });
  expect(slices.compatibleDetach).toMatchObject({ pluginRevision: null, pristineExport: "reused" });
  for (const name of ["restored", "unselected", "compatibleDetach"] as const) {
    expect(Buffer.from(slices[name].gcode).equals(Buffer.from(refs.unattached)), name).toBe(true);
  }
  for (const key of ["ids", "layerZs", "positions"] as const)
    expect(viewers.pristineViewer[key].count).toBeGreaterThan(0);
  expect(viewers.restoredViewer).toEqual(viewers.pristineViewer);
  expect(viewers.restoredLines).toEqual(viewers.pristineLines);
  expect(viewers.compatibleViewer).toEqual(viewers.pristineViewer);
}
