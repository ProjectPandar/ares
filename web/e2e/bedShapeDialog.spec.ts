// Bed Shape dialog (`BedShapeDialog.cpp`, `2DBed.cpp`) through its public component entry.
import { mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { build, preview } from "vite";
import { test } from "./failureDiagnostics";

const web = fileURLToPath(new URL("../", import.meta.url));
const artifacts = fileURLToPath(new URL("../../target/web-e2e/bed-shape-dialog/", import.meta.url));

async function serve() {
  const root = `${web}e2e/bed-shape-page`;
  await build({
    root,
    logLevel: "warn",
    build: { outDir: `${artifacts}page`, emptyOutDir: true, target: "es2022" },
  });
  return preview({
    root,
    logLevel: "warn",
    build: { outDir: `${artifacts}page` },
    preview: { host: "127.0.0.1", port: 0, strictPort: true },
  });
}

async function openDialog(page: Page, serverUrl: string, query: Record<string, string> = {}) {
  const url = new URL(serverUrl);
  for (const [key, value] of Object.entries(query)) url.searchParams.set(key, value);
  await page.goto(url.href);
  const dialog = page.getByRole("dialog", { name: "Bed Shape", exact: true });
  await expect(dialog).toBeVisible();
  return dialog;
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
  return dir;
}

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

test("Bed Shape rectangle, circle and custom pages follow core validation", async ({ page }) => {
  rmSync(artifacts, { recursive: true, force: true });
  const files = writeFixtures();
  const server = await serve();
  try {
    let dialog = await openDialog(page, server.resolvedUrls!.local[0]);
    await expect(dialog.getByLabel("Size X")).toHaveValue("200");
    await expect(dialog.getByLabel("Size Y")).toHaveValue("200");
    await expect(dialog.getByLabel("Origin X")).toHaveValue("0");
    await expect(dialog.getByRole("img", { name: "Bed preview, 1x1 Grid: 10 mm" })).toBeVisible();

    await dialog.getByLabel("Size X").fill("abc");
    await dialog.getByLabel("Size X").press("Enter");
    await expect(dialog.getByRole("alert")).toHaveText("Invalid numeric.");
    await expect(dialog.getByLabel("Size X")).toHaveValue("200");

    await dialog.getByLabel("Size X").fill("300000");
    await dialog.getByLabel("Size X").press("Enter");
    await expect(dialog.getByRole("alert")).toHaveText("Value is out of range.");
    await expect(dialog.getByLabel("Size X")).toHaveValue("214700");

    await dialog.getByLabel("Shape").selectOption("circle");
    await expect(dialog.getByLabel("Diameter")).toHaveValue("200");
    await dialog.getByLabel("Diameter").fill("150,5");
    await dialog.getByLabel("Diameter").press("Enter");
    await expect(dialog.getByLabel("Diameter")).toHaveValue("150.5");
    await expect(dialog.getByRole("img", { name: "Bed preview, 1x1 Grid: 10 mm" })).toBeVisible();
    await dialog.getByLabel("Diameter").fill("abc");
    await dialog.getByLabel("Diameter").press("Enter");
    await expect(dialog.getByRole("alert")).toHaveText("Invalid numeric.");
    await expect(dialog.getByLabel("Diameter")).toHaveValue("0");
    await dialog.getByLabel("Diameter").fill("12abc");
    await dialog.getByLabel("Diameter").press("Enter");
    await expect(dialog.getByRole("alert")).toHaveText("Invalid numeric.");
    await expect(dialog.getByLabel("Diameter")).toHaveValue("12");
    await dialog.getByLabel("Diameter").fill("50%");
    await dialog.getByLabel("Diameter").press("Enter");
    await expect(dialog.getByRole("alert")).toHaveText("Diameter can’t be a percentage");

    await dialog.getByLabel("Diameter").fill("200");
    await dialog.getByLabel("Diameter").press("Enter");
    await dialog.getByRole("button", { name: "OK", exact: true }).click();
    await expect(dialog).toHaveCount(0);
    const accepted = JSON.parse((await page.getByTestId("bed-shape-result").textContent()) ?? "null");
    expect(accepted.printableArea).toHaveLength(72);
    expect(accepted.bedCustomTexture).toBe("");
    expect(accepted.bedCustomModel).toBe("");

    dialog = await openDialog(page, server.resolvedUrls!.local[0], {
      points: JSON.stringify([
        [0, 0],
        [200.123, 0],
        [200.123, 150.456],
        [0, 150.456],
      ]),
    });
    await expect(dialog.getByLabel("Size X")).toHaveValue("200.12");
    await expect(dialog.getByLabel("Size Y")).toHaveValue("150.46");
    await dialog.getByRole("button", { name: "OK", exact: true }).click();
    await expect(dialog).toHaveCount(0);
    const rounded = JSON.parse((await page.getByTestId("bed-shape-result").textContent()) ?? "null");
    expect(rounded.printableArea).toEqual([
      [0, 0],
      [200.12, 0],
      [200.12, 150.46],
      [0, 150.46],
    ]);

    dialog = await openDialog(page, server.resolvedUrls!.local[0]);
    await dialog.getByLabel("Shape").selectOption("custom");
    await expect(dialog.getByLabel("Bed preview")).toBeVisible();
    await dialog.getByLabel("Load shape from STL").setInputFiles(`${files}cube.stl`);
    await expect(dialog.getByRole("img", { name: "Bed preview, 1x1 Grid: 10 mm" })).toBeVisible();
    await dialog.getByLabel("Load shape from STL").setInputFiles(`${files}not-stl.obj`);
    await expect(dialog.getByRole("alert")).toHaveText("Invalid file format.");
    await dialog.getByLabel("Load shape from STL").setInputFiles(`${files}malformed.stl`);
    await expect(dialog.getByRole("alert")).toHaveText("Error: invalid model");
    await dialog.getByLabel("Load shape from STL").setInputFiles(`${files}vertical.stl`);
    await expect(dialog.getByRole("alert")).toHaveText("The selected file contains no geometry.");
    await dialog.getByLabel("Load shape from STL").setInputFiles(`${files}disjoint.stl`);
    await expect(dialog.getByRole("alert")).toHaveText(
      "The selected file contains several disjointed areas. This is not supported.",
    );
    await dialog.getByRole("button", { name: "OK", exact: true }).click();
    await expect(dialog).toHaveCount(0);
    const custom = JSON.parse((await page.getByTestId("bed-shape-result").textContent()) ?? "null");
    expect(custom.printableArea).toHaveLength(4);

    // OK with an invalid entry keeps the dialog open with its message; the next OK closes.
    dialog = await openDialog(page, server.resolvedUrls!.local[0]);
    await dialog.getByLabel("Size X").fill("abc");
    await dialog.getByRole("button", { name: "OK", exact: true }).click();
    await expect(dialog).toBeVisible();
    await expect(dialog.getByRole("alert")).toHaveText("Invalid numeric.");
    await expect(dialog.getByLabel("Size X")).toHaveValue("200");
    await dialog.getByRole("button", { name: "OK", exact: true }).click();
    await expect(dialog).toHaveCount(0);
    const afterInvalid = JSON.parse((await page.getByTestId("bed-shape-result").textContent()) ?? "null");
    expect(afterInvalid.printableArea).toHaveLength(4);

    // Cancel and Escape close without calling onAccept.
    dialog = await openDialog(page, server.resolvedUrls!.local[0]);
    await dialog.getByRole("button", { name: "Cancel", exact: true }).click();
    await expect(dialog).toHaveCount(0);
    await expect(page.getByTestId("bed-shape-result")).toHaveText("");
    dialog = await openDialog(page, server.resolvedUrls!.local[0]);
    await page.keyboard.press("Escape");
    await expect(dialog).toHaveCount(0);
    await expect(page.getByTestId("bed-shape-result")).toHaveText("");
  } finally {
    await server.close();
  }
});

test("Bed Shape texture and model values keep missing files red and load/remove like upstream", async ({ page }) => {
  rmSync(artifacts, { recursive: true, force: true });
  const files = writeFixtures();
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
  const server = await serve();
  try {
    let dialog = await openDialog(page, server.resolvedUrls!.local[0], {
      texture: "missing/logo.png",
      model: "missing/bed.stl",
    });
    const textureName = dialog.getByTestId("bed-texture-name");
    const modelName = dialog.getByTestId("bed-model-name");
    await expect(textureName).toHaveText("logo.png");
    await expect(textureName).toHaveCSS("color", "rgb(225, 71, 71)");
    await expect(textureName).toHaveAttribute("title", "Not found: missing/logo.png");
    await expect(modelName).toHaveText("bed.stl");
    await expect(modelName).toHaveCSS("color", "rgb(225, 71, 71)");
    await expect(modelName).toHaveAttribute("title", "Not found: missing/bed.stl");
    await expect(dialog.getByRole("button", { name: "Remove", exact: true }).first()).toBeEnabled();

    await dialog.getByLabel("Load texture").setInputFiles(`${files}logo.png`);
    await expect(textureName).toHaveText("logo.png");
    await expect(textureName).not.toHaveCSS("color", "rgb(225, 71, 71)");
    await expect(textureName).toHaveAttribute("title", /^[0-9a-f]{16}\/logo\.png$/);
    const stored = await storedKeys(page);
    const storedLogo = stored.find((key) => /^[0-9a-f]{16}\/logo\.png$/.test(key));
    expect(storedLogo).toBeTruthy();

    // A file refused by the core is never stored.
    await dialog.getByLabel("Load texture").setInputFiles(`${files}bad.jpg`);
    await expect(dialog.getByRole("alert")).toHaveText("Invalid file format.");
    await expect(textureName).toHaveText("None");
    await expect(dialog.getByRole("button", { name: "Remove", exact: true }).first()).toBeDisabled();
    expect((await storedKeys(page)).some((key) => key.endsWith("/bad.jpg"))).toBe(false);

    // A failed storage write keeps the old texture, shows the error and does not block the dialog.
    await dialog.getByLabel("Load texture").setInputFiles(`${files}logo.png`);
    await expect(textureName).toHaveText("logo.png");
    await expect(textureName).toHaveAttribute("title", /^[0-9a-f]{16}\/logo\.png$/);
    const oldTitle = await textureName.getAttribute("title");
    await page.evaluate(() => {
      const proto = IDBObjectStore.prototype as unknown as {
        put: (...args: unknown[]) => IDBRequest;
        bedPut?: (...args: unknown[]) => IDBRequest;
      };
      proto.bedPut = proto.put;
      proto.put = function (...args: unknown[]) {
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
    await dialog.getByLabel("Load texture").setInputFiles(`${files}logo.svg`);
    await expect(dialog.getByRole("alert")).toContainText(/abort|quota/i);
    await expect(textureName).toHaveText("logo.png");
    await expect(textureName).toHaveAttribute("title", oldTitle!);
    await page.evaluate(() => {
      const proto = IDBObjectStore.prototype as unknown as {
        bedPut?: (...args: unknown[]) => IDBRequest;
      };
      if (proto.bedPut) {
        IDBObjectStore.prototype.put = proto.bedPut as typeof IDBObjectStore.prototype.put;
      }
    });
    await dialog.getByLabel("Load texture").setInputFiles(`${files}logo.svg`);
    await expect(textureName).toHaveText("logo.svg");
    await dialog.getByRole("button", { name: "Remove", exact: true }).first().click();
    await expect(textureName).toHaveText("None");
    await expect(dialog.getByRole("button", { name: "Remove", exact: true }).first()).toBeDisabled();
    await dialog.getByLabel("Load texture").setInputFiles(`${files}logo.svg`);
    await expect(textureName).toHaveText("logo.svg");
    await dialog.getByRole("button", { name: "Remove", exact: true }).first().click();
    await expect(textureName).toHaveText("None");

    await dialog.getByLabel("Load model").setInputFiles(`${files}bed.stl`);
    await expect(modelName).toHaveText("bed.stl");
    await expect(modelName).toHaveAttribute("title", /^[0-9a-f]{16}\/bed\.stl$/);
    await dialog.getByRole("button", { name: "Remove", exact: true }).nth(1).click();
    await expect(modelName).toHaveText("None");

    await dialog.getByRole("button", { name: "OK", exact: true }).click();
    await expect(dialog).toHaveCount(0);
    const accepted = JSON.parse((await page.getByTestId("bed-shape-result").textContent()) ?? "null");
    expect(accepted.bedCustomTexture).toBe("");
    expect(accepted.bedCustomModel).toBe("");

    dialog = await openDialog(page, server.resolvedUrls!.local[0], {
      texture: "missing/logo.png",
    });
    await expect(dialog.getByTestId("bed-texture-name")).toHaveCSS("color", "rgb(225, 71, 71)");
    await dialog.getByRole("button", { name: "OK", exact: true }).click();
    await expect(dialog).toHaveCount(0);
    const untouched = JSON.parse((await page.getByTestId("bed-shape-result").textContent()) ?? "null");
    expect(untouched.bedCustomTexture).toBe("missing/logo.png");
    expect(readFileSync(`${files}logo.png`)).toHaveLength(8);

    // Existing files are checked with count(), not by reading the bytes.
    await page.evaluate(() => {
      (window as unknown as { bedFileGets: number }).bedFileGets = 0;
    });
    if (!storedLogo) throw new Error("missing stored logo key");
    dialog = await openDialog(page, server.resolvedUrls!.local[0], {
      texture: storedLogo,
    });
    await expect(dialog.getByTestId("bed-texture-name")).toHaveText("logo.png");
    await expect(dialog.getByTestId("bed-texture-name")).toHaveAttribute("title", storedLogo);
    expect(await page.evaluate(() => (window as unknown as { bedFileGets: number }).bedFileGets)).toBe(0);
  } finally {
    await server.close();
  }
});

test("Bed Shape preview draws the bed, the origin dot and the background", async ({ page }) => {
  const server = await serve();
  try {
    const dialog = await openDialog(page, server.resolvedUrls!.local[0], {
      points: JSON.stringify([
        [-50, -20],
        [150, -20],
        [150, 80],
        [-50, 80],
      ]),
    });
    await expect(dialog.getByLabel("Size X")).toHaveValue("200");
    await expect(dialog.getByLabel("Size Y")).toHaveValue("100");
    await expect(dialog.getByLabel("Origin X")).toHaveValue("50");
    await expect(dialog.getByLabel("Origin Y")).toHaveValue("20");
    const colors = await page.evaluate(() => {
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
    expect(colors.origin).toEqual([47, 136, 233]);
    expect(colors.inside).toEqual(colors.bed);
    expect(colors.outside).toEqual(colors.panel);
  } finally {
    await server.close();
  }
});
