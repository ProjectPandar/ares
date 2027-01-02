import { join } from "node:path";
import { fileURLToPath } from "node:url";
import type { PaintedChannels, Scene, SceneVolume } from "@ares-slicer/wasm";
import { expect, type Page } from "@playwright/test";
import { build, preview, type PreviewServer } from "vite";
import { shownTab } from "./shownTab";

const oracleRoot = fileURLToPath(new URL("./plater-session-page", import.meta.url));

export type CoreScene = Omit<Scene, "positions" | "indices"> & {
  positions: number[];
  indices: number[];
};

export interface ProbeVolume {
  id: number;
  name: string;
  type: string;
  matrix: number[];
  vertexCount: number;
  indexCount: number;
  splittable: boolean;
  filament: number | null;
  effectiveFilament: number;
  preciseSeam: SceneVolume["preciseSeam"] | null;
  sourceFile?: string;
  sourceInInches?: boolean;
  sourceInMeters?: boolean;
  isText: boolean;
  isSvg: boolean;
  digest: string;
}

export interface ProbeScene {
  objects: {
    id: number;
    name: string;
    filament: number | null;
    enableSupport: boolean | null;
    options: Record<string, string>;
    usedFilaments: number[];
    painted: PaintedChannels;
    isCut: boolean;
    instances: { id: number[]; printable: boolean; auto_drop: boolean; matrix: number[] }[];
    volumes: ProbeVolume[];
  }[];
  plates: { id: number; origin: number[] | null; locked: boolean | null; instances: number[][] }[];
}

export async function startOracleServer(outDir: string): Promise<{ server: PreviewServer; url: string }> {
  await build({
    root: oracleRoot,
    logLevel: "warn",
    build: { outDir, emptyOutDir: true, target: "es2022", chunkSizeWarningLimit: 16_000 },
  });
  const server = await preview({
    root: oracleRoot,
    logLevel: "warn",
    build: { outDir },
    preview: { host: "127.0.0.1", port: 0 },
  });
  return { server, url: server.resolvedUrls!.local[0] };
}

export async function openOracle(page: Page, url: string) {
  await page.goto(url);
  await expect(page.getByTestId("ready")).toHaveText("ready", { timeout: 60_000 });
}

export const callOracle = <T>(page: Page, method: string, ...args: unknown[]) =>
  page.evaluate(
    ([name, values]) =>
      (window as unknown as { plater: Record<string, (...a: unknown[]) => Promise<unknown>> }).plater[name](...values),
    [method, args] as const,
  ) as Promise<T>;

export async function loadOracle(page: Page, name: string, bytes: Uint8Array) {
  await callOracle(page, "load", Array.from(bytes), name);
}

export async function oracleScene(page: Page) {
  return callOracle<CoreScene>(page, "scene");
}

export async function openApp(page: Page) {
  await page.goto("/?probes=1");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
}

export async function importAppFixture(page: Page, name: string, bytes: Uint8Array) {
  await page.getByTestId("import-input").setInputFiles({
    name,
    mimeType: "application/octet-stream",
    buffer: Buffer.from(bytes),
  });
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
}

export async function uiProbe(page: Page): Promise<ProbeScene> {
  const raw = await shownTab(page).locator(".viewport").getAttribute("data-instances");
  if (!raw) throw new Error("the viewport has no instances probe");
  const parsed = JSON.parse(raw) as { probe?: ProbeScene };
  if (!parsed.probe) throw new Error("the viewport probe is not enabled");
  return parsed.probe;
}

function fnv1a(bytes: Uint8Array, seed = 0x811c9dc5): number {
  let hash = seed;
  for (let index = 0; index < bytes.length; index += 1) hash = Math.imul(hash ^ bytes[index], 0x01000193) >>> 0;
  return hash;
}

function volumeDigest(scene: CoreScene, volume: SceneVolume): string {
  const positions = new Float32Array(
    scene.positions.slice(volume.vertexOffset * 3, (volume.vertexOffset + volume.vertexCount) * 3),
  );
  const indices = new Uint32Array(scene.indices.slice(volume.indexOffset, volume.indexOffset + volume.indexCount));
  const positionHash = fnv1a(new Uint8Array(positions.buffer));
  const indexHash = fnv1a(new Uint8Array(indices.buffer), positionHash);
  return indexHash.toString(16).padStart(8, "0");
}

export function probeFromScene(scene: CoreScene): ProbeScene {
  return {
    objects: scene.objects.map((object) => ({
      id: object.id,
      name: object.name,
      filament: object.filament ?? null,
      enableSupport: object.enableSupport ?? null,
      options: object.options ?? {},
      usedFilaments: [...object.usedFilaments],
      painted: object.painted,
      isCut: object.isCut === true,
      instances: object.instances.map((instance) => ({
        id: [...instance.id],
        printable: instance.printable,
        auto_drop: instance.auto_drop,
        matrix: [...instance.matrix],
      })),
      volumes: object.volumes.map((volume) => ({
        id: volume.id,
        name: volume.name,
        type: volume.type,
        matrix: [...volume.matrix],
        vertexCount: volume.vertexCount,
        indexCount: volume.indexCount,
        splittable: volume.splittable,
        filament: volume.filament ?? null,
        effectiveFilament: volume.effectiveFilament,
        preciseSeam: volume.preciseSeam ?? null,
        isText: volume.isText === true,
        isSvg: volume.isSvg === true,
        digest: volumeDigest(scene, volume),
      })),
    })),
    plates: scene.plates.map((plate) => ({
      id: plate.id,
      origin: plate.origin ? [...plate.origin] : null,
      locked: plate.locked ?? null,
      instances: plate.instances.map((instance) => [...instance]),
    })),
  };
}

const rounded = (value: number) => {
  const result = Math.round(value * 1e9) / 1e9;
  return Object.is(result, -0) ? 0 : result;
};

export function normalizedProbe(probe: ProbeScene) {
  return {
    objects: probe.objects.map((object) => ({
      ...object,
      instances: object.instances.map((instance) => ({
        ...instance,
        id: [...instance.id],
        matrix: instance.matrix.map(rounded),
      })),
      volumes: object.volumes.map((value) => {
        const {
          preciseSeam: _preciseSeam,
          isText: _isText,
          isSvg: _isSvg,
          ...volume
        } = value as typeof value & { preciseSeam?: unknown; isText?: unknown; isSvg?: unknown };
        return { ...volume, matrix: volume.matrix.map(rounded) };
      }),
    })),
    plates: probe.plates.map((plate) => ({
      ...plate,
      origin: plate.origin?.map(rounded) ?? null,
      instances: plate.instances.map((instance) => [...instance]),
    })),
  };
}

export function oracleOutDir(outputDir: string, name: string) {
  return join(outputDir, name);
}
