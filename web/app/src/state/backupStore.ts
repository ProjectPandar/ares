/**
 * IndexedDB store of incremental auto backups (`Format/bbs_3mf.cpp:9218-9580,9775-9880`):
 * one `ares-backup` database with owner records (`owners`, key = owner) and split members
 * (`members`, key = `[owner, name]`). One backup is one readwrite transaction over both stores.
 * Member bytes are stored as `Blob` so IndexedDB clones them by reference instead of copying
 * them on the main thread.
 */
import { notifications } from "../notifications/center";

export const BACKUP_DB = "ares-backup";
const OWNERS = "owners";
const MEMBERS = "members";

export interface BackupOwnerRecord {
  owner: string;
  origin: string;
  manifest: Blob;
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
        manifest: new Blob([new Uint8Array(write.manifest)]),
        updatedAt: write.updatedAt ?? Date.now(),
        closed: false,
      });
      for (const member of write.written) {
        members.put(new Blob([new Uint8Array(member.bytes)]), [write.owner, member.name]);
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

export async function readBackupMember(owner: string, name: string): Promise<Uint8Array | undefined> {
  const db = await openDb();
  try {
    const transaction = db.transaction(MEMBERS, "readonly");
    const request = transaction.objectStore(MEMBERS).get([owner, name]);
    await done(transaction);
    const value = request.result as Blob | Uint8Array | undefined;
    if (value === undefined) return undefined;
    return value instanceof Blob ? new Uint8Array(await value.arrayBuffer()) : value;
  } finally {
    db.close();
  }
}
