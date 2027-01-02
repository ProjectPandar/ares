/**
 * Official filament swatches (`FilamentBitmapUtils.cpp:93-153, 301-334, 349-471`, OrcaSlicer 2.5.5).
 *
 * Mixed-filament vertical ramps (`mixed_gradient_ramp`, W41's `rampInk`/`gradientRamp` in
 * `state/filamentColours.ts`) remain the sidebar swatch and are not duplicated here.
 */
import { parseHex, type Rgba } from "./colourPickerModel";

type Rgb = [number, number, number];

export interface FilamentSwatchOptions {
  forceGradient?: boolean;
  dark?: boolean;
}

/** Draws one opaque RGBA swatch (`create_filament_bitmap`) at the request pixel size. */
export function filamentSwatchPixels(
  colors: readonly string[],
  width: number,
  height: number,
  options: FilamentSwatchOptions = {},
): Uint8ClampedArray {
  if (colors.length === 0 || width <= 0 || height <= 0) return new Uint8ClampedArray(0);
  const parsed = colors.map((hex) => {
    const color = parseHex(hex);
    if (!color) throw new Error(`Invalid filament colour: ${hex}`);
    return color;
  });
  const pixels = new Uint8ClampedArray(width * height * 4);
  if (options.forceGradient && parsed.length >= 2) drawGradient(pixels, parsed, width, height);
  else drawByCount(pixels, parsed, width, height, options.dark ?? false);
  return pixels;
}

function drawByCount(pixels: Uint8ClampedArray, colors: Rgba[], width: number, height: number, dark: boolean) {
  if (colors.length === 1) drawSingle(pixels, colors[0], width, height, dark);
  else if (colors.length === 2) drawDual(pixels, colors, width, height);
  else if (colors.length === 3) drawTriple(pixels, colors, width, height);
  else if (colors.length === 4) drawQuad(pixels, colors, width, height);
  else drawGradient(pixels, colors, width, height);
}

function drawSingle(pixels: Uint8ClampedArray, color: Rgba, width: number, height: number, dark: boolean) {
  if (color[3] < 255) {
    fillCheckerboard(pixels, width, height);
    paintSection(pixels, width, { x0: 0, y0: 0, x1: width, y1: height }, color);
    return;
  }
  fillOpaque(pixels, width, { x0: 0, y0: 0, x1: width, y1: height }, color);
  const border: Rgb | null =
    !dark && color[0] > 224 && color[1] > 224 && color[2] > 224
      ? [130, 130, 128]
      : dark && color[0] < 45 && color[1] < 45 && color[2] < 45
        ? [207, 207, 207]
        : null;
  if (border) drawBorder(pixels, width, height, color, border);
}

function drawDual(pixels: Uint8ClampedArray, colors: Rgba[], width: number, height: number) {
  const split = Math.floor(width / 2);
  paintSections(pixels, width, height, colors, [
    { x0: 0, y0: 0, x1: split, y1: height },
    { x0: split, y0: 0, x1: width, y1: height },
  ]);
}

function drawTriple(pixels: Uint8ClampedArray, colors: Rgba[], width: number, height: number) {
  const third = Math.floor(width / 3);
  paintSections(pixels, width, height, colors, [
    { x0: 0, y0: 0, x1: third, y1: height },
    { x0: third, y0: 0, x1: third * 2, y1: height },
    { x0: third * 2, y0: 0, x1: width, y1: height },
  ]);
}

function drawQuad(pixels: Uint8ClampedArray, colors: Rgba[], width: number, height: number) {
  const halfWidth = Math.floor((width + 1) / 2);
  const halfHeight = Math.floor((height + 1) / 2);
  paintSections(pixels, width, height, colors, [
    { x0: 0, y0: 0, x1: halfWidth, y1: halfHeight },
    { x0: halfWidth, y0: 0, x1: width, y1: halfHeight },
    { x0: 0, y0: halfHeight, x1: halfWidth, y1: height },
    { x0: halfWidth, y0: halfHeight, x1: width, y1: height },
  ]);
}

interface Section {
  x0: number;
  y0: number;
  x1: number;
  y1: number;
}

function paintSections(pixels: Uint8ClampedArray, width: number, height: number, colors: Rgba[], sections: Section[]) {
  const transparent = colors.some((color) => color[3] < 255);
  if (transparent) fillCheckerboard(pixels, width, height);
  sections.forEach((section, index) => {
    if (transparent) paintSection(pixels, width, section, colors[index]);
    else fillOpaque(pixels, width, section, colors[index]);
  });
}

function drawGradient(pixels: Uint8ClampedArray, colors: Rgba[], width: number, height: number) {
  if (colors.length === 1) return;
  const transparent = colors.some((color) => color[3] < 255);
  if (transparent) fillCheckerboard(pixels, width, height);
  for (let x = 0; x < width; x += 1) {
    const color = gradientColumn(colors, x, width);
    const section = { x0: x, y0: 0, x1: x + 1, y1: height };
    if (transparent) paintSection(pixels, width, section, color);
    else fillOpaque(pixels, width, section, color);
  }
}

function gradientColumn(colors: Rgba[], x: number, width: number): Rgba {
  const count = colors.length;
  const position = width > 1 ? (x * (count - 1)) / (width - 1) : 0;
  const index = Math.min(Math.floor(position), count - 1);
  const from = colors[index];
  const to = colors[Math.min(index + 1, count - 1)];
  const t = position - index;
  const mix = (a: number, b: number) => Math.trunc(a + (b - a) * t + 0.5);
  return [mix(from[0], to[0]), mix(from[1], to[1]), mix(from[2], to[2]), mix(from[3], to[3])];
}

function fillOpaque(pixels: Uint8ClampedArray, width: number, section: Section, color: Rgba) {
  for (let y = section.y0; y < section.y1; y += 1) {
    for (let x = section.x0; x < section.x1; x += 1) {
      const at = (y * width + x) * 4;
      pixels[at] = color[0];
      pixels[at + 1] = color[1];
      pixels[at + 2] = color[2];
      pixels[at + 3] = 255;
    }
  }
}

function paintSection(pixels: Uint8ClampedArray, width: number, section: Section, color: Rgba) {
  for (let y = section.y0; y < section.y1; y += 1) {
    for (let x = section.x0; x < section.x1; x += 1) {
      const at = (y * width + x) * 4;
      const dst: Rgb = [pixels[at], pixels[at + 1], pixels[at + 2]];
      const out = over(color, dst);
      pixels[at] = out[0];
      pixels[at + 1] = out[1];
      pixels[at + 2] = out[2];
      pixels[at + 3] = 255;
    }
  }
}

function fillCheckerboard(pixels: Uint8ClampedArray, width: number, height: number) {
  const square = Math.max(1, Math.floor(height / 5));
  for (let y = 0; y < height; y += 1) {
    for (let x = 0; x < width; x += 1) {
      const dark = ((Math.floor(x / square) + Math.floor(y / square)) & 1) === 1;
      const value = dark ? 217 : 255;
      const at = (y * width + x) * 4;
      pixels[at] = value;
      pixels[at + 1] = value;
      pixels[at + 2] = value;
      pixels[at + 3] = 255;
    }
  }
}

// wxGCDC paints a solid RGBA brush through Cairo/Pixman: Cairo premultiplies into a 16-bit
// short (rounded), Pixman keeps its high byte, then OVER adds MUL_UN8(dst, 255 - alpha).
function over(src: Rgba, dst: Rgb): Rgb {
  if (src[3] === 255) return [src[0], src[1], src[2]];
  const alpha = src[3];
  const inverse = 255 - alpha;
  const channels = [0, 1, 2].map((index) =>
    Math.min(255, premultiplied(src[index], alpha) + multiply8(dst[index], inverse)),
  );
  return channels as Rgb;
}

function premultiplied(channel: number, alpha: number): number {
  return Math.round((channel * alpha * 257) / 255) >>> 8;
}

function multiply8(a: number, b: number): number {
  const value = a * b + 0x80;
  return (value + (value >>> 8)) >>> 8;
}

// The probe's wxGTK 1 px pen gives the four corner pixels 15/16 border coverage and full
// border colour on the other perimeter pixels.
function drawBorder(pixels: Uint8ClampedArray, width: number, height: number, fill: Rgba, border: Rgb) {
  for (let y = 0; y < height; y += 1) {
    for (let x = 0; x < width; x += 1) {
      const edgeX = x === 0 || x === width - 1;
      const edgeY = y === 0 || y === height - 1;
      if (!edgeX && !edgeY) continue;
      const at = (y * width + x) * 4;
      for (let channel = 0; channel < 3; channel += 1) {
        const corner = edgeX && edgeY;
        pixels[at + channel] = corner ? Math.floor((border[channel] * 15 + fill[channel] + 8) / 16) : border[channel];
      }
      pixels[at + 3] = 255;
    }
  }
}
