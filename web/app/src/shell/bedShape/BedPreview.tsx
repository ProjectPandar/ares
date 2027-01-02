import { useEffect, useRef } from "react";

const BORDER = 10;
const FONT = 10;

/** `Bed_2D::calculate_grid_step` (`2DBed.cpp:48-56`). */
export function gridStepFor(shape: readonly (readonly [number, number])[]): number {
  if (!shape.length) return 10;
  let minX = Infinity;
  let minY = Infinity;
  let maxX = -Infinity;
  let maxY = -Infinity;
  for (const [x, y] of shape) {
    minX = Math.min(minX, x);
    minY = Math.min(minY, y);
    maxX = Math.max(maxX, x);
    maxY = Math.max(maxY, y);
  }
  const shortEdge = Math.min(maxX - minX, maxY - minY);
  return shortEdge >= 6000 ? 100 : shortEdge >= 1200 ? 50 : shortEdge >= 600 ? 20 : 10;
}

function themeColor(style: CSSStyleDeclaration, name: string, fallback: string): string {
  return style.getPropertyValue(name).trim() || fallback;
}

function draw(canvas: HTMLCanvasElement, shape: readonly (readonly [number, number])[]) {
  const rect = canvas.getBoundingClientRect();
  const width = Math.max(1, Math.round(rect.width));
  const height = Math.max(1, Math.round(rect.height));
  const ratio = Math.min(window.devicePixelRatio || 1, 2);
  if (canvas.width !== width * ratio || canvas.height !== height * ratio) {
    canvas.width = width * ratio;
    canvas.height = height * ratio;
  }
  const context = canvas.getContext("2d")!;
  context.setTransform(ratio, 0, 0, ratio, 0, 0);
  const style = getComputedStyle(document.documentElement);
  const background = themeColor(style, "--panel", "#ffffff");
  context.fillStyle = background;
  context.fillRect(0, 0, width, height);
  if (!shape.length) return;

  const bed = themeColor(style, "--bed", "#434545");
  const grid = themeColor(style, "--bed-grid", "#878b88");
  const text = themeColor(style, "--text", "#262e30");
  const cw = width - 2 * BORDER;
  const ch = height - 2 * BORDER;
  if (cw <= 0 || ch <= 0) return;

  let minX = 0;
  let minY = 0;
  let maxX = 0;
  let maxY = 0;
  for (const [x, y] of shape) {
    minX = Math.min(minX, x);
    minY = Math.min(minY, y);
    maxX = Math.max(maxX, x);
    maxY = Math.max(maxY, y);
  }
  const bw = maxX - minX;
  const bh = maxY - minY;
  if (bw <= 0 || bh <= 0) return;
  const scale = Math.min(cw / bw, ch / bh);
  const centerX = cw / 2;
  const centerY = ch / 2;
  const bedCenterX = (minX + maxX) / 2;
  const bedCenterY = (minY + maxY) / 2;
  const shiftX = centerX - bedCenterX * scale;
  const shiftY = centerY - bedCenterY * scale;
  const toPixels = ([x, y]: readonly [number, number]): [number, number] => [
    x * scale + shiftX + BORDER,
    height - (y * scale + shiftY) - BORDER,
  ];

  const polygon = new Path2D();
  shape.forEach((point, index) => {
    const [px, py] = toPixels(point);
    if (index === 0) polygon.moveTo(px, py);
    else polygon.lineTo(px, py);
  });
  polygon.closePath();
  context.fillStyle = bed;
  context.fill(polygon);

  const step = gridStepFor(shape);
  context.save();
  context.clip(polygon);
  context.lineWidth = 1;
  const drawGrid = (bold: boolean) => {
    context.strokeStyle = grid;
    context.globalAlpha = bold ? 1 : 0.85;
    context.beginPath();
    const xStart = Math.ceil(minX / step) * step;
    for (let x = xStart, line = 0; x <= maxX && line < 2000; x += step, line++) {
      if ((Math.round(x / step) % 5 === 0) !== bold) continue;
      const [px, top] = toPixels([x, maxY]);
      const [, bottom] = toPixels([x, minY]);
      context.moveTo(px, top);
      context.lineTo(px, bottom);
    }
    const yStart = Math.ceil(minY / step) * step;
    for (let y = yStart, line = 0; y <= maxY && line < 2000; y += step, line++) {
      if ((Math.round(y / step) % 5 === 0) !== bold) continue;
      const [left, py] = toPixels([minX, y]);
      const [right] = toPixels([maxX, y]);
      context.moveTo(left, py);
      context.lineTo(right, py);
    }
    context.stroke();
  };
  drawGrid(false);
  drawGrid(true);
  context.restore();

  context.globalAlpha = 1;
  context.strokeStyle = grid;
  context.lineWidth = 1;
  context.stroke(polygon);

  const [originX, originY] = toPixels([0, 0]);
  const axesLength = 5 * 14;
  context.lineWidth = 2;
  context.strokeStyle = "#ff3c5b";
  context.beginPath();
  context.moveTo(originX, originY);
  context.lineTo(originX + axesLength, originY);
  context.stroke();
  context.strokeStyle = "#64c818";
  context.beginPath();
  context.moveTo(originX, originY);
  context.lineTo(originX, originY - axesLength);
  context.stroke();
  context.fillStyle = "#2f88e9";
  context.beginPath();
  context.arc(originX, originY, 3, 0, Math.PI * 2);
  context.fill();

  context.font = `${FONT}px sans-serif`;
  const originLabel = "(0,0)";
  const labelWidth = context.measureText(originLabel).width;
  context.fillStyle = bed;
  context.fillRect(originX + 2, originY - 14, labelWidth + 2, 13);
  context.fillStyle = "#ffffff";
  context.fillText(originLabel, originX + 3, originY - 4);

  const gridLabel = `1x1 Grid: ${step} mm`;
  const [labelX, labelY] = toPixels([Math.min(0, minX), Math.min(0, minY)]);
  context.fillStyle = text;
  context.fillText(gridLabel, labelX, labelY + 5 + FONT);
}

export function BedPreview({ shape }: { shape: readonly (readonly [number, number])[] }) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const step = gridStepFor(shape);
  useEffect(() => {
    const element = canvas.current;
    if (!element) return;
    const paint = () => draw(element, shape);
    paint();
    const observer = new ResizeObserver(paint);
    observer.observe(element);
    return () => observer.disconnect();
  }, [shape]);
  return (
    <canvas
      ref={canvas}
      className="bed-preview"
      role="img"
      aria-label={shape.length ? `Bed preview, 1x1 Grid: ${step} mm` : "Bed preview"}
    />
  );
}
