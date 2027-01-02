// Text emboss in the browser: the window matches the OrcaSlicer 2.5.5 Emboss gizmo.
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";
import { fresh, saveProject, sliceAndExport, expectNativeSlice } from "./colourPaintingProject";
import { test } from "./failureDiagnostics";
import { openApp, uiProbe, type ProbeScene } from "./platerOpsOracle";

const PRISM = fileURLToPath(new URL("../../tests/parity/print-object-centering/single.3mf", import.meta.url));
const CUT_OBJECT = fileURLToPath(new URL("../../tests/parity/export-stl-saved-project/saved-cut.3mf", import.meta.url));
const ORCA = process.env.ORCA_SLICER_DIR ?? fileURLToPath(new URL("../../OrcaSlicer/", import.meta.url));
const USER_FONT = `${ORCA.replace(/\/?$/, "/")}resources/fonts/Sarabun-Medium.ttf`;
const FONT = "HarmonyOS_Sans_SC_Regular.ttf";
const NO_BOLD_FONT = fileURLToPath(new URL("../../tests/parity/emboss/texgyreheros-regular.otf", import.meta.url));

const gizmoButton = (page: Page) =>
  page.getByRole("toolbar", { name: "Gizmos" }).getByRole("button", { name: "Emboss", exact: true });
const panel = (page: Page) => page.getByRole("region", { name: "Emboss", exact: true });
const objectList = (page: Page) => page.getByTestId("object-list");
const objectRow = (page: Page, text: string) =>
  objectList(page).locator(".object-row").filter({ hasText: text }).first();
const partRow = (page: Page, text: string) =>
  objectList(page).locator(".object-row.object-part").filter({ hasText: text }).first();

function config(saved: string) {
  return strFromU8(unzipSync(readFileSync(saved))["Metadata/model_settings.config"]);
}

function withProject(project: string, edit: (xml: string) => string) {
  const entries = unzipSync(readFileSync(project));
  entries["Metadata/model_settings.config"] = strToU8(edit(strFromU8(entries["Metadata/model_settings.config"])));
  return Buffer.from(zipSync(entries));
}

async function acceptProjectDialog(page: Page) {
  const open = page.getByRole("dialog", { name: "Load 3MF" }).getByRole("button", { name: "Open as project" });
  try {
    await open.waitFor({ state: "visible", timeout: 3000 });
    await open.click();
  } catch {}
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
}

async function importProject(page: Page, name: string, bytes: Uint8Array) {
  await page.getByTestId("import-input").setInputFiles({
    name,
    mimeType: "application/octet-stream",
    buffer: Buffer.from(bytes),
  });
  await acceptProjectDialog(page);
}

async function openPrism(page: Page) {
  await openApp(page);
  await page.getByRole("button", { name: "Printer preset", exact: true }).click();
  await page.getByRole("option", { name: "Select/Remove printers (system presets)" }).click();
  const wizard = page.getByRole("dialog", { name: "Printer Selection" });
  await wizard.getByRole("checkbox", { name: "All Creality models", exact: true }).check();
  await wizard.getByRole("button", { name: "Confirm" }).click();
  await expect(wizard).toHaveCount(0, { timeout: 60_000 });
  const entries = unzipSync(new Uint8Array(readFileSync(PRISM)));
  const settings = JSON.parse(strFromU8(entries["Metadata/project_settings.config"]));
  settings.thumbnails = "";
  entries["Metadata/project_settings.config"] = strToU8(JSON.stringify(settings));
  await importProject(page, "single.3mf", zipSync(entries));
}

function withVolume(scene: ProbeScene, name: string) {
  return scene.objects.find(({ volumes }) => volumes.some((volume) => volume.name === name));
}

async function clickEmptyBed(page: Page, button: "left" | "right" = "left") {
  const box = await page.locator('[data-testid="viewport"]:visible').boundingBox();
  if (!box) throw new Error("no viewport");
  await page.mouse.click(box.x + box.width * 0.16, box.y + box.height * 0.82, { button });
}

async function createTextObject(page: Page) {
  await gizmoButton(page).click();
  const dialog = panel(page);
  await expect(dialog).toBeVisible();
  await expect
    .poll(async () => (await uiProbe(page)).objects.some(({ volumes }) => volumes[0]?.name === "Embossed text"))
    .toBe(true);
  return dialog;
}

async function commitNumber(input: ReturnType<Page["getByLabel"]>, value: string) {
  await input.fill(value);
  await input.press("Enter");
}

test("emboss text typing keeps focus and Done flushes the pending edit", async ({ page }) => {
  test.setTimeout(600_000);
  const work = fresh("emboss-text", "typing");
  await openPrism(page);
  const before = await uiProbe(page);
  const dialog = await createTextObject(page);
  const text = dialog.getByLabel("Text", { exact: true });
  await text.fill("");
  await text.pressSequentially("Hello world", { delay: 250 });
  await expect(text).toHaveValue("Hello world");
  await expect.poll(async () => withVolume(await uiProbe(page), "Hello world") !== undefined).toBe(true);
  expect((await uiProbe(page)).objects).toHaveLength(before.objects.length + 1);

  await text.fill("Last edit");
  await dialog.getByRole("button", { name: "Done", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  const saved = `${work}saved.3mf`;
  await saveProject(page, saved);
  expect(config(saved)).toContain('text="Last edit"');
});

test("emboss number fields commit on Enter or blur, keep empty values and clamp", async ({ page }) => {
  test.setTimeout(600_000);
  const work = fresh("emboss-text", "numbers");
  await openPrism(page);
  const dialog = await createTextObject(page);
  const height = dialog.getByLabel("Height", { exact: true });
  await height.click();
  await height.fill("");
  await height.press("Enter");
  await expect(height).toHaveValue("10");
  const depth = dialog.getByLabel("Depth", { exact: true });
  await depth.click();
  await depth.fill("");
  await dialog.getByRole("heading", { name: "Emboss", exact: true }).click();
  await expect(depth).toHaveValue("1");
  await commitNumber(height, "0");
  await expect(height).toHaveValue("0.1");
  await commitNumber(depth, "20000");
  await expect(depth).toHaveValue("10000");
  await dialog.getByRole("button", { name: "Done", exact: true }).click();
  const saved = `${work}saved.3mf`;
  await saveProject(page, saved);
  const xml = config(saved);
  expect(Number(xml.match(/line_height="([^"]+)"/)?.[1])).toBeCloseTo(0.1);
  expect(xml).toContain('depth="10000"');
});

test("emboss opening creates text at once and the Operation row changes the volume type", async ({ page }) => {
  test.setTimeout(600_000);
  await openPrism(page);
  const before = await uiProbe(page);
  await gizmoButton(page).click();
  const dialog = panel(page);
  await expect(dialog).toBeVisible();
  await expect.poll(async () => (await uiProbe(page)).objects.length).toBe(before.objects.length + 1);
  await expect(dialog.getByRole("radio", { name: "Join", exact: true })).toHaveCount(0);
  await dialog.getByRole("button", { name: "Done", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  expect((await uiProbe(page)).objects.length).toBe(before.objects.length + 1);

  await openApp(page);
  await importProject(
    page,
    "single-cut.3mf",
    withProject(PRISM, (xml) => xml),
  );
  await objectRow(page, "cube10.stl").click();
  const sceneBefore = await uiProbe(page);
  await gizmoButton(page).click();
  await expect(panel(page)).toBeVisible();
  await expect.poll(async () => (await uiProbe(page)).objects[0].volumes.length).toBe(2);
  const sceneAfter = await uiProbe(page);
  expect(sceneAfter.objects).toHaveLength(sceneBefore.objects.length);
  const text = sceneAfter.objects[0].volumes[1];
  expect(text.type).toBe("ModelPart");
  expect(panel(page).getByRole("radio", { name: "Join", exact: true })).toBeChecked();
  await panel(page).getByRole("radio", { name: "Cut", exact: true }).check();
  await expect.poll(async () => (await uiProbe(page)).objects[0].volumes[1]?.type).toBe("NegativeVolume");
  expect((await uiProbe(page)).objects[0].volumes[1]?.id).toBe(text.id);
  await expect(panel(page)).toBeVisible();
  await panel(page).getByRole("radio", { name: "Join", exact: true }).check();
  await expect.poll(async () => (await uiProbe(page)).objects[0].volumes[1]?.type).toBe("ModelPart");

  await page.getByRole("slider", { name: "Settings mode" }).focus();
  await page.keyboard.press("End");
  await expect(panel(page).getByRole("radio", { name: "Modifier", exact: true })).toBeVisible();
  await panel(page).getByRole("radio", { name: "Modifier", exact: true }).check();
  await expect.poll(async () => (await uiProbe(page)).objects[0].volumes[1]?.type).toBe("ParameterModifier");
  await expect(panel(page).getByRole("radio", { name: "Modifier", exact: true })).toBeChecked();
});

test("emboss on a cut object does nothing", async ({ page }) => {
  test.setTimeout(600_000);
  await openApp(page);
  await page.getByRole("button", { name: "Printer preset", exact: true }).click();
  await page.getByRole("option", { name: "Select/Remove printers (system presets)" }).click();
  const wizard = page.getByRole("dialog", { name: "Printer Selection" });
  await wizard.getByRole("checkbox", { name: "All Creality models", exact: true }).check();
  await wizard.getByRole("button", { name: "Confirm" }).click();
  await expect(wizard).toHaveCount(0, { timeout: 60_000 });
  await importProject(page, "saved-cut.3mf", new Uint8Array(readFileSync(CUT_OBJECT)));
  const before = await uiProbe(page);
  const cut = before.objects.find((object) => object.isCut);
  if (!cut) throw new Error("fixture has no cut object");
  await objectRow(page, cut.name).click();
  await gizmoButton(page).click();
  await page.waitForTimeout(500);
  await expect(panel(page)).toHaveCount(0);
  expect((await uiProbe(page)).objects).toHaveLength(before.objects.length);
  expect((await uiProbe(page)).objects.find(({ id }) => id === cut.id)?.volumes).toHaveLength(cut.volumes.length);
});

test("emboss Done keeps empty text while clicking the 3D view deletes it", async ({ page }) => {
  test.setTimeout(600_000);
  const work = fresh("emboss-text", "done-delete");
  await openPrism(page);
  const dialog = await createTextObject(page);
  const text = dialog.getByLabel("Text", { exact: true });
  await text.fill("Keep");
  await expect.poll(async () => withVolume(await uiProbe(page), "Keep") !== undefined).toBe(true);
  await expect.poll(async () => (await uiProbe(page)).objects.length).toBe(2);
  await text.fill("");
  await dialog.getByRole("button", { name: "Done", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  expect(withVolume(await uiProbe(page), "Keep")).toBeDefined();
  const kept = `${work}kept.3mf`;
  await saveProject(page, kept);
  expect(config(kept)).toContain('text="Keep"');

  await objectRow(page, "Embossed text").click();
  await gizmoButton(page).click();
  await expect(panel(page).getByLabel("Text", { exact: true })).toHaveValue("Keep");
  await panel(page).getByLabel("Text", { exact: true }).fill("");
  await clickEmptyBed(page);
  await expect.poll(async () => (await uiProbe(page)).objects.length).toBe(1);
  await expect(panel(page)).toHaveCount(0);

  // T and Esc behave like Done: empty text leaves the volume.
  await objectRow(page, "cube10.stl").click();
  await gizmoButton(page).click();
  await expect(panel(page).getByRole("radio", { name: "Join", exact: true })).toBeVisible();
  await panel(page).getByLabel("Text", { exact: true }).fill("");
  await panel(page).getByRole("heading", { name: "Emboss", exact: true }).click();
  await page.keyboard.press("t");
  await expect(panel(page)).toHaveCount(0);
  expect((await uiProbe(page)).objects[0].volumes).toHaveLength(2);
});

test("emboss advanced fields, alignment, bold/italic, limits and Reset follow the original", async ({ page }) => {
  test.setTimeout(600_000);
  const work = fresh("emboss-text", "fields");
  await openPrism(page);
  const dialog = await createTextObject(page);
  const advanced = dialog.locator("details.emboss-advanced");
  await expect(advanced).not.toHaveAttribute("open", "");
  await expect(dialog.getByLabel("Char gap", { exact: true })).toBeHidden();
  await advanced.locator("summary").click();
  await expect(dialog.getByLabel("Char gap", { exact: true })).toBeVisible();
  await expect(dialog.getByLabel("Line gap", { exact: true })).toBeDisabled();
  await dialog.getByLabel("Text", { exact: true }).fill("A\nB");
  await expect(dialog.getByLabel("Line gap", { exact: true })).toBeEnabled();
  const alignment = dialog.getByRole("group", { name: "Alignment" });
  for (const name of ["Left", "Center", "Right", "Top", "Middle", "Bottom"]) {
    await expect(alignment.getByRole("button", { name, exact: true })).toBeVisible();
  }
  await expect(dialog.getByText("points", { exact: true })).toHaveCount(3);
  await dialog.getByLabel("Skew ratio").isVisible();

  const font = dialog.getByLabel("Font", { exact: true });
  await expect(font).toHaveValue(FONT);
  await dialog.getByRole("button", { name: "Bold", exact: true }).click();
  await expect(font).toHaveValue("HarmonyOS_Sans_SC_Bold.ttf");
  await dialog.getByRole("button", { name: "Bold", exact: true }).click();
  await expect(font).toHaveValue(FONT);
  await dialog.getByRole("button", { name: "Italic", exact: true }).click();
  await expect(dialog.getByLabel("Skew ratio")).toHaveValue("0.2");
  await dialog.getByRole("button", { name: "Italic", exact: true }).click();
  await expect(dialog.getByLabel("Skew ratio")).toHaveValue("");

  const reset = dialog.getByRole("button", { name: "Reset", exact: true });
  await expect(reset).toBeDisabled();
  await commitNumber(dialog.getByLabel("Height", { exact: true }), "5");
  await expect(reset).toBeEnabled();
  await reset.click();
  await expect(dialog.getByLabel("Height", { exact: true })).toHaveValue("10");
  await expect(dialog.getByLabel("Text", { exact: true })).toHaveValue("A\nB");
  await expect(reset).toBeDisabled();
  await dialog.getByRole("button", { name: "Done", exact: true }).click();
  const saved = `${work}saved.3mf`;
  await saveProject(page, saved);
  expect(config(saved)).toContain('line_height="10"');
});

test("emboss menus add parts, edit text and add text without a selection", async ({ page }) => {
  test.setTimeout(600_000);
  await openPrism(page);
  await objectRow(page, "cube10.stl").click({ button: "right" });
  let menu = page.getByRole("menu", { name: "Object menu" });
  await menu.getByRole("menuitem", { name: "Add Negative Part", exact: true }).click();
  await menu.getByRole("menuitem", { name: "Text", exact: true }).click();
  await expect(panel(page)).toBeVisible();
  await expect
    .poll(async () => (await uiProbe(page)).objects[0].volumes.some(({ type }) => type === "NegativeVolume"))
    .toBe(true);
  await panel(page).getByRole("button", { name: "Done", exact: true }).click();

  await objectRow(page, "cube10.stl").click({ button: "right" });
  menu = page.getByRole("menu", { name: "Object menu" });
  await menu.getByRole("menuitem", { name: "Add Modifier", exact: true }).click();
  await menu.getByRole("menuitem", { name: "Text", exact: true }).click();
  await expect
    .poll(async () => (await uiProbe(page)).objects[0].volumes.some(({ type }) => type === "ParameterModifier"))
    .toBe(true);
  await panel(page).getByRole("button", { name: "Done", exact: true }).click();

  const toggle = objectList(page).getByRole("button", { name: "Toggle parts" }).first();
  if ((await objectList(page).locator(".object-row.object-part").count()) === 0) await toggle.click();
  await partRow(page, "Embossed text").click({ button: "right" });
  await page
    .getByRole("menu", { name: "Object menu" })
    .getByRole("menuitem", { name: "Edit text", exact: true })
    .click();
  await expect(panel(page)).toBeVisible();
  await expect(panel(page).getByLabel("Text", { exact: true })).toHaveValue("Embossed text");
  await panel(page).getByRole("button", { name: "Done", exact: true }).click();

  await page.keyboard.press("Escape");
  await clickEmptyBed(page, "right");
  await page.getByRole("menu", { name: "Default menu" }).getByRole("menuitem", { name: "Text", exact: true }).click();
  await expect(panel(page)).toBeVisible();
  await expect
    .poll(async () => (await uiProbe(page)).objects.some(({ volumes }) => volumes[0]?.name === "Embossed text"))
    .toBe(true);
});

test("emboss writes font names and opens original bundled-font projects by face name", async ({ page }) => {
  test.setTimeout(600_000);
  const work = fresh("emboss-text", "font-names");
  await openPrism(page);
  const dialog = await createTextObject(page);
  await dialog.getByLabel("Text", { exact: true }).fill("Cross");
  await dialog.getByRole("button", { name: "Done", exact: true }).click();
  const saved = `${work}saved.3mf`;
  await saveProject(page, saved);
  const xml = config(saved);
  expect(xml).toContain('text="Cross"');
  expect(xml).toContain('font_descriptor="HarmonyOS_Sans_SC_Regular.ttf"');
  expect(xml).toContain('face_name="HarmonyOS Sans SC"');
  expect(xml).toMatch(/family="[^"]+"/);
  const original = withProject(saved, (value) =>
    value
      .replace('font_descriptor="HarmonyOS_Sans_SC_Regular.ttf"', 'font_descriptor="HarmonyOS Sans SC Regular"')
      .replace('font_descriptor_type="file_name"', 'font_descriptor_type="wx_win_font_descr"'),
  );
  const originalPath = `${work}original.3mf`;
  const { writeFileSync } = await import("node:fs");
  writeFileSync(originalPath, original);

  await openApp(page);
  await importProject(page, "original.3mf", new Uint8Array(readFileSync(originalPath)));
  await objectRow(page, "Embossed text").click();
  const digestImported = withVolume(await uiProbe(page), "Cross")?.volumes[0]?.digest;
  await gizmoButton(page).click();
  await expect(panel(page)).toBeVisible();
  await expect(panel(page).getByRole("alert")).toHaveCount(0);
  const text = panel(page).getByLabel("Text", { exact: true });
  await expect(text).toHaveValue("Cross");
  await expect(text).toBeEnabled();
  expect(digestImported).toBeDefined();
  expect(withVolume(await uiProbe(page), "Cross")?.volumes[0]?.digest).toBe(digestImported);
  await text.fill("Cross edited");
  await expect.poll(async () => withVolume(await uiProbe(page), "Cross edited") !== undefined).toBe(true);
});

test("emboss unknown font uses the original warning with Apply, saves no font bytes and reopens from IndexedDB", async ({
  page,
}) => {
  test.setTimeout(600_000);
  const work = fresh("emboss-text", "missing-font");
  await openPrism(page);
  const dialog = await createTextObject(page);
  await dialog.getByLabel("Text", { exact: true }).fill("Old");
  await expect.poll(async () => withVolume(await uiProbe(page), "Old") !== undefined).toBe(true);
  await dialog.getByRole("button", { name: "Done", exact: true }).click();
  const base = `${work}base.3mf`;
  await saveProject(page, base);
  const missing = withProject(base, (xml) =>
    xml.replaceAll(FONT, "MissingFont.ttf").replace('face_name="HarmonyOS Sans SC"', 'face_name="MissingFont"'),
  );

  await openApp(page);
  await importProject(page, "missing.3mf", missing);
  await objectRow(page, "Embossed text").click();
  await gizmoButton(page).click();
  const alert = panel(page).getByRole("alert");
  await expect(alert).toContainText(
    'Can\'t load exactly same font ("MissingFont.ttf"). Application selected a similar one (',
  );
  await expect(alert).toContainText("You have to specify font for enable edit text.");
  await expect(panel(page).getByLabel("Text", { exact: true })).toBeDisabled();
  await panel(page).getByLabel("Font", { exact: true }).selectOption("Sarabun-Medium.ttf");
  await panel(page).getByRole("button", { name: "Apply", exact: true }).click();
  await expect(alert).toHaveCount(0);
  const text = panel(page).getByLabel("Text", { exact: true });
  await expect(text).toBeEnabled();
  await panel(page).getByLabel("Text", { exact: true }).fill("New");
  await expect.poll(async () => withVolume(await uiProbe(page), "New") !== undefined).toBe(true);
  await panel(page).getByRole("button", { name: "Done", exact: true }).click();
  const saved = `${work}saved.3mf`;
  await saveProject(page, saved);
  const xml = config(saved);
  expect(xml).toContain('text="New"');
  expect(xml).toContain('font_descriptor="Sarabun-Medium.ttf"');
  expect(xml).toContain('face_name="Sarabun"');
  expect(xml).toContain('weight="medium"');
  expect(Object.keys(unzipSync(readFileSync(saved))).some((name) => /\.(ttf|ttc|otf)$/i.test(name))).toBe(false);
});

test("emboss stored user font is found by file name from a full path descriptor", async ({ page }) => {
  test.setTimeout(600_000);
  await openPrism(page);
  const dialog = await createTextObject(page);
  await dialog.locator('input[type="file"]').setInputFiles({
    name: "MyCustomFont.ttf",
    mimeType: "font/ttf",
    buffer: readFileSync(USER_FONT),
  });
  await expect(dialog.getByLabel("Font", { exact: true })).toHaveValue("MyCustomFont.ttf");
  await dialog.getByLabel("Text", { exact: true }).fill("Stored");
  await expect.poll(async () => withVolume(await uiProbe(page), "Stored") !== undefined).toBe(true);
  await dialog.getByRole("button", { name: "Done", exact: true }).click();
  const base = fresh("emboss-text", "stored-full-path") + "base.3mf";
  await saveProject(page, base);
  const fullPath = withProject(base, (xml) =>
    xml.replace('font_descriptor="MyCustomFont.ttf"', 'font_descriptor="/elsewhere/fonts/MyCustomFont.ttf"'),
  );
  await openApp(page);
  await importProject(page, "full-path.3mf", fullPath);
  await objectRow(page, "Embossed text").click();
  await gizmoButton(page).click();
  await expect(panel(page)).toBeVisible();
  await expect(panel(page).getByRole("alert")).toHaveCount(0);
  await expect(panel(page).getByLabel("Text", { exact: true })).toHaveValue("Stored");
  await expect(panel(page).getByLabel("Text", { exact: true })).toBeEnabled();
});

test("emboss font storage failure is shown", async ({ page }) => {
  test.setTimeout(600_000);
  await openPrism(page);
  const dialog = await createTextObject(page);
  await page.evaluate(() => {
    Object.defineProperty(window, "indexedDB", {
      configurable: true,
      value: {
        open() {
          throw new DOMException("storage blocked", "SecurityError");
        },
      },
    });
  });
  await dialog.locator('input[type="file"]').setInputFiles({
    name: "Blocked.ttf",
    mimeType: "font/ttf",
    buffer: readFileSync(USER_FONT),
  });
  await expect(dialog.getByRole("alert")).toContainText("could not be stored in this browser");
});

test("emboss saves metadata without font bytes, undoes text edits and slices like OrcaSlicer", async ({ page }) => {
  test.setTimeout(600_000);
  const work = fresh("emboss-text", "slice");
  await openPrism(page);
  const dialog = await createTextObject(page);
  const text = dialog.getByLabel("Text", { exact: true });
  await text.fill("Ab");
  await expect.poll(async () => withVolume(await uiProbe(page), "Ab") !== undefined).toBe(true);
  const afterText = withVolume(await uiProbe(page), "Ab")!;
  await commitNumber(dialog.getByLabel("Height", { exact: true }), "6");
  await expect
    .poll(async () => withVolume(await uiProbe(page), "Ab")?.volumes[0]?.digest)
    .not.toBe(afterText.volumes[0]?.digest);
  const height6 = withVolume(await uiProbe(page), "Ab")!;
  await commitNumber(dialog.getByLabel("Depth", { exact: true }), "2");
  await expect
    .poll(async () => withVolume(await uiProbe(page), "Ab")?.volumes[0]?.digest)
    .not.toBe(height6.volumes[0]?.digest);
  const edited = withVolume(await uiProbe(page), "Ab")!;
  await dialog.getByRole("heading", { name: "Emboss", exact: true }).click();
  await page.keyboard.press("Control+z");
  await expect
    .poll(async () => withVolume(await uiProbe(page), "Ab")?.volumes[0]?.digest)
    .toBe(height6.volumes[0]?.digest);
  await expect(dialog.getByLabel("Depth", { exact: true })).toHaveValue("1");
  await page.keyboard.press("Control+y");
  await expect
    .poll(async () => withVolume(await uiProbe(page), "Ab")?.volumes[0]?.digest)
    .toBe(edited.volumes[0]?.digest);
  await expect(dialog.getByLabel("Depth", { exact: true })).toHaveValue("2");
  await page.keyboard.press("Control+z");
  await expect
    .poll(async () => withVolume(await uiProbe(page), "Ab")?.volumes[0]?.digest)
    .toBe(height6.volumes[0]?.digest);
  await expect(dialog.getByLabel("Depth", { exact: true })).toHaveValue("1");
  await commitNumber(dialog.getByLabel("Height", { exact: true }), "7");
  await expect
    .poll(async () => withVolume(await uiProbe(page), "Ab")?.volumes[0]?.digest)
    .not.toBe(height6.volumes[0]?.digest);
  const undone = `${work}undone-depth.3mf`;
  await saveProject(page, undone);
  expect(config(undone)).toContain('line_height="7"');
  expect(config(undone)).toContain('depth="1"');
  await commitNumber(dialog.getByLabel("Height", { exact: true }), "6");
  await expect
    .poll(async () => withVolume(await uiProbe(page), "Ab")?.volumes[0]?.digest)
    .toBe(height6.volumes[0]?.digest);
  await commitNumber(dialog.getByLabel("Depth", { exact: true }), "2");
  await expect
    .poll(async () => withVolume(await uiProbe(page), "Ab")?.volumes[0]?.digest)
    .toBe(edited.volumes[0]?.digest);
  await dialog.getByRole("button", { name: "Done", exact: true }).click();
  const saved = `${work}saved.3mf`;
  await saveProject(page, saved);
  const xml = config(saved);
  expect(xml).toContain('text="Ab"');
  expect(xml).toContain('font_descriptor="HarmonyOS_Sans_SC_Regular.ttf"');
  expect(xml).toContain('line_height="6"');
  expect(xml).toContain('depth="2"');
  expect(Object.keys(unzipSync(readFileSync(saved))).some((name) => /\.(ttf|ttc|otf)$/i.test(name))).toBe(false);
  const capture = `${work}browser.gcode`;
  await sliceAndExport(page, capture);
  expectNativeSlice(capture, saved);
});

test("emboss per glyph and from surface fields save, reopen and slice like OrcaSlicer", async ({ page }) => {
  test.setTimeout(900_000);
  const work = fresh("emboss-surface", "text");
  await openPrism(page);
  await objectRow(page, "cube10.stl").click({ button: "right" });
  const menu = page.getByRole("menu", { name: "Object menu" });
  await menu.getByRole("menuitem", { name: "Add Part", exact: true }).click();
  await menu.getByRole("menuitem", { name: "Text", exact: true }).click();
  const dialog = panel(page);
  await expect(dialog).toBeVisible();
  const perGlyph = dialog.getByLabel("Per glyph", { exact: true });
  const fromSurface = dialog.getByLabel("From surface", { exact: true });
  await expect(perGlyph).toBeVisible();
  await expect(perGlyph).toBeEnabled();
  await expect(perGlyph).not.toBeChecked();
  await expect(fromSurface).toBeVisible();
  await expect(fromSurface).toBeEnabled();
  const before = withVolume(await uiProbe(page), "Embossed text")!.volumes.find(
    ({ name }) => name === "Embossed text",
  )!;
  await commitNumber(fromSurface, "-0.5");
  await expect(fromSurface).toHaveValue("-0.5");
  await expect
    .poll(async () => {
      const volume = withVolume(await uiProbe(page), "Embossed text")?.volumes.find(
        ({ name }) => name === "Embossed text",
      );
      return volume?.matrix[14];
    })
    .not.toBe(before.matrix[14]);
  const flatDigest = withVolume(await uiProbe(page), "Embossed text")?.volumes.find(
    ({ name }) => name === "Embossed text",
  )?.digest;
  await perGlyph.check();
  await expect(perGlyph).toBeChecked();
  await expect
    .poll(async () => {
      const volume = withVolume(await uiProbe(page), "Embossed text")?.volumes.find(
        ({ name }) => name === "Embossed text",
      );
      return volume?.digest;
    })
    .not.toBe(flatDigest);
  await expect(fromSurface).toHaveValue("-0.5");
  await dialog.getByRole("button", { name: "Done", exact: true }).click();
  const saved = `${work}saved.3mf`;
  await saveProject(page, saved);
  expect(config(saved)).toContain('per_glyph="1"');
  await openApp(page);
  await importProject(page, "saved.3mf", new Uint8Array(readFileSync(saved)));
  const toggle = objectList(page).getByRole("button", { name: "Toggle parts" }).first();
  if ((await objectList(page).locator(".object-row.object-part").count()) === 0) await toggle.click();
  await partRow(page, "Embossed text").click({ button: "right" });
  await page
    .getByRole("menu", { name: "Object menu" })
    .getByRole("menuitem", { name: "Edit text", exact: true })
    .click();
  await expect(panel(page).getByLabel("Per glyph", { exact: true })).toBeChecked();
  const capture = `${work}browser.gcode`;
  await sliceAndExport(page, capture);
  expectNativeSlice(capture, saved);
});

test("emboss undo removing the text volume closes the window without an error", async ({ page }) => {
  test.setTimeout(600_000);
  await openPrism(page);
  await objectRow(page, "cube10.stl").click({ button: "right" });
  const menu = page.getByRole("menu", { name: "Object menu" });
  await menu.getByRole("menuitem", { name: "Add Part", exact: true }).click();
  await menu.getByRole("menuitem", { name: "Text", exact: true }).click();
  await expect(panel(page)).toBeVisible();
  await expect.poll(async () => (await uiProbe(page)).objects[0].volumes.length).toBe(2);
  await panel(page).getByRole("heading", { name: "Emboss", exact: true }).click();
  await page.keyboard.press("Control+z");
  await expect(panel(page)).toHaveCount(0);
  expect((await uiProbe(page)).objects[0].volumes).toHaveLength(1);
  await expect(page.getByTestId("tool-error-notice")).toHaveCount(0);
});

test("emboss edits follow the volume ids after undo and redo shift the part indices", async ({ page }) => {
  test.setTimeout(600_000);
  await openPrism(page);
  await objectRow(page, "cube10.stl").click({ button: "right" });
  let menu = page.getByRole("menu", { name: "Object menu" });
  await menu.getByRole("menuitem", { name: "Add Negative Part", exact: true }).click();
  await menu.getByRole("menuitem", { name: "Text", exact: true }).click();
  let dialog = panel(page);
  await expect(dialog).toBeVisible();
  await dialog.getByLabel("Text", { exact: true }).fill("Cut");
  await expect.poll(async () => withVolume(await uiProbe(page), "Cut") !== undefined).toBe(true);
  await dialog.getByRole("button", { name: "Done", exact: true }).click();
  await expect(dialog).toHaveCount(0);

  await objectRow(page, "cube10.stl").click({ button: "right" });
  menu = page.getByRole("menu", { name: "Object menu" });
  await menu.getByRole("menuitem", { name: "Add Part", exact: true }).click();
  await menu.getByRole("menuitem", { name: "Text", exact: true }).click();
  dialog = panel(page);
  await expect(dialog).toBeVisible();
  await dialog.getByLabel("Text", { exact: true }).fill("Alpha");
  await expect.poll(async () => withVolume(await uiProbe(page), "Alpha") !== undefined).toBe(true);
  await dialog.getByRole("button", { name: "Done", exact: true }).click();
  await expect(dialog).toHaveCount(0);

  const toggle = objectList(page).getByRole("button", { name: "Toggle parts" }).first();
  if ((await objectList(page).locator(".object-row.object-part").count()) === 0) await toggle.click();
  const cutDigest = (await uiProbe(page)).objects[0].volumes.find(({ name }) => name === "Cut")!.digest;
  const alphaDigest = (await uiProbe(page)).objects[0].volumes.find(({ name }) => name === "Alpha")!.digest;
  const deleteCut = async () => {
    await partRow(page, "Cut").click({ button: "right" });
    await page
      .getByRole("menu", { name: "Object menu" })
      .getByRole("menuitem", { name: "Edit text", exact: true })
      .click();
    const cutPanel = panel(page);
    await expect(cutPanel).toBeVisible();
    await cutPanel.getByLabel("Text", { exact: true }).fill("");
    await clickEmptyBed(page);
    await expect(cutPanel).toHaveCount(0);
    await expect.poll(async () => withVolume(await uiProbe(page), "Cut") === undefined).toBe(true);
  };
  await deleteCut();

  await partRow(page, "Alpha").click({ button: "right" });
  await page
    .getByRole("menu", { name: "Object menu" })
    .getByRole("menuitem", { name: "Edit text", exact: true })
    .click();
  dialog = panel(page);
  await expect(dialog).toBeVisible();
  await dialog.getByRole("heading", { name: "Emboss", exact: true }).click();
  await page.keyboard.press("Control+z");
  await expect.poll(async () => withVolume(await uiProbe(page), "Cut") !== undefined).toBe(true);
  await partRow(page, "Alpha").click();
  await expect(dialog.getByLabel("Text", { exact: true })).toHaveValue("Alpha");
  await commitNumber(dialog.getByLabel("Height", { exact: true }), "6");
  await expect
    .poll(async () => (await uiProbe(page)).objects[0].volumes.find(({ name }) => name === "Alpha")?.digest)
    .not.toBe(alphaDigest);
  expect((await uiProbe(page)).objects[0].volumes.find(({ name }) => name === "Cut")?.digest).toBe(cutDigest);
  await dialog.getByRole("button", { name: "Done", exact: true }).click();
  await expect(dialog).toHaveCount(0);

  await deleteCut();
  await partRow(page, "Alpha").click({ button: "right" });
  await page
    .getByRole("menu", { name: "Object menu" })
    .getByRole("menuitem", { name: "Edit text", exact: true })
    .click();
  dialog = panel(page);
  await expect(dialog).toBeVisible();
  const editedDigest = (await uiProbe(page)).objects[0].volumes.find(({ name }) => name === "Alpha")!.digest;
  await dialog.getByRole("heading", { name: "Emboss", exact: true }).click();
  await page.keyboard.press("Control+z");
  await expect.poll(async () => withVolume(await uiProbe(page), "Cut") !== undefined).toBe(true);
  await page.keyboard.press("Control+y");
  await expect.poll(async () => withVolume(await uiProbe(page), "Cut") === undefined).toBe(true);
  await partRow(page, "Alpha").click();
  await expect(dialog.getByLabel("Text", { exact: true })).toHaveValue("Alpha");
  await commitNumber(dialog.getByLabel("Height", { exact: true }), "7");
  await expect
    .poll(async () => (await uiProbe(page)).objects[0].volumes.find(({ name }) => name === "Alpha")?.digest)
    .not.toBe(editedDigest);
  expect((await uiProbe(page)).objects[0].volumes.some(({ name }) => name === "Cut")).toBe(false);
});

test("emboss double click opens a text and leaves an open Cut tool alone", async ({ page }) => {
  test.setTimeout(600_000);
  await openPrism(page);
  await page.keyboard.press("Escape");
  await clickEmptyBed(page, "right");
  await page.getByRole("menu", { name: "Default menu" }).getByRole("menuitem", { name: "Text", exact: true }).click();
  const dialog = panel(page);
  await expect(dialog).toBeVisible();
  await dialog.getByLabel("Text", { exact: true }).fill("H");
  await commitNumber(dialog.getByLabel("Height", { exact: true }), "20");
  await expect.poll(async () => withVolume(await uiProbe(page), "H") !== undefined).toBe(true);
  await dialog.getByRole("button", { name: "Done", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  await page.keyboard.press("Escape");
  const box = await page.locator('[data-testid="viewport"]:visible').boundingBox();
  if (!box) throw new Error("no viewport");
  const center = [box.x + box.width * 0.488, box.y + box.height * 0.4955] as const;
  await page.mouse.click(center[0], center[1]);
  await page.mouse.dblclick(center[0], center[1]);
  await expect(panel(page)).toBeVisible();
  await expect(panel(page).getByLabel("Text", { exact: true })).toHaveValue("H");
  await panel(page).getByRole("button", { name: "Done", exact: true }).click();
  await expect(panel(page)).toHaveCount(0);

  await objectRow(page, "cube10.stl").click();
  await page.getByRole("toolbar", { name: "Gizmos" }).getByRole("button", { name: "Cut", exact: true }).click();
  const cut = page.locator(".cut-panel");
  await expect(cut).toBeVisible();
  await page.mouse.dblclick(center[0], center[1]);
  await expect(cut).toBeVisible();
  await expect(panel(page)).toHaveCount(0);
});

test("emboss bold and italic show the finished state without a bold face", async ({ page }) => {
  test.setTimeout(600_000);
  await openPrism(page);
  const dialog = await createTextObject(page);
  await dialog.locator('input[type="file"]').setInputFiles({
    name: "texgyreheros-regular.otf",
    mimeType: "font/otf",
    buffer: readFileSync(NO_BOLD_FONT),
  });
  await expect(dialog.getByLabel("Font", { exact: true })).toHaveValue("texgyreheros-regular.otf");
  const bold = dialog.getByRole("button", { name: "Bold", exact: true });
  const italic = dialog.getByRole("button", { name: "Italic", exact: true });
  await expect(bold).toHaveAttribute("title", "Set bold");
  await bold.click();
  await expect(bold).toHaveAttribute("title", "Unset bold");
  await expect(bold).toHaveAttribute("aria-pressed", "true");
  await bold.click();
  await expect(bold).toHaveAttribute("title", "Set bold");
  await expect(bold).toHaveAttribute("aria-pressed", "false");
  await expect(italic).toHaveAttribute("title", "Set italic");
  await italic.click();
  await expect(italic).toHaveAttribute("title", "Unset italic");
  await expect(italic).toHaveAttribute("aria-pressed", "true");
  await italic.click();
  await expect(italic).toHaveAttribute("title", "Set italic");
  await expect(italic).toHaveAttribute("aria-pressed", "false");
});

test("emboss text creation reports a font download failure", async ({ page }) => {
  test.setTimeout(600_000);
  await openPrism(page);
  await page.route("**/fonts/HarmonyOS_Sans_SC_Regular.ttf", (route) => route.abort());
  await gizmoButton(page).click();
  const notice = page.getByTestId("tool-error-notice");
  await expect(notice).toContainText('Font "HarmonyOS_Sans_SC_Regular.ttf" could not be downloaded.');
  await expect(panel(page)).toHaveCount(0);
  await expect
    .poll(async () => (await uiProbe(page)).objects.some(({ volumes }) => volumes.some(({ isText }) => isText)))
    .toBe(false);
  await notice.getByRole("button", { name: "Close" }).click();
  await objectRow(page, "cube10.stl").click({ button: "right" });
  const menu = page.getByRole("menu", { name: "Object menu" });
  await menu.getByRole("menuitem", { name: "Add Part", exact: true }).click();
  await menu.getByRole("menuitem", { name: "Text", exact: true }).click();
  await expect(notice).toContainText('Font "HarmonyOS_Sans_SC_Regular.ttf" could not be downloaded.');
  await expect(panel(page)).toHaveCount(0);
});
