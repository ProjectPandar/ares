import * as THREE from "three";

interface Level {
  width: number;
  height: number;
  rgba: Uint8Array<ArrayBuffer>;
}

export function decodeLayerHeightTexture(bytes: Uint8Array<ArrayBuffer>) {
  const header = new DataView(bytes.buffer, bytes.byteOffset, 20);
  const cells = header.getUint32(0, true);
  const width = header.getUint32(4, true);
  const height = header.getUint32(8, true);
  const plainWidth = header.getUint32(12, true);
  const plainHeight = header.getUint32(16, true);
  const split = 20 + width * height * 4;
  return {
    cells,
    detail: { width, height, rgba: bytes.subarray(20, split) },
    plain: { width: plainWidth, height: plainHeight, rgba: bytes.subarray(split) },
  };
}

type Texture = ReturnType<typeof decodeLayerHeightTexture>;
export interface LayerHeightOverlay {
  object: number;
  texture: Texture;
  top: number;
  hoverZ: number | undefined;
  band: number;
}

export function drawThicknessStrip(canvas: HTMLCanvasElement, { cells, detail }: Texture) {
  const context = canvas.getContext("2d");
  if (!context) return;
  const image = context.createImageData(1, canvas.height);
  for (let y = 0; y < canvas.height; y++) {
    const cell = Math.round((1 - (y + 0.5) / canvas.height) * (cells - 1));
    const offset = 4 * (cell + Math.floor(cell / (detail.width - 1)));
    image.data.set(detail.rgba.subarray(offset, offset + 4), y * 4);
  }
  context.putImageData(image, 0, 0);
}

function dataTexture(level: Level) {
  const texture = new THREE.DataTexture(level.rgba, level.width, level.height);
  texture.minFilter = texture.magFilter = THREE.LinearFilter;
  texture.needsUpdate = true;
  return texture;
}

// The GLCanvas3D variable-layer-height shader samples both levels with the same row coordinate.
const fragmentShader = `
  varying vec3 viewPosition;
  varying float z;
  uniform sampler2D detail;
  uniform sampler2D plain;
  uniform float maxZ;
  uniform float zToRow;
  uniform float detailRows;
  uniform float plainRows;
  uniform float cursorZ;
  uniform float band;
  void main() {
    float rowZ = clamp(z, 0.0, maxZ) * zToRow;
    float index = floor(rowZ);
    float column = fract(rowZ);
    float dx = dFdx(rowZ * 190.0);
    float dy = dFdy(rowZ * 190.0);
    float lod = clamp(0.5 * log2(max(max(dx * dx, dy * dy), 1e-6)), 0.0, 1.0);
    vec4 fineColor = texture2D(detail, vec2(column, (index + 0.5) / detailRows));
    vec4 plainColor = texture2D(plain, vec2(column, (index + 0.5) / plainRows));
    vec4 color = mix(fineColor, plainColor, lod);
    vec3 base = mix(vec3(0.25), color.rgb, color.a);
    float hover = 0.25 * cos(min(3.14159265, abs(3.14159265 * (z - cursorZ) * 1.8 / band))) + 0.25;
    vec3 normal = normalize(cross(dFdx(viewPosition), dFdy(viewPosition)));
    float diffuse = 0.3 + 0.48 * max(dot(normal, vec3(-0.4575, 0.4575, 0.7625)), 0.0)
      + 0.18 * max(dot(normal, vec3(0.6985, 0.1397, 0.7015)), 0.0);
    gl_FragColor = vec4(diffuse * mix(base, vec3(1.0, 1.0, 0.0), hover), 1.0);
  }
`;

export class LayerHeightMaterial {
  overlay?: LayerHeightOverlay;
  readonly #material = new THREE.ShaderMaterial({
    vertexShader: `
      varying vec3 viewPosition;
      varying float z;
      void main() {
        vec4 view = modelViewMatrix * vec4(position, 1.0);
        viewPosition = view.xyz;
        z = (modelMatrix * vec4(position, 1.0)).z;
        gl_Position = projectionMatrix * view;
      }
    `,
    fragmentShader,
    side: THREE.DoubleSide,
    uniforms: {
      detail: { value: null as THREE.DataTexture | null },
      plain: { value: null as THREE.DataTexture | null },
      maxZ: { value: 0 },
      zToRow: { value: 0 },
      detailRows: { value: 1 },
      plainRows: { value: 1 },
      cursorZ: { value: -1000 },
      band: { value: 2 },
    },
  });

  select(object: number | null, overlay: LayerHeightOverlay | undefined) {
    const { uniforms } = this.#material;
    if (overlay?.texture !== this.overlay?.texture) {
      uniforms.detail.value?.dispose();
      uniforms.plain.value?.dispose();
      uniforms.detail.value = overlay ? dataTexture(overlay.texture.detail) : null;
      uniforms.plain.value = overlay ? dataTexture(overlay.texture.plain) : null;
    }
    this.overlay = overlay;
    if (!overlay || overlay.object !== object) return;
    const { top, hoverZ, band, texture } = overlay;
    uniforms.maxZ.value = top;
    uniforms.zToRow.value = (texture.cells - 1) / (texture.detail.width * top);
    uniforms.detailRows.value = texture.detail.height;
    uniforms.plainRows.value = texture.plain.height;
    uniforms.cursorZ.value = hoverZ ?? -1000;
    uniforms.band.value = band;
    return this.#material;
  }

  dispose() {
    this.select(null, undefined);
    this.#material.dispose();
  }
}
