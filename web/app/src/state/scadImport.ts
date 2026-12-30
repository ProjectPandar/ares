import { unzipSync } from "fflate";
import { analyzeScadProjectGraph, normalizePosixPath, stripSingleCommonRoot, type VirtualFile } from "./scadGraph";
import type { CompiledStl, ScadBatchRequest, ScadWorkerResponse } from "./scadWorker";

export interface PathFile {
  path: string;
  file: File;
}

let worker: Worker | null = null;
let nextJobId = 0;
const pendingJobs = new Map<number, { resolve: (value: CompiledStl[]) => void; reject: (reason: Error) => void }>();

function getScadWorker(): Worker {
  if (!worker) {
    worker = new Worker(new URL("./scadWorker.ts", import.meta.url), { type: "module" });
    worker.addEventListener("message", (event: MessageEvent<ScadWorkerResponse>) => {
      const job = pendingJobs.get(event.data.id);
      if (!job) return;
      pendingJobs.delete(event.data.id);
      if (event.data.ok) job.resolve(event.data.compiled);
      else job.reject(new Error(event.data.error));
    });
    worker.addEventListener("error", (event: ErrorEvent) => {
      const error = new Error(event.message || "OpenSCAD worker failed");
      for (const job of pendingJobs.values()) job.reject(error);
      pendingJobs.clear();
      worker?.terminate();
      worker = null;
    });
  }
  return worker;
}

/**
 * Expands multi-file / folder / `.zip` OpenSCAD inputs, compiles top-level `.scad` entrypoints
 * in the lazy OpenSCAD Worker, and preserves any unreferenced standalone model files.
 */
export async function resolveScadProjectInputs(inputs: readonly PathFile[]): Promise<File[]> {
  const virtualFiles: VirtualFile[] = [];
  const originalByPath = new Map<string, File>();

  for (const { path, file } of inputs) {
    const cleanPath = normalizePosixPath(path || file.webkitRelativePath || file.name);
    const bytes = new Uint8Array(await file.arrayBuffer());
    if (/\.zip$/i.test(cleanPath)) {
      const archive = unzipSync(bytes);
      for (const [entryPath, entryBytes] of Object.entries(archive)) {
        if (entryPath.endsWith("/") || entryPath.includes("__MACOSX/")) continue;
        const normalized = normalizePosixPath(entryPath);
        if (normalized) virtualFiles.push({ path: normalized, bytes: entryBytes });
      }
    } else {
      virtualFiles.push({ path: cleanPath, bytes });
      originalByPath.set(cleanPath, file);
    }
  }

  const normalizedFiles = stripSingleCommonRoot(virtualFiles);
  if (!normalizedFiles.some((file) => /\.scad$/i.test(file.path))) {
    if (inputs.some(({ path }) => /\.zip$/i.test(path))) {
      const extractedModels = normalizedFiles
        .filter((file) => /\.(stl|3mf|step|stp|oltp|obj|amf|drc)$/i.test(file.path))
        .map((file) => new File([file.bytes as Uint8Array<ArrayBuffer>], file.path.split("/").at(-1)!));
      if (extractedModels.length > 0) return extractedModels;
      throw new Error("Archive contains no OpenSCAD (.scad), 3MF, STL, STEP, OBJ, AMF, DRC, or OLTP files");
    }
    return inputs.map((item) => item.file);
  }

  const { entrypoints, referencedAssets } = analyzeScadProjectGraph(normalizedFiles);
  const baseUrl = new URL(import.meta.env.BASE_URL, window.location.href).href;
  const id = ++nextJobId;

  const compiled = await new Promise<CompiledStl[]>((resolve, reject) => {
    pendingJobs.set(id, { resolve, reject });
    const request: ScadBatchRequest = { id, baseUrl, files: normalizedFiles, entrypoints };
    getScadWorker().postMessage(request);
  });

  const resolved: File[] = compiled.map(({ name, buffer }) => new File([buffer], name, { type: "model/stl" }));

  for (const file of normalizedFiles) {
    if (
      !/\.scad$/i.test(file.path) &&
      /\.(stl|3mf|step|stp|oltp|obj|amf|drc)$/i.test(file.path) &&
      !referencedAssets.has(file.path)
    ) {
      const original = originalByPath.get(file.path);
      resolved.push(original ?? new File([file.bytes as Uint8Array<ArrayBuffer>], file.path.split("/").at(-1)!));
    }
  }

  return resolved;
}
