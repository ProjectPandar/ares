import * as THREE from "three";

/** `fxaa.vs` (`resources/shaders/140/fxaa.vs`): full-screen triangle pair with the quad's UV. */
export const FXAA_VERTEX = `
varying vec2 vUv;
void main() {
  vUv = uv;
  gl_Position = vec4(position.xy, 0.0, 1.0);
}
`;

/** `fxaa.fs` (`resources/shaders/140/fxaa.fs`): 5-tap luma direction and two 3-tap averages. */
export const FXAA_FRAGMENT = `
uniform sampler2D uniformTexture;
uniform vec2 invTexSize;
varying vec2 vUv;

void main() {
  vec3 rgbNW = texture2D(uniformTexture, vUv + vec2(-1.0, -1.0) * invTexSize).rgb;
  vec3 rgbNE = texture2D(uniformTexture, vUv + vec2(1.0, -1.0) * invTexSize).rgb;
  vec3 rgbSW = texture2D(uniformTexture, vUv + vec2(-1.0, 1.0) * invTexSize).rgb;
  vec3 rgbSE = texture2D(uniformTexture, vUv + vec2(1.0, 1.0) * invTexSize).rgb;
  vec3 rgbM = texture2D(uniformTexture, vUv).rgb;

  vec3 lumaCoeff = vec3(0.299, 0.587, 0.114);
  float lumaNW = dot(rgbNW, lumaCoeff);
  float lumaNE = dot(rgbNE, lumaCoeff);
  float lumaSW = dot(rgbSW, lumaCoeff);
  float lumaSE = dot(rgbSE, lumaCoeff);
  float lumaM = dot(rgbM, lumaCoeff);

  float lumaMin = min(lumaM, min(min(lumaNW, lumaNE), min(lumaSW, lumaSE)));
  float lumaMax = max(lumaM, max(max(lumaNW, lumaNE), max(lumaSW, lumaSE)));

  vec2 dir;
  dir.x = -((lumaNW + lumaNE) - (lumaSW + lumaSE));
  dir.y = ((lumaNW + lumaSW) - (lumaNE + lumaSE));

  const float FXAA_REDUCE_MIN = 1.0 / 128.0;
  const float FXAA_REDUCE_MUL = 1.0 / 8.0;
  const float FXAA_SPAN_MAX = 8.0;

  float dirReduce = max((lumaNW + lumaNE + lumaSW + lumaSE) * (0.25 * FXAA_REDUCE_MUL), FXAA_REDUCE_MIN);
  float rcpDirMin = 1.0 / (min(abs(dir.x), abs(dir.y)) + dirReduce);
  dir = min(vec2(FXAA_SPAN_MAX), max(vec2(-FXAA_SPAN_MAX), dir * rcpDirMin)) * invTexSize;

  vec3 rgbA = 0.5 * (
    texture2D(uniformTexture, vUv + dir * (1.0 / 3.0 - 0.5)).rgb +
    texture2D(uniformTexture, vUv + dir * (2.0 / 3.0 - 0.5)).rgb
  );
  vec3 rgbB = rgbA * 0.5 + 0.25 * (
    texture2D(uniformTexture, vUv + dir * -0.5).rgb +
    texture2D(uniformTexture, vUv + dir * 0.5).rgb
  );
  float lumaB = dot(rgbB, lumaCoeff);
  gl_FragColor = (lumaB < lumaMin || lumaB > lumaMax) ? vec4(rgbA, 1.0) : vec4(rgbB, 1.0);
}
`;

export function fxaaMaterial() {
  return new THREE.ShaderMaterial({
    vertexShader: FXAA_VERTEX,
    fragmentShader: FXAA_FRAGMENT,
    uniforms: {
      uniformTexture: { value: null },
      invTexSize: { value: new THREE.Vector2(1, 1) },
    },
    depthTest: false,
    depthWrite: false,
    blending: THREE.NoBlending,
    transparent: false,
  });
}
