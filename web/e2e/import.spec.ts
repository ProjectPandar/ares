import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Locator, type Page } from "@playwright/test";
import { chooseProjectDrop, pickProjectDrop, projectDropDialog } from "./projectDrop";
import { browserGcodeForHeadlessComparison } from "./browserHeadlessGcode";
import { test } from "./failureDiagnostics";
import { withoutCliGroups } from "./platerExport";
import { openedSelection, withGuiProjectOptions, withSelectedPresets } from "./selectedPresetLines";
import { shownTab } from "./shownTab";

const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));
const artifacts = fileURLToPath(new URL("../../target/web-e2e/import/", import.meta.url));
const prisms = `${repositoryRoot}tests/parity/arachne/default-prisms.3mf`;
const cube = `${repositoryRoot}tests/parity/cube10.stl`;

const sha256 = (bytes: Buffer) => createHash("sha256").update(bytes).digest("hex");

/** Drops files on the workspace through a synthetic DataTransfer, as a desktop drag would. */
async function dropFiles(page: Page, files: { name: string; bytes: Buffer }[]) {
  const payload = files.map(({ name, bytes }) => ({ name, data: bytes.toString("base64") }));
  const transfer = await page.evaluateHandle((entries) => {
    const data = new DataTransfer();
    for (const { name, data: base64 } of entries) {
      data.items.add(new File([Uint8Array.from(atob(base64), (char) => char.charCodeAt(0))], name));
    }
    return data;
  }, payload);
  const target = page.getByTestId("workspace");
  await target.dispatchEvent("dragenter", { dataTransfer: transfer });
  await target.dispatchEvent("dragover", { dataTransfer: transfer });
  await expect(page.getByTestId("drop-overlay")).toBeVisible();
  await target.dispatchEvent("drop", { dataTransfer: transfer });
  await expect(page.getByTestId("drop-overlay")).toHaveCount(0);
}

/** Fraction of viewport pixels that are saturated, i.e. model colour rather than grey bed/background. */
function modelCoverage(page: Page) {
  return shownTab(page)
    .locator("[data-testid=viewport] canvas")
    .evaluate((canvas: HTMLCanvasElement) => {
      const probe = document.createElement("canvas");
      probe.width = 320;
      probe.height = 180;
      const context = probe.getContext("2d")!;
      context.drawImage(canvas, 0, 0, 320, 180);
      const pixels = context.getImageData(0, 0, 320, 180).data;
      let saturated = 0;
      for (let index = 0; index < pixels.length; index += 4) {
        const [r, g, b] = [pixels[index], pixels[index + 1], pixels[index + 2]];
        if (Math.max(r, g, b) - Math.min(r, g, b) > 60) saturated++;
      }
      return saturated / (pixels.length / 4);
    });
}

/** FNV-1a of the full-resolution canvas pixels: changes whenever a new frame differs. */
function canvasFingerprint(page: Page) {
  return shownTab(page)
    .locator("[data-testid=viewport] canvas")
    .evaluate((canvas: HTMLCanvasElement) => {
      const copy = document.createElement("canvas");
      copy.width = canvas.width;
      copy.height = canvas.height;
      const context = copy.getContext("2d")!;
      context.drawImage(canvas, 0, 0);
      const pixels = context.getImageData(0, 0, copy.width, copy.height).data;
      let hash = 0x811c9dc5;
      for (let index = 0; index < pixels.length; index++) hash = Math.imul(hash ^ pixels[index], 0x01000193);
      return hash >>> 0;
    });
}

/**
 * Pixels of a view cube face that show the face's own background: the stage screenshot's column
 * through the face centre, decoded in the page (its label leaves the column's ends free). A face
 * the compositor dropped shows the viewport behind it instead.
 */
function paintedFacePixels(page: Page, views: Locator, png: Buffer, face: string) {
  return views.locator(`.view-cube-face.${face}`).evaluate(
    (element, src) => {
      const stage = element.closest(".view-cube-stage")!.getBoundingClientRect();
      const box = element.getBoundingClientRect();
      return new Promise<number>((resolve) => {
        const image = new Image();
        image.onload = () => {
          const probe = document.createElement("canvas");
          probe.width = image.width;
          probe.height = image.height;
          const context = probe.getContext("2d")!;
          // The face's colour as sRGB bytes, whatever its computed syntax.
          context.fillStyle = getComputedStyle(element).backgroundColor;
          context.fillRect(0, 0, 1, 1);
          const color = context.getImageData(0, 0, 1, 1).data;
          context.drawImage(image, 0, 0);
          // The screenshot is in device pixels; the box is in CSS pixels.
          const scale = image.width / stage.width;
          const column = context.getImageData(
            Math.round((box.x + box.width / 2 - stage.x) * scale),
            Math.round((box.y + box.height / 2 - stage.y - 12) * scale),
            1,
            Math.round(25 * scale),
          ).data;
          let painted = 0;
          for (let index = 0; index < column.length; index += 4)
            if (color.every((channel, offset) => offset === 3 || Math.abs(column[index + offset] - channel) <= 10))
              painted++;
          resolve(painted);
        };
        image.src = src;
      });
    },
    `data:image/png;base64,${png.toString("base64")}`,
  );
}

test("drag-drop import, object list, camera views", async ({ page }) => {
  mkdirSync(artifacts, { recursive: true });
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));
  page.on("console", (message) => {
    if (message.type() === "error") errors.push(`${message.text()} (${message.location().url})`);
  });
  const status = page.getByTestId("status");
  const rows = page.getByTestId("object-list").getByRole("treeitem");

  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });

  // Unknown endings reach the named model loader, which reports the original text.
  await dropFiles(page, [{ name: "notes.txt", bytes: Buffer.from("not a model") }]);
  await expect(status).toHaveText(
    "Import failed: Unknown file format: input file must have .stl, .obj, or .amf(.xml) extension.",
  );
  await dropFiles(page, [
    { name: "a.stl", bytes: readFileSync(cube) },
    { name: "b.stl", bytes: readFileSync(cube) },
  ]);
  await expect(
    page.getByRole("dialog", { name: "An object with multiple parts was detected", exact: true }),
  ).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(page.getByRole("dialog")).toHaveCount(0);
  // Closing the multi-file question adds the objects separately with Auto-Drop as shown.
  await expect(status).toHaveText("Ready to slice");
  await expect(rows).toHaveCount(3);

  // STL by drag-drop adds to the open project.
  await dropFiles(page, [{ name: "cube10.stl", bytes: readFileSync(cube) }]);
  await expect(status).toHaveText("Ready to slice");
  // The first-run record stores a printer: the STL opens on its bed (Plater.cpp:7149-7160), under the
  // plate node like the project below (ObjectList::reload_all_plates).
  await expect(rows).toHaveCount(4);
  await expect(rows.first()).toHaveText("Plate 1");
  await expect(rows.filter({ hasText: "cube10" })).toHaveCount(1);

  // Multi-object 3MF by drag-drop, dropped on the Preview page.
  await page.getByRole("link", { name: "Preview" }).click();
  await dropFiles(page, [{ name: "default-prisms.3mf", bytes: readFileSync(prisms) }]);
  const dropDialog = projectDropDialog(page);
  await pickProjectDrop(dropDialog, "Open as project");
  const question = page.getByRole("alertdialog", { name: "Ares - Save" });
  await expect(question).toBeVisible();
  await question.getByRole("button", { name: "No", exact: true }).click();
  await expect(page).toHaveURL(/#\/prepare$/);
  await expect(status).toHaveText("Ready to slice");
  // ObjectList::reload_all_plates: the plate node, then its objects.
  await expect(rows).toHaveCount(4);
  await expect(rows.first()).toHaveText("Plate 1");
  for (const name of ["wide.stl", "neck.stl", "hole.stl"]) await expect(rows.filter({ hasText: name })).toHaveCount(1);
  await expect(page.getByTestId("object-count")).toHaveText("3");

  // Default Prepare camera frames the plate (zoom_to_plate); Fit frames the objects (zoom_to_volumes).
  await expect.poll(() => modelCoverage(page)).toBeGreaterThan(0.001);
  const plateCoverage = await modelCoverage(page);
  await page.screenshot({ path: `${artifacts}prepare-plate.png` });
  await page.keyboard.press("ControlOrMeta+a");
  await page.getByRole("button", { name: "Fit camera to scene or selected object." }).click();
  await page.keyboard.press("Escape");
  await expect.poll(() => modelCoverage(page)).toBeGreaterThan(plateCoverage * 4);
  const fitCoverage = await modelCoverage(page);
  await page.screenshot({ path: `${artifacts}prepare-fit.png` });

  // GLCanvas3D::on_char Ctrl+digit view keys: 1 top, 3 front, 0 plate. The Top button presses
  // before the top frame draws, so wait for a settled frame that differs from the fit one
  // (data-drawing marks a queued render, Viewport.render).
  const viewport = shownTab(page).getByTestId("viewport");
  await expect(viewport).not.toHaveAttribute("data-drawing");
  const fitFrame = await canvasFingerprint(page);
  await page.keyboard.press("ControlOrMeta+1");
  await expect(
    shownTab(page).getByTestId("view-toolbar").getByRole("button", { name: "Top", pressed: true }),
  ).toBeVisible();
  await expect
    .poll(
      async () =>
        (await viewport.getAttribute("data-drawing")) === null && (await canvasFingerprint(page)) !== fitFrame,
    )
    .toBe(true);
  await page.screenshot({ path: `${artifacts}prepare-top.png` });
  // The view cube follows the camera: from the top, its Top face is square to the viewer and painted.
  const views = shownTab(page).getByTestId("view-toolbar");
  const faceBox = async (face: string) => (await views.locator(`.view-cube-face.${face}`).boundingBox())!;
  /** How far a face moved or resized on screen since `before`, in px. */
  const faceShift = async (face: string, before: Awaited<ReturnType<typeof faceBox>>) => {
    const after = await faceBox(face);
    return Math.hypot(after.x - before.x, after.y - before.y, after.width - before.width, after.height - before.height);
  };
  const top = await faceBox("top");
  expect(Math.abs(top.width - top.height)).toBeLessThan(1);
  expect(top.width).toBeGreaterThan(40);
  expect(
    await paintedFacePixels(page, views, await views.locator(".view-cube-stage").screenshot(), "top"),
  ).toBeGreaterThan(0);
  // Dragging the cube orbits the camera like a canvas drag (GLCanvas3D::on_mouse Dragging,
  // Camera::rotate_on_sphere) and turns the cube with it; the press on its Top face selects no view.
  const topFrame = await canvasFingerprint(page);
  const stage = (await views.locator(".view-cube-stage").boundingBox())!;
  await page.mouse.move(stage.x + stage.width / 2, stage.y + stage.height / 2);
  await page.mouse.down();
  await page.mouse.move(stage.x + stage.width / 2 + 60, stage.y + stage.height / 2 + 40, { steps: 6 });
  await page.mouse.up();
  await expect(views.locator("[aria-pressed=true]")).toHaveCount(0);
  expect(await faceShift("top", top)).toBeGreaterThan(1);
  await expect
    .poll(
      async () =>
        (await viewport.getAttribute("data-drawing")) === null && (await canvasFingerprint(page)) !== topFrame,
    )
    .toBe(true);
  // An orbit on the canvas turns the cube too.
  const dragged = await faceBox("top");
  const canvasBox = (await viewport.locator("canvas").boundingBox())!;
  await page.mouse.move(canvasBox.x + canvasBox.width * 0.8, canvasBox.y + canvasBox.height * 0.3);
  await page.mouse.down();
  await page.mouse.move(canvasBox.x + canvasBox.width * 0.7, canvasBox.y + canvasBox.height * 0.35, { steps: 6 });
  await page.mouse.up();
  await expect.poll(() => faceShift("top", dragged)).toBeGreaterThan(1);
  // The view cube turns its Top face to the viewer; its iso corner turns the Front face back.
  const orbited = await canvasFingerprint(page);
  await page.getByRole("button", { name: "Iso view", exact: true }).click();
  await expect(views.locator(".view-cube-corner")).toHaveAttribute("aria-pressed", "true");
  await expect
    .poll(
      async () => (await viewport.getAttribute("data-drawing")) === null && (await canvasFingerprint(page)) !== orbited,
    )
    .toBe(true);
  // The iso view shows Top, Left and Front; every face facing the viewer is painted.
  const iso = await views.locator(".view-cube-stage").screenshot({ path: `${artifacts}view-cube-iso.png` });
  for (const face of ["top", "left", "front"])
    expect(await paintedFacePixels(page, views, iso, face), `${face} face painted`).toBeGreaterThan(0);
  const isoFrame = await canvasFingerprint(page);
  await page.getByRole("button", { name: "Front" }).click();
  await expect(
    shownTab(page).getByTestId("view-toolbar").getByRole("button", { name: "Front", pressed: true }),
  ).toBeVisible();
  await expect
    .poll(
      async () =>
        (await viewport.getAttribute("data-drawing")) === null && (await canvasFingerprint(page)) !== isoFrame,
    )
    .toBe(true);
  expect(
    await paintedFacePixels(page, views, await views.locator(".view-cube-stage").screenshot(), "front"),
  ).toBeGreaterThan(0);
  await page.keyboard.press("ControlOrMeta+0");
  await expect.poll(() => modelCoverage(page)).toBeLessThan(fitCoverage / 4);

  // Selecting in the list highlights the object and its row. The row commits before the
  // viewport effect queues the highlight frame, so wait for a settled frame that differs
  // from the unselected one.
  await expect(viewport).not.toHaveAttribute("data-drawing");
  const unselected = await canvasFingerprint(page);
  await rows.filter({ hasText: "neck.stl" }).click();
  await expect(rows.filter({ hasText: "neck.stl" })).toHaveAttribute("aria-selected", "true");
  await expect
    .poll(
      async () =>
        (await viewport.getAttribute("data-drawing")) === null && (await canvasFingerprint(page)) !== unselected,
    )
    .toBe(true);
  await page.screenshot({ path: `${artifacts}prepare-selected.png` });

  // Multi-object plate slicing matches the headless Ares CLI stream and supplies valid browser thumbnails.
  await page.getByRole("button", { name: "Slice plate" }).click();
  await expect(status).toContainText("Slice complete", { timeout: 240_000 });
  const [download] = await Promise.all([
    page.waitForEvent("download"),
    page.getByRole("button", { name: /Export G-code/ }).click(),
  ]);
  const gcodePath = `${artifacts}${download.suggestedFilename()}`;
  await download.saveAs(gcodePath);
  const gcode = readFileSync(gcodePath);
  const selection = openedSelection(prisms, `${artifacts}selection/`);
  if (selection) {
    const nativePath = `${artifacts}native.gcode`;
    const comparison = withGuiProjectOptions(prisms, selection, `${artifacts}reference/`);
    execFileSync(`${repositoryRoot}target/release/ares`, ["slice", "--plate", "1", "-o", nativePath, comparison]);
    const expected = withoutCliGroups(withSelectedPresets(readFileSync(nativePath, "utf8"), selection), selection);
    writeFileSync(`${artifacts}expected.gcode`, expected);
    const browser = new TextDecoder("utf-8", { fatal: true, ignoreBOM: true }).decode(gcode);
    const comparable = await browserGcodeForHeadlessComparison(page, browser, expected);
    expect(sha256(Buffer.from(comparable)), "browser G-code must match headless Ares CLI bytes").toBe(
      sha256(Buffer.from(expected)),
    );
  } else {
    test.info().annotations.push({
      type: "skip",
      description:
        "ARES_ORCA_PRESET_SELECT_BIN is unset: the ares-cli byte comparison needs the plater's selected presets and did not run",
    });
  }

  // Preview opens fitted to the objects. The toolpaths draw once the moves slider applies the engine's view
  // (aria-busy off, MovesSlider): that commit requests the frame (data-drawing, Viewport.render).
  await page.getByRole("link", { name: "Preview" }).click();
  await expect(shownTab(page).getByTestId("moves-slider")).toHaveAttribute("aria-busy", "false", { timeout: 60_000 });
  await expect(viewport).not.toHaveAttribute("data-drawing", { timeout: 60_000 });
  expect(await modelCoverage(page)).toBeGreaterThan(plateCoverage * 4);
  await page.screenshot({ path: `${artifacts}preview-fit.png` });

  writeFileSync(
    `${artifacts}result.json`,
    `${JSON.stringify({ fixture: "tests/parity/arachne/default-prisms.3mf", objects: 3, bytes: gcode.length, sha256: sha256(gcode), plateCoverage, fitCoverage }, null, 2)}\n`,
  );
  expect(errors).toEqual([]);
});

test("geometry-only 3MF slicing keeps full_fff_config group lines", async ({ page }) => {
  test.setTimeout(240_000);
  const model = `${repositoryRoot}tests/parity/adaptive-octree-spacing/baseline.3mf`;
  const directory = `${artifacts}geometry/`;
  mkdirSync(directory, { recursive: true });
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await page.getByTestId("import-input").setInputFiles(model);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await dropFiles(page, [{ name: "baseline.3mf", bytes: readFileSync(model) }]);
  await chooseProjectDrop(page, "Import geometry only");
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await page.getByRole("button", { name: "Slice plate" }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 180_000 });
  await page.getByRole("link", { name: "Preview" }).click();
  const [download] = await Promise.all([
    page.waitForEvent("download"),
    page.getByRole("button", { name: /Export G-code/ }).click(),
  ]);
  await download.saveAs(`${directory}browser.gcode`);
  const config = new Map<string, string>();
  for (const line of readFileSync(`${directory}browser.gcode`, "utf8").split("\n")) {
    const match = /^; (\S+) = (.*)$/.exec(line);
    if (match) config.set(match[1], match[2]);
  }
  const selection = openedSelection(model, `${directory}selection/`);
  if (selection) {
    const plater = JSON.parse(selection.full_fff_config) as Record<string, unknown>;
    for (const key of ["different_settings_to_system", "inherits_group"]) {
      if (!(key in plater)) expect(config.has(key), key).toBe(false);
    }
  }
  expect(config.get("different_settings_to_system")).toBeUndefined();
  expect(config.get("inherits_group")).toBe('"0.20mm Standard @BBL X1C";;');
});
