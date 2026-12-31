/**
 * IndexedDB store of incremental auto backups (`Format/bbs_3mf.cpp:9218-9580,9775-9880`):
 * one `ares-backup` database with owner records (`owners`, key = owner) and split members
 * (`members`, key = `[owner, name]`). One backup is one readwrite transaction over both stores.
 * Member bytes are stored as the worker's `Uint8Array`; `Blob` fails in WebKit private windows.
 */
import { notifications } from "../notifications/center";

export const BACKUP_DB = "ares-backup";
const OWNERS = "owners";
const MEMBERS = "members";

export interface BackupOwnerRecord {
  owner: string;
  origin: string;
  manifest: Uint8Array;
  updatedAt: number;
  closed: boolean;
}

export interface BackupWrite {
  owner: string;
  origin: string;
  manifest: Uint8Array;
  written: { name: string; bytes: Uint8Array }[];
  removed: string[];
  updatedAt?: number;
}

let failureHandler: (() => void | Promise<void>) | undefined;
let warned = false;

/** Called when a backup transaction fails or aborts, before the next attempt. */
export function setBackupFailureHandler(handler: (() => void | Promise<void>) | undefined) {
  failureHandler = handler;
}

function openDb(): Promise<IDBDatabase> {
  return new Promise((resolve, reject) => {
    const request = indexedDB.open(BACKUP_DB, 1);
    request.onupgradeneeded = () => {
      const db = request.result;
      db.createObjectStore(OWNERS, { keyPath: "owner" });
      db.createObjectStore(MEMBERS);
    };
    request.onsuccess = () => resolve(request.result);
    request.onerror = () => reject(request.error ?? new Error("cannot open backup database"));
  });
}

function done(transaction: IDBTransaction): Promise<void> {
  return new Promise((resolve, reject) => {
    transaction.oncomplete = () => resolve();
    transaction.onerror = () => reject(transaction.error ?? new Error("backup transaction failed"));
    transaction.onabort = () => reject(transaction.error ?? new Error("backup transaction aborted"));
  });
}

function warnOnce() {
  if (warned) return;
  warned = true;
  notifications.publish({
    type: "backup-warning",
    level: "warning",
    text: "Auto backup failed. The project will be backed up again later.",
    closable: true,
    testId: "backup-warning",
    role: "alert",
  });
}

async function failed() {
  try {
    await failureHandler?.();
  } catch {
    // The store reports one warning and the app continues; the next tick tries again.
  }
  warnOnce();
}

/** Stores one backup atomically: owner record, changed members, removed members. */
export async function storeBackup(write: BackupWrite): Promise<boolean> {
  let db: IDBDatabase | undefined;
  try {
    db = await openDb();
    const transaction = db.transaction([OWNERS, MEMBERS], "readwrite");
    const owners = transaction.objectStore(OWNERS);
    const members = transaction.objectStore(MEMBERS);
    const completed = done(transaction);
    try {
      owners.put({
        owner: write.owner,
        origin: write.origin,
        manifest: write.manifest,
        updatedAt: write.updatedAt ?? Date.now(),
        closed: false,
      });
      for (const member of write.written) {
        members.put(member.bytes, [write.owner, member.name]);
      }
      for (const name of write.removed) members.delete([write.owner, name]);
    } catch (error) {
      try {
        transaction.abort();
      } catch {
        // Already aborted by the failed request.
      }
      await completed.catch(() => undefined);
      throw error;
    }
    await completed;
    return true;
  } catch {
    await failed();
    return false;
  } finally {
    db?.close();
  }
}

export async function readBackupOwners(): Promise<BackupOwnerRecord[]> {
  const db = await openDb();
  try {
    const transaction = db.transaction(OWNERS, "readonly");
    const request = transaction.objectStore(OWNERS).getAll();
    await done(transaction);
    return request.result as BackupOwnerRecord[];
  } finally {
    db.close();
  }
}

export async function readBackupMembers(owner: string): Promise<{ name: string; bytes: Uint8Array }[]> {
  const db = await openDb();
  try {
    const transaction = db.transaction(MEMBERS, "readonly");
    const store = transaction.objectStore(MEMBERS);
    const range = IDBKeyRange.bound([owner], [owner, []]);
    const keyRequest = store.getAllKeys(range);
    const valueRequest = store.getAll(range);
    await done(transaction);
    const keys = keyRequest.result as [string, string][];
    const values = valueRequest.result as Uint8Array[];
    return keys.map(([, name], index) => ({ name, bytes: values[index] }));
  } finally {
    db.close();
  }
}

/** Deletes an owner's records and all of its members in one transaction. */
export async function clearBackup(owner: string): Promise<void> {
  const db = await openDb();
  try {
    const transaction = db.transaction([OWNERS, MEMBERS], "readwrite");
    const members = transaction.objectStore(MEMBERS);
    transaction.objectStore(OWNERS).delete(owner);
    const keys = members.getAllKeys();
    keys.onsuccess = () => {
      for (const key of keys.result as [string, string][]) {
        if (key[0] === owner) members.delete(key);
      }
    };
    await done(transaction);
  } finally {
    db.close();
  }
}
