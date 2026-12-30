import { inflateSync } from "node:zlib";
import { readFileSync } from "node:fs";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";
import { saveProjectFixture } from "./saveProjectFixture";

export function pngSize(bytes: Uint8Array): [number, number] {
  if (String.fromCharCode(...bytes.slice(1, 4)) !== "PNG") throw new Error("not a PNG");
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  return [view.getUint32(16), view.getUint32(20)];
}

/** RGBA rows as stored by the PNG (top row first). */
export function pngPixels(bytes: Uint8Array): { width: number; height: number; pixels: Uint8Array } {
  const [width, height] = pngSize(bytes);
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  let offset = 8;
  const compressed: Uint8Array[] = [];
  while (offset < bytes.length) {
    const length = view.getUint32(offset);
    const tag = String.fromCharCode(...bytes.slice(offset + 4, offset + 8));
    if (tag === "IDAT") compressed.push(bytes.slice(offset + 8, offset + 8 + length));
    offset += length + 12;
  }
  const raw = inflateSync(Buffer.concat(compressed));
  const stride = width * 4;
  const pixels = new Uint8Array(stride * height);
  for (let y = 0; y < height; y++) {
    const row = raw.subarray(y * (stride + 1), (y + 1) * (stride + 1));
    if (row[0] !== 0) throw new Error(`unsupported PNG filter ${row[0]}`);
    pixels.set(row.subarray(1), y * stride);
  }
  return { width, height, pixels };
}

export function pickIds(bytes: Uint8Array): Set<number> {
  const { pixels } = pngPixels(bytes);
  const ids = new Set<number>();
  for (let at = 0; at < pixels.length; at += 4) {
    if (pixels[at + 3] === 0) continue;
    const id = pixels[at] | (pixels[at + 1] << 8) | (pixels[at + 2] << 16);
    if (id !== 0) ids.add(id);
  }
  return ids;
}

export function pictureMembers(plates: readonly number[]): string[] {
  const out: string[] = [];
  for (const plate of plates) out.push(`Metadata/plate_${plate}.png`, `Metadata/plate_${plate}_small.png`);
  for (const plate of plates) out.push(`Metadata/plate_no_light_${plate}.png`);
  for (const plate of plates) out.push(`Metadata/top_${plate}.png`, `Metadata/pick_${plate}.png`);
  return out;
}

/** `saveProjectFixture` with the second Shim instance moved far outside plate 2. */
export function offPlateExport(): Buffer {
  const archive = unzipSync(saveProjectFixture());
  const model = strFromU8(archive["3D/3dmodel.model"]).replace(
    'transform="1 0 0 0 1 0 0 0 1 428.2 121 5"',
    'transform="1 0 0 0 1 0 0 0 1 2000 0 5"',
  );
  archive["3D/3dmodel.model"] = strToU8(model);
  return Buffer.from(zipSync(archive));
}

/** `painted-color.3mf` with a second filament so no-light alpha codes differ from 255. */
export function paintedTwoColourExport(): Buffer {
  const archive = unzipSync(
    readFileSync(new URL("../../tests/parity/window-export/painted-color.3mf", import.meta.url)),
  );
  const settings = JSON.parse(strFromU8(archive["Metadata/project_settings.config"])) as Record<string, unknown>;
  for (const key of ["filament_settings_id", "filament_type", "filament_ids", "filament_map"]) {
    const values = settings[key];
    if (Array.isArray(values)) settings[key] = [...values, values[0]];
  }
  settings.filament_colour = ["#F2754E", "#0000FF"];
  archive["Metadata/project_settings.config"] = strToU8(JSON.stringify(settings));
  return Buffer.from(zipSync(archive));
}
