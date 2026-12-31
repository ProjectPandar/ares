import { expect, type Locator, type Page } from "@playwright/test";

/** Records the pointer id and counts `pointerup` events delivered to the canvas. */
export async function installPointerCaptureProbe(canvas: Locator) {
  await canvas.evaluate((element) => {
    const probe = { id: -1, calls: 0 };
    (window as { pointerCaptureProbe?: typeof probe }).pointerCaptureProbe = probe;
    const html = element as HTMLCanvasElement;
    const capture = html.setPointerCapture.bind(html);
    html.setPointerCapture = (pointerId: number) => {
      probe.calls += 1;
      capture(pointerId);
    };
    window.addEventListener(
      "pointerdown",
      (event) => {
        if (event.target === element) probe.id = (event as PointerEvent).pointerId;
      },
      { capture: true },
    );
  });
}

export async function pointerCaptureState(canvas: Locator) {
  return canvas.evaluate((element) => {
    const probe = (window as unknown as { pointerCaptureProbe: { id: number; calls: number } }).pointerCaptureProbe;
    const html = element as HTMLCanvasElement;
    return { captured: probe.id >= 0 && html.hasPointerCapture(probe.id), calls: probe.calls };
  });
}

/** Presses at `point`, moves out of the 3D view and releases; the canvas holds the pointer until the release. */
export async function dragOutAndRelease(
  page: Page,
  canvas: Locator,
  point: { x: number; y: number },
  capturesAtLeast = 1,
) {
  const box = (await canvas.boundingBox())!;
  await installPointerCaptureProbe(canvas);
  await page.mouse.move(box.x + point.x, box.y + point.y);
  await page.mouse.down();
  await expect.poll(async () => (await pointerCaptureState(canvas)).calls).toBeGreaterThanOrEqual(capturesAtLeast);
  await expect.poll(async () => (await pointerCaptureState(canvas)).captured).toBe(true);
  await page.mouse.move(box.x - 80, box.y + box.height / 2, { steps: 3 });
  await page.mouse.up();
  await expect.poll(async () => (await pointerCaptureState(canvas)).captured).toBe(false);
}
