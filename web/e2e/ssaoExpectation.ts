/** Independent reproduction of `ssao.fs` on the step-part boxes and the app camera. */
export type SsaoCamera = { position: number[]; target: number[]; up: number[]; zoom: number };
type Vec3 = [number, number, number];
type Box = { min: Vec3; max: Vec3 };

const FOV = 35;
const NEAR = 0.5;
const FAR = 20000;
const STEP_BOXES: Box[] = [
  { min: [100, 105, 0], max: [120, 115, 5] },
  { min: [105, 105, 5], max: [115, 115, 10] },
];

const sub = (a: number[], b: number[]) => a.map((v, i) => v - b[i]);
const dot = (a: number[], b: number[]) => a.reduce((s, v, i) => s + v * b[i], 0);
const cross = (a: number[], b: number[]): Vec3 => [
  a[1] * b[2] - a[2] * b[1],
  a[2] * b[0] - a[0] * b[2],
  a[0] * b[1] - a[1] * b[0],
];
const norm = (a: number[]) => {
  const l = Math.hypot(...a);
  return a.map((v) => v / l);
};

function rayBox(origin: number[], dir: number[], box: Box): number | null {
  let tmin = 0;
  let tmax = Infinity;
  for (let axis = 0; axis < 3; axis++) {
    const lo = (box.min[axis] - origin[axis]) / dir[axis];
    const hi = (box.max[axis] - origin[axis]) / dir[axis];
    tmin = Math.max(tmin, Math.min(lo, hi));
    tmax = Math.min(tmax, Math.max(lo, hi));
  }
  return tmax >= tmin && tmin > 0 ? tmin : null;
}

export function ssaoFactor(camera: SsaoCamera, width: number, height: number, pixelX: number, pixelY: number) {
  const eye = camera.position;
  const z = norm(sub(eye, camera.target));
  const x = norm(cross(camera.up, z));
  const y = cross(z, x);
  const tan = Math.tan((FOV * Math.PI) / 360);
  const aspect = width / height;
  const sx = camera.zoom / (aspect * tan);
  const sy = camera.zoom / tan;
  const m22 = -(FAR + NEAR) / (FAR - NEAR);
  const m23 = (-2 * FAR * NEAR) / (FAR - NEAR);
  const worldDir = (ndcX: number, ndcY: number) => {
    const dx = (ndcX * tan * aspect) / camera.zoom;
    const dy = (ndcY * tan) / camera.zoom;
    return norm([-z[0] + x[0] * dx + y[0] * dy, -z[1] + x[1] * dx + y[1] * dy, -z[2] + x[2] * dx + y[2] * dy]);
  };
  const depthAt = (glX: number, glY: number) => {
    const cx = Math.min(Math.max(glX, 0), width - 1);
    const cy = Math.min(Math.max(glY, 0), height - 1);
    const ndcX = ((cx + 0.5) / width) * 2 - 1;
    const ndcY = ((cy + 0.5) / height) * 2 - 1;
    const dir = worldDir(ndcX, ndcY);
    let best: number | null = null;
    for (const box of STEP_BOXES) {
      const t = rayBox(eye, dir, box);
      if (t !== null && (best === null || t < best)) best = t;
    }
    if (best === null) return 1;
    const hit = eye.map((value, index) => value + dir[index] * best!);
    const v = sub(hit, eye);
    const viewZ = dot(v, z);
    const ndcZ = -m22 - m23 / viewZ;
    return ndcZ * 0.5 + 0.5;
  };
  const viewPos = (glX: number, glY: number): Vec3 => {
    const cx = Math.min(Math.max(glX, 0), width - 1);
    const cy = Math.min(Math.max(glY, 0), height - 1);
    const d = depthAt(cx, cy);
    const ndcX = ((cx + 0.5) / width) * 2 - 1;
    const ndcY = ((cy + 0.5) / height) * 2 - 1;
    const ndcZ = d * 2 - 1;
    const viewZ = m23 / (-m22 - ndcZ);
    return [(ndcX * -viewZ) / sx, (ndcY * -viewZ) / sy, viewZ];
  };
  const glX = pixelX;
  const glY = height - 1 - pixelY;
  if (depthAt(glX, glY) >= 0.9999) return { factor: 1, up: 0, normal: [0, 0, 1] as Vec3 };
  const center = viewPos(glX, glY);
  const px = viewPos(glX + 1, glY);
  const py = viewPos(glX, glY + 1);
  const n = cross(sub(px, center), sub(py, center));
  const nl = Math.hypot(...n);
  const normal = (nl > 1e-8 ? n.map((v) => v / nl) : [0, 0, 1]) as Vec3;
  const upView = norm([x[2], y[2], z[2]]);
  const up = Math.min(Math.max(dot(normal, upView), 0), 1);
  const radius = Math.trunc(2 + 2 * Math.min(Math.max(-center[2] / FAR, 0), 1));
  const offsets = [
    [1, 0],
    [-1, 0],
    [0, 1],
    [0, -1],
    [1, 1],
    [-1, 1],
    [1, -1],
    [-1, -1],
    [2, 0],
    [-2, 0],
    [0, 2],
    [0, -2],
  ];
  let occlusion = 0;
  const contributions: number[] = [];
  for (const [ox, oy] of offsets) {
    const delta = sub(viewPos(glX + ox * radius, glY + oy * radius), center);
    const dist = Math.hypot(...delta);
    const rise = dist > 1e-6 ? dot(delta, normal) / dist : 0;
    let contribution = 0;
    if (rise > 0.08) {
      contribution = Math.min(Math.max((rise - 0.08) / (0.6 - 0.08), 0), 1) ** 2;
    }
    contributions.push(Number(rise.toFixed(3)));
    occlusion += contribution;
  }
  const aoFactor = 1 - (occlusion / 12) * 0.6;
  const aoMin = 0.45 + (0.7 - 0.45) * up;
  return {
    factor: Math.min(Math.max(aoFactor, aoMin), 1),
    up,
    normal,
    radius,
    depth: depthAt(glX, glY),
    centerZ: center[2],
    contributions,
  };
}
