import type { GeometryQuestion, ModelFileDecisions, ModelFileInfo } from "@ares-slicer/wasm";
import { askModelFileQuestion } from "./modelFilePrompt";
import { askModelFilePrompt } from "./modelPrompt";

export const ZERO_VOLUME_TITLE = "The volume of the object is zero";
export const ZERO_VOLUME_MESSAGE = "Objects with zero volume removed";
export const UNIT_TITLE = "Object too small";
export const UNIT_MESSAGE = (name: string) =>
  `The object from file ${name} is too small, and may be in meters or inches.\nDo you want to scale to millimeters?`;
export const MULTIPART_TITLE = "Multi-part object detected";
export const MULTIPART_MESSAGE =
  "This file contains several objects positioned at multiple heights.\nInstead of considering them as multiple objects, should the file be loaded as a single object with multiple parts?\n";
export const MULTI_FILE_TITLE = "An object with multiple parts was detected";
export const MULTI_FILE_MESSAGE = "Load these files as a single object with multiple parts?";
export const TOO_LARGE_TITLE = "Object too large";
export const TOO_LARGE_MESSAGE =
  "Your object appears to be too large, do you want to scale it down to fit the print bed automatically?";

/** Per-file questions in `Plater::priv::load_files` order (`Plater.cpp:9928-9983`). */
export async function askFileDecisions(name: string, info: ModelFileInfo): Promise<ModelFileDecisions> {
  const decisions: ModelFileDecisions = { mergeMultipart: false };
  if (info.zeroVolumeRemoved > 0) {
    await askModelFilePrompt("zeroVolume", ZERO_VOLUME_TITLE, ZERO_VOLUME_MESSAGE);
  }
  if (info.unitHint && !info.useInches) {
    if (await askModelFilePrompt("unit", UNIT_TITLE, UNIT_MESSAGE(name))) decisions.unitScale = info.unitHint;
  }
  if (info.multipart) {
    if (await askModelFilePrompt("multipart", MULTIPART_TITLE, MULTIPART_MESSAGE)) decisions.mergeMultipart = true;
  }
  return decisions;
}

/** The multi-file question after all files were read; closing it means separate objects with Auto-Drop as shown. */
export function askMultiFileQuestion() {
  return askModelFileQuestion(MULTI_FILE_TITLE, MULTI_FILE_MESSAGE, true);
}

export async function answerTooLarge(questions: readonly GeometryQuestion[]): Promise<boolean[]> {
  const answers: boolean[] = [];
  for (const question of questions) {
    if (question.scaleMesh) {
      await askModelFilePrompt("tooLargeMesh", TOO_LARGE_TITLE, TOO_LARGE_MESSAGE);
      answers.push(true);
    } else {
      answers.push(await askModelFilePrompt("tooLarge", TOO_LARGE_TITLE, TOO_LARGE_MESSAGE));
    }
  }
  return answers;
}
