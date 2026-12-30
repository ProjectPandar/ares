/** Project name stem used for downloaded project, G-code and OBJ names (`Plater::get_export_file`). */
export function projectStem(name: string | undefined, fallback: string): string {
  const stem = name?.replace(/\.(3mf|stl|step|stp)$/i, "").replace(/[/\\\0]/g, "_");
  return stem || fallback;
}
