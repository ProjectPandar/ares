/** A selected bed file: a vendor model file or a custom option value. */
export type BedFile = { kind: "vendor"; vendor: string; file: string } | { kind: "custom"; value: string };

/** Selected printer bed assets (`Bed3D::detect_type`, `Plater::set_bed_shape`). */
export type BedPart = { x: number; y: number; w: number; h: number; file: string };

export type BedAssets = {
  model: BedFile | null;
  texture: BedFile | null;
  bedTypeLogo: boolean;
  caliLines: boolean;
  parts: BedPart[];
};
