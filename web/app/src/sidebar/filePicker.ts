export const MODEL_FILE_ACCEPT = ".stl,.oltp,.obj,.amf,.drc,.3mf,.step,.stp,.scad,.zip";

/** Opens the browser's file picker; the callback receives the chosen files once. */
export function chooseFiles(accept: string, multiple: boolean, onFiles: (files: File[]) => void) {
  const input = document.createElement("input");
  input.type = "file";
  input.accept = accept;
  input.multiple = multiple;
  input.onchange = () => {
    const files = [...(input.files ?? [])];
    if (files.length) onFiles(files);
  };
  input.click();
}
