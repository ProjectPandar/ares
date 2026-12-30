import type { Page } from "@playwright/test";

/** Resolves after the page's next animation frame callback (a frame signal, not a fixed time). */
export async function nextFrame(page: Page) {
  await page.evaluate(() => new Promise<void>((resolve) => requestAnimationFrame(() => resolve())));
}

/** A worker request answered in the page after the action: a definite event loop barrier. */
export async function workerAnswer(page: Page) {
  await page.evaluate(
    () =>
      new Promise<void>((resolve, reject) => {
        const url = URL.createObjectURL(new Blob(["onmessage = () => postMessage(1)"], { type: "text/javascript" }));
        const worker = new Worker(url);
        worker.onmessage = () => {
          worker.terminate();
          URL.revokeObjectURL(url);
          resolve();
        };
        worker.onerror = (event) => {
          worker.terminate();
          URL.revokeObjectURL(url);
          reject(new Error(event.message));
        };
        worker.postMessage(null);
      }),
  );
}
