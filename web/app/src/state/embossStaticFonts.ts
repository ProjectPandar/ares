import type { TextFontMetadata } from "@ares-slicer/wasm";

/** Font files copied from the OrcaSlicer checkout at build time; loaded lazily when needed. */
export const STATIC_FONTS: readonly { path: string; label: string; metadata: TextFontMetadata }[] = [
  {
    path: "HarmonyOS_Sans_SC_Regular.ttf",
    label: "HarmonyOS Sans SC Regular",
    metadata: {
      faceName: "HarmonyOS Sans SC",
      family: "swiss",
      style: null,
      weight: null,
      bold: false,
      italic: false,
      collectionCount: 1,
    },
  },
  {
    path: "HarmonyOS_Sans_SC_Bold.ttf",
    label: "HarmonyOS Sans SC Bold",
    metadata: {
      faceName: "HarmonyOS Sans SC",
      family: "swiss",
      style: null,
      weight: "bold",
      bold: true,
      italic: false,
      collectionCount: 1,
    },
  },
  {
    path: "NanumGothic-Regular.ttf",
    label: "NanumGothic Regular",
    metadata: {
      faceName: "NanumGothic",
      family: "swiss",
      style: null,
      weight: null,
      bold: false,
      italic: false,
      collectionCount: 1,
    },
  },
  {
    path: "NanumGothic-Bold.ttf",
    label: "NanumGothic Bold",
    metadata: {
      faceName: "NanumGothic",
      family: "swiss",
      style: null,
      weight: "semibold",
      bold: true,
      italic: false,
      collectionCount: 1,
    },
  },
  {
    path: "Sarabun-Medium.ttf",
    label: "Sarabun Medium",
    metadata: {
      faceName: "Sarabun",
      family: "swiss",
      style: null,
      weight: "medium",
      bold: false,
      italic: false,
      collectionCount: 1,
    },
  },
  {
    path: "Sarabun-SemiBold.ttf",
    label: "Sarabun SemiBold",
    metadata: {
      faceName: "Sarabun",
      family: "swiss",
      style: null,
      weight: "semibold",
      bold: true,
      italic: false,
      collectionCount: 1,
    },
  },
];

export const DEFAULT_EMBOSS_FONT = STATIC_FONTS[0].path;
