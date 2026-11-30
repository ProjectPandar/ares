import { execFileSync } from "node:child_process";
import { mkdirSync, readFileSync, realpathSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { expect } from "@playwright/test";
import { build, preview } from "vite";
import type { syncAms } from "./ams-sync-page/main";
import { test } from "./failureDiagnostics";
import { presetSelectProbe } from "./presetSelectOracle";

const root = fileURLToPath(new URL("./ams-sync-page/", import.meta.url));
const fixture = JSON.parse(readFileSync(join(root, "fixture.json"), "utf8"));

function save(path: string, value: unknown) {
  mkdirSync(dirname(path), { recursive: true });
  writeFileSync(path, JSON.stringify(value, null, 2));
}

function observe(binary: string, cwd: string, ams_sync: Record<string, unknown>) {
  const data_directory = join(cwd, "data");
  for (const vendor of fixture.catalog.vendors) {
    save(join(data_directory, "system", vendor.id + ".json"), vendor.index);
    for (const [file, preset] of Object.entries(vendor.files)) {
      save(join(data_directory, "system", vendor.id, file), preset);
    }
  }
  const request = join(cwd, "request.json");
  const output = join(cwd, "native.json");
  save(request, { data_directory, output, ams_sync });
  const env = { LC_ALL: "C", ARES_PRESET_SELECT_REQUEST: request };
  save(join(cwd, "command.json"), {
    binary,
    resolvedBinary: realpathSync(binary),
    cwd,
    env,
  });
  execFileSync(binary, { cwd, env: { ...process.env, ...env }, stdio: "pipe" });
  const observed = JSON.parse(readFileSync(output, "utf8"));
  expect(observed.upstream).toBe("40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19");
  return observed.ams_sync;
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
    for (const mode of fixture.modes) {
      const request = { ...fixture.request, mode };
      const browser = await run(request);
      save(info.outputPath(mode.kind, "browser.json"), browser);
      if (binary) {
        const { before_install, after_install, notices, ...result } = observe(
          binary,
          info.outputPath(mode.kind),
          request,
        );
        const system = before_install.system_visibility;
        expect(browser).toEqual({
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
