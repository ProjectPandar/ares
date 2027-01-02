// SVG emboss in the browser: the window matches the OrcaSlicer 2.5.5 SVG gizmo.
import { readFileSync } from "node:fs";
import { expect } from "@playwright/test";
import { strFromU8, unzipSync } from "fflate";
import { fresh, saveProject, sliceAndExport, expectNativeSlice } from "./colourPaintingProject";
import { test } from "./failureDiagnostics";
import { openApp, uiProbe } from "./platerOpsOracle";
import {
  SQUARE,
  STAR,
  WARN,
  addSvgObject,
  addSvgPart,
  chooseSvg,
  clickEmptyBed,
  commitNumber,
  config,
  fileMenu,
  importProject,
  objectList,
  objectRow,
  openPrism,
  panel,
  partRow,
} from "./svgWindowSupport";

test("svg default menu adds an object and the window shows depth and size", async ({ page }) => {
  test.setTimeout(600_000);
  await openPrism(page);
  const before = await uiProbe(page);
  await addSvgObject(page, "star.svg", STAR);
  expect((await uiProbe(page)).objects).toHaveLength(before.objects.length + 1);
  await expect(panel(page)).toContainText("star.svg");
  await expect(panel(page).getByRole("img", { name: "SVG preview" })).toBeVisible();
  await expect(panel(page).getByLabel("Depth", { exact: true })).toHaveValue("10");
  await expect(panel(page).getByRole("slider", { name: "Width", exact: true })).toBeVisible();
  await expect(panel(page).getByRole("button", { name: "Lock aspect ratio", exact: true })).toHaveAttribute(
    "aria-pressed",
    "true",
  );
  await expect(panel(page).getByRole("radio", { name: "Join", exact: true })).toHaveCount(0);
  await expect(panel(page).getByTestId("svg-warnings")).toHaveCount(0);
  await page.keyboard.press("Escape");
  await expect(panel(page)).toHaveCount(0);
});

test("svg object menu adds part negative and modifier and Operation changes the type", async ({ page }) => {
  test.setTimeout(600_000);
  await openPrism(page);
  await addSvgPart(page, "Add Negative Part", "star.svg", STAR);
  await expect
    .poll(async () => (await uiProbe(page)).objects[0].volumes.some(({ type }) => type === "NegativeVolume"))
    .toBe(true);
  const volume = (await uiProbe(page)).objects[0].volumes.find(({ type }) => type === "NegativeVolume")!;
  await expect(panel(page).getByRole("radio", { name: "Cut", exact: true })).toBeChecked();
  await expect(panel(page).getByRole("radio", { name: "Modifier", exact: true })).toHaveCount(0);
  await panel(page).getByRole("radio", { name: "Join", exact: true }).check();
  await expect
    .poll(async () => (await uiProbe(page)).objects[0].volumes.find(({ id }) => id === volume.id)?.type)
    .toBe("ModelPart");
  await expect(panel(page)).toBeVisible();
  await page.getByRole("slider", { name: "Settings mode" }).focus();
  await page.keyboard.press("End");
  await panel(page).getByRole("radio", { name: "Modifier", exact: true }).check();
  await expect
    .poll(async () => (await uiProbe(page)).objects[0].volumes.find(({ id }) => id === volume.id)?.type)
    .toBe("ParameterModifier");
  await expect(panel(page).getByRole("radio", { name: "Modifier", exact: true })).toBeChecked();
  await page.keyboard.press("Escape");
  await expect(panel(page)).toHaveCount(0);
});

test("svg Edit SVG and file menu change, forget, save as and bake", async ({ page }) => {
  test.setTimeout(600_000);
  const work = fresh("svg-window", "files");
  await openPrism(page);
  await addSvgPart(page, "Add Negative Part", "star.svg", STAR);
  await page.keyboard.press("Escape");
  await expect(panel(page)).toHaveCount(0);
  const toggle = objectList(page).getByRole("button", { name: "Toggle parts" }).first();
  if ((await objectList(page).locator(".object-row.object-part").count()) === 0) await toggle.click();
  await partRow(page, "star").click({ button: "right" });
  await page
    .getByRole("menu", { name: "Object menu" })
    .getByRole("menuitem", { name: "Edit SVG", exact: true })
    .click();
  await expect(panel(page)).toBeVisible();
  await expect(panel(page)).toContainText("star.svg");

  await panel(page).getByRole("button", { name: "File options", exact: true }).click();
  await chooseSvg(
    page,
    () =>
      fileMenu(page)
        .getByRole("menuitem", { name: /^Change file/ })
        .click(),
    "bad.png",
    STAR,
  );
  await expect(panel(page).getByRole("alert")).toContainText(
    'Filename has to end with ".svg" but you selected bad.png',
  );

  await panel(page).getByRole("button", { name: "File options", exact: true }).click();
  await chooseSvg(
    page,
    () =>
      fileMenu(page)
        .getByRole("menuitem", { name: /^Change file/ })
        .click(),
    "square.svg",
    SQUARE,
  );
  await expect(panel(page)).toContainText("square.svg");
  await expect(panel(page).getByRole("alert")).toHaveCount(0);

  await panel(page).getByRole("button", { name: "File options", exact: true }).click();
  await fileMenu(page).getByRole("menuitem", { name: "Forget the file path", exact: true }).click();
  await expect(panel(page)).toContainText("square.svg");
  await panel(page).getByRole("button", { name: "File options", exact: true }).click();
  await expect(fileMenu(page).getByRole("menuitem", { name: "Forget the file path", exact: true })).toBeDisabled();
  await page.keyboard.press("Escape");

  await panel(page).getByRole("button", { name: "File options", exact: true }).click();
  const downloadPromise = page.waitForEvent("download");
  await fileMenu(page)
    .getByRole("menuitem", { name: /^Save as/ })
    .click();
  const download = await downloadPromise;
  expect(download.suggestedFilename()).toMatch(/square\.svg$/);
  const savedSvg = readFileSync((await download.path())!);
  expect(strFromU8(new Uint8Array(savedSvg))).toBe(SQUARE);

  const saved = `${work}saved.3mf`;
  await saveProject(page, saved);
  expect(config(saved)).toContain('filepath3mf="3D/square.svg"');

  await panel(page).getByRole("button", { name: "File options", exact: true }).click();
  await fileMenu(page).getByRole("menuitem", { name: "Bake", exact: true }).click();
  await expect(panel(page)).toHaveCount(0);
  await partRow(page, "star").click({ button: "right" });
  await expect(
    page.getByRole("menu", { name: "Object menu" }).getByRole("menuitem", { name: "Edit SVG", exact: true }),
  ).toHaveCount(0);
});

test("svg depth and size commit, clamp, lock ratio, reset and undo one edit", async ({ page }) => {
  test.setTimeout(600_000);
  const work = fresh("svg-window", "size");
  await openPrism(page);
  await addSvgPart(page, "Add Negative Part", "star.svg", STAR);
  const dialog = panel(page);
  const volume = (await uiProbe(page)).objects[0].volumes.find(({ type }) => type === "NegativeVolume")!;
  const depth = dialog.getByLabel("Depth", { exact: true });
  await depth.click();
  await depth.fill("");
  await depth.press("Enter");
  await expect(depth).toHaveValue("10");
  await commitNumber(depth, "0");
  await expect(depth).toHaveValue("0.01");
  await commitNumber(depth, "20000");
  await expect(depth).toHaveValue("10000");
  await commitNumber(depth, "2");
  await expect(depth).toHaveValue("2");
  await expect
    .poll(async () => (await uiProbe(page)).objects[0].volumes.some(({ type }) => type === "NegativeVolume"))
    .toBe(true);

  const slider = dialog.getByRole("slider", { name: "Width", exact: true });
  const initial = Number(await slider.inputValue());
  await slider.fill("40");
  await expect(slider).toHaveValue("40");
  await expect(dialog.getByRole("button", { name: "Reset scale", exact: true })).toBeEnabled();
  await dialog.getByRole("button", { name: "Lock aspect ratio", exact: true }).click();
  await expect(dialog.getByRole("button", { name: "Lock aspect ratio", exact: true })).toHaveAttribute(
    "aria-pressed",
    "false",
  );
  const width = dialog.getByLabel("Width", { exact: true });
  const height = dialog.getByLabel("Height", { exact: true });
  await expect(width).toHaveValue("40");
  await expect(height).toBeVisible();
  const heightValue = Number(await height.inputValue());
  expect(heightValue).toBeGreaterThan(initial);
  await commitNumber(width, "30");
  await expect(width).toHaveValue("30");
  await expect(height).toHaveValue(String(heightValue));
  await dialog.getByRole("button", { name: "Reset scale", exact: true }).click();
  await expect(width).toHaveValue(String(initial));
  await expect(dialog.getByRole("button", { name: "Reset scale", exact: true })).toHaveCount(0);
  await expect
    .poll(async () => (await uiProbe(page)).objects[0].volumes.find(({ id }) => id === volume.id)?.matrix[0])
    .toBeCloseTo(1, 6);

  await page.keyboard.press("Control+z");
  await expect(dialog.getByRole("button", { name: "Reset scale", exact: true })).toBeEnabled();
  await page.keyboard.press("Control+y");
  await expect(dialog.getByRole("button", { name: "Reset scale", exact: true })).toHaveCount(0);
  const beforeDepth = (await uiProbe(page)).objects[0].volumes.find(({ id }) => id === volume.id)?.digest;
  await commitNumber(depth, "4");
  await expect
    .poll(async () => (await uiProbe(page)).objects[0].volumes.find(({ id }) => id === volume.id)?.digest)
    .not.toBe(beforeDepth);
  await page.keyboard.press("Control+z");
  await expect(depth).toHaveValue("2");
  await page.keyboard.press("Control+y");
  await expect(depth).toHaveValue("4");
  await page.keyboard.press("Escape");
  const saved = `${work}saved.3mf`;
  await saveProject(page, saved);
  expect(config(saved)).toContain('depth="4"');
});

test("svg mirror, operation and closing after a pending edit", async ({ page }) => {
  test.setTimeout(600_000);
  const work = fresh("svg-window", "mirror");
  await openPrism(page);
  await addSvgPart(page, "Add Negative Part", "star.svg", STAR);
  const dialog = panel(page);
  const volume = (await uiProbe(page)).objects[0].volumes.find(({ type }) => type === "NegativeVolume")!;
  const before = volume.matrix;
  await dialog.getByRole("button", { name: "Mirror vertically", exact: true }).click();
  await expect
    .poll(async () => (await uiProbe(page)).objects[0].volumes.find(({ id }) => id === volume.id)?.matrix[0])
    .toBe(-before[0]);
  await dialog.getByRole("button", { name: "Mirror horizontally", exact: true }).click();
  await expect
    .poll(async () => (await uiProbe(page)).objects[0].volumes.find(({ id }) => id === volume.id)?.matrix[5])
    .toBe(-before[5]);
  await page.keyboard.press("Control+z");
  await expect
    .poll(async () => (await uiProbe(page)).objects[0].volumes.find(({ id }) => id === volume.id)?.matrix[5])
    .toBe(before[5]);
  await page.keyboard.press("Control+y");

  await dialog.getByRole("radio", { name: "Join", exact: true }).check();
  await expect
    .poll(async () => (await uiProbe(page)).objects[0].volumes.find(({ id }) => id === volume.id)?.type)
    .toBe("ModelPart");
  const depth = dialog.getByLabel("Depth", { exact: true });
  await depth.fill("3");
  await clickEmptyBed(page);
  await expect(dialog).toHaveCount(0);
  const saved = `${work}saved.3mf`;
  await saveProject(page, saved);
  expect(config(saved)).toContain('depth="3"');
});

test("svg warning shows the original tooltip and survives save and reopen", async ({ page }) => {
  test.setTimeout(600_000);
  const work = fresh("svg-window", "warning");
  await openPrism(page);
  await addSvgObject(page, "warning.svg", WARN);
  const warnings = panel(page).getByTestId("svg-warnings");
  await expect(warnings).toHaveAttribute("title", /Fill of shape \(\) contains unsupported: Opacity \(0\.4\)\./);
  await expect(warnings).toHaveAttribute("title", /Stroke of shape \(\) is too thin \(minimal width is 0\.001 mm\)\./);
  const saved = `${work}saved.3mf`;
  await saveProject(page, saved);
  const entries = unzipSync(readFileSync(saved));
  expect(strFromU8(entries["3D/warning.svg"])).toBe(WARN);
  expect(config(saved)).toContain('filepath3mf="3D/warning.svg"');
  expect(Object.keys(entries).some((name) => /\.(ttf|ttc|otf)$/i.test(name))).toBe(false);
  await openApp(page);
  await importProject(page, "saved.3mf", new Uint8Array(readFileSync(saved)));
  await objectRow(page, "warning").click({ button: "right" });
  await page
    .getByRole("menu", { name: "Object menu" })
    .getByRole("menuitem", { name: "Edit SVG", exact: true })
    .click();
  await expect(panel(page).getByTestId("svg-warnings")).toHaveAttribute("title", /Opacity \(0\.4\)/);
});

test("svg drop adds an object and opens the window", async ({ page }) => {
  test.setTimeout(600_000);
  await openPrism(page);
  const before = await uiProbe(page);
  await page.getByTestId("workspace").evaluate((workspace, svg) => {
    const dataTransfer = new DataTransfer();
    dataTransfer.items.add(new File([svg], "dropped.svg", { type: "image/svg+xml" }));
    workspace.dispatchEvent(new DragEvent("dragover", { dataTransfer, bubbles: true, cancelable: true }));
    workspace.dispatchEvent(new DragEvent("drop", { dataTransfer, bubbles: true, cancelable: true }));
  }, STAR);
  await expect(panel(page)).toBeVisible();
  await expect.poll(async () => (await uiProbe(page)).objects.length).toBe(before.objects.length + 1);
  await expect(panel(page)).toContainText("dropped.svg");
});

test("svg double click on an SVG part opens the window", async ({ page }) => {
  test.setTimeout(600_000);
  await openPrism(page);
  await addSvgObject(page, "star.svg", STAR);
  await page.keyboard.press("Escape");
  await expect(panel(page)).toHaveCount(0);
  const box = await page.locator('[data-testid="viewport"]:visible').boundingBox();
  if (!box) throw new Error("no viewport");
  await page.mouse.dblclick(box.x + box.width * 0.5, box.y + box.height * 0.5);
  await expect(panel(page)).toBeVisible();
  await expect(panel(page)).toContainText("star.svg");
});

test("svg saves the SVG inside the 3MF, reopens it and slices like OrcaSlicer", async ({ page }) => {
  test.setTimeout(600_000);
  const work = fresh("svg-window", "slice");
  await openPrism(page);
  await addSvgPart(page, "Add Negative Part", "star.svg", STAR);
  await page.keyboard.press("Escape");
  await expect(panel(page)).toHaveCount(0);
  const saved = `${work}saved.3mf`;
  await saveProject(page, saved);
  const entries = unzipSync(readFileSync(saved));
  expect(strFromU8(entries["3D/star.svg"])).toBe(STAR);
  expect(config(saved)).toContain('filepath3mf="3D/star.svg"');
  const capture = `${work}browser.gcode`;
  await sliceAndExport(page, capture);
  expectNativeSlice(capture, saved);
});

test("svg from surface field moves the SVG and saves and reopens", async ({ page }) => {
  test.setTimeout(600_000);
  const work = fresh("emboss-surface", "svg");
  await openPrism(page);
  await addSvgPart(page, "Add Part", "star.svg", STAR);
  const dialog = panel(page);
  const fromSurface = dialog.getByLabel("From surface", { exact: true });
  await expect(fromSurface).toBeVisible();
  await expect(fromSurface).toBeEnabled();
  const beforeVolume = (await uiProbe(page)).objects[0].volumes.find(({ name }) => name !== "cube10.stl")!;
  await commitNumber(fromSurface, "-4");
  await expect(fromSurface).toHaveValue("-4");
  await expect
    .poll(async () => {
      const volume = (await uiProbe(page)).objects[0].volumes.find(({ name }) => name !== "cube10.stl");
      return volume?.matrix[14];
    })
    .not.toBe(beforeVolume.matrix[14]);
  const saved = `${work}saved.3mf`;
  await saveProject(page, saved);
  // The star's centre lies beside the cube, so the surface has no distance to it: the window keeps the typed one.
  await expect(fromSurface).toHaveValue("-4");
  await openApp(page);
  await importProject(page, "saved.3mf", new Uint8Array(readFileSync(saved)));
  const toggle = objectList(page).getByRole("button", { name: "Toggle parts" }).first();
  if ((await objectList(page).locator(".object-row.object-part").count()) === 0) await toggle.click();
  await partRow(page, "star").click({ button: "right" });
  await page
    .getByRole("menu", { name: "Object menu" })
    .getByRole("menuitem", { name: "Edit SVG", exact: true })
    .click();
  await expect(panel(page).getByLabel("From surface", { exact: true })).toBeVisible();
  const capture = `${work}browser.gcode`;
  await sliceAndExport(page, capture);
  expectNativeSlice(capture, saved);
});

test("svg distance typed with Enter is one undo step", async ({ page }) => {
  test.setTimeout(600_000);
  await openPrism(page);
  await addSvgPart(page, "Add Part", "star.svg", STAR);
  const height = async () =>
    (await uiProbe(page)).objects[0].volumes.find(({ name }) => name !== "cube10.stl")!.matrix[14];
  const before = await height();
  await commitNumber(panel(page).getByLabel("From surface", { exact: true }), "-4");
  await expect.poll(height).toBeCloseTo(before - 4, 5);
  await page.keyboard.press("Control+z");
  await expect.poll(height).toBe(before);
});
