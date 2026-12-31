import { mkdirSync, rmSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { build, preview } from "vite";
import { test } from "./failureDiagnostics";

const web = fileURLToPath(new URL("../", import.meta.url));
const artifacts = fileURLToPath(new URL("../../target/web-e2e/backup-store/", import.meta.url));
type Api = {
  storeBackup(write: {
    owner: string;
    origin: string;
    manifest: number[];
    written: { name: string; bytes: number[] }[];
    removed: string[];
    updatedAt?: number;
  }): Promise<boolean>;
  setForget(): void;
  forgetCalls(): number;
  notices(): { type: string; level: string; text: string }[];
};
const call = <T>(page: Page, method: keyof Api, ...args: unknown[]) =>
  page.evaluate(
    ([name, values]) => {
      const api = (window as unknown as { backupStore: Record<string, (...a: unknown[]) => unknown> }).backupStore;
      return api[name as string](...(values as unknown[]));
    },
    [method, args] as const,
  ) as Promise<T>;

async function openPage(page: Page, init?: string) {
  rmSync(artifacts, { recursive: true, force: true });
  mkdirSync(artifacts, { recursive: true });
  const root = `${web}e2e/backup-store-page`;
  await build({ root, logLevel: "warn", build: { outDir: `${artifacts}page`, emptyOutDir: true, target: "es2022" } });
  if (init) await page.addInitScript(init);
  const server = await preview({
    root,
    logLevel: "warn",
    build: { outDir: `${artifacts}page` },
    preview: { host: "127.0.0.1", port: 0, strictPort: true },
  });
  await page.goto(server.resolvedUrls!.local[0]);
  await expect(page.locator("output")).toHaveText("ready");
  return server;
}

async function readStore(page: Page) {
  return page.evaluate(async () => {
    const db = await new Promise<IDBDatabase>((resolve, reject) => {
      const request = indexedDB.open("ares-backup");
      request.onsuccess = () => resolve(request.result);
      request.onerror = () => reject(request.error);
    });
    const tx = db.transaction(["owners", "members"], "readonly");
    const ownersReq = tx.objectStore("owners").getAll();
    const membersReq = tx.objectStore("members").getAll();
    const keysReq = tx.objectStore("members").getAllKeys();
    await new Promise((resolve, reject) => {
      tx.oncomplete = resolve;
      tx.onerror = () => reject(tx.error);
    });
    const bytes = async (value: Blob | Uint8Array) =>
      Array.from(value instanceof Blob ? new Uint8Array(await value.arrayBuffer()) : value);
    const owners = await Promise.all(
      (
        ownersReq.result as {
          owner: string;
          origin: string;
          manifest: Blob | Uint8Array;
          updatedAt: number;
          closed: boolean;
        }[]
      ).map(async (owner) => ({ ...owner, manifest: await bytes(owner.manifest) })),
    );
    const members = await Promise.all((membersReq.result as (Blob | Uint8Array)[]).map(bytes));
    db.close();
    return { owners, members, keys: keysReq.result };
  });
}

test("a backup transaction replaces the owner and only changed or removed members", async ({ page }) => {
  const server = await openPage(page);
  try {
    const first = await call<boolean>(page, "storeBackup", {
      owner: "owner-a",
      origin: "a.3mf",
      manifest: [1],
      written: [
        { name: "3D/Objects/one_1.model", bytes: [1, 2] },
        { name: "3D/Objects/two_2.model", bytes: [3, 4] },
      ],
      removed: [],
      updatedAt: 10,
    });
    expect(first).toBe(true);
    const second = await call<boolean>(page, "storeBackup", {
      owner: "owner-a",
      origin: "b.3mf",
      manifest: [2],
      written: [{ name: "3D/Objects/two_2.model", bytes: [5, 6] }],
      removed: ["3D/Objects/one_1.model"],
      updatedAt: 20,
    });
    expect(second).toBe(true);
    expect(await readStore(page)).toEqual({
      owners: [{ owner: "owner-a", origin: "b.3mf", manifest: [2], updatedAt: 20, closed: false }],
      members: [[5, 6]],
      keys: [["owner-a", "3D/Objects/two_2.model"]],
    });
  } finally {
    await server.close();
  }
});

test("an aborted backup stores nothing, forgets backup state and warns once", async ({ page }) => {
  const server = await openPage(
    page,
    `const put = IDBObjectStore.prototype.put;
     IDBObjectStore.prototype.put = function (...args) {
       if (this.transaction.db.name === "ares-backup") {
         throw new DOMException("quota", "QuotaExceededError");
       }
       return put.apply(this, args);
     };`,
  );
  try {
    await call(page, "setForget");
    const write = {
      owner: "owner-b",
      origin: "c.3mf",
      manifest: [1],
      written: [{ name: "3D/Objects/one_1.model", bytes: [1, 2] }],
      removed: [],
    };
    expect(await call<boolean>(page, "storeBackup", write)).toBe(false);
    expect(await call<boolean>(page, "storeBackup", write)).toBe(false);
    expect(await call<number>(page, "forgetCalls")).toBe(2);
    expect(await call<{ type: string }[]>(page, "notices")).toEqual([
      {
        type: "backup-warning",
        level: "warning",
        text: "Auto backup failed. The project will be backed up again later.",
      },
    ]);
    expect(await readStore(page)).toEqual({ owners: [], members: [], keys: [] });
    expect(await page.evaluate(() => 2 + 2)).toBe(4);
  } finally {
    await server.close();
  }
});
