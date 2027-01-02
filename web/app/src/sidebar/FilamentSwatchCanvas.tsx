import { useEffect, useRef } from "react";
import { filamentSwatchPixels } from "./filamentSwatch";

export function FilamentSwatchCanvas({
  colors,
  size,
  forceGradient = false,
  dark = false,
}: {
  colors: readonly string[];
  size: number;
  forceGradient?: boolean;
  dark?: boolean;
}) {
  const canvas = useRef<HTMLCanvasElement>(null);
  useEffect(() => {
    const context = canvas.current?.getContext("2d");
    if (!context) return;
    const pixels = filamentSwatchPixels(colors, size, size, { forceGradient, dark });
    if (pixels.length) context.putImageData(new ImageData(new Uint8ClampedArray(pixels), size, size), 0, 0);
  }, [colors, size, forceGradient, dark]);
  return <canvas ref={canvas} width={size} height={size} aria-hidden="true" />;
}
