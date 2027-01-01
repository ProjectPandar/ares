import * as THREE from "three";

/** `ssao.vs` (`resources/shaders/140/ssao.vs`): full-screen triangle pair with the quad's UV. */
export const SSAO_VERTEX = `
varying vec2 vUv;
void main() {
  vUv = uv;
  gl_Position = vec4(position.xy, 0.0, 1.0);
}
`;

/** `ssao.fs` (`resources/shaders/140/ssao.fs`): 12 slope offsets, depth-reconstructed normals, 2..4 px radius. */
export const SSAO_FRAGMENT = `
uniform sampler2D colorTexture;
uniform sampler2D depthTexture;
uniform vec2 invTexSize;
uniform float zFar;
uniform bool isOutline;
uniform mat4 invProjectionMatrix;
uniform vec3 upView;
varying vec2 vUv;

vec3 viewPos(ivec2 pixel) {
  ivec2 p = clamp(pixel, ivec2(0), textureSize(depthTexture, 0) - 1);
  float d = texelFetch(depthTexture, p, 0).r;
  vec4 ndc = vec4((vec2(p) + 0.5) * invTexSize * 2.0 - 1.0, d * 2.0 - 1.0, 1.0);
  vec4 view = invProjectionMatrix * ndc;
  return view.xyz / view.w;
}

vec3 viewNormal(ivec2 pixel, vec3 p) {
  vec3 px = viewPos(pixel + ivec2(1, 0));
  vec3 py = viewPos(pixel + ivec2(0, 1));
  vec3 n = cross(px - p, py - p);
  float len = length(n);
  return (len > 1e-8) ? n / len : vec3(0.0, 0.0, 1.0);
}

void main() {
  if (isOutline) {
    gl_FragColor = vec4(texture2D(colorTexture, vUv).rgb, 1.0);
    return;
  }
  ivec2 pixel = ivec2(gl_FragCoord.xy);
  vec3 color = texture2D(colorTexture, vUv).rgb;
  if (texelFetch(depthTexture, pixel, 0).r >= 0.9999) {
    gl_FragColor = vec4(color, 1.0);
    return;
  }
  vec3 centerPos = viewPos(pixel);
  float centerDepth = -centerPos.z;
  vec3 normalCenter = viewNormal(pixel, centerPos);
  float upFactor = clamp(dot(normalCenter, upView), 0.0, 1.0);
  int radius = int(mix(2.0, 4.0, centerDepth / zFar));
  const int SAMPLE_COUNT = 12;
  const ivec2 offsets[SAMPLE_COUNT] = ivec2[](
    ivec2(1, 0), ivec2(-1, 0), ivec2(0, 1), ivec2(0, -1),
    ivec2(1, 1), ivec2(-1, 1), ivec2(1, -1), ivec2(-1, -1),
    ivec2(2, 0), ivec2(-2, 0), ivec2(0, 2), ivec2(0, -2)
  );
  const float SLOPE_MIN = 0.08;
  const float SLOPE_MAX = 0.60;
  float occlusion = 0.0;
  for (int i = 0; i < SAMPLE_COUNT; i++) {
    ivec2 samplePixel = pixel + offsets[i] * radius;
    vec3 delta = viewPos(samplePixel) - centerPos;
    float dist = length(delta);
    float rise = (dist > 1e-6) ? dot(delta, normalCenter) / dist : 0.0;
    float contribution = 0.0;
    if (rise > SLOPE_MIN) {
      contribution = (rise - SLOPE_MIN) / (SLOPE_MAX - SLOPE_MIN);
      contribution = clamp(contribution, 0.0, 1.0);
      contribution = pow(contribution, 2.0);
    }
    occlusion += contribution;
  }
  float aoFactor = 1.0 - (occlusion / float(SAMPLE_COUNT)) * 0.6;
  float aoMin = mix(0.45, 0.70, upFactor);
  occlusion = clamp(aoFactor, aoMin, 1.0);
  gl_FragColor = vec4(color * occlusion, 1.0);
}
`;

export function ssaoMaterial() {
  return new THREE.ShaderMaterial({
    vertexShader: SSAO_VERTEX,
    fragmentShader: SSAO_FRAGMENT,
    uniforms: {
      colorTexture: { value: null },
      depthTexture: { value: null },
      invTexSize: { value: new THREE.Vector2(1, 1) },
      zFar: { value: 20000 },
      isOutline: { value: false },
      invProjectionMatrix: { value: new THREE.Matrix4() },
      upView: { value: new THREE.Vector3(0, 0, 1) },
    },
    depthTest: false,
    depthWrite: false,
    blending: THREE.NoBlending,
    transparent: false,
  });
}
