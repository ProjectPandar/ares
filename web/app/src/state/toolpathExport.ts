import { projectStem } from "./fileNames";
import { downloadBlob } from "./gcodeExport";
import { slicer } from "./slicer";
import { useApp } from "./store";

/** Proposed native name for `Plater::get_export_file(FT_OBJ)` (`cube.obj`). */
export function toolpathsObjName(): string {
  const file = useApp.getState().file;
  return `${projectStem(file?.name, "Untitled")}.obj`;
}

/** `GCodeViewer::can_export_toolpaths` over the engine's current visible range. */
export function canExportToolpaths(): Promise<boolean> {
  return slicer.canExportToolpaths();
}

/**
 * File > Export toolpaths as OBJ (`Plater::export_toolpaths_to_obj`,
 * `Plater.cpp:20845-20859`): the proposal is `<project>.obj`; the browser
 * downloads the `.obj` and `.mtl` as one `<project>.obj.zip`.
 */
export async function exportToolpathsObj() {
  const { file, slice } = useApp.getState();
  if (!file || slice.status !== "done" || !slice.toolpaths) return;
  const name = toolpathsObjName();
  useApp.setState({ exportError: undefined });
  const chunks: Uint8Array<ArrayBuffer>[] = [];
  try {
    const result = await slicer.exportToolpathsObj(name, (chunk) => chunks.push(chunk));
    if (result.names.length === 0 || result.size === 0) throw new Error("No toolpaths in the preview.");
    if (useApp.getState().file !== file) return;
    const blob = new Blob(chunks, { type: "application/zip" });
    chunks.length = 0;
    downloadBlob(blob, `${name}.zip`);
  } catch (error) {
    if (useApp.getState().file === file) useApp.setState({ exportError: (error as Error).message });
  }
}
