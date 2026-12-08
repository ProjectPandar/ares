import { unzipSync } from "fflate";
import { createOpenSCAD, type EmscriptenFS } from "openscad-wasm";
import { detectReferencedLibraries, KNOWN_LIBRARIES, type LibraryName, type VirtualFile } from "./scadGraph";

export interface ScadBatchRequest {
  id: number;
  baseUrl: string;
  files: VirtualFile[];
  entrypoints: string[];
}

export interface CompiledStl {
  name: string;
  buffer: ArrayBuffer;
}

export type ScadWorkerResponse =
  { id: number; ok: true; compiled: CompiledStl[] } | { id: number; ok: false; error: string };

const libraryCache = new Map<string, Record<string, Uint8Array>>();

async function loadArchive(baseUrl: string, name: string): Promise<Record<string, Uint8Array> | null> {
  const cached = libraryCache.get(name);
  if (cached) return cached;
  const response = await fetch(`${baseUrl}openscad/libraries/${name}.zip`);
  if (!response.ok) return null;
  const unpacked = unzipSync(new Uint8Array(await response.arrayBuffer()));
  libraryCache.set(name, unpacked);
  return unpacked;
}

function detectMissingLibraries(stderr: string, mounted: ReadonlySet<LibraryName>): LibraryName[] {
  const missing: LibraryName[] = [];
  for (const lib of KNOWN_LIBRARIES) {
    if (
      !mounted.has(lib) &&
      (stderr.includes(`'${lib}/`) || stderr.includes(`"${lib}/`) || stderr.includes(`<${lib}/`))
    ) {
      missing.push(lib);
    }
  }
  return missing;
}

function ensureDir(fs: EmscriptenFS, path: string) {
  try {
    fs.mkdir(path);
  } catch {
    // Directory already exists in MEMFS.
  }
}

function writeFsFile(fs: EmscriptenFS, fullPath: string, data: Uint8Array) {
  const segments = fullPath.split("/").filter(Boolean);
  let current = "";
  for (let index = 0; index < segments.length - 1; index += 1) {
    current += `/${segments[index]}`;
    ensureDir(fs, current);
  }
  fs.writeFile(fullPath, data);
}

async function compileEntry(
  baseUrl: string,
  files: readonly VirtualFile[],
  entryPath: string,
  libraries: Set<LibraryName>,
): Promise<Uint8Array> {
  const stderrLines: string[] = [];
  const wrapper = await createOpenSCAD({
    noInitialRun: true,
    printErr: (line) => stderrLines.push(line),
  });
  const instance = wrapper.getInstance();
  if (instance.ENV) instance.ENV.OPENSCADPATH = "/libraries";

  const { FS } = instance;
  for (const dir of ["/libraries", "/work", "/locale", "/fonts"]) ensureDir(FS, dir);

  for (const lib of libraries) {
    const archive = await loadArchive(baseUrl, lib);
    if (!archive) continue;
    for (const [rel, bytes] of Object.entries(archive)) {
      if (!rel.endsWith("/")) writeFsFile(FS, `/libraries/${lib}/${rel}`, bytes);
    }
  }

  for (const file of files) {
    writeFsFile(FS, `/work/${file.path.replace(/^\/+/, "")}`, file.bytes);
  }

  FS.chdir("/");
  const inputPath = `/work/${entryPath.replace(/^\/+/, "")}`;
  const outputPath = "/output.stl";

  let exitCode: number;
  try {
    exitCode = instance.callMain([inputPath, "--export-format=binstl", "-o", outputPath]);
  } catch (error) {
    const detail =
      typeof error === "number" && instance.formatException ? instance.formatException(error) : String(error);
    throw new Error(`OpenSCAD failed on ${entryPath}: ${detail}\n${stderrLines.join("\n")}`, { cause: error });
  }

  const stderrText = stderrLines.join("\n");
  const missing = detectMissingLibraries(stderrText, libraries);
  if (missing.length > 0) {
    for (const lib of missing) libraries.add(lib);
    return compileEntry(baseUrl, files, entryPath, libraries);
  }

  // OpenSCAD CLI can return 0 on empty geometry or missing top-level root; verify output exists and is non-empty.
  if (exitCode !== 0 || /ERROR:/m.test(stderrText)) {
    throw new Error(stderrText || `OpenSCAD exited with status ${exitCode} on ${entryPath}`);
  }

  const bytes = FS.readFile(outputPath, { encoding: "binary" });
  if (bytes.byteLength <= 84) {
    throw new Error(stderrText || `OpenSCAD produced an empty mesh for ${entryPath}`);
  }
  return bytes;
}

addEventListener("message", async (event: MessageEvent<ScadBatchRequest>) => {
  const { id, baseUrl, files, entrypoints } = event.data;
  try {
    const libraries = detectReferencedLibraries(files);
    const compiled: CompiledStl[] = [];
    const transfers: ArrayBuffer[] = [];

    for (const entry of entrypoints) {
      const stl = await compileEntry(baseUrl, files, entry, libraries);
      const buffer = stl.buffer.slice(stl.byteOffset, stl.byteOffset + stl.byteLength) as ArrayBuffer;
      const stem =
        entry
          .split("/")
          .at(-1)!
          .replace(/\.scad$/i, "") || "model";
      compiled.push({ name: `${stem}.stl`, buffer });
      transfers.push(buffer);
    }

    const reply: ScadWorkerResponse = { id, ok: true, compiled };
    postMessage(reply, { transfer: transfers });
  } catch (error) {
    const reply: ScadWorkerResponse = { id, ok: false, error: (error as Error).message };
    postMessage(reply);
  }
});
