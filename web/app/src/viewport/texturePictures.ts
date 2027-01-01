import type { TextureLibraryAsset } from "@ares-slicer/wasm";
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

/** Converts a user picture (PNG/JPG/BMP) to an opaque PNG; the file stays in the project, not a library. */
export async function imageFileToTexture(file: File): Promise<TextureLibraryAsset> {
  const bitmap = await createImageBitmap(file);
  try {
    const canvas = document.createElement("canvas");
    canvas.width = bitmap.width;
    canvas.height = bitmap.height;
    const context = canvas.getContext("2d");
    if (!context) throw new Error("Failed to prepare the texture for use.");
    context.drawImage(bitmap, 0, 0);
    const image = context.getImageData(0, 0, canvas.width, canvas.height);
    for (let index = 3; index < image.data.length; index += 4) image.data[index] = 255;
    context.putImageData(image, 0, 0);
    const blob = await new Promise<Blob>((resolve, reject) =>
      canvas.toBlob(
        (result) => (result ? resolve(result) : reject(new Error("Failed to prepare the texture for use."))),
        "image/png",
      ),
    );
    return {
      name: file.name.replace(/\.[^.]+$/, ""),
      path: file.name,
      imageData: new Uint8Array(await blob.arrayBuffer()),
    };
  } finally {
    bitmap.close();
  }
}
