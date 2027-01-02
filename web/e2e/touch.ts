import { expect, type Locator, type Page } from "@playwright/test";
import { shownTab } from "./shownTab";

type Point = { x: number; y: number };
/** One gesture frame: the position of every finger. */
type Frame = Point[];

/**
 * Plays a multi-finger touch gesture. Chromium gets real touches through
 * CDP `Input.dispatchTouchEvent`, so `touch-action` and default panning apply
 * as on a phone. Playwright has no WebKit touch-move input, so WebKit gets
 * the same frames as `touch` pointer events dispatched at the element under
 * the first finger; `touch-action` is not exercised there. Those pointer ids
 * are not active browser pointers, so `setPointerCapture` would throw
 * NotFoundError; capture calls for them are no-ops while the frames play.
 */
export async function gesture(page: Page, frames: Frame[], rest = 0) {
  const browser = page.context().browser()!.browserType().name();
  if (browser === "chromium") {
    const cdp = await page.context().newCDPSession(page);
    const points = (frame: Frame) => frame.map(({ x, y }, id) => ({ x, y, id }));
    await cdp.send("Input.dispatchTouchEvent", { type: "touchStart", touchPoints: points(frames[0]) });
    for (const frame of frames.slice(1)) {
      await cdp.send("Input.dispatchTouchEvent", { type: "touchMove", touchPoints: points(frame) });
    }
    await page.waitForTimeout(rest);
    await cdp.send("Input.dispatchTouchEvent", { type: "touchEnd", touchPoints: [] });
    await cdp.detach();
    return "cdp-touch";
  }
  await page.evaluate(
    async ([played, ms]) => {
      const target = document.elementFromPoint(played[0][0].x, played[0][0].y)!;
      const { setPointerCapture, releasePointerCapture } = Element.prototype;
      const synthetic = (id: number) => id >= 100 && id < 100 + played[0].length;
      Element.prototype.setPointerCapture = function (id) {
        if (!synthetic(id)) setPointerCapture.call(this, id);
      };
      Element.prototype.releasePointerCapture = function (id) {
        if (!synthetic(id)) releasePointerCapture.call(this, id);
      };
      const fire = (type: string, frame: Point[]) =>
        frame.forEach(({ x, y }, index) =>
          target.dispatchEvent(
            new PointerEvent(type, {
              pointerId: 100 + index,
              pointerType: "touch",
              isPrimary: index === 0,
              clientX: x,
              clientY: y,
              bubbles: true,
              cancelable: true,
              composed: true,
              buttons: type === "pointerup" ? 0 : 1,
              button: 0,
            }),
          ),
        );
      fire("pointerdown", played[0]);
      for (const frame of played.slice(1)) fire("pointermove", frame);
      await new Promise((done) => setTimeout(done, ms));
      fire("pointerup", played.at(-1)!);
      // The click that follows one finger that did not move.
      if (ms > 0 && played.length === 1 && played[0].length === 1)
        target.dispatchEvent(
          new MouseEvent("click", {
            bubbles: true,
            cancelable: true,
            clientX: played[0][0].x,
            clientY: played[0][0].y,
          }),
        );
      Object.assign(Element.prototype, { setPointerCapture, releasePointerCapture });
    },
    [frames, rest] as const,
  );
  return "synthetic-pointer";
}

/** One finger that rests on a point for ms and then leaves. */
export const hold = (page: Page, point: Point, ms: number) => gesture(page, [[point]], ms);

const steps = (count: number) => Array.from({ length: count + 1 }, (_, index) => index / count);

/** One finger from `from` to `to`. */
export const swipe = (page: Page, from: Point, to: Point) =>
  gesture(
    page,
    steps(10).map((t) => [{ x: from.x + (to.x - from.x) * t, y: from.y + (to.y - from.y) * t }]),
  );

/** Two fingers moving apart symmetrically around `center` from `start` to `end` px apart. */
export const pinch = (page: Page, center: Point, start: number, end: number) =>
  gesture(
    page,
    steps(10).map((t) => {
      const half = (start + (end - start) * t) / 2;
      return [
        { x: center.x - half, y: center.y },
        { x: center.x + half, y: center.y },
      ];
    }),
  );

/** WCAG 2.5.5 target size, the 44 CSS px the mobile task requires. */
export const MIN_TARGET = 44;

/**
 * Every visible control on the page that is smaller than 44x44, as `name WxH`. A checkbox or
 * radio counts its label, which activates it too.
 */
export const undersized = (page: Page) =>
  page.evaluate((min) => {
    const controls = document.querySelectorAll<HTMLElement>(
      "button, a[href], input:not([type=hidden]), select, textarea, [role=slider], [role=option], [role=tab], [role=checkbox]",
    );
    return [...controls].flatMap((control) => {
      const target = control.matches("input[type=checkbox], input[type=radio]")
        ? (control.closest("label") ?? control)
        : control;
      const { width, height } = target.getBoundingClientRect();
      if (!width || !height || getComputedStyle(target).visibility !== "visible") return [];
      if (width >= min && height >= min) return [];
      const name = control.getAttribute("aria-label") ?? control.textContent?.trim().slice(0, 30) ?? "";
      return [
        `${control.tagName.toLowerCase()}.${control.className} "${name}" ${Math.round(width)}x${Math.round(height)}`,
      ];
    });
  }, MIN_TARGET);

/**
 * The page does not scroll sideways and every control is fully on screen, uncovered and at least
 * 44x44. Soft assertions, so one run reports every misfit.
 */
export async function expectFits(page: Page, controls: Locator[]) {
  const { scrollWidth, innerWidth } = await page.evaluate(() => ({
    scrollWidth: document.documentElement.scrollWidth,
    innerWidth: window.innerWidth,
  }));
  expect.soft(scrollWidth, "no horizontal scrolling").toBeLessThanOrEqual(innerWidth);
  const viewport = page.viewportSize()!;
  for (const control of controls) {
    const name = `${control}`;
    await expect.soft(control, `${name} is visible`).toBeVisible();
    if (!(await control.isVisible())) continue;
    const box = (await control.boundingBox())!;
    expect.soft(box.x, `${name} starts on screen`).toBeGreaterThanOrEqual(0);
    expect.soft(box.y, `${name} starts on screen`).toBeGreaterThanOrEqual(0);
    expect.soft(box.x + box.width, `${name} ends on screen`).toBeLessThanOrEqual(viewport.width);
    expect.soft(box.y + box.height, `${name} ends on screen`).toBeLessThanOrEqual(viewport.height);
    expect.soft(box.width, `${name} target width`).toBeGreaterThanOrEqual(MIN_TARGET);
    expect.soft(box.height, `${name} target height`).toBeGreaterThanOrEqual(MIN_TARGET);
    // Nothing covers the control's centre.
    const covered = await control.evaluate(
      (element, [x, y]) => {
        const top = document.elementFromPoint(x, y);
        return !top || !(element === top || element.contains(top));
      },
      [box.x + box.width / 2, box.y + box.height / 2],
    );
    expect.soft(covered, `${name} is not covered`).toBe(false);
  }
}

/** The 3D view overlays a touch layout must keep apart (GCodeViewer stacks its windows, never overlapping them). */
const OVERLAYS = ["view-cube-nav", "slice-result", "tool-position", "moves-slider", "layer-slider", "gcode-panel"];

/**
 * Every preview overlay is shown, lies inside the 3D view, no two overlap except the pairs in
 * `allowed` (`"over/under"` test ids), and nothing covers the 3D view centre, where gestures start.
 */
export async function expectNoOverlap(page: Page, allowed: string[]) {
  const viewport = (await shownTab(page).locator(".viewport").boundingBox())!;
  const boxes: { id: string; x: number; y: number; width: number; height: number }[] = [];
  for (const id of OVERLAYS) {
    const overlay = shownTab(page).locator(`.viewport .${id}`);
    await expect.soft(overlay, `${id} is shown`).toBeVisible();
    if (!(await overlay.isVisible())) continue;
    const box = (await overlay.boundingBox())!;
    boxes.push({ id, ...box });
    expect
      .soft(
        box.x >= viewport.x &&
          box.y >= viewport.y &&
          box.x + box.width <= viewport.x + viewport.width &&
          box.y + box.height <= viewport.y + viewport.height,
        `${id} lies inside the 3D view`,
      )
      .toBe(true);
  }
  for (const [index, a] of boxes.entries()) {
    for (const b of boxes.slice(index + 1)) {
      if (allowed.includes(`${a.id}/${b.id}`) || allowed.includes(`${b.id}/${a.id}`)) continue;
      const width = Math.min(a.x + a.width, b.x + b.width) - Math.max(a.x, b.x);
      const height = Math.min(a.y + a.height, b.y + b.height) - Math.max(a.y, b.y);
      expect
        .soft(
          width > 0 && height > 0 ? `${Math.round(width)}x${Math.round(height)}` : "none",
          `${a.id} and ${b.id} overlap`,
        )
        .toBe("none");
    }
  }
  const centre = await page.evaluate(
    ([x, y]) => document.elementFromPoint(x, y)?.tagName,
    [viewport.x + viewport.width / 2, viewport.y + viewport.height / 2],
  );
  expect.soft(centre, "nothing covers the 3D view centre").toBe("CANVAS");
  return boxes.map(({ id }) => id);
}

/** What a finger cannot use in `dialog`: parts off the screen, sideways scrolling, covered buttons, controls below 44 x 44, text touching its control. */
export const misfits = (dialog: Locator) =>
  dialog.evaluate((element) => {
    const faults: string[] = [];
    const name = (part: Element) =>
      part.getAttribute("aria-label") ?? part.textContent?.trim().slice(0, 30) ?? part.tagName;
    const { left, top, right, bottom } = element.getBoundingClientRect();
    if (left < 0 || top < 0 || right > innerWidth || bottom > innerHeight)
      faults.push(`box ${[left, top, right, bottom].map(Math.round)} on ${innerWidth} x ${innerHeight}`);
    for (const part of [element, ...element.querySelectorAll<HTMLElement>("*")])
      if (
        !part.classList.contains("object-table-grid") &&
        part.scrollWidth > part.clientWidth + 1 &&
        /auto|scroll/.test(getComputedStyle(part).overflowX)
      )
        faults.push(`sideways: ${part.className} ${part.scrollWidth} in ${part.clientWidth}`);
    for (const button of element.querySelectorAll<HTMLElement>(".dialog-header button, .dialog-footer button")) {
      const box = button.getBoundingClientRect();
      if (!button.contains(document.elementFromPoint(box.left + box.width / 2, box.top + box.height / 2)))
        faults.push(`covered: ${name(button)}`);
    }
    const controls =
      "button, a[href], input:not([type=hidden], [type=file]), select, textarea, [role=slider], [role=tab]";
    for (const control of element.querySelectorAll<HTMLElement>(controls)) {
      const target = control.matches("input[type=checkbox], input[type=radio]")
        ? (control.closest("label") ?? control)
        : control;
      const { width, height } = target.getBoundingClientRect();
      if (width && height && getComputedStyle(target).visibility === "visible" && (width < 44 || height < 44))
        faults.push(`small: ${name(target)} ${Math.round(width)} x ${Math.round(height)}`);
    }
    for (const label of element.querySelectorAll("label")) {
      const control = label.querySelector("input:not([type=file]), select, textarea");
      if (!control) continue;
      const box = control.getBoundingClientRect();
      const texts = document.createTreeWalker(label, NodeFilter.SHOW_TEXT);
      while (texts.nextNode()) {
        if (!texts.currentNode.textContent!.trim()) continue;
        const range = document.createRange();
        range.selectNodeContents(texts.currentNode);
        for (const line of range.getClientRects()) {
          const gap = Math.max(line.left - box.right, box.left - line.right);
          if (line.bottom > box.top + 4 && line.top < box.bottom - 4 && gap < 4)
            faults.push(`touching: ${name(label)} ${Math.round(gap)}`);
        }
      }
    }
    return faults;
  });
