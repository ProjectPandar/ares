import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { expect, type Page, test as base } from "@playwright/test";
import { build, preview } from "vite";
import { verifyHotReloadCloseout } from "./pluginHotReloadCloseout.js";

const root = fileURLToPath(new URL("../../", import.meta.url));
const consumer = join(root, "web/e2e/plugin-attachment-page");
const fixture = join(root, "tests/parity/mesh-edge-pairing/cube-control.3mf");
const project = Array.from(readFileSync(fixture));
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
// Compiled from crates/ares-plugin-host/tests/fixtures/append_scoped_comment.wat.
const appendGuest = "append_scoped_comment";

const test = base.extend<{ consumer: { page: Page; artifacts: string } }>({
  consumer: async ({ page }, use, testInfo) => {
    const artifacts = testInfo.outputPath("plugin-attachment");
    mkdirSync(artifacts, { recursive: true });
    writeFileSync(join(artifacts, "declaration.json"), declarationJson);
    const buildOptions = { outDir: join(artifacts, "page"), target: "es2022", emptyOutDir: true };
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
      await use({ page, artifacts });
    } finally {
      await server.close();
    }
  },
});

function nativeSlice(artifacts: string, name: string, guest?: string, jsSource?: string) {
  const output = join(artifacts, `${name}.gcode`);
  const result = spawnSync(
    join(root, "target/release/ares"),
    [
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
      ...(guest
        ? [
            "--ares-wasm-plugin",
            join(consumer, `${guest}.wasm`),
            "--ares-plugin-declaration",
            join(artifacts, "declaration.json"),
          ]
        : []),
      ...(jsSource
        ? ["--ares-js-plugin", jsSource, "--ares-plugin-declaration", join(artifacts, "declaration.json")]
        : []),
    ],
    { encoding: "utf-8" },
  );
  if (result.error) throw result.error;
  writeFileSync(join(artifacts, `${name}.stderr`), result.stderr);
  return { output, status: result.status, stderr: result.stderr };
}

function nativeBytes(artifacts: string, name: string, guest?: string) {
  const result = nativeSlice(artifacts, name, guest);
  expect(result.status, result.stderr).toBe(0);
  return readFileSync(result.output);
}

type BrowserSliceOptions = { guest?: string; withCatalog?: boolean; repeat?: number };

async function browserSlice(page: Page, { guest, withCatalog = true, repeat = 1 }: BrowserSliceOptions = {}) {
  return page.evaluate(
    (request) =>
      (
        window as unknown as {
          sliceWithGuest: (
            project: number[],
            overrides: Record<string, string | string[]>,
            plugin: { wasm: number[]; declarationJson: string } | undefined,
            withCatalog: boolean,
            repeat: number,
          ) => Promise<number[][]>;
        }
      ).sliceWithGuest(request.project, request.overrides, request.plugin, request.withCatalog, request.repeat),
    {
      project,
      overrides: scopedOverrides,
      plugin: guest ? { wasm: Array.from(readFileSync(join(consumer, `${guest}.wasm`))), declarationJson } : undefined,
      withCatalog,
      repeat,
    },
  );
}

async function browserBytes(page: Page, artifacts: string, name: string, options?: BrowserSliceOptions) {
  const [output] = await browserSlice(page, options);
  const bytes = Buffer.from(output);
  writeFileSync(join(artifacts, `${name}.gcode`), bytes);
  return bytes;
}

test("a scoped WASM plugin edits the same G-code through the CLI and browser worker", async ({
  consumer: { page: consumerPage, artifacts },
}) => {
  const nativeUnattached = nativeBytes(artifacts, "cli-unattached");
  const nativeAttached = nativeBytes(artifacts, "cli-attached", appendGuest);
  const expected = Buffer.concat([nativeUnattached, Buffer.from("\n; scoped options received\n")]);
  expect(nativeAttached.equals(expected), "CLI appended the scoped comment").toBe(true);

  const browserUnattached = await browserBytes(consumerPage, artifacts, "browser-unattached");
  expect(browserUnattached.equals(nativeUnattached), "unattached CLI and browser bytes match").toBe(true);
  const browserAttached = await browserBytes(consumerPage, artifacts, "browser-attached", {
    guest: appendGuest,
  });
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
});

test("reuses the caller's guest bytes across attached slices without a catalog", async ({
  consumer: { page: consumerPage, artifacts },
}) => {
  const original = nativeBytes(artifacts, "cli-unattached");
  const expected = nativeBytes(artifacts, "cli-attached", appendGuest);
  const outputs = await browserSlice(consumerPage, {
    guest: appendGuest,
    withCatalog: false,
    repeat: 2,
  });
  for (const [index, output] of outputs.entries()) {
    const bytes = Buffer.from(output);
    writeFileSync(join(artifacts, `browser-attached-${index}.gcode`), bytes);
    expect.soft(bytes.equals(expected), `attached slice ${index + 1}`).toBe(true);
  }
  const after = await browserBytes(consumerPage, artifacts, "browser-unattached-after", {
    withCatalog: false,
  });
  expect(after.equals(original), "unattached slice after attached slices").toBe(true);
});

function browserJsSlice(page: Page, source: string, declaration: string) {
  return page.evaluate(
    (request) =>
      (
        window as unknown as {
          sliceWithJsGuest: (
            project: number[],
            overrides: Record<string, string | string[]>,
            plugin: { source: string; declarationJson: string },
          ) => Promise<number[]>;
        }
      ).sliceWithJsGuest(request.project, request.overrides, request.plugin),
    { project, overrides: scopedOverrides, plugin: { source, declarationJson: declaration } },
  );
}

const jsEdit = `function gcodePostProcess(gcode, options) {
  if (options.print.mode !== 7n || options.print.max !== 9223372036854775807n ||
      options.printer.mode !== "fast" || options.filament.enabled !== true) throw Error("options");
  if (typeof Date !== "undefined" || typeof Math.random !== "undefined" ||
      typeof SharedArrayBuffer !== "undefined") throw Error("ambient state");
  const comment = "\\n; JS scoped options received\\n";
  const replacement = new Uint8Array(gcode.byteLength + comment.length);
  replacement.set(gcode);
  for (let i = 0; i < comment.length; i++) replacement[gcode.byteLength + i] = comment.charCodeAt(i);
  return replacement;
}`;
const jsDeclaration = declarationJson.replace(
  /\]\}$/,
  ',{"key":"max","label":"Max","tooltip":"","scope":"print","kind":{"type":"integer","default":9223372036854775807}}]}',
);

test("a JavaScript hook edits the same G-code through the CLI and browser worker", async ({
  consumer: { page, artifacts },
}) => {
  const original = nativeBytes(artifacts, "cli-unattached");
  const unattached = await browserBytes(page, artifacts, "browser-unattached");
  expect(unattached.equals(original), "unattached CLI and browser bytes match").toBe(true);
  const expected = Buffer.concat([original, Buffer.from("\n; JS scoped options received\n")]);
  const source = join(artifacts, "hook.js");
  writeFileSync(source, jsEdit);
  writeFileSync(join(artifacts, "declaration.json"), jsDeclaration);
  const native = nativeSlice(artifacts, "cli-js", undefined, source);
  expect.soft(native.status, native.stderr).toBe(0);
  if (existsSync(native.output)) expect.soft(readFileSync(native.output).equals(expected)).toBe(true);
  const browser = Buffer.from(await browserJsSlice(page, jsEdit, jsDeclaration));
  writeFileSync(join(artifacts, "browser-js.gcode"), browser);
  expect(browser.equals(expected), "the browser appended the scoped comment").toBe(true);
});

for (const [scenario, source, diagnostic] of [
  ["setup fuel", "while (true) {}", "WASM plugin fuel exhausted"],
  ["hook fuel", "function gcodePostProcess() { while (true) {} }", "WASM plugin fuel exhausted"],
  ["memory limit", "function gcodePostProcess() { return new Uint8Array(70000000); }", "WASM plugin trapped"],
]) {
  test(`a JavaScript hook rejects ${scenario} without publication and the Worker recovers`, async ({
    consumer: { page, artifacts },
  }) => {
    const path = join(artifacts, "hook.js");
    writeFileSync(path, source);
    writeFileSync(join(artifacts, "declaration.json"), jsDeclaration);
    const native = nativeSlice(artifacts, "cli-failed", undefined, path);
    expect.soft(native.status).not.toBe(0);
    expect.soft(native.stderr).toContain(diagnostic);
    expect.soft(existsSync(native.output)).toBe(false);
    const error = await browserJsSlice(page, source, jsDeclaration).then(
      () => "Browser unexpectedly published a slice",
      (failure: unknown) => String(failure),
    );
    writeFileSync(join(artifacts, "browser-error.txt"), error);
    expect.soft(error).toContain(diagnostic);
    const original = nativeBytes(artifacts, "cli-unattached");
    const expected = Buffer.concat([original, Buffer.from("\n; JS scoped options received\n")]);
    const recovery = Buffer.from(await browserJsSlice(page, jsEdit, jsDeclaration));
    writeFileSync(join(artifacts, "browser-recovery.gcode"), recovery);
    expect(recovery.equals(expected)).toBe(true);
  });
}

test("Worker hot reload captures the revision at slice start and reuses pristine G-code", async ({
  consumer: { page, artifacts },
}) => {
  const guests = {
    first: Array.from(readFileSync(join(consumer, appendGuest + ".wasm"))),
    second: Array.from(readFileSync(join(consumer, "grow-memory.wasm"))),
    trap: Array.from(readFileSync(join(consumer, "hook-fuel.wasm"))),
  };
  const expectedFirst = await browserBytes(page, artifacts, "reference-first", { guest: appendGuest });
  const expectedSecond = await browserBytes(page, artifacts, "reference-second", { guest: "grow-memory" });
  const outcome = await page.evaluate(
    (request) =>
      (
        window as unknown as {
          exerciseHotReload: typeof import("./plugin-attachment-page/main").exerciseHotReload;
        }
      ).exerciseHotReload(request),
    { project, overrides: scopedOverrides, declarationJson, guests },
  );
  function revision(wasm: number[]) {
    const hash = createHash("sha256").update("ares-gcode-attachment-v1");
    for (const bytes of [Buffer.from(wasm), Buffer.from(declarationJson)]) {
      const length = Buffer.alloc(8);
      length.writeBigUInt64BE(BigInt(bytes.length));
      hash.update(length).update(bytes);
    }
    return hash.digest("hex");
  }
  const first = revision(guests.first);
  const second = revision(guests.second);
  expect(outcome.revisions).toEqual([first, second, null]);
  for (const [name, result, expected, pluginRevision, pristineExport] of [
    ["earlier", outcome.earlier, expectedFirst, first, "built"],
    ["later", outcome.later, expectedSecond, second, "reused"],
    ["after-rejection", outcome.afterRejection, expectedSecond, second, "reused"],
    ["recovered", outcome.recovered, expectedFirst, first, "reused"],
    ["unattached", outcome.unattached, Buffer.from(outcome.reference), null, "built"],
  ] as const) {
    const bytes = Buffer.from(result.gcode);
    writeFileSync(join(artifacts, name + ".gcode"), bytes);
    expect.soft(bytes.equals(expected), name).toBe(true);
    expect.soft(result.pluginRevision, name).toBe(pluginRevision);
    expect.soft(result.pristineExport, name).toBe(pristineExport);
  }
  writeFileSync(join(artifacts, "reference-unattached.gcode"), Buffer.from(outcome.reference));
  expect(outcome.rejected).toContain("binary core WASM module");
  expect(outcome.trapped).toContain("WASM plugin fuel exhausted");
  expect(outcome.staleSelection).toContain("not attached");
  expect(outcome.closed).toContain("closed");
});

test("Worker hot reload rebuilds for override changes and restores the unedited viewer", async ({
  consumer: { page, artifacts },
}) => {
  await verifyHotReloadCloseout(page, { artifacts, consumer, project, scopedOverrides, declarationJson });
});

for (const { guest, comment } of [
  { guest: "grow-memory", comment: "\n; grew guest memory\n" },
  { guest: "depth-32", comment: "\n; guest ran\n" },
  { guest: "at-static-limits", comment: "\n; guest ran\n" },
]) {
  test(`preserves CLI parity for ${guest}`, async ({ consumer: { page: consumerPage, artifacts } }) => {
    const original = nativeBytes(artifacts, "cli-unattached");
    const expected = Buffer.concat([original, Buffer.from(comment)]);
    expect(nativeBytes(artifacts, "cli-attached", guest).equals(expected), "CLI output").toBe(true);
    const attached = await browserBytes(consumerPage, artifacts, "browser-attached", { guest });
    expect(attached.equals(expected), "browser output").toBe(true);
  });
}

for (const [guest, message] of [
  ["alloc-fuel", "WASM plugin fuel exhausted"],
  ["hook-fuel", "WASM plugin fuel exhausted"],
  ["bad-result-range", "WASM plugin replacement range is out of bounds"],
  ["depth-33", "WASM plugin call depth limit exceeded"],
  ["excess-slots", "WASM guest function exceeds the slot limit"],
  ["excess-frames", "WASM guest function exceeds the control frame limit"],
]) {
  test(`rejects ${guest} and slices again on the same worker`, async ({
    consumer: { page: consumerPage, artifacts },
  }) => {
    const failed = nativeSlice(artifacts, "cli-rejected", guest);
    expect.soft(failed.status, "CLI failed").not.toBe(0);
    expect.soft(failed.stderr, "CLI failure reason").toContain(message);
    expect.soft(existsSync(failed.output), "CLI published no output").toBe(false);

    const error = await browserSlice(consumerPage, { guest }).then(
      () => "Browser unexpectedly published a slice",
      (failure: unknown) => String(failure),
    );
    writeFileSync(join(artifacts, "browser-error.txt"), error);
    expect.soft(error, "browser failure reason").toContain(message);
    const expected = nativeBytes(artifacts, "cli-recovery", appendGuest);
    const recovery = await browserBytes(consumerPage, artifacts, "browser-recovery", {
      guest: appendGuest,
    });
    expect(recovery.equals(expected), "browser recovered on the same worker").toBe(true);
  });
}
