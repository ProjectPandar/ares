/** SVG emboss volume settings stored on a 3MF shape (`GLGizmoSVG.cpp`). */
export type SvgVolumeType = "ModelPart" | "NegativeVolume" | "ParameterModifier";
export type SvgMirrorAxis = "X" | "Y";

export interface SvgVolumeSettings {
  depth: number;
  width: number;
  height: number;
  scaleX: number;
  scaleY: number;
  path: string;
  pathIn3mf: string;
  warnings: string[];
  shapePoints: number;
  fromSurface: number | null;
}

export interface SvgVolumeUpdate {
  depth: number;
  width?: number | null;
  height?: number | null;
}
