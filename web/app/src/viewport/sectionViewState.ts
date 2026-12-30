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
