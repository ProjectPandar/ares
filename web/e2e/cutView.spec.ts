import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { project, setView } from "./groupTransformPointer";
import { importAppFixture, openApp, uiProbe } from "./platerOpsOracle";
import { shownTab } from "./shownTab";

const fixture = fileURLToPath(new URL("../../tests/parity/planar-cut/cut-prism.3mf", import.meta.url));
const cubeFixture = fileURLToPath(
  new URL("../../tests/parity/stl-loaded-filament-ids-tower/cube20.stl", import.meta.url),
);
const panel = (page: Page) => page.locator(".cut-panel");
const viewport = (page: Page) => shownTab(page).getByTestId("viewport");

async function openCut(page: Page, cube = false, secondCube = false) {
  await openApp(page);
  await importAppFixture(
    page,
    cube ? "cube20.stl" : "cut-prism.3mf",
    new Uint8Array(readFileSync(cube ? cubeFixture : fixture)),
  );
  if (secondCube) {
    await importAppFixture(page, "cube20.stl", new Uint8Array(readFileSync(cubeFixture)));
    const positionX = page.getByLabel("Position X", { exact: true });
    await positionX.fill("165");
    await positionX.press("Enter");
  }
  await page.getByTestId("object-list").locator(".object-row.object-nested").first().click();
  await page.getByRole("toolbar", { name: "Gizmos" }).getByRole("button", { name: "Cut", exact: true }).click();
  await expect(panel(page)).toBeVisible();
  await expect(page.locator("[data-cut-plane]").first()).toBeVisible({ timeout: 30_000 });
}

async function readPixels(page: Page, world?: readonly [number, number, number], radius = 0) {
  const point = world ? await project(page, world) : null;
  const canvas = viewport(page).locator("canvas");
  return canvas.evaluate(
    (node, { target, r }) => {
      const rect = (node as HTMLCanvasElement).getBoundingClientRect();
      const copy = document.createElement("canvas");
      copy.width = (node as HTMLCanvasElement).width;
      copy.height = (node as HTMLCanvasElement).height;
      copy.getContext("2d")!.drawImage(node as HTMLCanvasElement, 0, 0);
      const context = copy.getContext("2d")!;
      if (!target) return Array.from(context.getImageData(0, 0, copy.width, copy.height).data);
      const x = Math.round((target[0] / rect.width) * copy.width);
      const y = Math.round((target[1] / rect.height) * copy.height);
      return Array.from(context.getImageData(x - r, y - r, r * 2 + 1, r * 2 + 1).data);
    },
    { target: point, r: radius },
  );
}

async function pixel(page: Page, world: readonly [number, number, number]) {
  const data = await readPixels(page, world);
  return [data[0], data[1], data[2]] as [number, number, number];
}

async function ringTintNear(page: Page, world: readonly [number, number, number], radius = 5) {
  const data = await readPixels(page, world, radius);
  for (let i = 0; i < data.length; i += 4) {
    const [red, green, blue] = [data[i], data[i + 1], data[i + 2]];
    if (blue > 190 && green > 160 && blue - red > 8 && red > 110) return true;
  }
  return false;
}

const cyan = ([r, g, b]: readonly number[]) => g > r + 25 && b > r + 25;
const magenta = ([r, g, b]: readonly number[]) => r > g + 25 && b > g + 25;

test("Cut view splits the object into cyan above and magenta below, flips, and restores the filament colour", async ({
  page,
}) => {
  test.setTimeout(240_000);
  await openCut(page, true);
  await setView(page, "Front");
  const state = JSON.parse((await page.locator("[data-cut-plane]").first().getAttribute("data-cut-plane"))!) as {
    center: [number, number, number];
  };
  const [x, y, z] = state.center;
  const above: [number, number, number] = [x - 8, y - 10.2, z + 4];
  const below: [number, number, number] = [x - 8, y - 10.2, z - 4];
  await expect.poll(async () => magenta(await pixel(page, below))).toBe(true);
  await panel(page).getByRole("button", { name: "Add connectors", exact: true }).click();
  const grabbers = JSON.parse(
    (await page.locator("[data-cut-grabbers]").first().getAttribute("data-cut-grabbers"))!,
  ) as { center: [number, number] };
  const box = (await viewport(page).locator("canvas").boundingBox())!;
  await page.mouse.click(box.x + grabbers.center[0], box.y + grabbers.center[1]);
  await expect
    .poll(async () => {
      const raw = await page.locator("[data-cut-connectors]").first().getAttribute("data-cut-connectors");
      return raw ? (JSON.parse(raw) as { connectors: unknown[] }).connectors.length : 0;
    })
    .toBe(1);
  await panel(page).getByRole("button", { name: "Flip cut plane", exact: true }).click();
  await panel(page).getByRole("button", { name: "Confirm connectors", exact: true }).click();
  await expect(panel(page).getByRole("button", { name: "Edit connectors", exact: true })).toBeVisible();
  await expect.poll(async () => magenta(await pixel(page, above))).toBe(true);
  await panel(page).getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(panel(page)).toHaveCount(0);
  await expect.poll(async () => magenta(await pixel(page, above))).toBe(false);
});

test("Connector editing hides the half towards the camera and shows the background", async ({ page }) => {
  test.setTimeout(240_000);
  await openCut(page);
  const state = JSON.parse((await page.locator("[data-cut-plane]").first().getAttribute("data-cut-plane"))!) as {
    center: [number, number, number];
  };
  const [x, y, z] = state.center;
  const above: [number, number, number] = [x, y, z + 4];
  const background = await pixel(page, [x + 30, y + 30, z + 4]);
  await expect.poll(async () => cyan(await pixel(page, above))).toBe(true);
  await panel(page).getByRole("button", { name: "Add connectors", exact: true }).click();
  await expect
    .poll(async () => {
      const color = await pixel(page, above);
      return (
        Math.abs(color[0] - background[0]) + Math.abs(color[1] - background[1]) + Math.abs(color[2] - background[2])
      );
    })
    .toBeLessThan(80);
});

const white = ([r, g, b]: readonly number[]) =>
  r > 225 && g > 225 && b > 225 && Math.max(r, g, b) - Math.min(r, g, b) < 18;

async function whiteNear(page: Page, world: readonly [number, number, number], radius = 4, minWhite = 225) {
  const data = await readPixels(page, world, radius);
  for (let i = 0; i < data.length; i += 4) {
    const [red, green, blue] = [data[i], data[i + 1], data[i + 2]];
    if (
      red > minWhite &&
      green > minWhite &&
      blue > minWhite &&
      Math.max(red, green, blue) - Math.min(red, green, blue) < 22
    )
      return true;
  }
  return false;
}

const grey = ([r, g, b]: readonly number[]) => Math.abs(r - g) < 12 && Math.abs(g - b) < 12 && r >= 58 && r <= 100;

test("Cut view draws the white ring and only fills the section while editing connectors", async ({ page }) => {
  test.setTimeout(240_000);
  await openCut(page, true);
  const state = JSON.parse((await page.locator("[data-cut-plane]").first().getAttribute("data-cut-plane"))!) as {
    center: [number, number, number];
  };
  const [x, y, z] = state.center;
  const ring: [number, number, number] = [x - 10.2, y, z];
  const inside: [number, number, number] = [x - 8, y - 8, z];
  await expect.poll(async () => white(await pixel(page, ring)), { message: "ring before editing" }).toBe(true);
  await expect.poll(async () => grey(await pixel(page, inside)), { message: "no grey before editing" }).toBe(false);
  await panel(page).getByRole("button", { name: "Add connectors", exact: true }).click();
  await expect.poll(async () => grey(await pixel(page, inside)), { message: "grey while editing" }).toBe(true);
  await expect.poll(async () => white(await pixel(page, ring)), { message: "ring while editing" }).toBe(true);
  await panel(page).getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(panel(page).getByRole("button", { name: "Add connectors", exact: true })).toBeVisible();
  await panel(page).getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(panel(page)).toHaveCount(0);
  // Esc closes details first and keeps the selection; a second Esc deselects so the white selection outline is gone.
  await page.keyboard.press("Escape");
  await page.keyboard.press("Escape");
  await expect.poll(async () => white(await pixel(page, ring)), { message: "ring after close" }).toBe(false);
  await expect.poll(async () => grey(await pixel(page, inside)), { message: "grey after close" }).toBe(false);
});

test("Cut ring returns after reopening the tool even after several plane requests", async ({ page }) => {
  test.setTimeout(240_000);
  await openCut(page, true);
  const box = (await viewport(page).locator("canvas").boundingBox())!;
  for (let i = 0; i < 3; i += 1) {
    const handles = JSON.parse(
      (await page.locator("[data-cut-grabbers]").first().getAttribute("data-cut-grabbers"))!,
    ) as { z: [number, number] };
    const before = JSON.parse((await page.locator("[data-cut-plane]").first().getAttribute("data-cut-plane"))!) as {
      center: [number, number, number];
    };
    const point = [box.x + handles.z[0], box.y + handles.z[1]] as const;
    await page.mouse.move(...point);
    await page.mouse.down();
    await page.mouse.move(point[0], point[1] - 12, { steps: 3 });
    await page.mouse.up();
    await expect
      .poll(async () => {
        const after = JSON.parse((await page.locator("[data-cut-plane]").first().getAttribute("data-cut-plane"))!) as {
          center: [number, number, number];
        };
        return Math.abs(after.center[2] - before.center[2]);
      })
      .toBeGreaterThan(0.05);
  }
  await panel(page).getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(panel(page)).toHaveCount(0);
  await page.getByRole("toolbar", { name: "Gizmos" }).getByRole("button", { name: "Cut", exact: true }).click();
  await expect(panel(page)).toBeVisible();
  const state = JSON.parse((await page.locator("[data-cut-plane]").first().getAttribute("data-cut-plane"))!) as {
    center: [number, number, number];
  };
  const [x, y, z] = state.center;
  await expect.poll(async () => whiteNear(page, [x - 10.2, y, z]), { message: "ring after reopen" }).toBe(true);
});

const ringBlendNear = async (page: Page, world: readonly [number, number, number], radius = 4) => {
  const data = await readPixels(page, world, radius);
  for (let i = 0; i < data.length; i += 4) {
    const [red, green, blue] = [data[i], data[i + 1], data[i + 2]];
    if (red > 200 && green > 100 && blue > 200) return true;
  }
  return false;
};

test("Cut section is visible from below with the ring, fill while editing and the near half hidden", async ({
  page,
}) => {
  test.setTimeout(240_000);
  await openCut(page, true);
  // The white ring draws over the plane; from below its thin band blends with the handles and object.
  await setView(page, "Bottom");
  await expect(panel(page)).toHaveAttribute("data-cut-from-below", "true");
  const state = JSON.parse((await page.locator("[data-cut-plane]").first().getAttribute("data-cut-plane"))!) as {
    center: [number, number, number];
  };
  const [x, y, z] = state.center;
  const ring: [number, number, number] = [x - 10.2, y, z];
  const inside: [number, number, number] = [x - 8, y - 8, z];
  const below: [number, number, number] = [x - 8, y - 8, z - 4];
  await expect
    .poll(
      async () =>
        (await whiteNear(page, ring)) || (await ringTintNear(page, ring)) || (await ringBlendNear(page, ring)),
      {
        message: "below ring",
      },
    )
    .toBe(true);
  await panel(page).getByRole("button", { name: "Add connectors", exact: true }).click();
  await expect.poll(async () => grey(await pixel(page, inside)), { message: "below grey fill" }).toBe(true);
  await expect
    .poll(async () => magenta(await pixel(page, below)), { message: "near half hidden from below" })
    .toBe(false);
});

test("Dovetail shows its two halves in place of every object", async ({ page }) => {
  test.setTimeout(240_000);
  await openCut(page, true, true);
  await setView(page, "Front");
  const { center } = JSON.parse((await page.locator("[data-cut-plane]").first().getAttribute("data-cut-plane"))!) as {
    center: [number, number, number];
  };
  const [x, y, z] = center;
  const side = async (point: readonly [number, number, number]) => {
    const colour = await pixel(page, point);
    return cyan(colour) ? "upper" : magenta(colour) ? "lower" : "none";
  };
  const middle = [z + 0.5, z - 0.5].map((height) => [x, y - 10.2, height] as const);
  const colours = () => Promise.all(middle.map(side));
  await expect.poll(colours).toEqual(["upper", "lower"]);
  const mode = panel(page).getByLabel("Cut mode", { exact: true });
  await mode.selectOption("groove");
  const depth = panel(page).getByRole("spinbutton", { name: "Dovetail depth", exact: true });
  await depth.fill("3");
  await depth.press("Enter");
  const width = panel(page).getByRole("spinbutton", { name: "Dovetail width", exact: true });
  await width.fill("4");
  await width.press("Enter");
  await expect.poll(async () => new Set(await colours()).size).toBe(1);
  expect(await side([x - 8, y - 10.2, z + 4])).toBe("upper");
  expect(await side([x - 8, y - 10.2, z - 4])).toBe("lower");
  const probe = await uiProbe(page);
  const cut = probe.objects.find(
    (object) => Math.abs(object.instances[0].matrix[12] - x) < 1 && Math.abs(object.instances[0].matrix[13] - y) < 1,
  )!;
  const other = probe.objects.find((object) => object !== cut)!;
  const secondPoint = [
    x + other.instances[0].matrix[12] - cut.instances[0].matrix[12],
    y + other.instances[0].matrix[13] - cut.instances[0].matrix[13] - 10.2,
    z,
  ] as const;
  const secondColour = await pixel(page, secondPoint);
  expect(cyan(secondColour) || magenta(secondColour)).toBe(false);
  await mode.selectOption("planar");
  await expect.poll(colours).toEqual(["upper", "lower"]);
});

test("Dovetail shows the object while the depth slider is held and halves after release", async ({ page }) => {
  test.setTimeout(240_000);
  await openCut(page, true);
  await setView(page, "Front");
  const { center } = JSON.parse((await page.locator("[data-cut-plane]").first().getAttribute("data-cut-plane"))!) as {
    center: [number, number, number];
  };
  const [x, y, z] = center;
  const side = async (point: readonly [number, number, number]) => {
    const colour = await pixel(page, point);
    return cyan(colour) ? "upper" : magenta(colour) ? "lower" : "none";
  };
  const middle = [z + 0.5, z - 0.5].map((height) => [x, y - 10.2, height] as const);
  const colours = () => Promise.all(middle.map(side));
  const mode = panel(page).getByLabel("Cut mode", { exact: true });
  await mode.selectOption("groove");
  const depth = panel(page).getByRole("spinbutton", { name: "Dovetail depth", exact: true });
  await depth.fill("3");
  await depth.press("Enter");
  const width = panel(page).getByRole("spinbutton", { name: "Dovetail width", exact: true });
  await width.fill("4");
  await width.press("Enter");
  await expect.poll(async () => new Set(await colours()).size).toBe(1);
  const slider = panel(page).getByRole("slider", { name: "Dovetail depth slider" });
  const box = (await slider.boundingBox())!;
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
  await page.mouse.down();
  await page.mouse.move(box.x + box.width / 2 + 12, box.y + box.height / 2);
  await expect.poll(colours).toEqual(["upper", "lower"]);
  await page.mouse.up();
  await expect.poll(async () => new Set(await colours()).size).toBe(1);
});
