import type { RequestBody } from "./protocol.js";

export type Call = (body: RequestBody) => Promise<unknown>;

/** `SavePresetDialog.cpp:202-293` name validation result. */
export interface PresetNameCheck {
  status: "valid" | "warning" | "invalid";
  message: string;
  overwrite: boolean;
  project_embedded: boolean;
}

export interface PresetSaveOptions {
  overwrite?: boolean;
  detach?: boolean;
  save_to_project?: boolean;
  active_printer?: string;
}
