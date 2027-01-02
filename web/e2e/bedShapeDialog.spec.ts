// Bed Shape dialog (`BedShapeDialog.cpp`, `2DBed.cpp`) opened from Printer settings "Set...".
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { FIRST_RUN_CONFIG, test } from "./failureDiagnostics";
import { project, saveProject } from "./mixedFilamentProject";
import { heldReplies, holdReplies, installReplyHold, releaseReplies } from "./replyHold";
import { importPresets } from "./importPresets";

test.use({ firstRunConfig: false });

const root = fileURLToPath(new URL("../../", import.meta.url));
const artifacts = `${root}target/web-e2e/bed-shape-dialog/`;

async function developerConfig(page: Page) {
  await page.addInitScript(
    (config) => {
      if (localStorage.getItem("ares.config") === null) localStorage.setItem("ares.config", JSON.stringify(config));
    },
    {
      ...FIRST_RUN_CONFIG,
      mode: "advanced",
      installedPrinters: {
        BBL: { "Bambu Lab P1S": ["0.4"], "Bambu Lab X1 Carbon": ["0.4"] },
        Custom: { "Generic Klipper Printer": ["0.2", "0.4"] },
      },
      developerMode: true,
    },
  );
}

async function openFixture(page: Page, path: string) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(path);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await page.getByRole("button", { name: "Printer preset", exact: true }).click();
  await page.getByRole("option", { name: "Bambu Lab P1S", exact: true }).click();
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });
}

async function openBed(page: Page) {
  const settings = page.getByRole("dialog", { name: "Printer settings", exact: true });
  if ((await settings.count()) === 0) {
    await page.getByRole("button", { name: "Edit printer settings", exact: true }).click();
  }
  await expect(settings).toBeVisible();
  await settings.getByRole("button", { name: "Set...", exact: true }).click();
  const bed = page.getByRole("dialog", { name: "Bed Shape", exact: true });
  await expect(bed).toBeVisible();
  return { settings, bed };
}

const bedPolygon = async (page: Page) => {
  const raw = await page.getByTestId("viewport").first().getAttribute("data-bed");
  return raw ? (JSON.parse(raw) as { polygon: [number, number][] }).polygon : null;
};

async function storedKeys(page: Page) {
  return page.evaluate(async () => {
    const db = await new Promise<IDBDatabase>((resolve, reject) => {
      const request = indexedDB.open("ares-bed-files", 1);
      request.onsuccess = () => resolve(request.result);
      request.onerror = () => reject(request.error);
    });
    const tx = db.transaction("files", "readonly");
    const request = tx.objectStore("files").getAllKeys();
    const keys = await new Promise<string[]>((resolve, reject) => {
      request.onsuccess = () => resolve(request.result as string[]);
      request.onerror = () => reject(request.error);
    });
    db.close();
    return keys;
  });
}

function asciiStl(name: string, triangles: number[][][]) {
  let out = `solid ${name}\n`;
  for (const triangle of triangles) {
    out += "facet normal 0 0 1\nouter loop\n";
    for (const point of triangle) out += `vertex ${point[0]} ${point[1]} ${point[2]}\n`;
    out += "endloop\nendfacet\n";
  }
  return `${out}endsolid ${name}\n`;
}

function cube(x0: number, y0: number, size: number, height: number) {
  const p = (x: number, y: number, z: number) => [x0 + x * size, y0 + y * size, z * height];
  const tris: number[][][] = [];
  const quad = (a: number[], b: number[], c: number[], d: number[]) => {
    tris.push([a, b, c], [a, c, d]);
  };
  quad(p(0, 0, 0), p(0, 1, 0), p(1, 1, 0), p(1, 0, 0));
  quad(p(0, 0, 1), p(1, 0, 1), p(1, 1, 1), p(0, 1, 1));
  quad(p(0, 0, 0), p(1, 0, 0), p(1, 0, 1), p(0, 0, 1));
  quad(p(1, 0, 0), p(1, 1, 0), p(1, 1, 1), p(1, 0, 1));
  quad(p(1, 1, 0), p(0, 1, 0), p(0, 1, 1), p(1, 1, 1));
  quad(p(0, 1, 0), p(0, 0, 0), p(0, 0, 1), p(0, 1, 1));
  return tris;
}

function writeFixtures() {
  const dir = `${artifacts}files/`;
  mkdirSync(dir, { recursive: true });
  writeFileSync(`${dir}cube.stl`, asciiStl("cube", cube(0, 0, 10, 5)));
  writeFileSync(`${dir}malformed.stl`, asciiStl("bad", []));
  writeFileSync(
    `${dir}vertical.stl`,
    asciiStl("vertical_double", [
      [
        [0, 0, 0],
        [0, 0, 10],
        [0, 10, 0],
      ],
      [
        [0, 0, 0],
        [0, 10, 0],
        [0, 0, 10],
      ],
    ]),
  );
  writeFileSync(`${dir}disjoint.stl`, asciiStl("disjoint", [...cube(0, 0, 10, 5), ...cube(30, 0, 10, 5)]));
  writeFileSync(`${dir}not-stl.obj`, asciiStl("cube", cube(0, 0, 10, 5)));
  writeFileSync(`${dir}logo.png`, new Uint8Array([137, 80, 78, 71, 13, 10, 26, 10]));
  writeFileSync(`${dir}logo.svg`, '<svg xmlns="http://www.w3.org/2000/svg"/>');
  writeFileSync(`${dir}bad.jpg`, new Uint8Array([255, 216, 255]));
  writeFileSync(`${dir}bed.stl`, asciiStl("cube", cube(0, 0, 10, 5)));
  writeFileSync(
    `${dir}missing-printer.json`,
    JSON.stringify({
      from: "User",
      name: "Missing Bed Files",
      printer_settings_id: "Missing Bed Files",
      inherits: "Bambu Lab P1S 0.4 nozzle",
      bed_custom_texture: "missing/logo.png",
      bed_custom_model: "missing/bed.stl",
      version: "2.5.5.0",
    }),
  );
  return dir;
}

test("Bed Shape rectangle, circle and custom pages follow core validation", async ({ page }) => {
  mkdirSync(artifacts, { recursive: true });
  const files = writeFixtures();
  await developerConfig(page);
  await openFixture(
    page,
    project(`${artifacts}pages.3mf`, () => {}),
  );
  let { settings, bed } = await openBed(page);
  await expect(bed.getByLabel("Size X")).toHaveValue("256");
  await expect(bed.getByLabel("Size Y")).toHaveValue("256");
  await expect(bed.getByLabel("Origin X")).toHaveValue("0");
  await expect(bed.getByRole("img", { name: "Bed preview, 1x1 Grid: 10 mm" })).toBeVisible();

  await bed.getByLabel("Size X").fill("abc");
  await bed.getByLabel("Size X").press("Enter");
  await expect(bed.getByRole("alert")).toHaveText("Invalid numeric.");
  await expect(bed.getByLabel("Size X")).toHaveValue("256");
  await bed.getByLabel("Size X").fill("300000");
  await bed.getByLabel("Size X").press("Enter");
  await expect(bed.getByRole("alert")).toHaveText("Value is out of range.");
  await expect(bed.getByLabel("Size X")).toHaveValue("214700");

  await bed.getByLabel("Shape").selectOption("circle");
  await expect(bed.getByLabel("Diameter")).toHaveValue("200");
  await bed.getByLabel("Diameter").fill("150,5");
  await bed.getByLabel("Diameter").press("Enter");
  await expect(bed.getByLabel("Diameter")).toHaveValue("150.5");
  await bed.getByLabel("Diameter").fill("abc");
  await bed.getByLabel("Diameter").press("Enter");
  await expect(bed.getByRole("alert")).toHaveText("Invalid numeric.");
  await expect(bed.getByLabel("Diameter")).toHaveValue("0");
  await bed.getByLabel("Diameter").fill("12abc");
  await bed.getByLabel("Diameter").press("Enter");
  await expect(bed.getByRole("alert")).toHaveText("Invalid numeric.");
  await expect(bed.getByLabel("Diameter")).toHaveValue("12");
  await bed.getByLabel("Diameter").fill("50%");
  await bed.getByLabel("Diameter").press("Enter");
  await expect(bed.getByRole("alert")).toHaveText("Diameter can’t be a percentage");
  await bed.getByLabel("Diameter").fill("200");
  await bed.getByLabel("Diameter").press("Enter");
  await bed.getByRole("button", { name: "OK", exact: true }).click();
  await expect(bed).toHaveCount(0);
  await expect(settings.getByTestId("printer-edited")).toContainText("1 modified option");
  await expect.poll(async () => (await bedPolygon(page))?.length).toBe(72);
  await settings.locator("header button.close").first().click();
  await expect(settings).toHaveCount(0);

  ({ settings, bed } = await openBed(page));
  await bed.getByLabel("Shape").selectOption("custom");
  await bed.getByLabel("Load shape from STL").setInputFiles(`${files}cube.stl`);
  await expect(bed.getByRole("img", { name: "Bed preview, 1x1 Grid: 10 mm" })).toBeVisible();
  await bed.getByLabel("Load shape from STL").setInputFiles(`${files}not-stl.obj`);
  await expect(bed.getByRole("alert")).toHaveText("Invalid file format.");
  await bed.getByLabel("Load shape from STL").setInputFiles(`${files}malformed.stl`);
  await expect(bed.getByRole("alert")).toHaveText("Error: invalid model");
  await bed.getByLabel("Load shape from STL").setInputFiles(`${files}vertical.stl`);
  await expect(bed.getByRole("alert")).toHaveText("The selected file contains no geometry.");
  await bed.getByLabel("Load shape from STL").setInputFiles(`${files}disjoint.stl`);
  await expect(bed.getByRole("alert")).toHaveText(
    "The selected file contains several disjointed areas. This is not supported.",
  );
  await bed.getByRole("button", { name: "OK", exact: true }).click();
  await expect(bed).toHaveCount(0);
  await expect.poll(async () => (await bedPolygon(page))?.length).toBe(4);
  await expect
    .poll(async () => JSON.stringify(await bedPolygon(page)))
    .not.toBe(
      JSON.stringify([
        [0, 0],
        [256, 0],
        [256, 256],
        [0, 256],
      ]),
    );

  const beforeCancel = await bedPolygon(page);
  ({ bed } = await openBed(page));
  await bed.getByLabel("Shape").selectOption("rectangle");
  await bed.getByLabel("Size X").fill("180");
  await bed.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(bed).toHaveCount(0);
  expect(await bedPolygon(page)).toEqual(beforeCancel);
  ({ bed } = await openBed(page));
  await bed.getByLabel("Shape").selectOption("rectangle");
  await bed.getByLabel("Size X").fill("180");
  await page.keyboard.press("Escape");
  await expect(bed).toHaveCount(0);
  expect(await bedPolygon(page)).toEqual(beforeCancel);

  ({ bed } = await openBed(page));
  await bed.getByLabel("Shape").selectOption("rectangle");
  const previousSize = await bed.getByLabel("Size X").inputValue();
  await bed.getByLabel("Size X").fill("abc");
  await bed.getByRole("button", { name: "OK", exact: true }).click();
  await expect(bed).toBeVisible();
  await expect(bed.getByRole("alert")).toHaveText("Invalid numeric.");
  await expect(bed.getByLabel("Size X")).toHaveValue(previousSize);
  await bed.getByRole("button", { name: "OK", exact: true }).click();
  await expect(bed).toHaveCount(0);
});

test("Bed Shape keeps a field typed while the engine answers", async ({ page }) => {
  mkdirSync(artifacts, { recursive: true });
  await page.addInitScript(installReplyHold, "bedShapeRequest");
  await developerConfig(page);
  await openFixture(
    page,
    project(`${artifacts}typing.3mf`, () => {}),
  );
  const { bed } = await openBed(page);
  await holdReplies(page);
  await bed.getByLabel("Size X").fill("200");
  await bed.getByLabel("Size X").press("Enter");
  await expect.poll(() => heldReplies(page)).toBe(1);
  await bed.getByLabel("Size Y").fill("100");
  await releaseReplies(page);
  await expect(bed.getByLabel("Size X")).toHaveValue("200");
  await expect(bed.getByLabel("Size Y")).toHaveValue("100");
});

test("Bed Shape texture and model values store accepted files and keep missing values red", async ({ page }) => {
  mkdirSync(artifacts, { recursive: true });
  const files = writeFixtures();
  await developerConfig(page);
  await page.addInitScript(() => {
    const original = IDBObjectStore.prototype.get;
    (window as unknown as { bedFileGets: number }).bedFileGets = 0;
    IDBObjectStore.prototype.get = function (...args) {
      if (this.transaction.db.name === "ares-bed-files") {
        (window as unknown as { bedFileGets: number }).bedFileGets += 1;
      }
      return original.apply(this, args);
    };
  });
  await openFixture(
    page,
    project(`${artifacts}files.3mf`, () => {}),
  );
  const { settings, bed } = await openBed(page);
  const textureName = bed.getByTestId("bed-texture-name");
  const modelName = bed.getByTestId("bed-model-name");
  await expect(textureName).toHaveText("None");
  await expect(modelName).toHaveText("None");

  await bed.getByLabel("Load texture").setInputFiles(`${files}logo.png`);
  await expect(textureName).toHaveText("logo.png");
  await expect(textureName).not.toHaveCSS("color", "rgb(225, 71, 71)");
  await expect(textureName).toHaveAttribute("title", /^[0-9a-f]{16}\/logo\.png$/);
  expect(await page.evaluate(() => (window as unknown as { bedFileGets: number }).bedFileGets)).toBe(0);
  const stored = await storedKeys(page);
  const storedLogo = stored.find((key) => /^[0-9a-f]{16}\/logo\.png$/.test(key));
  expect(storedLogo).toBeTruthy();

  await bed.getByLabel("Load texture").setInputFiles(`${files}bad.jpg`);
  await expect(bed.getByRole("alert")).toHaveText("Invalid file format.");
  await expect(textureName).toHaveText("None");
  await expect(bed.getByRole("button", { name: "Remove", exact: true }).first()).toBeDisabled();
  expect((await storedKeys(page)).some((key) => key.endsWith("/bad.jpg"))).toBe(false);

  await bed.getByLabel("Load texture").setInputFiles(`${files}logo.png`);
  await expect(textureName).toHaveText("logo.png");
  const oldTitle = await textureName.getAttribute("title");
  await page.evaluate(() => {
    const proto = IDBObjectStore.prototype as unknown as {
      put: (...args: unknown[]) => IDBRequest;
      bedPut?: (...args: unknown[]) => IDBRequest;
    };
    proto.bedPut = proto.put;
    proto.put = function (this: IDBObjectStore, ...args: unknown[]) {
      const request = proto.bedPut!.apply(this, args);
      const tx = this.transaction;
      setTimeout(() => {
        try {
          tx.abort();
        } catch {
          // already finished
        }
      }, 0);
      return request;
    };
  });
  await bed.getByLabel("Load texture").setInputFiles(`${files}logo.svg`);
  await expect(bed.getByRole("alert")).toContainText(/abort|quota/i);
  await expect(textureName).toHaveText("logo.png");
  await expect(textureName).toHaveAttribute("title", oldTitle!);
  await page.evaluate(() => {
    const proto = IDBObjectStore.prototype as unknown as {
      bedPut?: (...args: unknown[]) => IDBRequest;
    };
    if (proto.bedPut) IDBObjectStore.prototype.put = proto.bedPut as typeof IDBObjectStore.prototype.put;
  });
  await bed.getByLabel("Load texture").setInputFiles(`${files}logo.svg`);
  await expect(textureName).toHaveText("logo.svg");
  await bed.getByRole("button", { name: "Remove", exact: true }).first().click();
  await expect(textureName).toHaveText("None");

  await bed.getByLabel("Load model").setInputFiles(`${files}bed.stl`);
  await expect(modelName).toHaveText("bed.stl");
  await expect(modelName).toHaveAttribute("title", /^[0-9a-f]{16}\/bed\.stl$/);
  await bed.getByRole("button", { name: "Remove", exact: true }).nth(1).click();
  await expect(modelName).toHaveText("None");
  await bed.getByRole("button", { name: "Cancel", exact: true }).click();
  await settings.locator("header button.close").first().click();

  await importPresets(page, `${files}missing-printer.json`);
  await page.getByRole("button", { name: "Printer preset", exact: true }).click();
  await page.getByRole("option", { name: "Missing Bed Files", exact: true }).click();
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });
  const missing = await openBed(page);
  await expect(missing.bed.getByTestId("bed-texture-name")).toHaveText("logo.png");
  await expect(missing.bed.getByTestId("bed-texture-name")).toHaveCSS("color", "rgb(225, 71, 71)");
  await expect(missing.bed.getByTestId("bed-texture-name")).toHaveAttribute("title", "Not found: missing/logo.png");
  await expect(missing.bed.getByTestId("bed-model-name")).toHaveText("bed.stl");
  await expect(missing.bed.getByTestId("bed-model-name")).toHaveCSS("color", "rgb(225, 71, 71)");
  await expect(missing.bed.getByTestId("bed-model-name")).toHaveAttribute("title", "Not found: missing/bed.stl");
  await missing.bed.getByRole("button", { name: "OK", exact: true }).click();
  await expect(missing.bed).toHaveCount(0);
  await expect(missing.settings.getByTestId("printer-edited")).toContainText("0 modified options");
  await missing.settings.locator("header button.close").first().click();
  const saved = await saveProject(page, `${artifacts}missing-saved.3mf`);
  expect(saved.bed_custom_texture).toBe("missing/logo.png");
  expect(saved.bed_custom_model).toBe("missing/bed.stl");
  expect(readFileSync(`${files}logo.png`)).toHaveLength(8);
});

test("Bed Shape preview draws the bed, the origin dot and the background", async ({ page }) => {
  mkdirSync(artifacts, { recursive: true });
  await developerConfig(page);
  await openFixture(
    page,
    project(`${artifacts}preview.3mf`, () => {}),
  );
  const { bed } = await openBed(page);
  for (const [label, value] of [
    ["Size X", "200"],
    ["Size Y", "100"],
    ["Origin X", "50"],
    ["Origin Y", "20"],
  ] as const) {
    await bed.getByLabel(label).fill(value);
    await bed.getByLabel(label).press("Enter");
    await expect(bed.getByLabel(label)).toHaveValue(value);
  }
  const readColors = () =>
    page.evaluate(() => {
      const canvas = document.querySelector("canvas.bed-preview") as HTMLCanvasElement;
      const rect = canvas.getBoundingClientRect();
      const width = Math.max(1, Math.round(rect.width));
      const height = Math.max(1, Math.round(rect.height));
      const ratio = canvas.width / width;
      const border = 10;
      const minX = -50;
      const minY = -20;
      const maxX = 150;
      const maxY = 80;
      const bw = maxX - minX;
      const bh = maxY - minY;
      const cw = width - 2 * border;
      const ch = height - 2 * border;
      const scale = Math.min(cw / bw, ch / bh);
      const shiftX = cw / 2 - ((minX + maxX) / 2) * scale;
      const shiftY = ch / 2 - ((minY + maxY) / 2) * scale;
      const toPixel = ([x, y]: number[]) => [
        Math.round((x * scale + shiftX + border) * ratio),
        Math.round((height - (y * scale + shiftY) - border) * ratio),
      ];
      const context = canvas.getContext("2d")!;
      const pixel = (point: number[]) => {
        const data = context.getImageData(point[0], point[1], 1, 1).data;
        return [data[0], data[1], data[2]];
      };
      const style = getComputedStyle(document.documentElement);
      const color = (name: string, fallback: string) => {
        const probe = document.createElement("span");
        probe.style.color = style.getPropertyValue(name).trim() || fallback;
        document.body.appendChild(probe);
        const rgb = getComputedStyle(probe).color.match(/\d+/g)!.map(Number).slice(0, 3);
        probe.remove();
        return rgb;
      };
      return {
        origin: pixel(toPixel([0, 0])),
        inside: pixel(toPixel([33, 17])),
        outside: pixel(toPixel([-20, -35])),
        bed: color("--bed", "#434545"),
        panel: color("--panel", "#ffffff"),
      };
    });
  await expect.poll(async () => (await readColors()).origin).toEqual([47, 136, 233]);
  const colors = await readColors();
  expect(colors.inside).toEqual(colors.bed);
  expect(colors.outside).toEqual(colors.panel);
});
