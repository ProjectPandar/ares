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

/** `FileArchiveDialog.cpp:225-272` (`adjust_stack`): folders from every entry with an extension, then model leaves. */
export function archiveTree(
  entries: readonly ZipArchiveEntry[],
  fallback: (entry: ZipArchiveEntry) => string,
): ArchiveNode[] {
  const hasExtension = (path: string) => {
    const file = path.slice(path.lastIndexOf("/") + 1);
    const dot = file.lastIndexOf(".");
    return dot > 0 && dot < file.length;
  };
  const parentPath = (path: string) => {
    const slash = path.lastIndexOf("/");
    return slash > 0 ? path.slice(0, slash) : "";
  };
  const fileName = (path: string) => path.slice(path.lastIndexOf("/") + 1);
  const filtered = entries
    .map((entry) => ({ entry, name: entry.name || fallback(entry) }))
    .filter(({ name }) => name && hasExtension(name) && !name.startsWith("__MACOSX"))
    .sort((left, right) => compareBytes(left.name, right.name));
  const roots: ArchiveNode[] = [];
  const stack: ArchiveNode[] = [];
  const reduceStack = (size: number) => {
    if (size === 0) stack.length = 0;
    while (stack.length > size) stack.pop();
  };
  const adjustStack = (path: string): number => {
    const parent = parentPath(path);
    const structSize = parent ? adjustStack(parent) : 0;
    const file = fileName(path);
    if (stack.length > structSize && (hasExtension(path) || file !== stack[structSize].name)) reduceStack(structSize);
    if (!hasExtension(path) && stack.length === structSize) {
      const node: ArchiveNode = {
        name: file,
        path,
        container: true,
        toggle: false,
        children: [],
      };
      (stack.length ? stack[stack.length - 1].children : roots).push(node);
      stack.push(node);
    }
    return structSize + 1;
  };
  let entryCount = 0;
  for (const { entry, name } of filtered) {
    adjustStack(name);
    if (!SHOWN_ENTRY.test(fileName(name))) continue;
    const leaf = fileName(name);
    const node: ArchiveNode = {
      name: leaf,
      path: name,
      container: false,
      toggle: false,
      entry: { ...entry, name, size: entry.size },
      children: [],
    };
    (stack.length ? stack[stack.length - 1].children : roots).push(node);
    entryCount += 1;
  }
  if (entryCount === 1) setAll(roots, true);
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
