import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import type { Page } from "@playwright/test";

const shaderSource = fileURLToPath(new URL("../app/src/viewport/segmentShader.ts", import.meta.url));

/** The fragment shader source exported by `segmentShader.ts`, without the TypeScript wrapper. */
export function segmentFragmentShader(): string {
  const source = readFileSync(shaderSource, "utf8");
  const match = /export const fragmentShader = \/\* glsl \*\/ `([\s\S]*?)`;/.exec(source);
  if (!match) throw new Error("segmentShader.ts has no fragmentShader template literal");
  return match[1];
}

export interface ShaderProbe {
  fragment: string;
  color: [number, number, number];
  colorDirect: [number, number, number];
  cutColorDirect?: [number, number, number];
  clippingPlane?: [number, number, number, number];
  world: [number, number, number];
  normal: [number, number, number];
  alpha: number;
  segmentId: number;
  gloss: number;
  lightTopDir: [number, number, number];
  orthographic: boolean;
  positions: number[];
  heightsWidths: number[];
}

/** Draws one 1x1 fragment with the fragment shader and returns its RGBA pixel. */
export async function renderSegmentProbe(page: Page, probe: ShaderProbe): Promise<[number, number, number, number]> {
  return page.evaluate((input) => {
    const canvas = document.createElement("canvas");
    canvas.width = 1;
    canvas.height = 1;
    const gl = canvas.getContext("webgl2", {
      antialias: false,
      alpha: true,
      preserveDrawingBuffer: true,
    });
    if (!gl) throw new Error("no WebGL2 context");
    const compile = (type: number, source: string) => {
      const shader = gl.createShader(type)!;
      gl.shaderSource(shader, source);
      gl.compileShader(shader);
      if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS)) {
        throw new Error(gl.getShaderInfoLog(shader) ?? "shader compile failed");
      }
      return shader;
    };
    const vertex = compile(
      gl.VERTEX_SHADER,
      `#version 300 es
precision highp float;
precision highp int;
uniform mat4 viewMatrix;
uniform bool isOrthographic;
uniform vec3 probeColor;
uniform vec3 probeDirect;
uniform vec3 probeCutDirect;
uniform vec3 probeWorld;
uniform vec3 probeNormal;
uniform float probeAlpha;
uniform int probeSegment;
out vec3 color;
out vec3 color_direct;
out vec3 cut_color_direct;
out vec3 world_position;
out vec3 shadow_normal;
flat out int segment_id;
flat out float alpha;
void main() {
  vec2 corner = vec2(float((gl_VertexID << 1) & 2), float(gl_VertexID & 2));
  gl_Position = vec4(corner * 2.0 - 1.0, 0.0, 1.0);
  color = probeColor;
  color_direct = probeDirect;
  cut_color_direct = probeCutDirect;
  world_position = probeWorld;
  shadow_normal = probeNormal;
  segment_id = probeSegment;
  alpha = probeAlpha;
}`,
    );
    const fragment = compile(
      gl.FRAGMENT_SHADER,
      `#version 300 es
precision highp float;
precision highp int;
uniform mat4 viewMatrix;
uniform mat4 projectionMatrix;
uniform vec3 cameraPosition;
uniform bool isOrthographic;
${input.fragment}`,
    );
    const program = gl.createProgram()!;
    gl.attachShader(program, vertex);
    gl.attachShader(program, fragment);
    gl.linkProgram(program);
    if (!gl.getProgramParameter(program, gl.LINK_STATUS)) {
      throw new Error(gl.getProgramInfoLog(program) ?? "shader link failed");
    }
    gl.useProgram(program);
    gl.viewport(0, 0, 1, 1);
    gl.disable(gl.DEPTH_TEST);
    gl.disable(gl.BLEND);
    const uniform = (name: string, set: (location: WebGLUniformLocation) => void) => {
      const location = gl.getUniformLocation(program, name);
      if (location) set(location);
    };
    uniform("isOrthographic", (location) => gl.uniform1i(location, input.orthographic ? 1 : 0));
    uniform("probeColor", (location) => gl.uniform3fv(location, input.color));
    uniform("probeDirect", (location) => gl.uniform3fv(location, input.colorDirect));
    uniform("probeCutDirect", (location) => gl.uniform3fv(location, input.cutColorDirect ?? [0, 0, 0]));
    uniform("clipping_plane", (location) => gl.uniform4fv(location, input.clippingPlane ?? [0, 0, 0, 1]));
    uniform("probeWorld", (location) => gl.uniform3fv(location, input.world));
    uniform("probeNormal", (location) => gl.uniform3fv(location, input.normal));
    uniform("probeAlpha", (location) => gl.uniform1f(location, input.alpha));
    uniform("probeSegment", (location) => gl.uniform1i(location, input.segmentId));
    uniform("gloss_strength", (location) => gl.uniform1f(location, input.gloss));
    uniform("light_top_dir", (location) => gl.uniform3fv(location, input.lightTopDir));
    uniform("shadow_intensity", (location) => gl.uniform1f(location, 0));
    uniform("exposure", (location) => gl.uniform1f(location, 1));
    uniform("saturation", (location) => gl.uniform1f(location, 1));
    uniform("uPass", (location) => gl.uniform1i(location, 1));
    uniform("viewMatrix", (location) =>
      gl.uniformMatrix4fv(location, false, new Float32Array([1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1])),
    );
    uniform("projectionMatrix", (location) =>
      gl.uniformMatrix4fv(location, false, new Float32Array([1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1])),
    );
    uniform("cameraPosition", (location) => gl.uniform3fv(location, [0, 0, 1]));
    const texture = (unit: number, data: number[]) => {
      const tex = gl.createTexture()!;
      gl.activeTexture(gl.TEXTURE0 + unit);
      gl.bindTexture(gl.TEXTURE_2D, tex);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA32F, data.length / 4, 1, 0, gl.RGBA, gl.FLOAT, new Float32Array(data));
    };
    texture(0, input.positions);
    texture(1, input.heightsWidths);
    uniform("position_tex", (location) => gl.uniform1i(location, 0));
    uniform("height_width_angle_tex", (location) => gl.uniform1i(location, 1));
    gl.clearColor(0, 0, 0, 0);
    gl.clear(gl.COLOR_BUFFER_BIT);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
    const pixel = new Uint8Array(4);
    gl.readPixels(0, 0, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, pixel);
    gl.deleteTexture(gl.getParameter(gl.TEXTURE_BINDING_2D));
    return [pixel[0], pixel[1], pixel[2], pixel[3]] as [number, number, number, number];
  }, probe);
}
