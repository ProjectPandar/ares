/** Preview-only mode for an opened `.gcode` file (`Plater::m_only_gcode`, `Plater.cpp:18252`). */
import type { AppState } from "./store";

export const PREVIEW_ONLY_IMPORT_MESSAGE = "Unable to add models in preview mode";

export const previewOnlyPrepareQuestion = (file: string) =>
  `${file} will be closed before creating a new model. Do you want to continue?`;

export const previewOnlyTitle = (file: string) => file.replace(/\.gcode$/i, "");

export const previewOnly = (state: Pick<AppState, "previewOnly">) => state.previewOnly !== null;

export const previewOnlyBlocked = (state: Pick<AppState, "previewOnly">) =>
  state.previewOnly === null ? undefined : "Unavailable in preview mode.";
