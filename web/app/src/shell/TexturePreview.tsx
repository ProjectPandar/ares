import { type PointerEvent as ReactPointerEvent, useEffect, useRef } from "react";
import * as THREE from "three";
import type { TexturedMatchState, TextureImportPreview } from "@ares-slicer/wasm";
import { useApp } from "../state/store";

const DEFAULT_VIEW = { rotX: -30, rotY: 30, zoom: 1, panX: 0, panY: 0 };
const VERTEX = `
attribute vec3 aColor;
varying vec3 vColor;
varying vec2 vUv;
varying float vLight;
void main() {
  vec3 n = normalize(normalMatrix * normal);
  float light = 0.5 + 0.8 * max(0.0, dot(n, normalize(vec3(0.5, 1.0, 1.0))));
  vLight = light;
  vColor = aColor;
  vUv = uv;
  gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0);
}`;
const FRAGMENT = `
uniform sampler2D map;
uniform bool useTexture;
varying vec3 vColor;
varying vec2 vUv;
varying float vLight;
void main() {
  vec3 base = useTexture ? texture2D(map, vUv).rgb : vColor;
  gl_FragColor = vec4(base * vLight, 1.0);
}`;

function shaderMaterial(texture?: THREE.Texture) {
  const map = texture ?? new THREE.DataTexture(new Uint8Array([255, 255, 255, 255]), 1, 1, THREE.RGBAFormat);
  map.needsUpdate = true;
  return new THREE.ShaderMaterial({
    vertexShader: VERTEX,
    fragmentShader: FRAGMENT,
    uniforms: { map: { value: map }, useTexture: { value: Boolean(texture) } },
    side: THREE.DoubleSide,
    depthTest: true,
    depthWrite: true,
  });
}

function makeTexture(texture: NonNullable<TextureImportPreview["textures"]>[number]) {
  const map = new THREE.DataTexture(texture.pixels, texture.width, texture.height, THREE.RGBAFormat);
  map.wrapS = THREE.RepeatWrapping;
  map.wrapT = THREE.RepeatWrapping;
  map.minFilter = THREE.LinearFilter;
  map.magFilter = THREE.LinearFilter;
  map.generateMipmaps = false;
  map.flipY = false;
  map.needsUpdate = true;
  return map;
}

const packed = (color: readonly number[]) => (color[0] << 16) | (color[1] << 8) | color[2];
function filamentMap(state: TexturedMatchState | null) {
  const map = new Map<number, [number, number, number]>();
  if (!state) return map;
  for (const match of state.matches) {
    if (match.filamentIndex === null) continue;
    const color = state.filaments[match.filamentIndex].color;
    map.set(packed(match.clusterColor), [
      Math.round(color[0] * 255),
      Math.round(color[1] * 255),
      Math.round(color[2] * 255),
    ]);
  }
  return map;
}

interface ColorGroup {
  attribute: THREE.BufferAttribute;
  faceColors: Uint8Array;
}

interface BuiltMesh {
  meshes: THREE.Mesh[];
  colorGroups: ColorGroup[];
}

function buildGeometry(preview: TextureImportPreview, state: TexturedMatchState | null, mapped: boolean): BuiltMesh {
  const positions = preview.positions;
  const indices = preview.indices;
  const uvData = preview.uvs;
  const textureData = preview.textures;
  const textureIds = preview.faceTextureIds;
  const textured = Boolean(!mapped && textureData && uvData && textureIds);
  const faceCount = indices.length / 3;
  const counts = new Map<number, number>();
  for (let face = 0; face < faceCount; face += 1) {
    const id = textured ? textureIds![face] : -1;
    counts.set(id, (counts.get(id) ?? 0) + 1);
  }
  const groups = new Map<
    number,
    {
      position: Float32Array;
      normal: Float32Array;
      color: Float32Array;
      uv: Float32Array;
      faceColors: Uint8Array;
      offset: number;
    }
  >();
  for (const [id, count] of counts) {
    groups.set(id, {
      position: new Float32Array(count * 9),
      normal: new Float32Array(count * 9),
      color: new Float32Array(count * 9),
      uv: new Float32Array(count * 6),
      faceColors: new Uint8Array(count * 3),
      offset: 0,
    });
  }
  const colorMap = mapped ? filamentMap(state) : new Map<number, [number, number, number]>();
  for (let face = 0; face < faceCount; face += 1) {
    const textureId = textured ? textureIds![face] : -1;
    const group = groups.get(textureId)!;
    const a = indices[face * 3];
    const b = indices[face * 3 + 1];
    const c = indices[face * 3 + 2];
    const va = [positions[a * 3], positions[a * 3 + 1], positions[a * 3 + 2]];
    const vb = [positions[b * 3], positions[b * 3 + 1], positions[b * 3 + 2]];
    const vc = [positions[c * 3], positions[c * 3 + 1], positions[c * 3 + 2]];
    let nx = (vb[1] - va[1]) * (vc[2] - va[2]) - (vb[2] - va[2]) * (vc[1] - va[1]);
    let ny = (vb[2] - va[2]) * (vc[0] - va[0]) - (vb[0] - va[0]) * (vc[2] - va[2]);
    let nz = (vb[0] - va[0]) * (vc[1] - va[1]) - (vb[1] - va[1]) * (vc[0] - va[0]);
    const length = Math.sqrt(nx * nx + ny * ny + nz * nz);
    if (length > 1e-8) {
      nx /= length;
      ny /= length;
      nz /= length;
    }
    const raw = [preview.colors[face * 3], preview.colors[face * 3 + 1], preview.colors[face * 3 + 2]] as [
      number,
      number,
      number,
    ];
    const color = colorMap.get(packed(raw)) ?? raw;
    group.faceColors.set(raw, group.offset * 3);
    for (const [corner, vertex] of [
      [0, a],
      [1, b],
      [2, c],
    ] as const) {
      const vertexIndex = group.offset * 3 + corner;
      const at = vertexIndex * 3;
      group.position.set([positions[vertex * 3], positions[vertex * 3 + 1], positions[vertex * 3 + 2]], at);
      group.normal.set([nx, ny, nz], at);
      if (textured) {
        group.color.set([1, 1, 1], at);
        group.uv.set([uvData![face * 6 + corner * 2], uvData![face * 6 + corner * 2 + 1]], vertexIndex * 2);
      } else {
        group.color.set([color[0] / 255, color[1] / 255, color[2] / 255], at);
        group.uv.set([0, 0], vertexIndex * 2);
      }
    }
    group.offset += 1;
  }
  const meshes: THREE.Mesh[] = [];
  const colorGroups: ColorGroup[] = [];
  const maps = textured ? preview.textures!.map(makeTexture) : [];
  for (const [textureId, group] of groups) {
    const geometry = new THREE.BufferGeometry();
    geometry.setAttribute("position", new THREE.BufferAttribute(group.position, 3));
    geometry.setAttribute("normal", new THREE.BufferAttribute(group.normal, 3));
    const colorAttribute = new THREE.BufferAttribute(group.color, 3);
    geometry.setAttribute("aColor", colorAttribute);
    geometry.setAttribute("uv", new THREE.BufferAttribute(group.uv, 2));
    const map = textureId >= 0 ? maps[textureId] : undefined;
    meshes.push(new THREE.Mesh(geometry, shaderMaterial(map)));
    if (!textured) colorGroups.push({ attribute: colorAttribute, faceColors: group.faceColors });
  }
  return { meshes, colorGroups };
}
function disposeMeshes(meshes: THREE.Mesh[]) {
  for (const mesh of meshes) {
    mesh.geometry.dispose();
    const material = mesh.material as THREE.ShaderMaterial;
    material.uniforms.map?.value?.dispose?.();
    material.dispose();
  }
}

/** Small three.js preview matching `TextureImportDialog.cpp:1240-1735`. */
export function TexturePreview({
  original,
  painted,
  tab,
  state,
}: {
  original: TextureImportPreview | null;
  painted: TextureImportPreview | null;
  tab: "original" | "multi";
  state: TexturedMatchState | null;
}) {
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const frameRef = useRef<HTMLDivElement>(null);
  const rendererRef = useRef<THREE.WebGLRenderer | null>(null);
  const sceneRef = useRef<THREE.Scene | null>(null);
  const cameraRef = useRef<THREE.PerspectiveCamera | null>(null);
  const groupRef = useRef<THREE.Group | null>(null);
  const colorGroupsRef = useRef<ColorGroup[]>([]);
  const viewRef = useRef({ ...DEFAULT_VIEW });
  const dragRef = useRef<{ mode: "rotate" | "pan"; x: number; y: number } | null>(null);
  const boundsRef = useRef({ center: new THREE.Vector3(), radius: 1 });
  const theme = useApp((value) => value.theme);
  const background = theme === "dark" ? "#4C4C55" : "#EEEEEE";

  const render = () => {
    const renderer = rendererRef.current;
    const scene = sceneRef.current;
    const camera = cameraRef.current;
    const group = groupRef.current;
    const frame = frameRef.current;
    if (!renderer || !scene || !camera || !group || !frame) return;
    const width = frame.clientWidth || 1;
    const height = frame.clientHeight || 1;
    renderer.setSize(width, height, false);
    renderer.setClearColor(background, 1);
    const view = viewRef.current;
    const { center, radius } = boundsRef.current;
    const dist = (radius * 3) / view.zoom;
    camera.aspect = width / height;
    camera.near = dist * 0.01;
    camera.far = dist * 10;
    camera.updateProjectionMatrix();
    const model = new THREE.Matrix4()
      .makeTranslation(0, 0, -dist)
      .multiply(new THREE.Matrix4().makeTranslation(view.panX, view.panY, 0))
      .multiply(new THREE.Matrix4().makeRotationX(THREE.MathUtils.degToRad(view.rotX)))
      .multiply(new THREE.Matrix4().makeRotationY(THREE.MathUtils.degToRad(view.rotY)))
      .multiply(new THREE.Matrix4().makeTranslation(-center.x, -center.y, -center.z));
    group.matrix.copy(model);
    group.matrixWorldNeedsUpdate = true;
    renderer.render(scene, camera);
  };
  const renderRef = useRef(render);
  useEffect(() => {
    renderRef.current = render;
    renderRef.current();
  });

  useEffect(() => {
    const canvas = canvasRef.current!;
    const renderer = new THREE.WebGLRenderer({ canvas, antialias: true, preserveDrawingBuffer: true });
    renderer.setPixelRatio(window.devicePixelRatio || 1);
    rendererRef.current = renderer;
    const scene = new THREE.Scene();
    sceneRef.current = scene;
    const camera = new THREE.PerspectiveCamera(45, 1, 0.01, 1000);
    camera.position.set(0, 0, 0);
    cameraRef.current = camera;
    const group = new THREE.Group();
    group.matrixAutoUpdate = false;
    scene.add(group);
    groupRef.current = group;
    const observer = new ResizeObserver(() => renderRef.current());
    if (frameRef.current) observer.observe(frameRef.current);
    return () => {
      observer.disconnect();
      disposeMeshes(group.children as THREE.Mesh[]);
      group.clear();
      renderer.dispose();
      rendererRef.current = null;
      queueMicrotask(() => {
        if (!canvas.isConnected) renderer.forceContextLoss();
      });
    };
  }, []);

  useEffect(() => {
    const group = groupRef.current;
    if (!group) return;
    disposeMeshes(group.children as THREE.Mesh[]);
    group.clear();
    const mapped = tab === "multi" && painted !== null;
    const preview = mapped ? painted : original;
    colorGroupsRef.current = [];
    if (!preview) {
      renderRef.current();
      return;
    }
    const built = buildGeometry(preview, state, mapped);
    colorGroupsRef.current = built.colorGroups;
    for (const mesh of built.meshes) group.add(mesh);
    const positions = preview.positions;
    const min = [Infinity, Infinity, Infinity];
    const max = [-Infinity, -Infinity, -Infinity];
    for (let index = 0; index < positions.length; index += 3) {
      for (let axis = 0; axis < 3; axis += 1) {
        min[axis] = Math.min(min[axis], positions[index + axis]);
        max[axis] = Math.max(max[axis], positions[index + axis]);
      }
    }
    const center = new THREE.Vector3((min[0] + max[0]) / 2, (min[1] + max[1]) / 2, (min[2] + max[2]) / 2);
    const radius = Math.sqrt((max[0] - min[0]) ** 2 + (max[1] - min[1]) ** 2 + (max[2] - min[2]) ** 2) / 2;
    boundsRef.current = { center, radius: radius < 1e-6 ? 1 : radius };
    renderRef.current();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [original, painted, tab]);

  useEffect(() => {
    if (tab !== "multi" || !painted) return;
    const map = filamentMap(state);
    for (const group of colorGroupsRef.current) {
      const colors = group.attribute.array as Float32Array;
      for (let face = 0; face < group.faceColors.length / 3; face += 1) {
        const base = [group.faceColors[face * 3], group.faceColors[face * 3 + 1], group.faceColors[face * 3 + 2]];
        const color = map.get(packed(base)) ?? base;
        for (let corner = 0; corner < 3; corner += 1) {
          const at = (face * 3 + corner) * 3;
          colors[at] = color[0] / 255;
          colors[at + 1] = color[1] / 255;
          colors[at + 2] = color[2] / 255;
        }
      }
      group.attribute.needsUpdate = true;
    }
    renderRef.current();
  }, [state, tab, painted]);

  const moveDrag = (event: ReactPointerEvent<HTMLCanvasElement>) => {
    const drag = dragRef.current;
    if (!drag) return;
    const frame = frameRef.current!;
    const dx = event.clientX - drag.x;
    const dy = event.clientY - drag.y;
    if (drag.mode === "rotate") {
      viewRef.current.rotY += dx * 0.5;
      viewRef.current.rotX = Math.max(-89, Math.min(89, viewRef.current.rotX + dy * 0.5));
    } else {
      const radius = boundsRef.current.radius;
      const zoom = viewRef.current.zoom;
      if (frame.clientWidth > 0) viewRef.current.panX += ((dx / frame.clientWidth) * radius * 2) / zoom;
      if (frame.clientHeight > 0) viewRef.current.panY -= ((dy / frame.clientHeight) * radius * 2) / zoom;
    }
    drag.x = event.clientX;
    drag.y = event.clientY;
    renderRef.current();
  };

  return (
    <div className="ti-preview-surface" ref={frameRef}>
      <canvas
        ref={canvasRef}
        className="ti-preview-canvas"
        aria-label="Model preview"
        onContextMenu={(event) => event.preventDefault()}
        onPointerDown={(event) => {
          event.currentTarget.setPointerCapture(event.pointerId);
          dragRef.current = {
            mode: event.button === 0 ? "rotate" : "pan",
            x: event.clientX,
            y: event.clientY,
          };
        }}
        onPointerMove={(event) => {
          moveDrag(event);
        }}
        onPointerUp={() => {
          dragRef.current = null;
        }}
        onPointerCancel={() => {
          dragRef.current = null;
        }}
        onWheel={(event) => {
          event.preventDefault();
          viewRef.current.zoom = Math.max(0.1, Math.min(20, viewRef.current.zoom * (event.deltaY < 0 ? 1.1 : 0.9)));
          renderRef.current();
        }}
      />
      <button
        type="button"
        className="ti-preview-reset"
        aria-label="Reset view"
        title="Reset view"
        onClick={() => {
          viewRef.current = { ...DEFAULT_VIEW };
          renderRef.current();
        }}
      >
        <svg width="36" height="36" viewBox="0 0 36 36" aria-hidden="true">
          <circle
            cx={theme === "dark" ? 17.5 : 17}
            cy={theme === "dark" ? 17.5 : 17}
            r={theme === "dark" ? 17.5 : 17}
            fill={theme === "dark" ? "#393c42" : "#fafafa"}
          />
          <g fill="none" stroke={theme === "dark" ? "#b6b6b6" : "#2b3436"} strokeMiterlimit="10">
            <circle cx="16.03" cy="15.97" r="6.47" strokeWidth={theme === "dark" ? 1.08 : 1} />
            <path d="M11.56,15.97c0-2.47,2-4.47,4.47-4.47" strokeWidth={theme === "dark" ? 0.75 : 1} />
            <line x1="20.53" y1="20.47" x2="24.5" y2="24.5" strokeWidth="1" />
          </g>
        </svg>
      </button>
    </div>
  );
}
