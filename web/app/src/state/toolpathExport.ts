import { download } from "./gcodeExport";
import { slicer } from "./slicer";
import { useApp } from "./store";

const stem = (name: string) => name.replace(/\.(3mf|stl|step|stp)$/i, "").replace(/[/\\\0]/g, "_") || "Untitled";

/** Proposed native name for `Plater::get_export_file(FT_OBJ)` (`cube.obj`). */
export function toolpathsObjName(): string {
  const file = useApp.getState().file;
  return `${stem(file?.name ?? "")}.obj`;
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
  try {
    const result = await slicer.exportToolpathsObj(name);
    if (result.bytes.length === 0) return;
    download(result.bytes, `${name}.zip`, "application/zip");
  } catch (error) {
    console.error(error);
  }
}
