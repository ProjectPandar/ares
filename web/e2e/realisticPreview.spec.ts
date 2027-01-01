import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { setView } from "./groupTransformPointer";
import { viewport } from "./groupTransformSupport";
import { importAppFixture, openApp } from "./platerOpsOracle";
import { observeDrawings, waitForFrame } from "./previewFrame";

const fixture = (name: string) =>
  readFileSync(fileURLToPath(new URL(`../../tests/parity/plater-shading/${name}`, import.meta.url)));
type FrameDiff = {
  changed: number;
  maxDiff: number;
  maxDrop: {
    x: number;
    y: number;
    before: number[];
    after: number[];
    drop: number;
  };
  maxRise: {
    x: number;
    y: number;
    before: number[];
    after: number[];
    rise: number;
  };
};

async function storeFrame(page: Page, name: string) {
  await page.evaluate((key) => {
    const source = document.querySelector<HTMLCanvasElement>(".tab-pane:not([hidden]) [data-testid=viewport] canvas")!;
    const copy = document.createElement("canvas");
    copy.width = source.width;
    copy.height = source.height;
    const context = copy.getContext("2d")!;
    context.drawImage(source, 0, 0);
    const frames = ((window as unknown as { previewFrames?: Record<string, ImageData> }).previewFrames ??= {});
    frames[key] = context.getImageData(0, 0, source.width, source.height);
  }, name);
}

async function compareFrames(page: Page, before: string, after: string): Promise<FrameDiff> {
  return page.evaluate(
    ([first, second]) => {
      const frames = (window as unknown as { previewFrames: Record<string, ImageData> }).previewFrames;
      const a = frames[first];
      const b = frames[second];
      const diff: FrameDiff = {
        changed: 0,
        maxDiff: 0,
        maxDrop: { x: 0, y: 0, before: [0, 0, 0], after: [0, 0, 0], drop: 0 },
        maxRise: { x: 0, y: 0, before: [0, 0, 0], after: [0, 0, 0], rise: 0 },
      };
      const luma = (r: number, g: number, blue: number) => 0.2126 * r + 0.7152 * g + 0.0722 * blue;
      for (let index = 0; index < a.data.length; index += 4) {
        const ar = a.data[index];
        const ag = a.data[index + 1];
        const ab = a.data[index + 2];
        const br = b.data[index];
        const bg = b.data[index + 1];
        const bb = b.data[index + 2];
        const channel = Math.max(Math.abs(ar - br), Math.abs(ag - bg), Math.abs(ab - bb));
        if (channel > 0) diff.changed++;
        if (channel > diff.maxDiff) diff.maxDiff = channel;
        const toolpath = ar > 70 && ar > ag + 20 && ag > ab + 5;
        if (!toolpath) continue;
        const delta = luma(br, bg, bb) - luma(ar, ag, ab);
        const x = (index / 4) % a.width;
        const y = Math.floor(index / 4 / a.width);
        if (delta < 0 && -delta > diff.maxDrop.drop)
          diff.maxDrop = {
            x,
            y,
            before: [ar, ag, ab],
            after: [br, bg, bb],
            drop: -delta,
          };
        if (delta > 0 && delta > diff.maxRise.rise)
          diff.maxRise = {
            x,
            y,
            before: [ar, ag, ab],
            after: [br, bg, bb],
            rise: delta,
          };
      }
      return diff;
    },
    [before, after],
  );
}

async function toggleRealistic(page: Page) {
  const toolbar = page.getByRole("toolbar", { name: "Canvas toolbar" });
  await toolbar.getByRole("button", { name: "View menu" }).click();
  await page
    .getByRole("menu", { name: "View menu" })
    .getByRole("menuitemcheckbox", { name: "Realistic View", exact: true })
    .click();
  await toolbar.getByRole("button", { name: "View menu" }).click();
}

async function setPreviewPreferences(page: Page, change: (dialog: ReturnType<Page["getByRole"]>) => Promise<void>) {
  await page.getByRole("button", { name: "Menu", exact: true }).click();
  await page.getByRole("menuitem", { name: "Preferences", exact: true }).click();
  const dialog = page.getByRole("dialog", { name: "Preferences", exact: true });
  await dialog.getByRole("tab", { name: "Graphics", exact: true }).click();
  await change(dialog);
  await page.keyboard.press("Escape");
  await expect(dialog).toBeHidden();
}

test("Realistic View changes shadowed and lit toolpaths only when Enable in Preview is on", async ({ page }) => {
  test.setTimeout(300_000);
  await page.addInitScript(() => {
    const state = { draws: 0 };
    (window as unknown as { previewDraws: typeof state }).previewDraws = state;
    const proto = WebGL2RenderingContext.prototype as unknown as Record<string, (...args: unknown[]) => unknown>;
    for (const name of [
      "drawArrays",
      "drawElements",
      "drawArraysInstanced",
      "drawElementsInstanced",
      "drawRangeElements",
    ]) {
      const original = proto[name];
      if (!original) continue;
      proto[name] = function (this: unknown, ...args: unknown[]) {
        state.draws++;
        return original.apply(this, args);
      };
    }
  });
  await openApp(page);
  await observeDrawings(page);
  await importAppFixture(page, "step-part.3mf", fixture("step-part.3mf"));
  await page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", {
    timeout: 240_000,
  });
  await expect(page.getByTestId("toolpaths-pending")).toHaveCount(0);
  await expect(viewport(page)).not.toHaveAttribute("data-drawing");
  const draws = () =>
    page.evaluate(() => (window as unknown as { previewDraws: { draws: number } }).previewDraws.draws);
  const resetDraws = () =>
    page.evaluate(() => {
      (window as unknown as { previewDraws: { draws: number } }).previewDraws.draws = 0;
    });
  const frameDraws = async () => {
    await waitForFrame(page, async () => {
      await resetDraws();
      await page.keyboard.press("Control+1");
    });
    return draws();
  };
  await waitForFrame(page, () => setView(page, "Top"));
  await storeFrame(page, "base");
  const baseDraws = await frameDraws();

  await waitForFrame(page, () => toggleRealistic(page));
  await storeFrame(page, "menuOnly");
  expect(
    (await compareFrames(page, "base", "menuOnly")).maxDiff,
    "Enable in Preview off leaves Preview unchanged",
  ).toBe(0);
  expect(JSON.parse((await viewport(page).getAttribute("data-shadows"))!)).toMatchObject({
    mode: "off",
    texture: false,
  });
  expect(JSON.parse((await viewport(page).getAttribute("data-post"))!)).toMatchObject({ ssao: false, target: false });
  expect(await frameDraws(), "Enable in Preview off keeps the same draw calls").toBe(baseDraws);

  await waitForFrame(page, () =>
    setPreviewPreferences(page, async (dialog) => {
      await dialog.getByRole("checkbox", { name: "Enable in Preview", exact: true }).check();
      await dialog.getByRole("combobox", { name: "Shadows", exact: true }).selectOption("static");
    }),
  );
  await expect.poll(async () => JSON.parse((await viewport(page).getAttribute("data-shadows"))!).mode).toBe("static");
  await storeFrame(page, "realistic");
  const on = await compareFrames(page, "base", "realistic");
  expect(on.maxDrop.drop, "a shadowed toolpath point darkens").toBeGreaterThan(3);
  expect(on.maxRise.rise, "a lit toolpath point changes brightness").toBeGreaterThan(1);
  expect(on.maxDrop.before).not.toEqual(on.maxDrop.after);

  await waitForFrame(page, () =>
    setPreviewPreferences(page, async (dialog) => {
      await dialog.getByRole("checkbox", { name: "Enable in Preview", exact: true }).uncheck();
    }),
  );
  await expect.poll(async () => JSON.parse((await viewport(page).getAttribute("data-shadows"))!).mode).toBe("off");
  expect(await frameDraws(), "Enable in Preview off restores the draw calls").toBe(baseDraws);
  await storeFrame(page, "previewOff");
  expect(
    (await compareFrames(page, "base", "previewOff")).maxDiff,
    "turning Enable in Preview off restores Preview",
  ).toBe(0);
});
