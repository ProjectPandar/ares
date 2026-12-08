export interface VirtualFile {
  path: string;
  bytes: Uint8Array;
}

export const KNOWN_LIBRARIES = ["BOSL2", "MCAD"] as const;
export type LibraryName = (typeof KNOWN_LIBRARIES)[number];

export function normalizePosixPath(raw: string): string {
  const parts: string[] = [];
  for (const seg of raw.replaceAll("\\", "/").split("/")) {
    if (!seg || seg === ".") continue;
    if (seg === "..") parts.pop();
    else parts.push(seg);
  }
  return parts.join("/");
}

export function resolveRelativePath(fromFile: string, target: string): string {
  if (target.startsWith("/")) return normalizePosixPath(target);
  const slash = fromFile.lastIndexOf("/");
  const dir = slash >= 0 ? fromFile.slice(0, slash) : "";
  return normalizePosixPath(dir ? `${dir}/${target}` : target);
}

/** Strips a shared single top-level wrapper folder (such as an unpacked archive root). */
export function stripSingleCommonRoot(files: readonly VirtualFile[]): VirtualFile[] {
  if (!files.some((file) => /\.scad$/i.test(file.path)) || files.some((file) => !file.path.includes("/"))) {
    return [...files];
  }
  const firstPrefix = `${files[0].path.split("/")[0]}/`;
  if (!files.every((file) => file.path.startsWith(firstPrefix))) return [...files];
  return files.map((file) => ({ path: file.path.slice(firstPrefix.length), bytes: file.bytes }));
}

function stripScadComments(source: string): string {
  return source.replaceAll(/\/\*[\s\S]*?\*\//g, "").replaceAll(/\/\/.*$/gm, "");
}

export function detectReferencedLibraries(files: readonly VirtualFile[]): Set<LibraryName> {
  const decoder = new TextDecoder();
  const needed = new Set<LibraryName>();
  const includeRe = /(?:^|[\s;])(?:include|use)\s*<\s*([^/>\s]+)\//gm;
  for (const file of files) {
    if (!/\.scad$/i.test(file.path)) continue;
    const clean = stripScadComments(decoder.decode(file.bytes));
    for (const match of clean.matchAll(includeRe)) {
      const candidate = match[1] as LibraryName;
      if ((KNOWN_LIBRARIES as readonly string[]).includes(candidate)) needed.add(candidate);
    }
  }
  return needed;
}

/**
 * Resolves intra-project `include`/`use` and `import()`/`surface()` edges so only
 * top-level unreferenced `.scad` files (in-degree 0) compile into printable STLs,
 * while helper `.stl`/`.dxf`/`.svg` assets referenced by `.scad` are not duplicated.
 */
export function analyzeScadProjectGraph(files: readonly VirtualFile[]): {
  entrypoints: string[];
  referencedAssets: Set<string>;
} {
  const decoder = new TextDecoder();
  const knownPaths = new Map<string, string>();
  const basenameMap = new Map<string, string[]>();

  for (const file of files) {
    knownPaths.set(file.path.toLowerCase(), file.path);
    const base = file.path.split("/").at(-1)!.toLowerCase();
    const list = basenameMap.get(base);
    if (list) list.push(file.path);
    else basenameMap.set(base, [file.path]);
  }

  const scadFiles = files.filter((file) => /\.scad$/i.test(file.path));
  const inDegree = new Map<string, number>(scadFiles.map((file) => [file.path, 0]));
  const referencedAssets = new Set<string>();

  const includeRe = /(?:^|[\s;])(?:include|use)\s*<\s*([^>]+?)\s*>/gm;
  const assetRe = /\b(?:import|surface)\s*\(\s*(?:file\s*=\s*)?"([^"]+)"/gm;

  const resolveWorkspaceTarget = (fromPath: string, rawTarget: string): string | undefined => {
    const resolved = resolveRelativePath(fromPath, rawTarget).toLowerCase();
    const exact = knownPaths.get(resolved);
    if (exact) return exact;
    const base = rawTarget.replaceAll("\\", "/").split("/").at(-1)!.toLowerCase();
    const byName = basenameMap.get(base);
    return byName?.length === 1 ? byName[0] : undefined;
  };

  for (const scad of scadFiles) {
    const clean = stripScadComments(decoder.decode(scad.bytes));
    for (const match of clean.matchAll(includeRe)) {
      const target = resolveWorkspaceTarget(scad.path, match[1]);
      if (target && target !== scad.path && inDegree.has(target)) {
        inDegree.set(target, (inDegree.get(target) ?? 0) + 1);
      }
    }
    for (const match of clean.matchAll(assetRe)) {
      const target = resolveWorkspaceTarget(scad.path, match[1]);
      if (target) referencedAssets.add(target);
    }
  }

  let entrypoints = [...inDegree.entries()].filter(([, degree]) => degree === 0).map(([path]) => path);
  if (entrypoints.length === 0 && scadFiles.length > 0) {
    const fallback = [...scadFiles].sort((left, right) => {
      const leftMain = /^(?:main|index)\.scad$/i.test(left.path.split("/").at(-1)!) ? 0 : 1;
      const rightMain = /^(?:main|index)\.scad$/i.test(right.path.split("/").at(-1)!) ? 0 : 1;
      if (leftMain !== rightMain) return leftMain - rightMain;
      return left.path.split("/").length - right.path.split("/").length;
    });
    entrypoints = [fallback[0].path];
  }

  return { entrypoints, referencedAssets };
}
