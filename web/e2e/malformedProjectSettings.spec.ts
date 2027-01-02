import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect } from "@playwright/test";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";
import { test } from "./failureDiagnostics";

test("loadScene exposes the option default and keeps later saved-project settings", async ({ page }) => {
  const fixture = new URL("../../tests/parity/orca_cli_ender3.3mf", import.meta.url);
  const archive = unzipSync(readFileSync(fixture));
  const member = "Metadata/project_settings.config";
  const config = JSON.parse(strFromU8(archive[member]));
  config.upward_compatible_machine = ["ok", 1];
  config.wall_loops = "7";
  archive[member] = strToU8(JSON.stringify(config));
  const inputBytes = Buffer.from(zipSync(archive));

  const origin = "http://slicer.test";
  const pkg = new URL("../packages/ares-wasm-js/src/wasm/", import.meta.url);
  await page.route(`${origin}/`, (route) => route.fulfill({ contentType: "text/html", body: "<!doctype html>" }));
  for (const [name, contentType] of [
    ["ares_wasm.js", "text/javascript"],
    ["ares_wasm_bg.wasm", "application/wasm"],
  ]) {
    const path = fileURLToPath(new URL(name, pkg));
    await page.route(`${origin}/${name}`, (route) => route.fulfill({ path, contentType }));
  }
  await page.route(`${origin}/input.3mf`, (route) =>
    route.fulfill({ contentType: "application/octet-stream", body: inputBytes }),
  );
  await page.goto(origin);

  const { settings, substitutedSettings } = await page.evaluate(async (modulePath) => {
    const wasm: typeof import("../packages/ares-wasm-js/src/wasm/ares_wasm") = await import(modulePath);
    await wasm.default({ module_or_path: "/ares_wasm_bg.wasm" });
    const input = await fetch("/input.3mf").then((response) => response.arrayBuffer());
    const scene = wasm.loadScene(new Uint8Array(input), "input.3mf");
    try {
      return JSON.parse(scene.metadata);
    } finally {
      scene.free();
    }
  }, "/ares_wasm.js");
  expect(settings.printer.upward_compatible_machine).toEqual([]);
  expect(settings.process.wall_loops).toBe("7");
  expect(substitutedSettings, "public loadScene should report the replaced setting details").toContainEqual({
    key: "upward_compatible_machine",
    oldValue: '["ok",1]',
    newValue: "",
  });
});
