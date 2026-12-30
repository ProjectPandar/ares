/** Text emboss style/configuration stored on a 3MF text volume (`TextConfiguration.hpp`). */
export type TextHorizontalAlign = "left" | "center" | "right" | "undefined";
export type TextVerticalAlign = "top" | "center" | "bottom" | "undefined";
export type TextEmbossStyleType = "undefined" | "filePath" | "wxWinFontDescr" | "wxLinFontDescr" | "wxMacFontDescr";

export interface TextFontProp {
  charGap: number | null;
  lineGap: number | null;
  boldness: number | null;
  skew: number | null;
  collectionNumber: number | null;
  perGlyph: boolean;
  align: [TextHorizontalAlign, TextVerticalAlign];
  sizeInMm: number;
  family: string | null;
  faceName: string | null;
  style: string | null;
  weight: string | null;
}

export interface TextEmbossStyle {
  name: string;
  path: string;
  kind: TextEmbossStyleType;
  prop: TextFontProp;
}

export interface TextVolumeSettings {
  text: string;
  style: TextEmbossStyle;
  depth: number;
  fromSurface?: number | null;
}

export type TextVolumeType = "ModelPart" | "NegativeVolume" | "ParameterModifier";

export interface TextFontMetadata {
  faceName: string;
  family: string | null;
  style: string | null;
  weight: string | null;
  bold: boolean;
  italic: boolean;
  collectionCount: number;
}
