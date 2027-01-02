import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { filamentSwatchPixels } from "../app/src/sidebar/filamentSwatch.ts";

const probe = JSON.parse(
  readFileSync(new URL("../../tests/parity/filament-colour-library/swatch-probe.json", import.meta.url), "utf8"),
);

function hex(pixels) {
  let out = "";
  for (const byte of pixels) out += byte.toString(16).padStart(2, "0");
  return out;
}

for (const item of probe.swatches) {
  test(`filament swatch ${item.name} matches FilamentBitmapUtils::create_filament_bitmap`, () => {
    const pixels = filamentSwatchPixels(item.colors, item.width, item.height, {
      forceGradient: item.forceGradient,
      dark: item.dark,
    });
    expect(pixels.length).toBe(item.width * item.height * 4);
    expect(hex(pixels)).toBe(item.pixels);
  });
}

test("filament swatch rejects empty colours and non-positive sizes", () => {
  expect(filamentSwatchPixels([], 24, 24).length).toBe(0);
  expect(filamentSwatchPixels(["#ffffffff"], 0, 24).length).toBe(0);
  expect(filamentSwatchPixels(["#ffffffff"], 24, -1).length).toBe(0);
});
