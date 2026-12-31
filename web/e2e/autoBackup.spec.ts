import { fileURLToPath } from "node:url";
import { unzipSync } from "fflate";
import { expect, type Page } from "@playwright/test";
import { FIRST_RUN_CONFIG, test } from "./failureDiagnostics";
import { heldReplies, holdReplies, installReplyHold, releaseReplies } from "./replyHold";
import { shownTab } from "./shownTab";

const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));
const FIXTURE = "tests/parity/custom-gcode-overview/two-plates.3mf";

const backupRequests = (page: Page) =>
  page.evaluate(() => (window as unknown as { aresBackupRequests: number }).aresBackupRequests);

async function seed(page: Page, failOpen = false) {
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

async function open(page: Page, failOpen = false) {
  page.setDefaultTimeout(20_000);
  await seed(page, failOpen);
  await page.clock.install();
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await page.getByTestId("import-input").setInputFiles(`${repositoryRoot}${FIXTURE}`);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await page.clock.pauseAt(await page.evaluate(() => Date.now() + 100));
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
      members: (members.result as Uint8Array[]).map((member) => Array.from(member)),
    };
  });

/** Every request of the page is answered; the page's own promise chain ran before the reply was counted. */
const settled = (page: Page) =>
  expect
    .poll(
      () => page.evaluate(() => (window as unknown as { aresPendingRequests: () => number }).aresPendingRequests()),
      {
        timeout: 30_000,
      },
    )
    .toBe(0);
/** One backup interval of page time. */
/** One backup interval of page time. The page clock has fractions of a millisecond, so a timer can be due just after 10 s. */
async function tick(page: Page) {
  await settled(page);
  await page.clock.runFor(10_500);
}

test("(a) opened and unchanged: two ticks send no backup request", async ({ page }) => {
  test.setTimeout(120_000);
  await open(page);
  await tick(page);
  await tick(page);
  await settled(page);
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
  await tick(page);
  await expect
    .poll(() => page.evaluate(async () => (await indexedDB.databases()).some((db) => db.name === "ares-backup")))
    .toBe(true);
  await expect.poll(async () => (await backupDb(page)).owners.length, { timeout: 30_000 }).toBe(1);
  const stored = await backupDb(page);
  expect(stored.owners[0]).toMatchObject({ origin: expect.any(String), closed: false });
  expect(stored.owners[0].manifest.byteLength).toBeGreaterThan(0);
  expect(stored.members).toHaveLength(2);
  expect(await backupRequests(page)).toBe(1);
  await tick(page);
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
    await tick(page);
    await expect.poll(() => backupRequests(page), { timeout: 15_000 }).toBe(count);
    await settled(page);
    await expect(page.getByTestId("backup-warning")).toHaveCount(1);
  }
  await page.clock.resume();
  await page.getByRole("button", { name: "File", exact: true }).click();
  await page.getByRole("menuitem", { name: "Save Project as…", exact: true }).click();
  const saveAs = page.getByRole("dialog", { name: "Save file as" });
  await saveAs.getByRole("textbox", { name: "Project name" }).fill("Still saves");
  const [download] = await Promise.all([
    page.waitForEvent("download"),
    saveAs.getByRole("button", { name: "Save", exact: true }).click(),
  ]);
  expect(download.suggestedFilename()).toBe("Still saves.3mf");
  await expect(saveAs).toBeHidden();
  await expect(page.getByTestId("status")).not.toContainText("Save Project failed");
  await expect(page.locator(".titlebar-title")).not.toContainText("*");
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
  await tick(page);
  await expect.poll(() => backupRequests(page), { timeout: 30_000 }).toBe(1);
  await expect.poll(() => heldReplies(page), { timeout: 30_000 }).toBe(1);
  await position.fill("130");
  await position.press("Enter");
  await releaseReplies(page);
  await expect
    .poll(() => page.evaluate(async () => (await indexedDB.databases()).some((db) => db.name === "ares-backup")))
    .toBe(true);
  await expect.poll(async () => (await backupDb(page)).owners.length, { timeout: 30_000 }).toBe(1);
  await tick(page);
  await expect.poll(() => backupRequests(page), { timeout: 30_000 }).toBe(2);
  await expect
    .poll(async () => {
      const stored = await backupDb(page);
      if (!stored.owners[0]) return "";
      const model = new TextDecoder().decode(unzipSync(stored.owners[0].manifest)["3D/3dmodel.model"]);
      const items = [...model.matchAll(/<item [^>]*transform="([^"]+)"/g)];
      return items.map((item) => Number(item[1].split(" ").at(9)));
    })
    .toContain(130);
});

test("(h) continuous edits delay a backup by at most 10 s", async ({ page }) => {
  test.setTimeout(120_000);
  await open(page);
  const tree = page.getByTestId("object-list");
  await tree.getByRole("treeitem").nth(1).click();
  const position = page.getByRole("textbox", { name: "Position X", exact: true });
  const edit = async (x: number) => {
    await position.fill(String(x));
    await position.press("Enter");
    await expect
      .poll(() =>
        page.evaluate(() => (window as unknown as { aresPendingRequests: () => number }).aresPendingRequests()),
      )
      .toBe(0);
    await page.clock.runFor(2_000);
  };
  for (let second = 0; second < 14; second += 2) await edit(121 + second);
  expect(await backupRequests(page)).toBe(0);
  for (let second = 14; second < 22; second += 2) await edit(121 + second);
  await expect.poll(() => backupRequests(page), { timeout: 30_000 }).toBe(1);
});

test("(c) painting one object writes only this object's member", async ({ page }) => {
  test.setTimeout(180_000);
  await open(page);
  const tree = page.getByTestId("object-list");
  await tree.getByRole("treeitem").nth(1).click();
  const position = page.getByRole("textbox", { name: "Position X", exact: true });
  await position.fill("120");
  await position.press("Enter");
  await tick(page);
  await expect
    .poll(() => page.evaluate(async () => (await indexedDB.databases()).some((db) => db.name === "ares-backup")))
    .toBe(true);
  await expect.poll(async () => (await backupDb(page)).owners.length, { timeout: 30_000 }).toBe(1);
  const before = await backupDb(page);
  expect(before.members).toHaveLength(2);
  const memberWrites = () => page.evaluate(() => (window as unknown as { aresMemberWrites: number }).aresMemberWrites);
  expect(await memberWrites()).toBe(2);
  const toolbar = page.getByRole("toolbar", { name: "Gizmos" });
  const paint = toolbar.getByRole("button", { name: "Support Painting", exact: true });
  await paint.click();
  const viewport = shownTab(page).getByTestId("viewport");
  await expect
    .poll(async () => JSON.parse((await viewport.getAttribute("data-gizmo")) ?? "{}").mode)
    .toBe("supportPainting");
  const { corners } = JSON.parse((await viewport.getAttribute("data-gizmo"))!) as { corners: [number, number][] };
  const point = [0, 1].map((axis) => (corners[7][axis] + corners[4][axis] + corners[5][axis]) / 3) as [number, number];
  const canvas = (await viewport.locator("canvas").boundingBox())!;
  await page.mouse.click(canvas.x + point[0], canvas.y + point[1]);
  await paint.click();
  await expect
    .poll(() => page.evaluate(() => (window as unknown as { aresPendingRequests: () => number }).aresPendingRequests()))
    .toBe(0);
  await tick(page);
  await expect.poll(() => backupRequests(page), { timeout: 30_000 }).toBe(2);
  await expect
    .poll(async () => {
      const now = await backupDb(page);
      return now.members.filter((member, index) => JSON.stringify(member) !== JSON.stringify(before.members[index]))
        .length;
    })
    .toBe(1);
  const after = await backupDb(page);
  const changed = after.members.find(
    (member, index) => JSON.stringify(member) !== JSON.stringify(before.members[index]),
  )!;
  const model = new TextDecoder().decode(new Uint8Array(changed));
  expect(model).toContain("paint_supports");
  expect(await memberWrites()).toBe(3);
});

test("(d) deleting an object removes its member", async ({ page }) => {
  test.setTimeout(180_000);
  await open(page);
  const tree = page.getByTestId("object-list");
  await tree.getByRole("treeitem").nth(1).click();
  const position = page.getByRole("textbox", { name: "Position X", exact: true });
  await position.fill("120");
  await position.press("Enter");
  await tick(page);
  await expect
    .poll(() => page.evaluate(async () => (await indexedDB.databases()).some((db) => db.name === "ares-backup")))
    .toBe(true);
  await expect.poll(async () => (await backupDb(page)).owners.length, { timeout: 30_000 }).toBe(1);
  const before = await backupDb(page);
  expect(before.members).toHaveLength(2);
  const writes = await page.evaluate(() => (window as unknown as { aresMemberWrites: number }).aresMemberWrites);
  await tree.getByRole("treeitem").nth(1).click({ button: "right" });
  await page.getByRole("menu", { name: "Object menu" }).getByRole("menuitem", { name: "Delete" }).click();
  await tick(page);
  await expect.poll(() => backupRequests(page), { timeout: 30_000 }).toBe(2);
  await expect
    .poll(async () => {
      const now = await backupDb(page);
      if (now.members.length !== 1) return 0;
      const model = new TextDecoder().decode(unzipSync(now.owners[0].manifest)["3D/3dmodel.model"]);
      return (model.match(/<item /g) ?? []).length;
    })
    .toBe(1);
  const after = await backupDb(page);
  expect(after.members).toHaveLength(1);
  expect(before.members.some((member) => JSON.stringify(member) === JSON.stringify(after.members[0]))).toBe(true);
  expect(await page.evaluate(() => (window as unknown as { aresMemberWrites: number }).aresMemberWrites)).toBe(writes);
});

test("(e) saving removes the backup while a cancelled save keeps it", async ({ page }) => {
  test.setTimeout(180_000);
  await open(page);
  const tree = page.getByTestId("object-list");
  await tree.getByRole("treeitem").nth(1).click();
  const position = page.getByRole("textbox", { name: "Position X", exact: true });
  await position.fill("120");
  await position.press("Enter");
  await tick(page);
  await expect
    .poll(() => page.evaluate(async () => (await indexedDB.databases()).some((db) => db.name === "ares-backup")))
    .toBe(true);
  await expect.poll(async () => (await backupDb(page)).owners.length, { timeout: 30_000 }).toBe(1);
  await page.clock.resume();
  await page.getByRole("button", { name: "File", exact: true }).click();
  await page.getByRole("menuitem", { name: "Save Project as…", exact: true }).click();
  const dialog = page.getByRole("dialog", { name: "Save file as" });
  await dialog.getByRole("button", { name: "Cancel", exact: true }).click();
  expect((await backupDb(page)).owners).toHaveLength(1);
  await page.getByRole("button", { name: "File", exact: true }).click();
  await page.getByRole("menuitem", { name: "Save Project as…", exact: true }).click();
  await dialog.getByRole("textbox", { name: "Project name" }).fill("Saved");
  await Promise.all([page.waitForEvent("download"), dialog.getByRole("button", { name: "Save", exact: true }).click()]);
  await expect.poll(async () => (await backupDb(page)).owners.length, { timeout: 30_000 }).toBe(0);
  await tick(page);
  expect(await backupRequests(page)).toBe(1);
});

test("(i) the first backup after a save is complete", async ({ page }) => {
  test.setTimeout(180_000);
  await open(page);
  const tree = page.getByTestId("object-list");
  await tree.getByRole("treeitem").nth(1).click();
  const position = page.getByRole("textbox", { name: "Position X", exact: true });
  await position.fill("120");
  await position.press("Enter");
  await tick(page);
  await expect
    .poll(() => page.evaluate(async () => (await indexedDB.databases()).some((db) => db.name === "ares-backup")))
    .toBe(true);
  await expect.poll(async () => (await backupDb(page)).owners.length, { timeout: 30_000 }).toBe(1);
  await page.clock.resume();
  await page.getByRole("button", { name: "File", exact: true }).click();
  await page.getByRole("menuitem", { name: "Save Project as…", exact: true }).click();
  const dialog = page.getByRole("dialog", { name: "Save file as" });
  await dialog.getByRole("button", { name: "Cancel", exact: true }).click();
  expect((await backupDb(page)).owners).toHaveLength(1);
  await page.getByRole("button", { name: "File", exact: true }).click();
  await page.getByRole("menuitem", { name: "Save Project as…", exact: true }).click();
  await dialog.getByRole("textbox", { name: "Project name" }).fill("Saved");
  await Promise.all([page.waitForEvent("download"), dialog.getByRole("button", { name: "Save", exact: true }).click()]);
  await expect.poll(async () => (await backupDb(page)).owners.length, { timeout: 30_000 }).toBe(0);
  await position.fill("140");
  await position.press("Enter");
  await expect
    .poll(() => page.evaluate(() => (window as unknown as { aresPendingRequests: () => number }).aresPendingRequests()))
    .toBe(0);
  await tick(page);
  await expect.poll(async () => (await backupDb(page)).owners.length, { timeout: 30_000 }).toBe(1);
  expect((await backupDb(page)).members).toHaveLength(2);
});

test("(j) no backup starts while a plate is being sliced", async ({ page }) => {
  test.setTimeout(180_000);
  await page.addInitScript(installReplyHold, "platerSliceWithProfiles");
  await open(page);
  const tree = page.getByTestId("object-list");
  await tree.getByRole("treeitem").nth(1).click();
  const position = page.getByRole("textbox", { name: "Position X", exact: true });
  await position.fill("120");
  await position.press("Enter");
  await expect
    .poll(() => page.evaluate(() => (window as unknown as { aresPendingRequests: () => number }).aresPendingRequests()))
    .toBe(0);
  await holdReplies(page);
  await page.getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect.poll(() => heldReplies(page), { timeout: 60_000 }).toBe(1);
  await page.clock.runFor(20_000);
  expect(await backupRequests(page)).toBe(0);
  await releaseReplies(page);
  await expect
    .poll(() => page.evaluate(() => (window as unknown as { aresPendingRequests: () => number }).aresPendingRequests()))
    .toBe(0);
  await tick(page);
  await expect.poll(() => backupRequests(page), { timeout: 30_000 }).toBe(1);
});

test("(k) the preference row switches the backup and moves the next one", async ({ page }) => {
  test.setTimeout(180_000);
  await open(page);
  const tree = page.getByTestId("object-list");
  await tree.getByRole("treeitem").nth(1).click();
  const position = page.getByRole("textbox", { name: "Position X", exact: true });
  await position.fill("130");
  await position.press("Enter");
  await expect
    .poll(() => page.evaluate(() => (window as unknown as { aresPendingRequests: () => number }).aresPendingRequests()))
    .toBe(0);
  const openGeneral = async () => {
    await page.getByRole("button", { name: "Menu", exact: true }).click();
    await page.getByRole("menuitem", { name: "Preferences", exact: true }).click();
    const dialog = page.getByRole("dialog", { name: "Preferences", exact: true });
    await dialog.getByRole("tab", { name: "General", exact: true }).click();
    return dialog;
  };
  let dialog = await openGeneral();
  const checkbox = dialog.getByRole("checkbox", { name: "Auto backup", exact: true });
  const field = dialog.getByRole("textbox", { name: "Auto backup interval in seconds", exact: true });
  await expect(checkbox).toBeChecked();
  await expect(field).toHaveValue("10");
  await checkbox.uncheck();
  await expect(field).toBeDisabled();
  await dialog.getByRole("button", { name: "Close", exact: true }).click();
  await expect(dialog).toBeHidden();
  await page.clock.runFor(30_000);
  expect(await backupRequests(page)).toBe(0);
  dialog = await openGeneral();
  await dialog.getByRole("checkbox", { name: "Auto backup", exact: true }).check();
  await dialog.getByRole("button", { name: "Close", exact: true }).click();
  await expect(dialog).toBeHidden();
  await page.clock.runFor(1_000);
  await expect.poll(() => backupRequests(page), { timeout: 30_000 }).toBe(1);
  dialog = await openGeneral();
  const interval = dialog.getByRole("textbox", { name: "Auto backup interval in seconds", exact: true });
  await interval.fill("60x");
  await expect(interval).toHaveValue("60");
  await interval.press("Enter");
  await dialog.getByRole("button", { name: "Close", exact: true }).click();
  await expect(dialog).toBeHidden();
  await position.fill("140");
  await position.press("Enter");
  await expect
    .poll(() => page.evaluate(() => (window as unknown as { aresPendingRequests: () => number }).aresPendingRequests()))
    .toBe(0);
  await tick(page);
  expect(await backupRequests(page)).toBe(1);
  await page.clock.runFor(60_000);
  await expect.poll(() => backupRequests(page), { timeout: 30_000 }).toBe(2);
  dialog = await openGeneral();
  await dialog.getByRole("checkbox", { name: "Remember printer configuration", exact: true }).uncheck();
  await dialog.getByRole("button", { name: "Close", exact: true }).click();
  await expect(dialog).toBeHidden();
  await page.reload();
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  dialog = await openGeneral();
  await expect(dialog.getByRole("checkbox", { name: "Auto backup", exact: true })).toBeChecked();
  await expect(dialog.getByRole("textbox", { name: "Auto backup interval in seconds", exact: true })).toHaveValue("60");
});
