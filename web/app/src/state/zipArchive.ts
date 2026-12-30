import type { ZipArchiveEntry } from "@ares-slicer/wasm";
import { slicer } from "./slicer";
import { useApp } from "./store";

/** `FileArchiveDialog` (`FileArchiveDialog.cpp:240-270`): entries shown in the tree. */
const SHOWN_ENTRY = /\.(stl|obj|amf|3mf|step|stp)$/i;

export interface ArchiveNode {
  name: string;
  path: string;
  container: boolean;
  toggle: boolean;
  entry?: ZipArchiveEntry;
  children: ArchiveNode[];
}

export interface ArchivePrompt {
  id: number;
  filename: string;
  roots: ArchiveNode[];
  resolve: (selected: ZipArchiveEntry[] | null) => void;
}

let nextArchivePromptId = 0;

function compareBytes(left: string, right: string) {
  const a = new TextEncoder().encode(left);
  const b = new TextEncoder().encode(right);
  for (let index = 0; index < Math.min(a.length, b.length); index += 1) {
    if (a[index] !== b[index]) return a[index] - b[index];
  }
  return a.length - b.length;
}

/** Filters and folds one listing like `FileArchiveDialog` (sorted paths, folder nodes, single preselection). */
export function archiveTree(
  entries: readonly ZipArchiveEntry[],
  fallback: (entry: ZipArchiveEntry) => string,
): ArchiveNode[] {
  const shown = entries
    .filter((entry) => {
      const name = entry.name || fallback(entry);
      if (!name || name.endsWith("/") || name.startsWith("__MACOSX")) return false;
      const leaf = name.split("/").at(-1) ?? "";
      return leaf.lastIndexOf(".") > 0 && SHOWN_ENTRY.test(leaf);
    })
    .map((entry) => ({ entry, name: entry.name || fallback(entry) }))
    .sort((left, right) => compareBytes(left.name, right.name));
  const roots: ArchiveNode[] = [];
  const folders = new Map<string, ArchiveNode>();
  for (const { entry, name } of shown) {
    const parts = name.split("/");
    const leaf = parts.pop()!;
    let parent = roots;
    let prefix = "";
    for (const part of parts) {
      prefix = prefix ? `${prefix}/${part}` : part;
      let folder = folders.get(prefix);
      if (!folder) {
        folder = { name: part, path: prefix, container: true, toggle: false, children: [] };
        folders.set(prefix, folder);
        parent.push(folder);
      }
      parent = folder.children;
    }
    parent.push({
      name: leaf,
      path: name,
      container: false,
      toggle: false,
      entry: { ...entry, name, size: entry.size },
      children: [],
    });
  }
  if (shown.length === 1) setAll(roots, true);
  return roots;
}

export function setAll(nodes: ArchiveNode[], value: boolean) {
  for (const node of nodes) {
    node.toggle = value;
    setAll(node.children, value);
  }
}

/** Checks a folder with all descendants; unchecking clears ancestor folders (`ArchiveViewModel::SetValue`). */
export function toggleNode(roots: ArchiveNode[], target: ArchiveNode, value: boolean) {
  target.toggle = value;
  if (target.container) setAll(target.children, value);
  if (!value) {
    const clearAncestors = (nodes: ArchiveNode[]): boolean => {
      for (const node of nodes) {
        if (node === target) return true;
        if (clearAncestors(node.children)) {
          node.toggle = false;
          return true;
        }
      }
      return false;
    };
    clearAncestors(roots);
  }
}

export function selectedEntries(roots: ArchiveNode[]): ZipArchiveEntry[] {
  const result: ZipArchiveEntry[] = [];
  const walk = (nodes: ArchiveNode[]) => {
    for (const node of nodes) {
      if (node.entry) {
        if (node.toggle) result.push(node.entry);
      } else walk(node.children);
    }
  };
  walk(roots);
  return result;
}

export function askArchiveEntries(
  filename: string,
  entries: readonly ZipArchiveEntry[],
): Promise<ZipArchiveEntry[] | null> {
  const roots = archiveTree(entries, (entry) => entry.name);
  return new Promise((resolve) => {
    const id = ++nextArchivePromptId;
    useApp.setState({
      archivePrompt: {
        id,
        filename,
        roots,
        resolve: (selected) => {
          useApp.setState({ archivePrompt: null });
          resolve(selected);
        },
      },
    });
  });
}

/** `FileArchiveDialog.cpp:192-283`: shown model entries only; collapses duplicate names to `(1)`, `(2)`. */
export function hasScadEntry(entries: readonly ZipArchiveEntry[]): boolean {
  return entries.some(({ name }) => !name.startsWith("__MACOSX") && !name.endsWith("/") && /\.scad$/i.test(name));
}

function uniqueFileName(name: string, used: ReadonlySet<string>) {
  const leaf = name.split("/").at(-1) ?? name;
  const dot = leaf.lastIndexOf(".");
  const stem = leaf.slice(0, dot);
  const extension = leaf.slice(dot);
  let version = 0;
  let candidate = leaf;
  while (used.has(candidate)) {
    version += 1;
    candidate = `${stem}(${version})${extension}`;
  }
  return candidate;
}

/** Reads only the chosen entries from the worker handle and names them like `preview_zip_archive`. */
export async function extractArchiveEntries(
  archiveId: number,
  selected: readonly ZipArchiveEntry[],
): Promise<{ files: File[]; errors: string[] }> {
  const files: File[] = [];
  const errors: string[] = [];
  const used = new Set<string>();
  for (const entry of selected) {
    const name = uniqueFileName(entry.name, used);
    try {
      const bytes = await slicer.readZipArchiveEntry(archiveId, entry.index);
      used.add(name);
      files.push(new File([bytes as Uint8Array<ArrayBuffer>], name));
    } catch (error) {
      const reason = error instanceof Error ? error.message : String(error);
      errors.push(`Failed to unzip file to ${name}: ${reason}`);
    }
  }
  return { files, errors };
}
