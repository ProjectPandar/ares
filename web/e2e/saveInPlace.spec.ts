// Save writes the project's own file where the browser can: docs/architecture/web-save-in-place.md.
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { strFromU8, unzipSync } from "fflate";
import { test } from "./failureDiagnostics";

test.use({ fileAccess: true });

const root = fileURLToPath(new URL("../../", import.meta.url));
const PROJECT = readFileSync(`${root}tests/parity/orca_cli_ender3.3mf`);
const CUBE = `${root}tests/parity/cube10.stl`;

async function start(page: Page, save: string | null = "saved.3mf") {
  await page.addInitScript((name) => {
    const suggested: (string | undefined)[] = [];
    const entry = async (path: string) =>
      (await navigator.storage.getDirectory()).getFileHandle(path, { create: true });
    Object.assign(window, { suggested });
    window.showOpenFilePicker = async () => [await entry("opened.3mf")];
    window.showSaveFilePicker = async (options) => {
      suggested.push(options?.suggestedName);
      if (name === null) throw new DOMException("The user aborted a request.", "AbortError");
      return entry(name);
    };
  }, save);
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
}
const suggested = (page: Page) => page.evaluate(() => (window as unknown as { suggested: string[] }).suggested);
async function read(page: Page, name: string) {
  const bytes = await page.evaluate(async (path) => {
    const handle = await (await navigator.storage.getDirectory()).getFileHandle(path);
    return [...new Uint8Array(await (await handle.getFile()).arrayBuffer())];
  }, name);
  return Buffer.from(bytes);
}
async function positions(page: Page, name: string) {
  const model = strFromU8(unzipSync(await read(page, name))["3D/3dmodel.model"]!);
  return [...model.matchAll(/<item [^>]*transform="([^"]+)"/g)].map((item) => Number(item[1]!.split(" ").at(9)));
}
const title = (page: Page) => page.locator(".titlebar-title");
async function file(page: Page, item: string) {
  await page.getByRole("button", { name: "File", exact: true }).click();
  await page.getByRole("menuitem", { name: item, exact: true }).click();
}
const ready = (page: Page) => expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
async function open(page: Page) {
  await page.evaluate(
    async (bytes) => {
      const folder = await navigator.storage.getDirectory();
      const stream = await (await folder.getFileHandle("opened.3mf", { create: true })).createWritable();
      await stream.write(new Uint8Array(bytes));
      await stream.close();
    },
    [...PROJECT],
  );
  await file(page, "Open Project…");
  await expect(title(page)).toHaveText("opened.3mf - Ares", { timeout: 60_000 });
  await ready(page);
}
async function importCube(page: Page) {
  await page.getByTestId("import-input").setInputFiles(CUBE);
  await ready(page);
}
async function move(page: Page, x: number) {
  const row = page
    .getByTestId("object-list")
    .getByRole("treeitem", { name: /cube10\.stl/ })
    .first();
  if ((await row.getAttribute("aria-selected")) !== "true") await row.click();
  const position = page.getByRole("textbox", { name: "Position X", exact: true });
  await position.fill(String(x));
  await position.press("Enter");
  await expect(position).toHaveValue(`${x}.00`);
}

test("Save writes the opened file each time, without a download", async ({ page }) => {
  const downloads: string[] = [];
  page.on("download", (download) => downloads.push(download.suggestedFilename()));
  await start(page);
  await open(page);
  for (const x of [130, 140]) {
    await move(page, x);
    await expect(title(page)).toHaveText("*opened.3mf - Ares");
    await file(page, "Save Project");
    await expect(title(page)).toHaveText("opened.3mf - Ares");
    expect(await positions(page, "opened.3mf")).toContain(x);
  }
  expect(await suggested(page)).toEqual([]);
  expect(downloads).toEqual([]);
});
test("a new project asks for its file once", async ({ page }) => {
  await start(page, "My cube.3mf");
  await importCube(page);
  await file(page, "Save Project");
  await expect(title(page)).toHaveText("My cube - Ares");
  await move(page, 120);
  await file(page, "Save Project");
  await expect(title(page)).toHaveText("My cube - Ares");
  expect(await positions(page, "My cube.3mf")).toEqual([120]);
  expect(await suggested(page)).toEqual(["cube10.3mf"]);
});
test("Save as starts a new file and leaves the first one as it was", async ({ page }) => {
  await start(page);
  await open(page);
  await move(page, 130);
  await file(page, "Save Project as…");
  await expect(title(page)).toHaveText("saved - Ares");
  await move(page, 140);
  await file(page, "Save Project");
  await expect(title(page)).toHaveText("saved - Ares");
  expect(await positions(page, "saved.3mf")).toContain(140);
  expect((await read(page, "opened.3mf")).equals(PROJECT)).toBe(true);
});
test("a closed dialog saves nothing", async ({ page }) => {
  await start(page, null);
  await importCube(page);
  await file(page, "Save Project");
  await expect.poll(() => suggested(page)).toHaveLength(1);
  await expect(title(page)).toHaveText(/^\*/);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice");
});

test("a refused permission is reported like a file that cannot be written", async ({ page }) => {
  await start(page);
  await open(page);
  await page.evaluate(() => {
    FileSystemHandle.prototype.requestPermission = async () => "denied";
  });
  await move(page, 130);
  await file(page, "Save Project");
  const message = page.getByRole("dialog", { name: "Save project", exact: true });
  await expect(message).toContainText("Failed to save the project.");
  await message.getByRole("button", { name: "OK", exact: true }).click();
  await expect(title(page)).toHaveText("*opened.3mf - Ares");
  expect((await read(page, "opened.3mf")).equals(PROJECT)).toBe(true);
});

test("a file that cannot be written is reported and stays as it was", async ({ page }) => {
  await start(page);
  await open(page);
  await page.evaluate(() => {
    const { createWritable } = FileSystemFileHandle.prototype;
    FileSystemFileHandle.prototype.createWritable = async function () {
      FileSystemFileHandle.prototype.createWritable = createWritable;
      throw new DOMException("The file is locked.", "NoModificationAllowedError");
    };
  });
  await move(page, 130);
  await file(page, "Save Project");
  const message = page.getByRole("dialog", { name: "Save project", exact: true });
  await expect(message).toContainText("Failed to save the project.");
  await message.getByRole("button", { name: "OK", exact: true }).click();
  await expect(title(page)).toHaveText("*opened.3mf - Ares");
  expect((await read(page, "opened.3mf")).equals(PROJECT)).toBe(true);
  await file(page, "Save Project");
  await expect(title(page)).toHaveText("opened.3mf - Ares");
  expect(await positions(page, "opened.3mf")).toContain(130);
});
test("an edit made while the file is written stays unsaved", async ({ page }) => {
  await start(page);
  await open(page);
  await page.evaluate(() => {
    const { createWritable } = FileSystemFileHandle.prototype;
    let release = () => {};
    const gate = new Promise<void>((resolve) => {
      release = resolve;
    });
    Object.assign(window, { release, writing: false });
    FileSystemFileHandle.prototype.createWritable = async function (options) {
      Object.assign(window, { writing: true });
      await gate;
      return createWritable.call(this, options);
    };
  });
  await move(page, 130);
  await file(page, "Save Project");
  await expect.poll(() => page.evaluate(() => (window as unknown as { writing: boolean }).writing)).toBe(true);
  await move(page, 140);
  await page.evaluate(() => (window as unknown as { release: () => void }).release());
  await expect.poll(() => positions(page, "opened.3mf")).toContain(130);
  await page.evaluate(() => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done))));
  await expect(title(page)).toHaveText("*opened.3mf - Ares");
  await file(page, "Save Project");
  await expect(title(page)).toHaveText("opened.3mf - Ares");
  expect(await positions(page, "opened.3mf")).toContain(140);
});
test("a new project does not write the file of the one before", async ({ page }) => {
  await start(page);
  await importCube(page);
  await file(page, "Save Project");
  await expect(title(page)).toHaveText("saved - Ares");
  await file(page, "New Project");
  await expect(title(page)).toHaveText("Ares");
  await importCube(page);
  await file(page, "Save Project");
  await expect(title(page)).toHaveText("saved - Ares");
  // The dialog came a second time: the first project's file was not written silently.
  expect(await suggested(page)).toEqual(["cube10.3mf", "cube10.3mf"]);
});

test("Save writes a dropped project's file", async ({ page }) => {
  await start(page);
  await page.evaluate(
    async (bytes) => {
      const folder = await navigator.storage.getDirectory();
      const handle = await folder.getFileHandle("dropped.3mf", { create: true });
      const stream = await handle.createWritable();
      await stream.write(new Uint8Array(bytes));
      await stream.close();
      DataTransferItem.prototype.getAsFileSystemHandle = async () => handle;
      const data = new DataTransfer();
      data.items.add(await handle.getFile());
      const target = document.querySelector("[data-testid=viewport]")!;
      for (const type of ["dragenter", "dragover", "drop"])
        target.dispatchEvent(new DragEvent(type, { bubbles: true, cancelable: true, dataTransfer: data }));
    },
    [...PROJECT],
  );
  await expect(title(page)).toHaveText("dropped.3mf - Ares", { timeout: 60_000 });
  await ready(page);
  await move(page, 130);
  await file(page, "Save Project");
  await expect(title(page)).toHaveText("dropped.3mf - Ares");
  expect(await positions(page, "dropped.3mf")).toContain(130);
  expect(await suggested(page)).toEqual([]);
});

const write = (page: Page, name: string, bytes: Buffer) =>
  page.evaluate(
    async ({ path, data }) => {
      const handle = await (await navigator.storage.getDirectory()).getFileHandle(path, { create: true });
      const stream = await handle.createWritable();
      await stream.write(new Uint8Array(data));
      await stream.close();
    },
    { path: name, data: [...bytes] },
  );
const recent = (page: Page) => page.getByRole("menu", { name: "Recent files", exact: true });
async function openRecent(page: Page, name: string) {
  await page.getByRole("button", { name: "File", exact: true }).click();
  await page.getByRole("menuitem", { name: "Recent files", exact: true }).hover();
  await recent(page).getByRole("menuitem", { name, exact: true }).click();
}
async function saved(page: Page) {
  await file(page, "Save Project");
  await expect(title(page)).toHaveText("opened.3mf - Ares");
}
const permission = (page: Page, answer: PermissionState) =>
  page.evaluate((state) => {
    FileSystemHandle.prototype.requestPermission = async () => state;
  }, answer);

test("a recent project opens the file as it is on disk, and Save writes it", async ({ page }) => {
  await start(page);
  await open(page);
  await move(page, 130);
  await saved(page);
  const earlier = await read(page, "opened.3mf");
  await move(page, 140);
  await saved(page);
  await file(page, "New Project");
  await expect(title(page)).toHaveText("Ares");
  await write(page, "opened.3mf", earlier);
  await openRecent(page, "opened.3mf");
  await expect(title(page)).toHaveText("opened.3mf - Ares", { timeout: 60_000 });
  await ready(page);
  await page
    .getByTestId("object-list")
    .getByRole("treeitem", { name: /cube10\.stl/ })
    .first()
    .click();
  await expect(page.getByRole("textbox", { name: "Position X", exact: true })).toHaveValue("130.00");
  await move(page, 120);
  await saved(page);
  expect(await positions(page, "opened.3mf")).toContain(120);
  expect(await suggested(page)).toEqual([]);
});
test("a recent project whose file is gone leaves the list", async ({ page }) => {
  await start(page);
  await open(page);
  await file(page, "New Project");
  await expect(title(page)).toHaveText("Ares");
  await page.evaluate(async () => (await navigator.storage.getDirectory()).removeEntry("opened.3mf"));
  await openRecent(page, "opened.3mf");
  await expect(page.getByText("The project is no longer available.")).toBeVisible();
});
test("a recent project opens from the stored copy when the file may not be read", async ({ page }) => {
  await start(page);
  await open(page);
  await file(page, "New Project");
  await expect(title(page)).toHaveText("Ares");
  await permission(page, "denied");
  await openRecent(page, "opened.3mf");
  await expect(title(page)).toHaveText("opened.3mf - Ares", { timeout: 60_000 });
  await ready(page);
  await permission(page, "granted");
  await move(page, 130);
  await file(page, "Save Project");
  await expect.poll(() => suggested(page)).toHaveLength(1);
});
