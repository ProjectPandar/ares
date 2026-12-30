/** Project name stem used for downloaded project, G-code and OBJ names (`Plater::get_export_file`). */
export function projectStem(name: string | null | undefined, fallback: string): string {
  const stem = name?.replace(/\.(3mf|stl|step|stp|scad|zip|obj|amf|drc|oltp)$/i, "").replace(/[/\\\0]/g, "_");
  return stem || fallback;
}
