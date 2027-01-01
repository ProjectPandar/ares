import { useEffect, useRef, useState } from "react";

interface MeshData {
  vertices: readonly (readonly [number, number, number])[];
  indices: readonly (readonly [number, number, number])[];
  colors: readonly (readonly [number, number, number])[];
}

/** Software-rendered model preview for the Import Model window's two tabs. */
export function TexturePreview({ mesh }: { mesh: MeshData }) {
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const [view, setView] = useState({ yaw: 0.55, pitch: -0.3, zoom: 1, panX: 0, panY: 0 });
  const drag = useRef<{ x: number; y: number; yaw: number; pitch: number; pan: boolean } | null>(null);

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const draw = () => {
      const bounds = canvas.getBoundingClientRect();
      const dpr = window.devicePixelRatio || 1;
      const width = Math.max(1, Math.round(bounds.width * dpr));
      const height = Math.max(1, Math.round(bounds.height * dpr));
      if (canvas.width !== width) canvas.width = width;
      if (canvas.height !== height) canvas.height = height;
      const context = canvas.getContext("2d")!;
      context.setTransform(1, 0, 0, 1, 0, 0);
      context.clearRect(0, 0, width, height);
      const vertices = mesh.vertices;
      if (!vertices.length || !mesh.indices.length) return;
      const min = [Infinity, Infinity, Infinity];
      const max = [-Infinity, -Infinity, -Infinity];
      for (const vertex of vertices) {
        for (let axis = 0; axis < 3; axis += 1) {
          min[axis] = Math.min(min[axis], vertex[axis]);
          max[axis] = Math.max(max[axis], vertex[axis]);
        }
      }
      const center = [(min[0] + max[0]) / 2, (min[1] + max[1]) / 2, (min[2] + max[2]) / 2];
      const extent = Math.max(max[0] - min[0], max[1] - min[1], max[2] - min[2]) || 1;
      const scale = (Math.min(width, height) * 0.82 * view.zoom) / extent;
      const cy = Math.cos(view.yaw);
      const sy = Math.sin(view.yaw);
      const cp = Math.cos(view.pitch);
      const sp = Math.sin(view.pitch);
      const projected: [number, number, number][] = vertices.map(([px, py, pz]) => {
        const ox = px - center[0];
        const oy = py - center[1];
        const oz = pz - center[2];
        const rx = ox * cy + oz * sy;
        const rz = -ox * sy + oz * cy;
        const ry = oy * cp - rz * sp;
        const depth = oy * sp + rz * cp;
        return [width / 2 + rx * scale + view.panX * dpr, height / 2 - ry * scale + view.panY * dpr, depth];
      });
      const light = [-0.3, 0.6, 0.75];
      const faces = mesh.indices.map((face, index) => {
        const [a, b, c] = [projected[face[0]], projected[face[1]], projected[face[2]]];
        const ux = projected[face[1]][0] - a[0];
        const uy = projected[face[1]][1] - a[1];
        const vx = projected[face[2]][0] - a[0];
        const vy = projected[face[2]][1] - a[1];
        const crossZ = ux * vy - uy * vx;
        const depth = (a[2] + b[2] + c[2]) / 3;
        return { a, b, c, depth, crossZ, index };
      });
      faces.sort((left, right) => left.depth - right.depth);
      for (const face of faces) {
        const color = mesh.colors[face.index] ?? [160, 160, 160];
        const shade = (Math.abs(face.crossZ) > 1e-9 ? 1 : 1) * 0.82 + 0.18 * Math.max(0, light[2]);
        const rgb = color.map((channel) => Math.round(channel * shade));
        context.beginPath();
        context.moveTo(face.a[0], face.a[1]);
        context.lineTo(face.b[0], face.b[1]);
        context.lineTo(face.c[0], face.c[1]);
        context.closePath();
        context.fillStyle = `rgb(${rgb[0]},${rgb[1]},${rgb[2]})`;
        context.fill();
        context.strokeStyle = context.fillStyle;
        context.lineWidth = 0.5 * dpr;
        context.stroke();
      }
    };
    draw();
    const observer = new ResizeObserver(draw);
    observer.observe(canvas);
    return () => observer.disconnect();
  }, [mesh, view]);

  const reset = () => setView({ yaw: 0.55, pitch: -0.3, zoom: 1, panX: 0, panY: 0 });
  return (
    <div className="ti-preview-surface">
      <canvas
        ref={canvasRef}
        className="ti-preview-canvas"
        aria-label="Model preview"
        onPointerDown={(event) => {
          event.currentTarget.setPointerCapture(event.pointerId);
          drag.current = {
            x: event.clientX,
            y: event.clientY,
            yaw: view.yaw,
            pitch: view.pitch,
            pan: event.button === 1 || event.button === 2,
          };
        }}
        onPointerMove={(event) => {
          const start = drag.current;
          if (!start) return;
          const dx = event.clientX - start.x;
          const dy = event.clientY - start.y;
          if (start.pan || event.shiftKey) {
            setView((current) => ({ ...current, panX: current.panX + dx, panY: current.panY + dy }));
            drag.current = { ...start, x: event.clientX, y: event.clientY };
          } else {
            setView((current) => ({
              ...current,
              yaw: start.yaw + dx * 0.01,
              pitch: Math.max(-1.5, Math.min(1.5, start.pitch + dy * 0.01)),
            }));
          }
        }}
        onPointerUp={() => {
          drag.current = null;
        }}
        onPointerCancel={() => {
          drag.current = null;
        }}
        onWheel={(event) => {
          event.preventDefault();
          setView((current) => ({
            ...current,
            zoom: Math.max(0.35, Math.min(4, current.zoom * Math.exp(-event.deltaY * 0.001))),
          }));
        }}
        onContextMenu={(event) => event.preventDefault()}
      />
      <button type="button" className="ti-preview-reset" aria-label="Reset view" title="Reset view" onClick={reset}>
        ⟲
      </button>
    </div>
  );
}
