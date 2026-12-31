/** The shipped height-map pictures (`OrcaSlicer/resources/textures/displacement`, sorted by stem like the original library). */
export const TEXTURE_PICTURES = [
  "Bark",
  "Basket Weave",
  "Bricks",
  "Bricks weathered",
  "Bubbles",
  "Camouflage",
  "Carbon Fibre",
  "Chainmail",
  "Chevron",
  "Cobblestone",
  "Colour Bricks",
  "Cracked Earth",
  "Diamond Plate",
  "Fine Knurl",
  "Grid",
  "Hammered",
  "Herringbone",
  "Hex Tiles",
  "Hexagons",
  "Honeycomb",
  "Knurl",
  "Leather",
  "Mosaic Tiles",
  "Noise",
  "Perforated",
  "Pyramids",
  "Quilt",
  "Ripples",
  "Roof Tiles",
  "Rope",
  "Sand Ripples",
  "Scales",
  "Slate",
  "Star Tiles",
  "Stone Wall",
  "Studs",
  "Tartan",
  "Terrazzo",
  "Triangles",
  "Waffle",
  "Waves",
  "Weave",
  "Wood Grain",
  "Wood Planks",
] as const;

export const DEFAULT_TEXTURE_PICTURE = "Bark";

export const texturePicturePath = (name: string) => `resources/textures/displacement/${name}.png`;

export function texturePictureUrl(name: string): string {
  return `${import.meta.env.BASE_URL}textures/displacement/${encodeURIComponent(name)}.png`;
}
