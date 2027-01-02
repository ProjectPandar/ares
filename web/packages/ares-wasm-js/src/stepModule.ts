import stepGlueSource from "./wasm/ares_step.js?raw";
import type * as StepGlue from "./wasm/ares_step.js";
import type { CadImportOptions } from "./types.js";

type StepWasm = typeof StepGlue;

/** Solid meshes carried from the lazy STEP module to the main engine (ARD-0143). */
export interface StepGeometryData {
  /** JSON array of solid names in solid order. */
  namesJson: string;
  /** Nine numbers per triangle. */
  points: Float64Array;
  /** Triangle count per solid. */
  triangles: Uint32Array;
}

export type StepReadOptions = Partial<Pick<CadImportOptions, "linearDeflection" | "angleDeflection" | "splitCompound">>;

const STEP_HEADER = "ISO-10303-21;";

function errorMessage(error: unknown): string {
  if (error instanceof Error) return error.message;
  if (typeof error === "string") return error;
  return String(error);
}

/** Mirrors `ares_cad::step::looks_like_step`: BOM and leading ASCII whitespace. */
export function isStepInput(input: Uint8Array): boolean {
  let index = input.length >= 3 && input[0] === 0xef && input[1] === 0xbb && input[2] === 0xbf ? 3 : 0;
  while (index < input.length) {
    const byte = input[index];
    if (byte === 0x20 || (byte >= 0x09 && byte <= 0x0d)) index++;
    else break;
  }
  if (index + STEP_HEADER.length > input.length) return false;
  for (let offset = 0; offset < STEP_HEADER.length; offset++) {
    if (input[index + offset] !== STEP_HEADER.charCodeAt(offset)) return false;
  }
  return true;
}

export function isStepFilename(filename: string | undefined): boolean {
  return filename !== undefined && /\.(step|stp)$/i.test(filename);
}

export function parseStepImport(json: string): { filename: string; options: StepReadOptions } {
  let parsed: unknown;
  try {
    parsed = JSON.parse(json);
  } catch (error) {
    throw new Error(`invalid STEP options: ${errorMessage(error)}`, { cause: error });
  }
  if (typeof parsed !== "object" || parsed === null) throw new Error("invalid STEP options: expected object");
  const record = parsed as Record<string, unknown>;
  if (typeof record.filename !== "string") throw new Error("invalid STEP options: missing filename");
  return {
    filename: record.filename,
    options: {
      linearDeflection: typeof record.linearDeflection === "number" ? record.linearDeflection : undefined,
      angleDeflection: typeof record.angleDeflection === "number" ? record.angleDeflection : undefined,
      splitCompound: record.splitCompound === true,
    },
  };
}

async function compileStepModule(url: string | undefined): Promise<WebAssembly.Module> {
  if (url === undefined) throw new Error("missing STEP module URL");
  const response = await fetch(url);
  if (!response.ok) throw new Error(`HTTP ${response.status}`);
  return await WebAssembly.compile(await response.arrayBuffer());
}

/** Keeps the fetched/compiled module, but replaces the glue instance after a trap. */
export class StepModuleLoader {
  #url: string | undefined;
  #compiled: Promise<WebAssembly.Module> | undefined;
  #instance: Promise<StepWasm> | undefined;

  constructor(url: string | undefined) {
    this.#url = url;
  }

  setUrl(url: string | undefined): void {
    if (url === this.#url) return;
    this.#url = url;
    this.#compiled = undefined;
    this.#instance = undefined;
  }

  #compiledModule(): Promise<WebAssembly.Module> {
    if (this.#compiled === undefined) {
      const pending = compileStepModule(this.#url).catch((error) => {
        this.#compiled = undefined;
        throw error;
      });
      this.#compiled = pending;
    }
    return this.#compiled;
  }

  #glue(): Promise<StepWasm> {
    if (this.#instance === undefined) {
      const pending = (async () => {
        const module = await this.#compiledModule();
        const blobUrl = URL.createObjectURL(new Blob([stepGlueSource], { type: "text/javascript" }));
        try {
          const glue = (await import(/* @vite-ignore */ blobUrl)) as StepWasm;
          glue.initSync({ module });
          return glue;
        } finally {
          URL.revokeObjectURL(blobUrl);
        }
      })().catch((error) => {
        this.#instance = undefined;
        throw error;
      });
      this.#instance = pending;
    }
    return this.#instance;
  }

  async call<T>(run: (glue: StepWasm) => T): Promise<T> {
    let glue: StepWasm;
    try {
      glue = await this.#glue();
    } catch (error) {
      throw new Error(`STEP file reader could not be loaded: ${errorMessage(error)}`, { cause: error });
    }
    try {
      return run(glue);
    } catch (error) {
      const rustError = typeof error === "string" || (error instanceof Error && error.name === "Error");
      if (rustError) {
        throw error instanceof Error ? error : new Error(errorMessage(error), { cause: error });
      }
      this.#instance = undefined;
      throw new Error(`STEP reader failed: ${errorMessage(error)}`, { cause: error });
    }
  }
}

export function stepTriangleCount(
  loader: StepModuleLoader,
  input: Uint8Array,
  options: Pick<StepReadOptions, "linearDeflection" | "angleDeflection"> = {},
): Promise<number> {
  return loader.call((glue) => glue.stepTriangleCount(input, options.linearDeflection, options.angleDeflection));
}

export function readStepGeometry(
  loader: StepModuleLoader,
  input: Uint8Array,
  options: StepReadOptions = {},
): Promise<StepGeometryData> {
  return loader.call((glue) => {
    const geometry = glue.readStep(
      input,
      options.linearDeflection,
      options.angleDeflection,
      options.splitCompound === true,
    );
    try {
      const names = Array.from(geometry.names, String);
      return {
        namesJson: JSON.stringify(names),
        points: geometry.takePoints(),
        triangles: geometry.takeTriangleCounts(),
      };
    } finally {
      geometry.free();
    }
  });
}
