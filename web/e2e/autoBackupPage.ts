import { fileURLToPath } from "node:url";
import type { Locator, Page } from "@playwright/test";
type InputFile = Parameters<Locator["setInputFiles"]>[0];
import { expect } from "@playwright/test";
import { FIRST_RUN_CONFIG } from "./failureDiagnostics";
export const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));
export const FIXTURE = "tests/parity/custom-gcode-overview/two-plates.3mf";

export const backupRequests = (page: Page) =>
  page.evaluate(() => (window as unknown as { aresBackupRequests: number }).aresBackupRequests);

export async function seed(page: Page, failOpen = false) {
  await page.addInitScript(
    ({ config, fail }) => {
      if (!localStorage.getItem("ares.config")) localStorage.setItem("ares.config", JSON.stringify(config));
      const counter = { value: 0 };
      const pending = new Set<number>();
      const watched = new WeakSet<Worker>();
      (window as unknown as { aresPendingRequests: () => number }).aresPendingRequests = () => pending.size;
      (window as unknown as { aresBackupRequests: number }).aresBackupRequests = 0;
      (window as unknown as { aresMemberWrites: number }).aresMemberWrites = 0;
      const put = IDBObjectStore.prototype.put;
      IDBObjectStore.prototype.put = function (this: IDBObjectStore, ...args: Parameters<IDBObjectStore["put"]>) {
        if (this.name === "members") {
          const w = window as unknown as { aresMemberWrites: number };
          w.aresMemberWrites += 1;
        }
        return put.apply(this, args);
      };
      const original = Worker.prototype.postMessage as unknown as (
        this: Worker,
        message: unknown,
        transfer?: Transferable[],
      ) => void;
      Worker.prototype.postMessage = function (this: Worker, message: unknown, transfer?: Transferable[]) {
        if (!watched.has(this)) {
          watched.add(this);
          this.addEventListener("message", (event) => {
            const reply = event.data as { id?: number; status?: unknown } | null;
            if (reply?.id !== undefined && !("status" in reply)) pending.delete(reply.id);
          });
        }
        const id = (message as { id?: number } | null)?.id;
        if (id !== undefined) pending.add(id);
        const kind = (message as { kind?: string } | null)?.kind;
        if (kind === "platerBackup" || kind === "platerBackupWithProfiles") {
          counter.value += 1;
          (window as unknown as { aresBackupRequests: number }).aresBackupRequests = counter.value;
        }
        return original.call(this, message, transfer);
      } as typeof Worker.prototype.postMessage;
      if (fail) {
        const openDb = indexedDB.open.bind(indexedDB);
        indexedDB.open = ((name: string, ...rest: unknown[]) => {
          if (name === "ares-backup") throw new DOMException("open failed", "UnknownError");
          return (openDb as (...args: unknown[]) => IDBOpenDBRequest)(name, ...rest);
        }) as typeof indexedDB.open;
      }
    },
    {
      config: { ...FIRST_RUN_CONFIG, preferences: { autoBackup: true, backupIntervalSeconds: 10 } },
      fail: failOpen,
    },
  );
}

export async function open(page: Page, failOpen = false, file: InputFile = `${repositoryRoot}${FIXTURE}`) {
  page.setDefaultTimeout(20_000);
  await seed(page, failOpen);
  await page.clock.install();
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await page.getByTestId("import-input").setInputFiles(file);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await page.clock.pauseAt(await page.evaluate(() => Date.now() + 100));
}

export const backupDb = (page: Page) =>
  page.evaluate(async () => {
    const db = await new Promise<IDBDatabase>((resolve, reject) => {
      const request = indexedDB.open("ares-backup");
      request.onsuccess = () => resolve(request.result);
      request.onerror = () => reject(request.error);
    });
    const tx = db.transaction(["owners", "members"], "readonly");
    const owners = tx.objectStore("owners").getAll();
    const members = tx.objectStore("members").getAll();
    await new Promise((resolve, reject) => {
      tx.oncomplete = resolve;
      tx.onerror = () => reject(tx.error);
    });
    db.close();
    return {
      owners: owners.result as {
        owner: string;
        origin: string;
        manifest: Uint8Array;
        updatedAt: number;
        closed: boolean;
      }[],
      members: (members.result as Uint8Array[]).map((member) => Array.from(member)),
    };
  });

/** Every request of the page is answered; the page's own promise chain ran before the reply was counted. */
export const settled = (page: Page) =>
  expect
    .poll(
      () => page.evaluate(() => (window as unknown as { aresPendingRequests: () => number }).aresPendingRequests()),
      {
        timeout: 30_000,
      },
    )
    .toBe(0);
/** One backup interval of page time. The page clock has fractions of a millisecond, so a timer can be due just after 10 s. */
export async function tick(page: Page) {
  await settled(page);
  await page.clock.runFor(10_500);
}

/** Opens the fixture, moves one object and waits for its first backup. */
export async function openBackedUp(page: Page, file?: InputFile, owners = 1) {
  await open(page, false, file);
  await page.getByTestId("object-list").getByRole("treeitem").nth(1).click();
  const position = page.getByRole("textbox", { name: "Position X", exact: true });
  await position.fill("120");
  await position.press("Enter");
  await tick(page);
  await expect
    .poll(() => page.evaluate(async () => (await indexedDB.databases()).some((db) => db.name === "ares-backup")))
    .toBe(true);
  await expect.poll(async () => (await backupDb(page)).owners.length, { timeout: 30_000 }).toBe(owners);
  return position;
}

export const stored = async (page: Page) => {
  const { owners, members } = await backupDb(page);
  return [owners.length, members.length];
};

export async function nextPage(page: Page) {
  const next = await page.context().newPage();
  await next.goto("/");
  await next.locator(".engine-dot.ready").waitFor({ timeout: 60_000 });
  return next;
}
