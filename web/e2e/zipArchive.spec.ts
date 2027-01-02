import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { zipSync } from "fflate";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { chooseProjectDrop, projectDropDialog } from "./projectDrop";

const root = fileURLToPath(new URL("../../", import.meta.url));
const STL = `${root}tests/parity/cube10.stl`;
const PROJECT = `${root}tests/parity/three-mf-geometry-import/bambu-modern-nonempty.3mf`;
const PRISMS = `${root}tests/parity/arachne/default-prisms.3mf`;
const SURFACES = `${root}tests/parity/bbl-eager-enforce/all-surfaces.3mf`;

const bytes = (path: string) => new Uint8Array(readFileSync(path));
const zipOf = (entries: Record<string, Uint8Array>) => Buffer.from(zipSync(entries));
const archiveDialog = (page: Page) => page.getByRole("dialog", { name: "Archive preview" });
const treeRows = (page: Page) => archiveDialog(page).getByRole("treeitem");

async function dropFile(page: Page, name: string, data: Buffer) {
  const transfer = await page.evaluateHandle(
    ({ name: fileName, base64 }) => {
      const payload = new DataTransfer();
      payload.items.add(new File([Uint8Array.from(atob(base64), (char) => char.charCodeAt(0))], fileName));
      return payload;
    },
    { name, base64: data.toString("base64") },
  );
  await page.getByTestId("workspace").dispatchEvent("drop", { dataTransfer: transfer });
}

async function openReady(page: Page) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
}

async function openPrisms(page: Page) {
  await openReady(page);
  await page.getByTestId("import-input").setInputFiles(PRISMS);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await expect(page.getByTestId("object-count")).toHaveText("3");
}

test("a dropped or picked ZIP shows the archive list, filters entries, and cancel or empty choice changes nothing", async ({
  page,
}) => {
  test.setTimeout(120_000);
  const zip = zipOf({
    "folder/single.stl": bytes(STL),
    "readme.txt": new TextEncoder().encode("not a model"),
    "__MACOSX/._single.stl": bytes(STL),
    notes: new TextEncoder().encode("no extension"),
  });
  await openReady(page);
  await dropFile(page, "models.zip", zip);
  const dialog = archiveDialog(page);
  await expect(dialog).toBeVisible();
  await expect(dialog.getByText("filename", { exact: true })).toBeVisible();
  await expect(treeRows(page)).toHaveCount(2);
  await expect(treeRows(page).nth(0)).toContainText("folder");
  await expect(treeRows(page).nth(1)).toContainText("single.stl");
  await expect(dialog).not.toContainText("readme.txt");
  await expect(dialog).not.toContainText("notes");
  // One shown leaf is preselected (FileArchiveDialog.cpp:273-274).
  const leaf = dialog.getByRole("checkbox", { name: "folder/single.stl", exact: true });
  await expect(leaf).toBeChecked();
  await dialog.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  await expect(page.getByTestId("object-count")).toHaveText("0");

  // File > Import > Import ZIP Archive opens the same dialog.
  await page.getByRole("button", { name: "File", exact: true }).click();
  await page.getByRole("menuitem", { name: "Import", exact: true }).hover();
  const zipItem = page.getByRole("menuitem", { name: "Import ZIP Archive…", exact: true });
  await expect(zipItem).not.toHaveAttribute("aria-disabled", "true");
  const chooser = page.waitForEvent("filechooser");
  await zipItem.click();
  await (await chooser).setFiles({ name: "models.zip", mimeType: "application/zip", buffer: zip });
  await expect(dialog).toBeVisible();
  await dialog.getByRole("button", { name: "None", exact: true }).click();
  await expect(leaf).not.toBeChecked();
  await dialog.getByRole("button", { name: "Open", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  await expect(page.getByTestId("object-count")).toHaveText("0");

  await page
    .getByTestId("zip-import-input")
    .setInputFiles({ name: "models.zip", mimeType: "application/zip", buffer: zip });
  await expect(dialog).toBeVisible();
  await dialog.getByRole("button", { name: "All", exact: true }).click();
  await expect(leaf).toBeChecked();
  await dialog.getByRole("button", { name: "Open", exact: true }).click();
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await expect(page.getByTestId("object-count")).toHaveText("1");
  await expect(page.getByTestId("object-list")).toContainText("single.stl");
});

test("chosen ZIP models load once, folders toggle their children, and duplicate names get (1)", async ({ page }) => {
  test.setTimeout(150_000);
  const zip = zipOf({
    "a.stl": bytes(STL),
    "folder/a.stl": bytes(STL),
    "folder/b.stl": bytes(STL),
  });
  await openPrisms(page);
  await page
    .getByTestId("zip-import-input")
    .setInputFiles({ name: "batch.zip", mimeType: "application/zip", buffer: zip });
  const dialog = archiveDialog(page);
  await expect(dialog).toBeVisible();
  await expect(treeRows(page)).toHaveCount(4);
  const rootLeaf = dialog.getByRole("checkbox", { name: "a.stl", exact: true });
  const folderBox = dialog.getByRole("checkbox", { name: "folder", exact: true });
  const folderA = dialog.getByRole("checkbox", { name: "folder/a.stl", exact: true });
  const folderB = dialog.getByRole("checkbox", { name: "folder/b.stl", exact: true });
  // Several leaves start unselected.
  for (const box of [rootLeaf, folderBox, folderA, folderB]) await expect(box).not.toBeChecked();
  await folderBox.check();
  await expect(rootLeaf).not.toBeChecked();
  for (const box of [folderBox, folderA, folderB]) await expect(box).toBeChecked();
  await folderA.uncheck();
  await expect(folderBox).not.toBeChecked();
  await expect(rootLeaf).not.toBeChecked();
  await expect(folderB).toBeChecked();
  await rootLeaf.check();
  await folderBox.check();
  await expect(rootLeaf).toBeChecked();
  await dialog.getByRole("button", { name: "Open", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  await expect(page.getByRole("dialog", { name: "An object with multiple parts was detected" })).toHaveCount(0);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await expect(page.getByTestId("object-count")).toHaveText("6");
  const objectList = page.getByTestId("object-list");
  await expect(objectList).toContainText("a.stl");
  await expect(objectList).toContainText("a(1).stl");
  await expect(objectList).toContainText("b.stl");
});

test("one project plus models opens the project and adds the models, several projects add as geometry", async ({
  page,
}) => {
  test.setTimeout(150_000);
  const projectAndModels = zipOf({
    "folder/cube.stl": bytes(STL),
    "p.3mf": bytes(PRISMS),
    "extra.stl": bytes(STL),
  });
  await openReady(page);
  await page.getByTestId("zip-import-input").setInputFiles({
    name: "project-and-models.zip",
    mimeType: "application/zip",
    buffer: projectAndModels,
  });
  const dialog = archiveDialog(page);
  await expect(dialog).toBeVisible();
  await dialog.getByRole("button", { name: "All", exact: true }).click();
  await dialog.getByRole("button", { name: "Open", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await expect(page.getByTestId("object-count")).toHaveText("5");
  await expect(page.getByTestId("object-list")).toContainText("cube.stl");
  await expect(page.getByTestId("object-list")).toContainText("extra.stl");
  await expect(page.getByRole("dialog", { name: "An object with multiple parts was detected" })).toHaveCount(0);

  const twoProjects = zipOf({
    "first.3mf": bytes(PROJECT),
    "second.3mf": bytes(PROJECT),
  });
  await page.getByTestId("zip-import-input").setInputFiles({
    name: "two-projects.zip",
    mimeType: "application/zip",
    buffer: twoProjects,
  });
  const second = archiveDialog(page);
  await expect(second).toBeVisible();
  await second.getByRole("button", { name: "All", exact: true }).click();
  await second.getByRole("button", { name: "Open", exact: true }).click();
  await expect(page.getByRole("dialog", { name: "Drop project file" })).toHaveCount(0);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await expect(page.getByTestId("object-count")).toHaveText("7");
});

test("a damaged archive reports the original open text and an entry read error reports its final name", async ({
  page,
}) => {
  test.setTimeout(120_000);
  await openPrisms(page);
  await page.getByTestId("zip-import-input").setInputFiles({
    name: "broken.zip",
    mimeType: "application/zip",
    buffer: Buffer.from("PK not a zip archive"),
  });
  await expect(archiveDialog(page)).toHaveCount(0);
  await expect(page.getByTestId("status")).toContainText("Loading of a ZIP archive on path broken.zip has failed.");
  await expect(page.getByTestId("object-count")).toHaveText("3");

  const stored = Buffer.from(zipSync({ "good.stl": bytes(STL) }, { level: 0 }));
  const nameLength = stored.readUInt16LE(26);
  const extraLength = stored.readUInt16LE(28);
  stored[30 + nameLength + extraLength] ^= 0xff;
  await page.getByTestId("zip-import-input").setInputFiles({
    name: "damaged-entry.zip",
    mimeType: "application/zip",
    buffer: stored,
  });
  const dialog = archiveDialog(page);
  await expect(dialog).toBeVisible();
  await dialog.getByRole("button", { name: "Open", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  await expect(page.getByTestId("status")).toContainText("Failed to unzip file to good.stl:");
  await expect(page.getByTestId("object-count")).toHaveText("3");
});

test("a ZIP written by Python with a folder entry, special characters and duplicate names opens and loads every entry", async ({
  page,
}, testInfo) => {
  test.setTimeout(150_000);
  const archive = testInfo.outputPath("python-tools.zip");
  execFileSync("python3", [
    "-c",
    `import sys, zipfile
with zipfile.ZipFile(sys.argv[1], "w") as z:
    z.writestr("folder/", b"")
    z.write(sys.argv[2], "folder/50% #2.stl")
    z.write(sys.argv[2], "dup.stl")
    z.write(sys.argv[2], "dup.stl")`,
    archive,
    STL,
  ]);
  await openReady(page);
  await page.getByTestId("zip-import-input").setInputFiles(archive);
  const dialog = archiveDialog(page);
  await expect(dialog).toBeVisible({ timeout: 30_000 });
  await expect(treeRows(page)).toHaveCount(4);
  await expect(dialog.getByRole("checkbox", { name: "folder/50% #2.stl", exact: true })).toBeVisible();
  await dialog.getByRole("button", { name: "All", exact: true }).click();
  await dialog.getByRole("button", { name: "Open", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await expect(page.getByTestId("object-count")).toHaveText("3");
  const list = page.getByTestId("object-list");
  await expect(list).toContainText("50% #2.stl");
  await expect(list).toContainText("dup.stl");
  await expect(list).toContainText("dup(1).stl");
});

test("the archive tree keeps the dialog's folder rules for dotted and empty folders", async ({ page }) => {
  test.setTimeout(120_000);
  const zip = zipOf({
    "v1.2/a.stl": bytes(STL),
    "docs/readme.txt": new TextEncoder().encode("notes"),
    "sub/x/b.stl": bytes(STL),
    "c.stl": bytes(STL),
  });
  await openReady(page);
  await page
    .getByTestId("zip-import-input")
    .setInputFiles({ name: "tree.zip", mimeType: "application/zip", buffer: zip });
  const dialog = archiveDialog(page);
  await expect(dialog).toBeVisible();
  const rows = await treeRows(page).evaluateAll((items) =>
    items.map((item) => ({
      text: item.querySelector(".check span")?.textContent ?? "",
      level: Number(item.getAttribute("aria-level") ?? "0"),
    })),
  );
  expect(rows).toEqual([
    { text: "c.stl", level: 1 },
    { text: "docs", level: 1 },
    { text: "sub", level: 1 },
    { text: "x", level: 2 },
    { text: "b.stl", level: 3 },
    { text: "a.stl", level: 1 },
  ]);
});

test("a ZIP with other files loads the ZIP first, the rest in one load, and undo removes the whole import once", async ({
  page,
}) => {
  test.setTimeout(150_000);
  const zip = zipOf({ "zip.stl": bytes(STL) });
  await openReady(page);
  await page.getByTestId("import-input").setInputFiles([
    { name: "a.stl", mimeType: "model/stl", buffer: Buffer.from(bytes(STL)) },
    { name: "b.zip", mimeType: "application/zip", buffer: zip },
    { name: "c.stl", mimeType: "model/stl", buffer: Buffer.from(bytes(STL)) },
  ]);
  const dialog = archiveDialog(page);
  await expect(dialog).toBeVisible();
  await dialog.getByRole("button", { name: "Open", exact: true }).click();
  const multiple = page.getByRole("dialog", { name: "An object with multiple parts was detected" });
  await expect(multiple).toBeVisible({ timeout: 60_000 });
  await multiple.getByRole("button", { name: "No", exact: true }).click();
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await expect(page.getByTestId("object-count")).toHaveText("3");
  const names = await page
    .getByTestId("object-list")
    .getByRole("treeitem")
    .evaluateAll((items) => items.map((item) => item.textContent ?? ""));
  expect(names.findIndex((name) => name.includes("zip.stl"))).toBeLessThan(
    names.findIndex((name) => name.includes("a.stl")),
  );
  await page.keyboard.press("ControlOrMeta+z");
  await expect(page.getByTestId("object-count")).toHaveText("0", { timeout: 60_000 });
});

test("two projects from one ZIP are a single undo step", async ({ page }) => {
  test.setTimeout(150_000);
  const twoProjects = zipOf({
    "first.3mf": bytes(PROJECT),
    "second.3mf": bytes(PROJECT),
  });
  await openPrisms(page);
  await page.getByTestId("zip-import-input").setInputFiles({
    name: "two-projects-undo.zip",
    mimeType: "application/zip",
    buffer: twoProjects,
  });
  const dialog = archiveDialog(page);
  await expect(dialog).toBeVisible();
  await dialog.getByRole("button", { name: "All", exact: true }).click();
  await dialog.getByRole("button", { name: "Open", exact: true }).click();
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await expect(page.getByTestId("object-count")).toHaveText("5");
  await page.keyboard.press("ControlOrMeta+z");
  await expect(page.getByTestId("object-count")).toHaveText("3", { timeout: 60_000 });
});

test("files next to a ZIP are taken by name and other kinds of files are left out", async ({ page }) => {
  test.setTimeout(150_000);
  await openReady(page);
  await page.getByTestId("import-input").setInputFiles([
    { name: "b.3mf", mimeType: "model/3mf", buffer: readFileSync(PROJECT) },
    { name: "notes.txt", mimeType: "text/plain", buffer: Buffer.from("not a model") },
    { name: "x.zip", mimeType: "application/zip", buffer: zipOf({ "zip.stl": bytes(STL) }) },
    { name: "a.3mf", mimeType: "model/3mf", buffer: readFileSync(PRISMS) },
  ]);
  const dialog = archiveDialog(page);
  await expect(dialog).toBeVisible({ timeout: 60_000 });
  await dialog.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  // a.3mf opens as the project, b.3mf is added to it (Plater.cpp:18909, 18951-18965).
  await expect(page.locator(".titlebar-title")).toContainText("a.3mf");
  await expect(page.getByTestId("object-count")).toHaveText("4");
});

for (const [answer, objects] of [
  ["Cancel", "4"],
  ["Import geometry only", "5"],
] as const)
  test(`a ZIP with one project and a model is one undo step after "${answer}"`, async ({ page }) => {
    test.setTimeout(150_000);
    await openPrisms(page);
    await page.getByTestId("zip-import-input").setInputFiles({
      name: "project-and-model.zip",
      mimeType: "application/zip",
      buffer: zipOf({ "model.stl": bytes(STL), "project.3mf": bytes(PROJECT) }),
    });
    const dialog = archiveDialog(page);
    await expect(dialog).toBeVisible();
    await dialog.getByRole("button", { name: "All", exact: true }).click();
    await dialog.getByRole("button", { name: "Open", exact: true }).click();
    if (answer === "Cancel") await projectDropDialog(page).getByRole("button", { name: "Cancel", exact: true }).click();
    else await chooseProjectDrop(page, answer);
    // The models follow whatever became of the project (Plater.cpp:18607-18610).
    await expect(page.getByTestId("object-count")).toHaveText(objects, { timeout: 60_000 });
    await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
    await page.keyboard.press("ControlOrMeta+z");
    await expect(page.getByTestId("object-count")).toHaveText("3", { timeout: 60_000 });
  });

test("opening the only project of a ZIP leaves no undo step", async ({ page }) => {
  test.setTimeout(150_000);
  await openPrisms(page);
  await page.getByTestId("zip-import-input").setInputFiles({
    name: "project.zip",
    mimeType: "application/zip",
    buffer: zipOf({ "project.3mf": bytes(SURFACES) }),
  });
  await archiveDialog(page).getByRole("button", { name: "Open", exact: true }).click();
  await chooseProjectDrop(page, "Open as project");
  await expect(page.getByTestId("object-count")).toHaveText("1", { timeout: 60_000 });
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await page.getByRole("button", { name: "Edit", exact: true }).click();
  await expect(page.getByRole("menuitem", { name: "Undo", exact: true })).toBeDisabled();
});
