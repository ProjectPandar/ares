import { importFile } from "./actions";
import { performBackup, withRestoreCandidate } from "./autoBackup";
import { type BackupOwnerRecord, clearBackup, readBackupMembers, readBackupOwners } from "./backupStore";
import { markProjectUnsaved } from "./projectDirty";
import { slicer } from "./slicer";
import { useApp } from "./store";

/** `LoadStrategy::Restore` (`ProjectStrategy.hpp:30-45`). */
const RESTORE = 0x1003c;

const askRestore = () =>
  new Promise<boolean>((resolve) => {
    useApp.setState({
      restorePrompt: (yes) => {
        useApp.setState({ restorePrompt: null });
        resolve(yes);
      },
    });
  });

/** `load_project(backup, origin)` and `backup_soon` (`Plater.cpp:16204-16345, 8384`); a failed load keeps the backup. */
async function restore({ owner, origin, manifest }: BackupOwnerRecord) {
  const projectName = origin || "Untitled";
  const projectHandle = useApp.getState().projectHandle;
  const bytes = await slicer.backupArchive(manifest, await readBackupMembers(owner));
  await importFile(new File([bytes], `${projectName}.3mf`), RESTORE);
  if (useApp.getState().loadError) return;
  useApp.setState({ projectName, projectFile: origin || null, projectHandle });
  markProjectUnsaved();
  if (await performBackup()) await clearBackup(owner);
}

/** Restores one owner without a question (engine restart); true when it was stored. */
export async function restoreRecoveryOwner(owner: string): Promise<boolean> {
  let restored = false;
  await navigator.locks.request(`ares-backup/${owner}`, async () => {
    const record = (await readBackupOwners()).find((candidate) => candidate.owner === owner);
    if (!record) return;
    await restore(record);
    restored = useApp.getState().plater !== null;
  });
  return restored;
}

/** The question of the start (`Plater.cpp:8366-8395`). */
export async function offerRestore(reopened: boolean) {
  if (reopened) return;
  try {
    await withRestoreCandidate(async (candidate) => {
      if (await askRestore()) await restore(candidate);
      else await clearBackup(candidate.owner);
    });
  } catch (error) {
    console.warn("The backup could not be restored", error);
  }
}
