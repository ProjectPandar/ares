/** Opening a `.gcode` file for preview (`Plater::load_gcode`, `Plater.cpp:18215-18390`). */
import { newProject } from "./actions";
import { setSliceResult } from "./gcodeExport";
import { confirmUnsavedProject } from "./projectClose";
import { slicer } from "./slicer";
import { useApp } from "./store";

export async function openGcodeFile(file: File) {
  if (useApp.getState().previewOnly?.file === file.name) return;
  if (!(await confirmUnsavedProject())) return;
  await newProject();
  useApp.setState({
    loadingFile: true,
    loadError: undefined,
    loadWarning: undefined,
  });
  try {
    const bytes = new Uint8Array(await file.arrayBuffer());
    const result = await slicer.openGcode(bytes, file.name);
    setSliceResult(result, 0);
    useApp.setState({
      loadingFile: false,
      previewOnly: { file: file.name },
      slice: { ...result, status: "done", elapsedMs: 0 },
    });
    if (window.location.hash !== "#/preview") window.location.hash = "#/preview";
  } catch (error) {
    useApp.setState({
      loadingFile: false,
      loadError: (error as Error).message,
    });
  }
}
