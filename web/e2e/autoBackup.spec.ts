import { fileURLToPath } from "node:url";
import { unzipSync } from "fflate";
import { expect, type Page } from "@playwright/test";
import { FIRST_RUN_CONFIG, test } from "./failureDiagnostics";
import { heldReplies, holdReplies, installReplyHold, releaseReplies } from "./replyHold";

const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));
const FIXTURE = "tests/parity/custom-gcode-overview/two-plates.3mf";

const backupRequests = (page: Page) =>
  page.evaluate(() => (window as unknown as { aresBackupRequests: number }).aresBackupRequests);

async function seed(page: Page, failOpen = false) {
  await page.addInitScript(
    ({ config, fail }) => {
      localStorage.setItem("ares.config", JSON.stringify(config));
      const counter = { value: 0 };
      (window as unknown as { aresBackupRequests: number }).aresBackupRequests = 0;
      const original = Worker.prototype.postMessage as unknown as (
        this: Worker,
        message: unknown,
        transfer?: Transferable[],
      ) => void;
      Worker.prototype.postMessage = function (this: Worker, message: unknown, transfer?: Transferable[]) {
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
      config: { ...FIRST_RUN_CONFIG, preferences: { backup_switch: true, backup_interval: 10 } },
      fail: failOpen,
    },
  );
}

async function open(page: Page, failOpen = false) {
  await seed(page, failOpen);
  await page.clock.install();
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await page.getByTestId("import-input").setInputFiles(`${repositoryRoot}${FIXTURE}`);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await page.evaluate(() => window.dispatchEvent(new Event("ares-start-auto-backup")));
}

const backupDb = (page: Page) =>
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
      members: (members.result as Uint8Array[]).map((member) => member.byteLength),
    };
  });

test("(a) opened and unchanged: two ticks send no backup request", async ({ page }) => {
  test.setTimeout(120_000);
  await open(page);
  await page.clock.fastForward(20_000);
  expect(await backupRequests(page)).toBe(0);
});

test("(b) moving an object stores the manifest and two members, and another tick sends nothing", async ({ page }) => {
  test.setTimeout(120_000);
  await open(page);
  const tree = page.getByTestId("object-list");
  await tree.getByRole("treeitem").nth(1).click();
  const position = page.getByRole("textbox", { name: "Position X", exact: true });
  await position.fill("120");
  await position.press("Enter");
  await page.clock.fastForward(10_000);
  await expect
    .poll(() => page.evaluate(async () => (await indexedDB.databases()).some((db) => db.name === "ares-backup")))
    .toBe(true);
  await expect.poll(async () => (await backupDb(page)).owners.length, { timeout: 30_000 }).toBe(1);
  const stored = await backupDb(page);
  expect(stored.owners[0]).toMatchObject({ origin: expect.any(String), closed: false });
  expect(stored.owners[0].manifest.byteLength).toBeGreaterThan(0);
  expect(stored.members).toHaveLength(2);
  expect(await backupRequests(page)).toBe(1);
  await page.clock.fastForward(10_000);
  expect(await backupRequests(page)).toBe(1);
});

test("(f) when the backup database fails, three ticks show one warning and Save still downloads", async ({ page }) => {
  test.setTimeout(120_000);
  await open(page, true);
  const tree = page.getByTestId("object-list");
  await tree.getByRole("treeitem").nth(1).click();
  const position = page.getByRole("textbox", { name: "Position X", exact: true });
  await position.fill("120");
  await position.press("Enter");
  for (const count of [1, 2, 3]) {
    await page.clock.runFor(10_000);
    await expect.poll(() => backupRequests(page), { timeout: 30_000 }).toBe(count);
    await expect(page.getByTestId("backup-warning")).toHaveCount(1);
  }
  await page.getByRole("button", { name: "File", exact: true }).click();
  await page.getByRole("menuitem", { name: "Save Project as…", exact: true }).click();
  const saveAs = page.getByRole("dialog", { name: "Save file as" });
  await saveAs.getByRole("textbox", { name: "Project name" }).fill("Still saves");
  const [download] = await Promise.all([
    page.waitForEvent("download"),
    saveAs.getByRole("button", { name: "Save", exact: true }).click(),
  ]);
  expect(download.suggestedFilename()).toBe("Still saves.3mf");
});

test("(g) an edit during a running backup is backed up at the next interval", async ({ page }) => {
  test.setTimeout(120_000);
  await page.addInitScript(installReplyHold, "platerBackupWithProfiles");
  await open(page);
  const tree = page.getByTestId("object-list");
  await tree.getByRole("treeitem").nth(1).click();
  const position = page.getByRole("textbox", { name: "Position X", exact: true });
  await position.fill("120");
  await position.press("Enter");
  await holdReplies(page);
  await page.clock.runFor(10_000);
  await expect.poll(() => backupRequests(page), { timeout: 30_000 }).toBe(1);
  await expect.poll(() => heldReplies(page), { timeout: 30_000 }).toBe(1);
  await position.fill("130");
  await position.press("Enter");
  await releaseReplies(page);
  await expect
    .poll(() => page.evaluate(async () => (await indexedDB.databases()).some((db) => db.name === "ares-backup")))
    .toBe(true);
  await expect.poll(async () => (await backupDb(page)).owners.length, { timeout: 30_000 }).toBe(1);
  await page.clock.runFor(10_000);
  await page.clock.runFor(10_000);
  await expect.poll(() => backupRequests(page), { timeout: 30_000 }).toBe(2);
  await expect
    .poll(async () => {
      const stored = await backupDb(page);
      if (!stored.owners[0]) return "";
      const model = new TextDecoder().decode(unzipSync(stored.owners[0].manifest)["3D/3dmodel.model"]);
      const items = [...model.matchAll(/<item [^>]*transform="([^"]+)"/g)];
      const numbers = items[1]?.[1].split(" ").map(Number) ?? [];
      return numbers.at(9);
    })
    .toBe(130);
});

test("(h) continuous edits delay a backup by at most 10 s", async ({ page }) => {
  test.setTimeout(120_000);
  await open(page);
  const tree = page.getByTestId("object-list");
  await tree.getByRole("treeitem").nth(1).click();
  const position = page.getByRole("textbox", { name: "Position X", exact: true });
  await position.fill("120");
  await position.press("Enter");
  await page.clock.runFor(10_000);
  for (let value = 121; value <= 127; value += 1) {
    await page.clock.runFor(2_000);
    await position.fill(String(value));
    await position.press("Enter");
  }
  await expect.poll(() => backupRequests(page), { timeout: 30_000 }).toBeGreaterThanOrEqual(1);
});
