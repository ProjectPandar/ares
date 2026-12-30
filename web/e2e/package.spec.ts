import { execFileSync } from "node:child_process";
import { cpSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { basename } from "node:path";
import { fileURLToPath } from "node:url";
import { expect } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { build, preview } from "vite";
import { systemPresetCatalog } from "./systemPresetCatalog";

const web = fileURLToPath(new URL("../", import.meta.url));
const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));
const artifacts = fileURLToPath(new URL("../../target/web-e2e/package/", import.meta.url));
const consumer = `${artifacts}consumer/`;
const installed = `${consumer}node_modules/@ares-slicer/wasm/`;
const fixture = "tests/parity/arachne/default-prisms.3mf";
const resources = process.env.ARES_PARITY_PROFILE_RESOURCES_DIR ?? `${repositoryRoot}OrcaSlicer/resources`;

const PACKED_FILES = [
  "LICENSE",
  "README.md",
  "dist/alignProtocol.d.ts",
  "dist/amsSync.d.ts",
  "dist/ares-gcode-js-runner.LICENSE.txt",
  "dist/ares-gcode-js-runner.wasm",
  "dist/ares_wasm_bg.wasm",
  "dist/clipboardProtocol.d.ts",
  "dist/configDef.d.ts",
  "dist/configMethods.d.ts",
  "dist/centerOfMass.d.ts",
  "dist/cutProtocol.d.ts",
  "dist/dropProtocol.d.ts",
  "dist/extruderSwitch.d.ts",
  "dist/filamentSlots.d.ts",
  "dist/index.d.ts",
  "dist/index.js",
  "dist/layerTicks.d.ts",
  "dist/nozzleCount.d.ts",
  "dist/platerGeometry.d.ts",
  "dist/platerGrouping.d.ts",
  "dist/platerNozzleCount.d.ts",
  "dist/platerObjectConfig.d.ts",
  "dist/platerPaint.d.ts",
  "dist/platerSequences.d.ts",
  "dist/platerSession.d.ts",
  "dist/platerSessionHandle.d.ts",
  "dist/platerSpiralVase.d.ts",
  "dist/platerTicks.d.ts",
  "dist/presetCatalog.d.ts",
  "dist/projectSliceSession.d.ts",
  "dist/protocol.d.ts",
  "dist/publicExports.d.ts",
  "dist/purgeMode.d.ts",
  "dist/slicerOptions.d.ts",
  "dist/toolpaths.d.ts",
  "dist/types.d.ts",
  "dist/typesPresets.d.ts",
  "dist/viewerMethods.d.ts",
  "dist/worker.d.ts",
  "dist/worker.js",
  "dist/workerErrors.d.ts",
  "dist/workerJsRunner.d.ts",
  "dist/workerMessages.d.ts",
  "dist/workerNozzleCount.d.ts",
  "dist/workerProjectOptions.d.ts",
  "dist/workerProjectSession.d.ts",
  "dist/workerPurgeMode.d.ts",
  "dist/workerScene.d.ts",
  "dist/workerSpiralVase.d.ts",
  "package.json",
];

const run = (command: string, args: string[], cwd: string) =>
  execFileSync(command, args, { cwd, encoding: "utf8", stdio: ["ignore", "pipe", "pipe"] });

test("the packed @ares-slicer/wasm tarball works for a third-party consumer", async ({ page }) => {
  test.setTimeout(240_000);
  rmSync(artifacts, { recursive: true, force: true });
  mkdirSync(installed, { recursive: true });

  // bun pm pack (runs prepack: build + LICENSE): exactly the publishable files and registry metadata.
  const tarball = run("bun", ["pm", "pack", "--destination", artifacts, "--quiet"], `${web}packages/ares-wasm-js`)
    .trim()
    .split("\n")
    .pop()!;
  const packedFiles = run("tar", ["-tzf", tarball], artifacts)
    .trim()
    .split("\n")
    .map((entry) => entry.replace(/^package\//, ""))
    .sort();
  expect(packedFiles).toEqual(PACKED_FILES);
  run("tar", ["-xzf", tarball, "--strip-components=1", "-C", installed], artifacts);
  const manifest = JSON.parse(readFileSync(`${installed}package.json`, "utf8"));
  expect(manifest).toMatchObject({
    name: "@ares-slicer/wasm",
    license: "AGPL-3.0-or-later",
    repository: {
      type: "git",
      url: expect.stringContaining("github.com/ProjectPandar/ares"),
      directory: "web/packages/ares-wasm-js",
    },
    publishConfig: { access: "public" },
  });
  expect(manifest.dependencies ?? {}).toEqual({});

  // Type exports: a consumer outside the workspace, under both module resolutions.
  cpSync(`${web}e2e/consumer`, consumer, { recursive: true });
  mkdirSync(`${consumer}public`, { recursive: true });
  writeFileSync(`${consumer}public/system-presets.json`, await systemPresetCatalog());
  for (const resolution of ["bundler", "nodenext"]) {
    try {
      run(`${web}node_modules/.bin/tsc`, ["-p", `tsconfig.${resolution}.json`], consumer);
    } catch (error) {
      throw new Error(`tsc (${resolution}) failed:\n${(error as { stdout: string }).stdout}`, { cause: error });
    }
  }

  // Runtime: the README usage, bundled by Vite from the extracted tarball, slices byte-identically to native.
  await build({ root: consumer, logLevel: "warn", build: { outDir: "dist", target: "es2022" } });
  const port = Number(process.env.ARES_WEB_HELPER_PORT ?? 4245);
  const server = await preview({
    root: consumer,
    logLevel: "warn",
    preview: { host: "127.0.0.1", port, strictPort: true },
  });
  try {
    await page.goto(server.resolvedUrls!.local[0]);
    await page.getByTestId("input").setInputFiles(`${repositoryRoot}${fixture}`);
    const result = page.getByTestId("result");
    await expect(result).not.toBeEmpty({ timeout: 120_000 });
    const browser = JSON.parse((await result.textContent())!);

    run(
      `${repositoryRoot}target/release/ares`,
      ["slice", "--resources-dir", resources, "--plate", "1", "-o", `${artifacts}native.gcode`, fixture],
      repositoryRoot,
    );
    const native = run("sha256sum", [`${artifacts}native.gcode`], artifacts).split(" ")[0];
    writeFileSync(
      `${artifacts}result.json`,
      `${JSON.stringify({ tarball: basename(tarball), files: PACKED_FILES, browser, native }, null, 2)}\n`,
    );
    expect(browser).toEqual({
      objects: 3,
      bytes: readFileSync(`${artifacts}native.gcode`).length,
      sha256: native,
      centerOfMass: {
        count: expect.any(Number),
        kinds: expect.arrayContaining([0, 1]),
        plateMass: expect.any(Number),
      },
    });
    expect(browser.centerOfMass.count).toBeGreaterThan(1);
    expect(browser.centerOfMass.plateMass).toBeGreaterThan(0);
  } finally {
    // PreviewServer.close destroys open sockets; httpServer.close waits on a browser preconnect forever.
    await server.close();
  }
});
