import { readFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { expect } from "@playwright/test";
import { build, preview } from "vite";
import type { syncAms, syncHubAms } from "./ams-sync-page/main";
import { test } from "./failureDiagnostics";
import { observeAms, save } from "./hubAmsOracle";
import { presetSelectProbe } from "./presetSelectOracle";

const root = fileURLToPath(new URL("./ams-sync-page/", import.meta.url));
const fixture = JSON.parse(readFileSync(join(root, "fixture.json"), "utf8"));

function observe(binary: string, cwd: string, request: Record<string, unknown>) {
  for (const vendor of fixture.catalog.vendors) {
    const system = join(cwd, "data", "system");
    save(join(system, vendor.id + ".json"), vendor.index);
    for (const [file, preset] of Object.entries(vendor.files)) save(join(system, vendor.id, file), preset);
  }
  return observeAms(binary, cwd, request);
}

test("catalog worker synchronizes mapped materials and colour-only trays like OrcaSlicer", async ({ page }, info) => {
  const binary = presetSelectProbe();
  const outDir = info.outputPath("page");
  await build({
    root,
    logLevel: "warn",
    build: { outDir, target: "es2022", chunkSizeWarningLimit: 16_000 },
  });
  const server = await preview({
    root,
    logLevel: "warn",
    build: { outDir },
    preview: { host: "127.0.0.1", port: 0, strictPort: true },
  });
  try {
    await page.goto(server.resolvedUrls!.local[0]);
    const run = (request: Parameters<typeof syncAms>[0]["request"]) =>
      page.evaluate((input) => (window as Window & { syncAms?: typeof syncAms }).syncAms!(input), {
        catalog: fixture.catalog,
        request,
      });
    const runHub = (project: Parameters<typeof syncHubAms>[0]["project"]) =>
      page.evaluate((input) => (window as Window & { syncHubAms?: typeof syncHubAms }).syncHubAms!(input), {
        catalog: fixture.catalog,
        printer: {
          materials: {
            ams_units: [
              {
                unit_id: "0",
                toolhead: "R",
                trays: [
                  {
                    tray_id: "0",
                    type: "PLA",
                    color: "ABFECD",
                    multi_color: ["ABFECD"],
                    filament_id: "PLA",
                    exists: true,
                  },
                ],
              },
            ],
            external_spools: [],
          },
        },
        project,
      });
    const { trays, ...initial } = fixture.request;
    const project = { ...initial, mode: { kind: "overwrite" } };
    const native =
      binary &&
      observe(binary, info.outputPath("hub"), {
        ...project,
        trays: {
          "65536": {
            ...trays[2],
            ams_id: "0",
            tray_name: "A1",
            filament_colour_type: "0",
            filament_multi_colour: ["#ABFECD"],
          },
        },
      });
    const hub = await runHub(project);
    save(info.outputPath("hub", "browser.json"), hub);
    if (native) {
      expect(hub.state.filaments).toEqual(native.state.filaments);
      expect(hub.state.filament_colour).toEqual(native.state.filament_colour);
      expect(hub.state.filament_multi_colour).toEqual(native.state.filament_multi_colour);
      expect(hub.state.filament_colour_type).toEqual(native.state.filament_colour_type);
      expect(hub.extruder_tray_keys).toEqual(native.extruder_tray_keys);
    }
    for (const mode of fixture.modes) {
      const request = { ...fixture.request, mode };
      const browser = await run(request);
      save(info.outputPath(mode.kind, "browser.json"), browser);
      if (binary) {
        const { before_install, after_install, notices, loaded_state, colour_witness, ...result } = observe(
          binary,
          info.outputPath(mode.kind),
          request,
        );
        expect(loaded_state).toBeDefined();
        expect(colour_witness).toEqual([]);
        const system = before_install.system_visibility;
        const compared: Record<string, unknown> = { ...browser };
        delete compared.flush_recalculation_slots;
        expect(compared).toEqual({
          ...result,
          notices: notices.map(({ tray_key, code }: { tray_key: number; code: string }) => ({
            tray_key,
            code,
          })),
          system_filaments_to_install:
            mode.kind === "mapped"
              ? [...new Set(result.state.filaments.filter((name: string) => Object.hasOwn(system, name)))].sort()
              : [],
        });
        const visibility = { ...system };
        const installed = new Set(before_install.installed_filaments);
        for (const name of browser.system_filaments_to_install) {
          installed.add(name);
          visibility[name] = true;
        }
        expect({
          installed_filaments: [...installed].sort(),
          system_visibility: visibility,
        }).toEqual(after_install);
      }
    }
    const invalid = {
      ...fixture.request,
      mode: fixture.modes[0],
      trays: { "2147483648": fixture.request.trays[2] },
    };
    await expect(run(invalid)).rejects.toThrow(/invalid.*AMS/i);
  } finally {
    await server.close();
  }
});
