import { rememberHandle } from "../state/projectHandle";
import type { PathFile } from "../state/scadImport";

function readEntryFile(entry: FileSystemFileEntry): Promise<File> {
  return new Promise((resolve, reject) => entry.file(resolve, reject));
}

async function readDirectoryChildren(reader: FileSystemDirectoryReader): Promise<FileSystemEntry[]> {
  const entries: FileSystemEntry[] = [];
  while (true) {
    const batch = await new Promise<FileSystemEntry[]>((resolve, reject) => reader.readEntries(resolve, reject));
    if (batch.length === 0) break;
    entries.push(...batch);
  }
  return entries;
}

async function walkEntry(entry: FileSystemEntry, prefix = ""): Promise<PathFile[]> {
  const currentPath = prefix ? `${prefix}/${entry.name}` : entry.name;
  if (entry.isFile) {
    return [{ path: currentPath, file: await readEntryFile(entry as FileSystemFileEntry) }];
  }
  if (entry.isDirectory) {
    const children = await readDirectoryChildren((entry as FileSystemDirectoryEntry).createReader());
    const nested = await Promise.all(children.map((child) => walkEntry(child, currentPath)));
    return nested.flat();
  }
  return [];
}

/**
 * Extracts dropped files or nested folder trees with their relative paths intact.
 * Snapshots `DataTransfer` lists synchronously before yielding to async entry readers.
 */
export async function extractDroppedPathFiles(dataTransfer: DataTransfer): Promise<PathFile[]> {
  const pendingHandles = [...dataTransfer.items]
    .filter((item) => item.kind === "file")
    .map((item) => item.getAsFileSystemHandle?.());
  const fallbackFiles = [...dataTransfer.files].map((file) => ({
    path: file.webkitRelativePath || file.name,
    file,
  }));
  const entries = [...dataTransfer.items]
    .map((item) => item.webkitGetAsEntry?.())
    .filter((entry): entry is FileSystemEntry => entry !== null && entry !== undefined);
  if (entries.length === 0 || !entries.some((entry) => entry.isDirectory)) {
    const droppedHandles = await Promise.all(pendingHandles);
    droppedHandles.forEach((handle, index) => {
      if (handle?.kind === "file" && fallbackFiles[index])
        rememberHandle(fallbackFiles[index].file, handle as FileSystemFileHandle);
    });
    return fallbackFiles;
  }
  const collected = (await Promise.all(entries.map((entry) => walkEntry(entry)))).flat();
  return collected.length > 0 ? collected : fallbackFiles;
}
