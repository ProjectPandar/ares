import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { expect, type Page, type TestInfo } from "@playwright/test";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";
import { test } from "./failureDiagnostics";

const dome = fileURLToPath(new URL("../../tests/parity/object-layer-profiles/dome.3mf", import.meta.url));
const profileMember = "Metadata/layer_heights_profile.txt";

function profile(path: string) {
  const member = unzipSync(readFileSync(path))[profileMember];
  return member && strFromU8(member);
}

async function save(page: Page, info: TestInfo, name: string) {
  await page.getByRole("button", { name: "File", exact: true }).click();
  const saveItem = page.getByRole("menuitem", { name: "Save Project", exact: true });
  const pending = page.waitForEvent("download");
  if ((await saveItem.getAttribute("aria-disabled")) === "true") {
    await page.getByRole("menuitem", { name: "Save Project as…", exact: true }).click();
    await page.getByRole("dialog", { name: "Save file as" }).getByRole("button", { name: "Save", exact: true }).click();
  } else await saveItem.click();
  const path = info.outputPath(`${name}.3mf`);
  await (await pending).saveAs(path);
  return profile(path);
}

function layerSchedule(path: string) {
  return readFileSync(path, "utf8").match(/^;(?:Z|HEIGHT):[^\r\n]+/gm);
}

async function slice(page: Page, info: TestInfo, name: string) {
  const nav = page.getByRole("navigation");
  await nav.getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 120_000 });
  const pending = page.waitForEvent("download");
  await nav.getByRole("button", { name: "Export G-code file", exact: true }).click();
  const path = info.outputPath(`${name}.gcode`);
  await (await pending).saveAs(path);
  await page.getByRole("link", { name: "Prepare" }).click();
  return layerSchedule(path);
}

test("adapt, smooth and reset the selected object's saved and sliced layer heights", async ({ page }, info) => {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await page.getByTestId("import-input").setInputFiles(dome);
  const status = page.getByTestId("status");
  await expect(status).toHaveText("Ready to slice", { timeout: 60_000 });

  const fixedSchedule = await slice(page, info, "fixed");
  expect(fixedSchedule?.length).toBeGreaterThan(0);
  const object = page.getByTestId("object-list").getByRole("treeitem").filter({ hasText: "fixed.stl" });
  await object.getByText("fixed.stl", { exact: true }).click();
  await expect(object).toHaveAttribute("aria-selected", "true");
  const toggle = page.getByRole("button", { name: "Variable layer height", exact: true });
  await expect(toggle).toBeEnabled();
  await toggle.click();
  const reset = page.getByRole("button", { name: "Reset", exact: true });
  await expect(page.getByRole("group", { name: "Layer height brush" })).toHaveAttribute("aria-busy", "false");
  await expect(reset).toBeDisabled();
  await page.keyboard.press("ControlOrMeta+z");
  await expect(object).toHaveAttribute("aria-selected", "true");
  await expect(status).toContainText("Slice complete");
  await expect(page.getByRole("slider", { name: "Quality / Speed", exact: true })).toHaveValue("0.5");
  await expect(page.getByRole("slider", { name: "Radius", exact: true })).toHaveValue("5");
  await expect(page.getByRole("checkbox", { name: "Keep min" })).not.toBeChecked();
  await page.getByRole("button", { name: "Adaptive", exact: true }).click();
  await expect(status).toHaveText("Ready to slice");
  const adaptive = await save(page, info, "adaptive");
  expect(adaptive).toMatch(/^object_id=1\|0\.000000;0\.300000;/);

  await page.getByRole("button", { name: "Smooth", exact: true }).click();
  const smooth = await save(page, info, "smooth");
  expect(smooth).toMatch(/^object_id=1\|0\.000000;0\.300000;/);
  expect(smooth).not.toEqual(adaptive);
  const smoothSchedule = await slice(page, info, "smooth");
  expect(smoothSchedule).toHaveLength(54);
  expect(smoothSchedule).not.toEqual(fixedSchedule);

  if (process.env.ARES_E2E_LAYER_HEIGHT_GUI) {
    expect(adaptive).toBe(profile(join(process.env.ARES_E2E_LAYER_HEIGHT_GUI, "dome-q050.3mf")));
    expect(smooth).toBe(profile(join(process.env.ARES_E2E_LAYER_HEIGHT_GUI, "dome-q050-smooth.3mf")));
  }
  const core = process.env.ARES_E2E_LAYER_HEIGHT_CORE;
  if (core) {
    expect(adaptive).toBe(readFileSync(join(core, "adaptive.txt"), "utf8"));
    expect(smooth).toBe(readFileSync(join(core, "smooth.txt"), "utf8"));
    expect(smoothSchedule).toEqual(layerSchedule(join(core, "smooth.gcode")));
  }

  if (!(await reset.isVisible())) await toggle.click();
  await expect(reset).toBeEnabled();
  await reset.click();
  await expect(status).toHaveText("Ready to slice");
  await expect(page.getByRole("group", { name: "Layer height brush" })).toHaveAttribute("aria-busy", "false");
  await expect(reset).toBeDisabled();
  expect(await save(page, info, "reset")).toBeUndefined();
  expect(await slice(page, info, "reset")).toEqual(fixedSchedule);
  await page.keyboard.press("ControlOrMeta+z");
  await expect(status).toHaveText("Ready to slice");
  expect(await save(page, info, "undo-reset")).toBe(smooth);
});

test("retain the typed quality setting and use it to generate an adaptive profile", async ({ page }, info) => {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await page.getByTestId("import-input").setInputFiles(dome);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await page.getByTestId("object-list").getByText("fixed.stl", { exact: true }).click();
  const toggle = page.getByRole("button", { name: "Variable layer height", exact: true });
  await toggle.click();
  const slider = page.getByRole("slider", { name: "Quality / Speed", exact: true });
  const value = page.getByRole("spinbutton", { name: "Quality / Speed value" });
  await expect(value).toHaveValue("0.50");
  await value.fill("-0.1");
  await value.press("Enter");
  await expect(slider).toHaveValue("0");
  await value.fill("1.1");
  await value.press("Tab");
  await expect(slider).toHaveValue("1");
  await slider.press("ArrowLeft");
  await expect(value).toHaveValue("0.99");
  await value.fill("");
  await value.press("Enter");
  await expect(value).toHaveValue("0.99");
  await value.fill("0.14");
  await toggle.click();
  await expect(value).toBeHidden();
  await toggle.click();
  await expect(value).toHaveValue("0.14");
  await expect(slider).toHaveValue("0.14");
  expect(await save(page, info, "quality-setting-only")).toBeUndefined();

  const adaptive = page.getByRole("button", { name: "Adaptive", exact: true });
  await adaptive.click();
  await expect(adaptive).toBeEnabled();
  const generated = await save(page, info, "adaptive-quality-014");
  expect(generated).toMatch(/^object_id=1\|0\.000000;0\.300000;/);
  expect(generated?.trimEnd().split(";")).toHaveLength(76);
  const gui = process.env.ARES_E2E_LAYER_HEIGHT_GUI;
  if (gui) expect(generated).toBe(profile(join(gui, "dome-q014.3mf")));
});

test("retain smoothing settings and apply numeric edits through the radius slider", async ({ page }, info) => {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await page.getByTestId("import-input").setInputFiles(dome);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  const object = page.getByTestId("object-list").getByRole("treeitem").filter({ hasText: "fixed.stl" });
  await object.getByText("fixed.stl", { exact: true }).click();
  const toggle = page.getByRole("button", { name: "Variable layer height", exact: true });
  const value = page.getByRole("spinbutton", { name: "Radius value" });
  const slider = page.getByRole("slider", { name: "Radius", exact: true });
  const keepMin = page.getByRole("checkbox", { name: "Keep min" });
  const smooth = page.getByRole("button", { name: "Smooth", exact: true });
  await toggle.click();
  await expect(value).toHaveValue("5");
  await value.fill("2");
  await value.press("Enter");
  await expect(slider).toHaveValue("5");
  await expect(value).toHaveValue("5");
  await value.fill("9");
  await value.press("Tab");
  await expect(value).toHaveValue("5");

  const sliderValue = page.getByRole("spinbutton", { name: "Radius", exact: true });
  const typeSliderValue = async (text: string, key: string) => {
    await slider.click({ modifiers: ["Control"] });
    await sliderValue.fill(text);
    await sliderValue.press(key);
  };
  await typeSliderValue("0", "Enter");
  await expect(value).toHaveValue("1");
  await typeSliderValue("15", "Tab");
  await expect(value).toHaveValue("10");
  await typeSliderValue("", "Tab");
  await expect(value).toHaveValue("10");
  await typeSliderValue("2", "Enter");
  await expect(slider).toHaveValue("2");
  await keepMin.check();
  await toggle.click();
  await expect(value).toHaveCount(0);
  await toggle.click();
  await expect(value).toHaveValue("2");
  await expect(slider).toHaveValue("2");
  await expect(keepMin).toBeChecked();

  await page.getByRole("button", { name: "Adaptive", exact: true }).click();
  await expect(smooth).toBeEnabled();
  const adaptive = await save(page, info, "before-custom-smoothing");
  await smooth.click();
  await expect(smooth).toBeEnabled();
  const typed = await save(page, info, "smooth-from-field");
  expect(typed).toBeDefined();
  expect(typed).not.toBe(adaptive);
  await page.keyboard.press("ControlOrMeta+z");
  await expect(page.getByRole("group", { name: "Layer height brush" })).toHaveAttribute("aria-busy", "false");
  expect(await save(page, info, "undo-custom-smoothing")).toBe(adaptive);
  await slider.press("Home");
  await expect(value).toHaveValue("1");
  await slider.press("ArrowRight");
  await expect(value).toHaveValue("2");
  await smooth.click();
  await expect(smooth).toBeEnabled();
  expect(await save(page, info, "smooth-from-slider")).toBe(typed);
});

test("adjust and retain brush width without editing the layer profile", async ({ page }, info) => {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await page.getByTestId("import-input").setInputFiles(dome);
  const status = page.getByTestId("status");
  await expect(status).toHaveText("Ready to slice", { timeout: 60_000 });
  await slice(page, info, "wheel-fixed");
  const object = page.getByTestId("object-list").getByRole("treeitem").filter({ hasText: "fixed.stl" });
  await object.getByText("fixed.stl", { exact: true }).click();
  const toggle = page.getByRole("button", { name: "Variable layer height", exact: true });
  const brush = page.getByRole("group", { name: "Layer height brush" });
  const width = page.getByRole("status", { name: "Brush width" });
  await toggle.click();
  await expect(brush).toHaveAttribute("aria-busy", "false");
  await expect(width).toHaveText("2.0 mm");
  await brush.hover();
  await page.mouse.wheel(0, -50);
  await expect(width).toHaveText("2.1 mm");
  await toggle.click();
  await expect(brush).toHaveCount(0);
  await toggle.click();
  await expect(brush).toHaveAttribute("aria-busy", "false");
  await expect(width).toHaveText("2.1 mm");

  const wheel = (input: Pick<WheelEventInit, "deltaMode" | "deltaX" | "deltaY" | "ctrlKey">) =>
    brush.evaluate(
      (bar, init) => !bar.dispatchEvent(new WheelEvent("wheel", { bubbles: true, cancelable: true, ...init })),
      input,
    );
  expect(await wheel({ deltaMode: 1, deltaY: -3 })).toBe(true);
  await expect(width).toHaveText("2.3 mm");
  expect(await wheel({ deltaMode: 2, deltaY: 1 })).toBe(true);
  await expect(width).toHaveText("2.1 mm");
  expect(await wheel({ deltaX: 100 })).toBe(false);
  expect(await wheel({ deltaY: -100, ctrlKey: true })).toBe(false);
  await expect(width).toHaveText("2.1 mm");
  expect(await wheel({ deltaMode: 2, deltaY: -1000 })).toBe(true);
  await expect(width).toHaveText("10.0 mm");
  expect(await wheel({ deltaMode: 2, deltaY: 1000 })).toBe(true);
  await expect(width).toHaveText("1.5 mm");
  expect(await save(page, info, "wheel-only")).toBeUndefined();
  await page.keyboard.press("ControlOrMeta+z");
  await expect(status).toContainText("Slice complete");
  await expect(object).toHaveAttribute("aria-selected", "true");
});

test("read the layer thickness under the brush before and during a draft", async ({ page }, info) => {
  const original =
    "object_id=1|0.000000;0.300000;0.300000;0.300000;0.300000;0.200000;2.000000;0.200000;4.000000;0.320000;6.000000;0.320000";
  const members = unzipSync(readFileSync(dome));
  members[profileMember] = strToU8(`${original}\n`);
  const fixture = info.outputPath("thickness-ramp.3mf");
  writeFileSync(fixture, zipSync(members));

  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await page.getByTestId("import-input").setInputFiles(fixture);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await page.getByTestId("object-list").getByText("fixed.stl", { exact: true }).click();
  await page.getByRole("button", { name: "Variable layer height", exact: true }).click();
  const brush = page.getByRole("group", { name: "Layer height brush" });
  const thickness = page.getByRole("status", { name: "Layer thickness at cursor" });
  await expect(brush).toHaveAttribute("aria-busy", "false");
  const rect = (await brush.boundingBox())!;
  const x = rect.x + 10;
  const yAt = (z: number) => rect.y + rect.height - 1 - (rect.height * z) / 6;
  await page.mouse.move(x, yAt(0.15));
  await expect(thickness).toHaveText("0.300 mm");
  await brush.dispatchEvent("pointermove", { clientX: x, clientY: yAt(0.3) });
  await expect(thickness).toHaveText("0.200 mm");

  const now = new Date();
  await page.clock.install({ time: now });
  await page.clock.pauseAt(new Date(now.getTime() + 1000));
  await page.mouse.move(x, yAt(3));
  await expect(thickness).toHaveText("0.260 mm");
  await page.mouse.down();
  await expect(thickness).toHaveText("0.255 mm");
  await brush.dispatchEvent("pointercancel", { pointerId: 1, pointerType: "mouse" });
  await page.mouse.up();
  await page.clock.resume();
  await expect(thickness).toHaveText("0.260 mm");
  await page.mouse.move(1, 1);
  await expect(thickness).toBeHidden();
  expect((await save(page, info, "hover-draft-cancelled"))?.trimEnd()).toBe(original);
});

test("paint a layer height stroke, save and slice it, then undo it as one edit", async ({ page }, info) => {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await page.getByTestId("import-input").setInputFiles(dome);
  const status = page.getByTestId("status");
  await expect(status).toHaveText("Ready to slice", { timeout: 60_000 });
  const fixed = await slice(page, info, "brush-fixed");
  const object = page.getByTestId("object-list").getByRole("treeitem").filter({ hasText: "fixed.stl" });
  await object.getByText("fixed.stl", { exact: true }).click();
  const toggle = page.getByRole("button", { name: "Variable layer height", exact: true });
  await toggle.click();
  const brush = page.getByRole("group", { name: "Layer height brush" });
  await expect(brush).toBeVisible();
  const curve = brush.locator("polyline");
  await expect(curve).toBeVisible();
  const before = (await curve.getAttribute("points"))!;
  const rect = (await brush.boundingBox())!;
  const x = rect.x + 10;
  const y = rect.y + rect.height / 2;

  const now = new Date();
  await page.clock.install({ time: now });
  await page.clock.pauseAt(new Date(now.getTime() + 1000));
  await page.mouse.move(x, y);
  const sampledZ = await brush.evaluateHandle((bar) => {
    const positions: number[] = [];
    const record = (event: Event) => {
      const bounds = bar.getBoundingClientRect();
      const offset = Math.fround(bounds.bottom - (event as PointerEvent).clientY - 1);
      positions.push(Math.fround(Math.fround(6 * offset) / bounds.height));
    };
    bar.addEventListener("pointerdown", record, { once: true });
    bar.addEventListener("pointermove", record, { once: true });
    return positions;
  });
  await page.mouse.down();
  await page.mouse.move(x, y + 12);
  await expect(curve).not.toHaveAttribute("points", before);
  const dragged = (await curve.getAttribute("points"))!;
  await page.clock.runFor(100);
  await expect(curve).not.toHaveAttribute("points", dragged);
  await page.mouse.up();
  await page.clock.resume();
  const [pressedZ, draggedZ] = await sampledZ.jsonValue();
  expect(Number.isFinite(pressedZ) && Number.isFinite(draggedZ)).toBe(true);
  writeFileSync(info.outputPath("brush-stamps.json"), JSON.stringify([pressedZ, draggedZ, draggedZ]));
  await expect(status).toHaveText("Ready to slice");
  const painted = await save(page, info, "brush-painted");
  expect(painted).toMatch(/^object_id=1\|0\.000000;0\.300000;/);
  expect(painted?.trimEnd()).toMatch(/;6\.000000;0\.200000$/);
  expect(await slice(page, info, "brush-painted")).not.toEqual(fixed);

  if (!(await brush.isVisible())) await toggle.click();
  await expect(brush).toBeVisible();
  const current = (await curve.getAttribute("points"))!;
  const strip = page.getByRole("img", { name: "Layer thickness texture" });
  await expect(strip).toBeVisible();
  const pixels = () => strip.evaluate((element) => (element as HTMLCanvasElement).toDataURL());
  const stripBefore = await pixels();
  const viewport = page.getByTestId("viewport").filter({ visible: true });
  const model = async () => {
    await expect(viewport).not.toHaveAttribute("data-drawing", "");
    const png = await viewport.locator("canvas").evaluate((canvas: HTMLCanvasElement) => canvas.toDataURL());
    return Buffer.from(png.split(",")[1], "base64");
  };
  await page.mouse.move(1, 1);
  const textured = await model();
  await page.mouse.move(x, y);
  writeFileSync(info.outputPath("brush-model-texture.png"), textured);
  await expect.poll(async () => (await model()).equals(textured)).toBe(false);
  const highlighted = await model();
  writeFileSync(info.outputPath("brush-model-highlight.png"), highlighted);
  await page.mouse.wheel(0, -100);
  await expect(page.getByText("2.2 mm", { exact: true })).toBeVisible();
  await page.keyboard.down("Shift");
  await page.mouse.down({ button: "right" });
  await expect(curve).not.toHaveAttribute("points", current);
  await expect.poll(pixels).not.toBe(stripBefore);
  await brush.dispatchEvent("pointercancel", { pointerId: 1, pointerType: "mouse" });
  await page.mouse.up({ button: "right" });
  await page.keyboard.up("Shift");
  await expect(curve).toHaveAttribute("points", current);
  await expect.poll(pixels).toBe(stripBefore);
  expect(await save(page, info, "brush-cancelled")).toBe(painted);
  if (await brush.isVisible()) await toggle.click();
  await expect(strip).toHaveCount(0);
  await expect.poll(async () => (await model()).equals(textured)).toBe(false);
  const normal = await model();
  writeFileSync(info.outputPath("brush-model-normal.png"), normal);
  await page.keyboard.press("ControlOrMeta+z");
  await expect(status).toHaveText("Ready to slice");
  expect(await save(page, info, "brush-undone")).toBeUndefined();
});
