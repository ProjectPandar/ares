/** `get_selection_support_normal_z` (`3DScene.cpp:1161-1205`): overhang slope normal z from the support settings. */
function value(process: Record<string, unknown> | null | undefined, key: string): string | number | undefined {
  const raw = process?.[key];
  if (Array.isArray(raw)) return raw[0] as string | number | undefined;
  return raw as string | number | undefined;
}

function absolute(process: Record<string, unknown> | null | undefined, key: string, base: number): number {
  const raw = value(process, key);
  if (raw === undefined) return base;
  const text = String(raw).trim();
  if (text.endsWith("%")) return (Number.parseFloat(text) / 100) * base;
  const number = Number.parseFloat(text);
  return Number.isFinite(number) ? number : base;
}

export function supportNormalZ(process: Record<string, unknown> | null | undefined): number {
  const threshold = Number.parseInt(String(value(process, "support_threshold_angle") ?? "0"), 10);
  let angle: number;
  if (threshold > 0) {
    angle = (Math.min(threshold + 1, 89) * Math.PI) / 180;
  } else if (String(value(process, "support_type") ?? "").startsWith("tree")) {
    angle = (30 * Math.PI) / 180;
  } else {
    const layerHeight = Number.parseFloat(String(value(process, "layer_height") ?? "0.2"));
    const nozzles = process?.nozzle_diameter;
    const diameters = Array.isArray(nozzles) ? nozzles.map(Number) : [Number(nozzles ?? 0.4)];
    const wall = Number.parseInt(String(value(process, "outer_wall_filament_id") ?? "0"), 10);
    const nozzle = diameters[wall > 0 && wall <= diameters.length ? wall - 1 : 0] || diameters[0] || 0.4;
    let width = absolute(process, "outer_wall_line_width", nozzle);
    if (width <= 0) width = absolute(process, "line_width", nozzle);
    if (width <= 0) width = nozzle;
    const overlap = absolute(process, "support_threshold_overlap", width);
    const offset = Math.max(0, width - overlap);
    angle = offset <= 1e-4 ? (89 * Math.PI) / 180 : Math.atan(layerHeight / offset);
  }
  return -Math.cos(Math.min(Math.max(angle, 0), (89 * Math.PI) / 180));
}
