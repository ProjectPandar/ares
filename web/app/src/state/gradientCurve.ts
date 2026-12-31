/** `FilamentMixer.cpp:232-399`: gradient-curve anchors and Fritsch-Carlson PCHIP sampling. */

export interface GradientAnchor {
  x: number;
  y: number;
  mIn: number;
  mOut: number;
}

const MIN_RATIO = 0.1;
const MAX_RATIO = 0.9;

function parseTangent(token: string | undefined): number {
  if (!token || token.trim().toLowerCase() === "nan") return Number.NaN;
  const value = Number.parseFloat(token);
  return Number.isFinite(value) ? value : Number.NaN;
}

/** `parse_gradient_curve` (`FilamentMixer.cpp:269-329`). */
export function parseGradientCurve(text: string): GradientAnchor[] {
  if (!text) return [];
  const points: GradientAnchor[] = [];
  for (const segment of text.split("|")) {
    if (!segment) continue;
    const fields = segment.split(",");
    if (fields.length !== 2 && fields.length !== 4) continue;
    const x = Number.parseFloat(fields[0]!);
    const y = Number.parseFloat(fields[1]!);
    if (!Number.isFinite(x) || !Number.isFinite(y)) continue;
    points.push({
      x: Math.max(0, Math.min(1, x)),
      y: Math.max(MIN_RATIO, Math.min(MAX_RATIO, y)),
      mIn: fields.length === 4 ? parseTangent(fields[2]) : Number.NaN,
      mOut: fields.length === 4 ? parseTangent(fields[3]) : Number.NaN,
    });
  }
  if (points.length < 2) return [];
  points.sort((a, b) => a.x - b.x);
  return points;
}

/** `compute_pchip_default_tangents` (`FilamentMixer.cpp:232-267`). */
function defaultTangents(points: readonly GradientAnchor[]): number[] {
  const n = points.length;
  const m = new Array<number>(n).fill(0);
  if (n < 2) return m;
  const d = new Array<number>(n - 1).fill(0);
  for (let i = 0; i + 1 < n; i++) {
    const h = Math.max(1e-12, points[i + 1]!.x - points[i]!.x);
    d[i] = (points[i + 1]!.y - points[i]!.y) / h;
  }
  m[0] = d[0];
  m[n - 1] = d[n - 2];
  for (let i = 1; i + 1 < n; i++) m[i] = 0.5 * (d[i - 1]! + d[i]!);
  for (let i = 0; i + 1 < n; i++) {
    if (d[i] === 0) {
      m[i] = 0;
      m[i + 1] = 0;
      continue;
    }
    const a = m[i]! / d[i]!;
    const b = m[i + 1]! / d[i]!;
    const s = a * a + b * b;
    if (s > 9) {
      const tau = 3 / Math.sqrt(s);
      m[i] = tau * a * d[i]!;
      m[i + 1] = tau * b * d[i]!;
    }
  }
  return m;
}

/** `sample_gradient_curve` (`FilamentMixer.cpp:357-398`). */
export function sampleGradientCurve(points: readonly GradientAnchor[], t: number): number {
  if (points.length < 2) return 0.5;
  if (t <= points[0]!.x) return points[0]!.y;
  const last = points[points.length - 1]!;
  if (t >= last.x) return last.y;
  const m = defaultTangents(points);
  for (let i = 1; i < points.length; i++) {
    const x0 = points[i - 1]!.x;
    const x1 = points[i]!.x;
    if (t > x1) continue;
    const y0 = points[i - 1]!.y;
    const y1 = points[i]!.y;
    const h = Math.max(1e-12, x1 - x0);
    const left = Number.isFinite(points[i - 1]!.mOut) ? points[i - 1]!.mOut : m[i - 1]!;
    const right = Number.isFinite(points[i]!.mIn) ? points[i]!.mIn : m[i]!;
    const u = (t - x0) / h;
    const u2 = u * u;
    const u3 = u2 * u;
    const y =
      (2 * u3 - 3 * u2 + 1) * y0 + (u3 - 2 * u2 + u) * h * left + (-2 * u3 + 3 * u2) * y1 + (u3 - u2) * h * right;
    return Math.max(MIN_RATIO, Math.min(MAX_RATIO, y));
  }
  return last.y;
}

export function mixedGradientCurve(values: Record<string, unknown>, slot: number): GradientAnchor[] {
  const slotText = (value: unknown) => {
    if (Array.isArray(value)) return value[slot] === undefined ? "" : String(value[slot]);
    return slot === 0 && value !== undefined && value !== null ? String(value) : "";
  };
  const custom = parseGradientCurve(slotText(values.filament_mixed_gradient_curve));
  if (custom.length >= 2) return custom;
  let start = MIN_RATIO;
  let end = MAX_RATIO;
  const range = slotText(values.filament_mixed_gradient_range).split(",").map(Number);
  if (range.length === 2 && range.every((v) => v > 0 && v < 1)) {
    start = range[0]!;
    end = range[1]!;
  }
  return [
    { x: 0, y: start, mIn: Number.NaN, mOut: Number.NaN },
    { x: 1, y: end, mIn: Number.NaN, mOut: Number.NaN },
  ];
}
