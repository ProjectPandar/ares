import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { expect, test } from "@playwright/test";
import { build, preview } from "vite";

const root = fileURLToPath(new URL("../../", import.meta.url));
const consumer = join(root, "web/e2e/plugin-attachment-page");
const fixture = join(root, "tests/parity/mesh-edge-pairing/cube-control.3mf");
const uuid = "1c53a7e0-7ccf-4f59-9f05-3ee741486b16";
const capability = "append-comment";
const scopedOverrides = {
  plugins: JSON.stringify(`Comment Tools;${uuid};${capability}`),
  slicing_pipeline_plugin: [capability],
  print_plugin_config_overrides: JSON.stringify([
    {
      plugin_key: uuid,
      capability,
      capability_type: "slicing-pipeline",
      plugin_version: "1.0.0",
      cap_config: { mode: 7 },
    },
  ]),
};
const declarationJson = JSON.stringify({
  reference: { name: "Comment Tools", uuid, capability },
  version: "1.0.0",
  options: [
    {
      key: "enabled",
      label: "Enabled",
      tooltip: "",
      scope: "filament",
      kind: { type: "boolean", default: true },
    },
    {
      key: "mode",
      label: "Mode",
      tooltip: "",
      scope: "print",
      kind: { type: "integer", default: 2, range: { min: 1, max: 8 } },
    },
    {
      key: "mode",
      label: "Mode",
      tooltip: "",
      scope: "printer",
      kind: { type: "text", default: "fast" },
    },
  ],
});

test("a scoped WASM plugin edits the same G-code through the CLI and browser worker", async ({ page }, testInfo) => {
  const artifacts = testInfo.outputPath("plugin-attachment");
  mkdirSync(artifacts, { recursive: true });
  // Compiled from crates/ares-plugin-host/tests/fixtures/append_scoped_comment.wat.
  const guest = join(consumer, "append_scoped_comment.wasm");
  const declaration = join(artifacts, "declaration.json");
  writeFileSync(declaration, declarationJson);
  const nativeSlice = (name: string, attach: boolean) => {
    const output = join(artifacts, `${name}.gcode`);
    execFileSync(join(root, "target/release/ares"), [
      "slice",
      "--resources-dir",
      artifacts,
      "--plate",
      "1",
      "--overrides",
      JSON.stringify(scopedOverrides),
      "-o",
      output,
      fixture,
      ...(attach ? ["--ares-wasm-plugin", guest, "--ares-plugin-declaration", declaration] : []),
    ]);
    return readFileSync(output);
  };
  const nativeUnattached = nativeSlice("cli-unattached", false);
  const nativeAttached = nativeSlice("cli-attached", true);
  const expected = Buffer.concat([nativeUnattached, Buffer.from("\n; scoped options received\n")]);
  expect(nativeAttached.equals(expected), "CLI appended the scoped comment").toBe(true);

  const buildOptions = {
    outDir: join(artifacts, "page"),
    target: "es2022",
    emptyOutDir: true,
  };
  await build({ root: consumer, logLevel: "warn", build: buildOptions });
  const server = await preview({
    root: consumer,
    logLevel: "warn",
    build: buildOptions,
    preview: { host: "127.0.0.1", port: 0 },
  });
  try {
    await page.goto(server.resolvedUrls!.local[0]);
    await expect(page.getByTestId("ready")).toHaveText("ready");
    const browserSlice = async (name: string, wasm?: number[]) => {
      const output = await page.evaluate(
        ({ project, overrides, plugin }) =>
          (
            window as unknown as {
              sliceWithGuest: (
                project: number[],
                overrides: Record<string, string | string[]>,
                plugin?: { wasm: number[]; declarationJson: string },
              ) => Promise<number[]>;
            }
          ).sliceWithGuest(project, overrides, plugin),
        {
          project: Array.from(readFileSync(fixture)),
          overrides: scopedOverrides,
          plugin: wasm && { wasm, declarationJson },
        },
      );
      const bytes = Buffer.from(output);
      writeFileSync(join(artifacts, `${name}.gcode`), bytes);
      return bytes;
    };
    const browserUnattached = await browserSlice("browser-unattached");
    expect(browserUnattached.equals(nativeUnattached), "unattached CLI and browser bytes match").toBe(true);
    const browserAttached = await browserSlice("browser-attached", Array.from(readFileSync(guest)));
    const sha256 = (bytes: Buffer) => createHash("sha256").update(bytes).digest("hex");
    writeFileSync(
      join(artifacts, "sha256.json"),
      JSON.stringify({
        nativeUnattached: sha256(nativeUnattached),
        nativeAttached: sha256(nativeAttached),
        browserUnattached: sha256(browserUnattached),
        browserAttached: sha256(browserAttached),
      }),
    );
    expect(browserAttached.equals(nativeAttached), "attached CLI and browser bytes match").toBe(true);
  } finally {
    await server.close();
  }
});
