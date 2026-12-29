import type { ModelFileFormat } from "@ares-slicer/wasm";

/** Every openable model/project ending; one accept list for the whole app. */
export const MODEL_FILE_ACCEPT = ".3mf,.stl,.step,.stp,.scad,.zip,.obj,.amf,.drc,.oltp";

const MODEL_FILE_ENDING = /\.(3mf|stl|step|stp|scad|zip|obj|amf|drc|oltp)$/i;
const NAMED_MODEL_FILE = /\.(stl|oltp|obj|amf|drc)$/i;

export const isSupportedModelPath = (name: string) => MODEL_FILE_ENDING.test(name);
export const isNamedModelFile = (name: string) => NAMED_MODEL_FILE.test(name);
export const isStepFile = (name: string) => /\.(step|stp)$/i.test(name);
export const isThreeMfFile = (name: string) => /\.3mf$/i.test(name);

/** Scene `format` word of a named model file (`oltp` reads as `stl`). */
export function modelFileFormatWord(format: ModelFileFormat): "stl" | "obj" | "amf" | "drc" {
  return format === "oltp" ? "stl" : format;
}

/** Saved project and exported G-code stem: the file name without its ending. */
export const modelFileStem = (name: string) => name.replace(MODEL_FILE_ENDING, "");

/** Scene format word of a model file name. */
export function modelFileFormatFromName(name: string): "stl" | "obj" | "amf" | "drc" {
  const lower = name.toLowerCase();
  if (lower.endsWith(".obj")) return "obj";
  if (lower.endsWith(".amf")) return "amf";
  if (lower.endsWith(".drc")) return "drc";
  return "stl";
}
