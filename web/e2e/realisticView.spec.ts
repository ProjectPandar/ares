import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { project, setView } from "./groupTransformPointer";
import { canvas } from "./groupTransformSupport";
import { importAppFixture, openApp } from "./platerOpsOracle";

const fixture = (name: string) =>
  readFileSync(fileURLToPath(new URL(`../../tests/parity/plater-shading/${name}`, import.meta.url)));
type Rgb = [number, number, number];

async function pixel(page: Page, world: readonly [number, number, number]): Promise<Rgb> {
  const at = await project(page, world);
  return canvas(page).evaluate((node, point) => {
    const source = node as HTMLCanvasElement;
    const rect = source.getBoundingClientRect();
    const copy = document.createElement("canvas");
    copy.width = source.width;
    copy.height = source.height;
    const context = copy.getContext("2d")!;
    context.drawImage(source, 0, 0);
    const x = Math.round((point[0] / rect.width) * source.width);
    const y = Math.round((point[1] / rect.height) * source.height);
    const data = context.getImageData(x, y, 1, 1).data;
    return [data[0], data[1], data[2]] as Rgb;
  }, at);
}

async function expectPixel(
  page: Page,
  world: readonly [number, number, number],
  expected: Rgb,
  label: string,
  tolerance = 2,
) {
  await expect
    .poll(async () => {
      const got = await pixel(page, world);
      return Math.max(...got.map((value, index) => Math.abs(value - expected[index])));
    }, `${label}: expected ${expected}`)
    .toBeLessThanOrEqual(tolerance);
}

async function toggleRealistic(page: Page) {
  const toolbar = page.getByRole("toolbar", { name: "Canvas toolbar" });
  await toolbar.getByRole("button", { name: "View menu" }).click();
  const menu = page.getByRole("menu", { name: "View menu" });
  await menu.getByRole("menuitemcheckbox", { name: "Realistic View", exact: true }).click();
  await toolbar.getByRole("button", { name: "View menu" }).click();
}

async function setGraphics(page: Page, change: (dialog: ReturnType<Page["getByRole"]>) => Promise<void>) {
  await page.getByRole("button", { name: "Menu", exact: true }).click();
  await page.getByRole("menuitem", { name: "Preferences", exact: true }).click();
  const dialog = page.getByRole("dialog", { name: "Preferences", exact: true });
  await dialog.getByRole("tab", { name: "Graphics", exact: true }).click();
  await change(dialog);
  await page.keyboard.press("Escape");
  await expect(dialog).toBeHidden();
}

const PLANE: [number, number, number] = [75, 128, 30];
// Face 0 of sphere16 at azimuth 5.625 degrees (shapes.3mf): centre and face normal.
const SPHERE_FACE: [number, number, number] = [129.652603333, 128.162767333, 31.868666667];

test("Phong matches the 140 two-light and porthole formulas on the sphere and plane", async ({ page }) => {
  test.setTimeout(120_000);
  await openApp(page);
  await importAppFixture(page, "shapes.3mf", fixture("shapes.3mf"));
  await setView(page, "Top");
  // Top view camera at (128,127.9,1000), target (128,128,0); #F2754E = (.94902,.45882,.30588).
  // Gouraud (gouraud.vs) plane normal +Z: diffuse .3 + .48*.7624929 + .18*.6985074 = .7917279;
  // specular .075*(.7625)^20 = .000326; base*diffuse+spec -> (192,93,62).
  // Sphere face normal above: diffuse .779123, spec .000291 -> (190,92,61).
  await expectPixel(page, PLANE, [192, 93, 62], "Gouraud plane");
  await expectPixel(page, SPHERE_FACE, [190, 92, 61], "Gouraud sphere face");
  // Phong (phong.fs): diffuse .25 + .51*NdotL_top + .21*NdotL_front; Blinn specular
  // .21*(N.H_top)^32 + .072*(N.H_front)^16; porthole reflection is 0 here (uv radius .808/.945 > .5).
  // Plane: diffuse .785558, spec .050684 -> base*diffuse+spec -> (203.03,104.84,74.20) = (203,105,74).
  // Sphere face: diffuse .779123, spec .045402 -> (200.13,102.73,72.35) = (200,103,72).
  await toggleRealistic(page);
  await expectPixel(page, PLANE, [203, 105, 74], "Phong plane");
  await expectPixel(page, SPHERE_FACE, [200, 103, 72], "Phong sphere face");
});

test("Smooth normals replace the fine sphere's flat facets with its radial corner normals", async ({ page }) => {
  test.setTimeout(120_000);
  await openApp(page);
  await importAppFixture(page, "shapes-fine.3mf", fixture("shapes-fine.3mf"));
  await setView(page, "Top");
  const point = [120.179474, 131.32432, 29.55001] as const;
  for (let index = 0; index < 25; index++) await page.keyboard.press("i");
  await toggleRealistic(page);
  // At barycentric (.7,.15,.15) of face 9395: flat normal (-.47613,.21574,.85250) -> (213.53,112.97,81.59);
  // smooth corner normals interpolate to (-.48981,.20742,.84680), diffuse .800426, spec .064505,
  // porthole 0 (uv radius > .5) -> (210.15,110.10,78.88) = (210,110,79).
  await expectPixel(page, point, [214, 113, 82], "flat sphere facet");
  await setGraphics(page, async (dialog) => {
    await dialog.getByRole("checkbox", { name: "Smooth normals", exact: true }).check();
  });
  await expectPixel(page, point, [210, 110, 79], "smooth sphere corner normal", 1);
});

test("Translucent filament uses the premultiplied material and glosses only in Realistic View", async ({ page }) => {
  test.setTimeout(120_000);
  await openApp(page);
  await importAppFixture(page, "shapes-clear.3mf", fixture("shapes-clear.3mf"));
  await setView(page, "Top");
  // #F2754E80: alpha .50196; bed behind the cube is (52,52,57).
  // Gouraud off: plane diffuse .791728, opacity a = 1-(1-.50196)^(2*.9/.4) = .95665;
  // pow(color*diffuse,1)*a + bed*(1-a) -> (186,91,62).
  await expectPixel(page, PLANE, [186, 91, 62], "matte translucent plane");
  // Phong + Realistic View: gloss adds specular .050684 + porthole 0 to the premultiplied color:
  // (color*diffuse*a + specular) + bed*(1-a) -> (197,103,74).
  await toggleRealistic(page);
  await expectPixel(page, PLANE, [197, 103, 74], "glossy translucent plane");
});

test("Realistic View changes the picture at once, survives reload and Phong off is Gouraud", async ({ page }) => {
  test.setTimeout(180_000);
  await openApp(page);
  await importAppFixture(page, "shapes.3mf", fixture("shapes.3mf"));
  await setView(page, "Top");
  await expectPixel(page, PLANE, [192, 93, 62], "off plane");
  await toggleRealistic(page);
  await expectPixel(page, PLANE, [203, 105, 74], "menu on plane");
  expect(await page.evaluate(() => JSON.parse(localStorage.getItem("ares.config")!).realisticView)).toBe(true);
  await page.reload();
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await importAppFixture(page, "shapes.3mf", fixture("shapes.3mf"));
  await setView(page, "Top");
  const toolbar = page.getByRole("toolbar", { name: "Canvas toolbar" });
  await toolbar.getByRole("button", { name: "View menu" }).click();
  await expect(page.getByRole("menuitemcheckbox", { name: "Realistic View", exact: true })).toHaveAttribute(
    "aria-checked",
    "true",
  );
  await toolbar.getByRole("button", { name: "View menu" }).click();
  await expectPixel(page, PLANE, [203, 105, 74], "reloaded realistic plane");
  await setGraphics(page, async (dialog) => {
    await dialog.getByRole("checkbox", { name: "Phong shading", exact: true }).uncheck();
  });
  await expectPixel(page, PLANE, [192, 93, 62], "realistic view with Phong off");
});
