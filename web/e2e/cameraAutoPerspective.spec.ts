import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import {
  type Mode,
  camera,
  dot,
  normalize,
  openFixture,
  openView,
  setProjection,
  sub,
} from "./cameraProjectionSupport";
import { fixture as sectionFixture, poll, viewport as fixtureViewport } from "./measureFixture";
import { importAppFixture, openApp, uiProbe } from "./platerOpsOracle";
import { shownTab } from "./shownTab";
import { swipe } from "./touch";
import { viewport } from "./groupTransformSupport";

type Preset = "iso" | "plate" | "top" | "bottom" | "front" | "rear" | "left" | "right";

const PRESETS: { preset: Preset; preferred: Mode; invoke: (page: Page) => Promise<void>; eye: number[] }[] = [
  {
    preset: "iso",
    preferred: "perspective",
    invoke: (page) =>
      shownTab(page)
        .locator(".view-cube-corner")
        .evaluate((element) => (element as HTMLElement).click()),
    eye: [-0.5, -0.5, Math.SQRT1_2],
  },
  {
    preset: "plate",
    preferred: "perspective",
    invoke: (page) => page.keyboard.press("Control+0"),
    eye: [0, -Math.SQRT1_2, Math.SQRT1_2],
  },
  { preset: "top", preferred: "orthographic", invoke: (page) => page.keyboard.press("Control+1"), eye: [0, -1e-4, 1] },
  {
    preset: "bottom",
    preferred: "orthographic",
    invoke: (page) => page.keyboard.press("Control+2"),
    eye: [0, -1e-4, -1],
  },
  { preset: "front", preferred: "orthographic", invoke: (page) => page.keyboard.press("Control+3"), eye: [0, -1, 0] },
  { preset: "rear", preferred: "orthographic", invoke: (page) => page.keyboard.press("Control+4"), eye: [0, 1, 0] },
  { preset: "left", preferred: "orthographic", invoke: (page) => page.keyboard.press("Control+5"), eye: [-1, 0, 0] },
  { preset: "right", preferred: "orthographic", invoke: (page) => page.keyboard.press("Control+6"), eye: [1, 0, 0] },
];

async function waitPreset(page: Page, eye: number[]) {
  const want = normalize(eye);
  await expect
    .poll(async () => {
      const probe = await camera(page);
      return dot(normalize(sub(probe.position, probe.target)), want);
    })
    .toBeGreaterThan(0.9999);
}

async function setAutoPerspective(page: Page, enabled: boolean) {
  const menu = await openView(page);
  const row = menu.getByRole("menuitemcheckbox", { name: "Auto Perspective", exact: true });
  const checked = (await row.getAttribute("aria-checked")) === "true";
  if (checked !== enabled) await row.click();
  else await page.keyboard.press("Escape");
  await expect(page.getByRole("menu", { name: "View", exact: true })).toHaveCount(0);
}

async function chooseMode(page: Page, mode: Mode) {
  await setProjection(page, mode);
}

async function prepare(page: Page, start: Mode, auto: boolean, prevent: boolean) {
  await setAutoPerspective(page, true);
  if (prevent) {
    await chooseMode(page, start === "perspective" ? "orthographic" : "perspective");
    await chooseMode(page, start);
  } else {
    await page.keyboard.press("Control+1");
    await waitPreset(page, [0, -1e-4, 1]);
    if (start === "perspective") {
      await page.keyboard.press("Control+0");
      await waitPreset(page, [0, -Math.SQRT1_2, Math.SQRT1_2]);
    }
  }
  await expect(viewport(page)).toHaveAttribute("data-camera", new RegExp(`"projection":"${start}"`));
  if (!auto) await setAutoPerspective(page, false);
}

const cases = PRESETS.flatMap(({ preset, preferred, invoke, eye }) =>
  [true, false].flatMap((auto) =>
    [true, false].map((prevent) => {
      const start = (preferred === "perspective" ? "orthographic" : "perspective") as Mode;
      const expected = (
        !auto ? start : !prevent ? preferred : preferred === "orthographic" ? "orthographic" : start
      ) as Mode;
      return { preset, preferred, invoke, eye, auto, prevent, start, expected };
    }),
  ),
);

test("Auto Perspective table: every preset for flag on/off and prevent set/clear", async ({ page }) => {
  test.setTimeout(300_000);
  await openFixture(page);
  for (const item of cases) {
    const label = `${item.preset} auto=${item.auto} prevent=${item.prevent}`;
    await prepare(page, item.start, item.auto, item.prevent);
    await item.invoke(page);
    await waitPreset(page, item.eye);
    await expect(viewport(page), label).toHaveAttribute("data-camera", new RegExp(`"projection":"${item.expected}"`));
    await expect
      .poll(async () => page.evaluate(() => JSON.parse(localStorage.getItem("ares.config")!).usePerspectiveCamera), {
        message: label,
      })
      .toBe(item.expected === "perspective");
  }
});

test("An automatic switch updates the View menu and stored use_perspective_camera", async ({ page }) => {
  test.setTimeout(300_000);
  await openFixture(page);
  await setAutoPerspective(page, true);
  await page.keyboard.press("Control+1");
  await waitPreset(page, [0, -1e-4, 1]);
  await expect(viewport(page)).toHaveAttribute("data-camera", /"projection":"orthographic"/);
  const menu = await openView(page);
  await expect(menu.getByRole("menuitemradio", { name: "Use Orthogonal View", exact: true })).toHaveAttribute(
    "aria-checked",
    "true",
  );
  await expect(menu.getByRole("menuitemradio", { name: "Use Perspective View", exact: true })).toHaveAttribute(
    "aria-checked",
    "false",
  );
  await page.keyboard.press("Escape");
  expect(await page.evaluate(() => JSON.parse(localStorage.getItem("ares.config")!).usePerspectiveCamera)).toBe(false);
  await shownTab(page).locator(".view-cube-corner").click();
  await waitPreset(page, [-0.5, -0.5, Math.SQRT1_2]);
  await expect(viewport(page)).toHaveAttribute("data-camera", /"projection":"perspective"/);
  expect(await page.evaluate(() => JSON.parse(localStorage.getItem("ares.config")!).usePerspectiveCamera)).toBe(true);
  await poll(async () => await fixtureViewport(page).getAttribute("data-drawing")).toBe(null);
});

test("Auto Perspective follows mouse orbit drags and the view cube", async ({ page }) => {
  test.setTimeout(300_000);
  await openFixture(page);
  await setAutoPerspective(page, true);
  await page.keyboard.press("Control+1");
  await waitPreset(page, [0, -1e-4, 1]);
  await expect(viewport(page)).toHaveAttribute("data-camera", /"projection":"orthographic"/);
  await shownTab(page).locator(".view-cube-face.top").click();
  await waitPreset(page, [0, -1e-4, 1]);
  await expect(viewport(page)).toHaveAttribute("data-camera", /"projection":"orthographic"/);
  await shownTab(page).locator(".view-cube-corner").click();
  await waitPreset(page, [-0.5, -0.5, Math.SQRT1_2]);
  await expect(viewport(page)).toHaveAttribute("data-camera", /"projection":"perspective"/);
  await page.keyboard.press("Control+1");
  await waitPreset(page, [0, -1e-4, 1]);
  await expect(viewport(page)).toHaveAttribute("data-camera", /"projection":"orthographic"/);
  const stage = (await shownTab(page).locator(".view-cube-stage").boundingBox())!;
  await page.mouse.move(stage.x + stage.width / 2, stage.y + stage.height / 2);
  await page.mouse.down();
  await page.mouse.move(stage.x + stage.width / 2 + 30, stage.y + stage.height / 2 + 10, { steps: 5 });
  await page.mouse.up();
  await expect(viewport(page)).toHaveAttribute("data-camera", /"projection":"perspective"/);
  await page.keyboard.press("Control+1");
  await waitPreset(page, [0, -1e-4, 1]);
  await expect(viewport(page)).toHaveAttribute("data-camera", /"projection":"orthographic"/);
  const canvas = (await shownTab(page).locator(".viewport canvas").boundingBox())!;
  await page.mouse.move(canvas.x + canvas.width * 0.5, canvas.y + canvas.height * 0.5);
  await page.mouse.down();
  await page.mouse.move(canvas.x + canvas.width * 0.5 + 60, canvas.y + canvas.height * 0.5 + 10, { steps: 6 });
  await page.mouse.up();
  await expect(viewport(page)).toHaveAttribute("data-camera", /"projection":"perspective"/);
});

test.describe("touch orbit", () => {
  test.use({ hasTouch: true, viewport: { width: 1600, height: 900 } });

  test("touch rotation switches orthographic back to perspective when Auto Perspective is on", async ({ page }) => {
    test.setTimeout(300_000);
    await openApp(page);
    await importAppFixture(page, "section-pixels.3mf", new Uint8Array(sectionFixture()));
    await poll(async () => (await uiProbe(page)).objects.length).toBe(2);
    await setAutoPerspective(page, true);
    await page.keyboard.press("Control+1");
    await waitPreset(page, [0, -1e-4, 1]);
    await expect(viewport(page)).toHaveAttribute("data-camera", /"projection":"orthographic"/);
    const canvas = (await shownTab(page).locator(".viewport canvas").boundingBox())!;
    await swipe(
      page,
      { x: canvas.x + canvas.width * 0.25, y: canvas.y + canvas.height * 0.75 },
      { x: canvas.x + canvas.width * 0.25 + 90, y: canvas.y + canvas.height * 0.75 + 20 },
    );
    await expect(viewport(page)).toHaveAttribute("data-camera", /"projection":"perspective"/);
    expect(await page.evaluate(() => JSON.parse(localStorage.getItem("ares.config")!).usePerspectiveCamera)).toBe(true);
  });
});
