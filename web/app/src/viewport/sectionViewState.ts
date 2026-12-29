import { create } from "zustand";

type Vec3 = [number, number, number];

export interface SectionPlaneData {
  normal: Vec3;
  offset: number;
}

interface SectionViewState {
  ratio: number;
  lastRatio: number;
  normal: Vec3 | null;
  panelOpen: boolean;
}

export const useSectionView = create<SectionViewState>(() => ({
  ratio: 0,
  lastRatio: 0,
  normal: null,
  panelOpen: false,
}));

export function setSectionPanelOpen(open: boolean) {
  useSectionView.setState({ panelOpen: open });
}

export function setSectionNormal(normal: Vec3) {
  useSectionView.setState({ normal });
}

export function setSectionRatio(ratio: number) {
  const next = Math.max(0, Math.min(1, ratio));
  const current = useSectionView.getState();
  if (next === current.ratio) return;
  useSectionView.setState({
    ratio: next,
    lastRatio: next === 0 ? current.ratio : current.lastRatio,
  });
}

export function toggleSectionView() {
  const current = useSectionView.getState();
  setSectionRatio(current.ratio !== 0 ? 0 : current.lastRatio > 0 ? current.lastRatio : 0.5);
}

export function alignSectionView(forward: Vec3) {
  const length = Math.hypot(forward[0], forward[1], forward[2]) || 1;
  useSectionView.setState({ normal: [-forward[0] / length, -forward[1] / length, -forward[2] / length] });
}

/** ClippingPlane from GLCanvas3D::_get_section_view_plane: normal is the camera-facing side. */
export function sectionPlaneFor(
  normal: Vec3,
  ratio: number,
  bounds: { center: Vec3; radius: number },
): SectionPlaneData {
  const offset =
    normal[0] * bounds.center[0] +
    normal[1] * bounds.center[1] +
    normal[2] * bounds.center[2] +
    bounds.radius -
    2 * bounds.radius * ratio;
  return { normal, offset };
}

/** The kept side of the section plane: ClippingPlane::distance >= 0. */
export function sectionPointVisible(plane: SectionPlaneData | null, point: readonly [number, number, number]) {
  if (!plane) return true;
  return plane.normal[0] * point[0] + plane.normal[1] * point[1] + plane.normal[2] * point[2] <= plane.offset + 1e-6;
}

/** Column-major 4x4 multiply: a * b. */
export function multiplyMatrix(a: readonly number[], b: readonly number[]): number[] {
  const out = new Array<number>(16).fill(0);
  for (let column = 0; column < 4; column++) {
    for (let row = 0; row < 4; row++) {
      let sum = 0;
      for (let k = 0; k < 4; k++) sum += a[k * 4 + row] * b[column * 4 + k];
      out[column * 4 + row] = sum;
    }
  }
  return out;
}

/** The local normal of the world plane `normal · x = offset` under column-major affine `matrix`. */
export function localPlaneNormal(normal: Vec3, matrix: readonly number[]): Vec3 {
  const c0 = [matrix[0], matrix[1], matrix[2]];
  const c1 = [matrix[4], matrix[5], matrix[6]];
  const c2 = [matrix[8], matrix[9], matrix[10]];
  const cross = (a: number[], b: number[]) => [
    a[1] * b[2] - a[2] * b[1],
    a[2] * b[0] - a[0] * b[2],
    a[0] * b[1] - a[1] * b[0],
  ];
  const x = cross(c1, c2);
  const y = cross(c2, c0);
  const z = cross(c0, c1);
  const det = x[0] * c0[0] + x[1] * c0[1] + x[2] * c0[2];
  if (Math.abs(det) < 1e-12) return normal;
  const dot = (a: number[]) => a[0] * normal[0] + a[1] * normal[1] + a[2] * normal[2];
  return [dot(x) / det, dot(y) / det, dot(z) / det];
}
