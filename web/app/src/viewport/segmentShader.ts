import { KIND_OPTION } from "@ares-slicer/wasm";

// libvgcode `Segments_Vertex_Shader_ES` (`ShadersES.hpp:13-230`, POINTY_CAPS and
// FIX_TWISTING): instance `n` is the enabled segment `id_a = aSegment[n]` to
// `id_b = id_a + 1` (`segment_index_tex`, `ShadersES.hpp:94-97`), whose ends are
// fetched from the per-vertex textures. The `w` of the position texel holds the
// vertex layer and that of the heights/widths/angles texel the role or option kind,
// for the layer and visibility filter. The template vertex id arrives as
// `position.x`. A plate's moves are in its own coordinates; the mesh translation, the plate
// origin, moves them into world space (`GCodeProcessor::set_xy_offset`) like `cameraPosition`
// and `viewMatrix`; the model matrix is otherwise identity (`ViewerImpl.cpp:1300-1302`).
export const vertexShader = /* glsl */ `
#define POINTY_CAPS
#define FIX_TWISTING
uniform bool uRealistic;
uniform vec3 light_top_dir;
uniform float gloss_strength;
const float light_top_diffuse = 0.6 * 0.8;
const float light_top_specular = 0.6 * 0.125;
const float light_top_shininess = 20.0;
const vec3  light_front_dir = vec3(0.6985074, 0.1397015, 0.6985074);
const float light_front_diffuse = 0.6 * 0.3;
const float ambient = 0.3;
const float emission = 0.15;
const vec3 UP = vec3(0, 0, 1);
uniform sampler2D position_tex;
uniform sampler2D height_width_angle_tex;
uniform sampler2D color_tex;
in uint aSegment;
uniform vec2 uLayers;
uniform int uHiddenRoles;
uniform int uOptions;
out vec3 color;
out vec3 color_direct;
out vec3 world_position;
out vec3 shadow_normal;
flat out int segment_id;
flat out float alpha;

float lighting(vec3 eye_position, vec3 eye_normal) {
  float top_diffuse = light_top_diffuse * max(dot(eye_normal, light_top_dir), 0.0);
  float front_diffuse = light_front_diffuse * max(dot(eye_normal, light_front_dir), 0.0);
  float top_specular = light_top_specular * pow(max(dot(-normalize(eye_position), reflect(-light_top_dir, eye_normal)), 0.0), light_top_shininess);
  return ambient + top_diffuse + front_diffuse + top_specular + emission;
}

float direct_lighting_real(vec3 eye_position, vec3 eye_normal) {
  float top_diffuse = light_top_diffuse * max(dot(eye_normal, light_top_dir), 0.0);
  float front_diffuse = light_front_diffuse * max(dot(eye_normal, light_front_dir), 0.0);
  float top_specular = 0.6 * 0.25 * pow(max(dot(-normalize(eye_position), reflect(-light_top_dir, eye_normal)), 0.0), light_top_shininess);
  return top_diffuse + front_diffuse + top_specular;
}

float diffuse_lighting(vec3 eye_normal) {
  return light_top_diffuse * max(dot(eye_normal, light_top_dir), 0.0) + light_front_diffuse * max(dot(eye_normal, light_front_dir), 0.0);
}

ivec2 tex_coord(sampler2D sampler, int id) {
  ivec2 tex_size = textureSize(sampler, 0);
  return (tex_size.y == 1) ? ivec2(id, 0) : ivec2(id % tex_size.x, id / tex_size.x);
}

bool hidden(float layer, int kind) {
  if (layer < uLayers.x || layer > uLayers.y) return true;
  if (kind >= ${KIND_OPTION}) return ((uOptions >> (kind - ${KIND_OPTION})) & 1) == 0;
  return ((uHiddenRoles >> kind) & 1) == 1;
}

void main() {
  int id_a = int(aSegment);
  int id_b = id_a + 1;
  vec4 position_layer_b = texelFetch(position_tex, tex_coord(position_tex, id_b), 0);
  vec4 height_width_angle_kind_b = texelFetch(height_width_angle_tex, tex_coord(height_width_angle_tex, id_b), 0);
  if (hidden(position_layer_b.w, int(height_width_angle_kind_b.w))) {
    gl_Position = vec4(2.0, 2.0, 2.0, 1.0);
    return;
  }
  int vertex_id = int(position.x);
  vec3 origin = modelMatrix[3].xyz;
  vec3 pos_a = texelFetch(position_tex, tex_coord(position_tex, id_a), 0).xyz + origin;
  vec3 pos_b = position_layer_b.xyz + origin;
  vec3 line = pos_b - pos_a;
  // directions of the line box in world space
  float line_len = length(line);
  vec3 line_dir;
  if (line_len < 1e-4)
    line_dir = vec3(1.0, 0.0, 0.0);
  else
    line_dir = line / line_len;
  vec3 line_right_dir;
  if (abs(dot(line_dir, UP)) > 0.9) {
    // For vertical lines, the width and height should be same, there is no concept of up and down.
    // For simplicity, the code will expand width in the x axis, and height in the y axis
    line_right_dir = normalize(cross(vec3(1, 0, 0), line_dir));
  }
  else
    line_right_dir = normalize(cross(line_dir, UP));
  vec3 line_up_dir = normalize(cross(line_right_dir, line_dir));
  const vec2 horizontal_vertical_view_signs_array[16] = vec2[](
    //horizontal view (from right)
    vec2(1.0, 0.0),
    vec2(0.0, 1.0),
    vec2(0.0, 0.0),
    vec2(0.0, -1.0),
    vec2(0.0, -1.0),
    vec2(1.0, 0.0),
    vec2(0.0, 1.0),
    vec2(0.0, 0.0),
    // vertical view (from top)
    vec2(0.0, 1.0),
    vec2(-1.0, 0.0),
    vec2(0.0, 0.0),
    vec2(1.0, 0.0),
    vec2(1.0, 0.0),
    vec2(0.0, 1.0),
    vec2(-1.0, 0.0),
    vec2(0.0, 0.0)
    );
  vec3 hwa_a = texelFetch(height_width_angle_tex, tex_coord(height_width_angle_tex, id_a), 0).xyz;
  vec3 hwa_b = height_width_angle_kind_b.xyz;
  vec3 endpoint_pos = vertex_id < 4 ? pos_a : pos_b;
  vec3 height_width_angle = vertex_id < 4 ? hwa_a : hwa_b;
#ifdef FIX_TWISTING
  bool closer_a = dot(cameraPosition - pos_a, cameraPosition - pos_a) < dot(cameraPosition - pos_b, cameraPosition - pos_b);
  vec3 closer_pos = closer_a ? pos_a : pos_b;
  vec3 camera_view_dir = normalize(closer_pos - cameraPosition);
  vec3 closer_height_width_angle = closer_a ? hwa_a : hwa_b;
  vec3 diagonal_dir_border = normalize(closer_height_width_angle.x * line_up_dir + closer_height_width_angle.y * line_right_dir);
#else
  vec3 camera_view_dir = normalize(endpoint_pos - cameraPosition);
  vec3 diagonal_dir_border = normalize(height_width_angle.x * line_up_dir + height_width_angle.y * line_right_dir);
#endif
  bool is_vertical_view = abs(dot(camera_view_dir, line_up_dir)) / abs(dot(diagonal_dir_border, line_up_dir)) >
    abs(dot(camera_view_dir, line_right_dir)) / abs(dot(diagonal_dir_border, line_right_dir));
  vec2 signs = horizontal_vertical_view_signs_array[vertex_id + 8 * int(is_vertical_view)];
#ifndef POINTY_CAPS
  if (vertex_id == 2 || vertex_id == 7) signs = -horizontal_vertical_view_signs_array[(vertex_id - 2) + 8 * int(is_vertical_view)];
#endif
  float view_right_sign = sign(dot(-camera_view_dir, line_right_dir));
  float view_top_sign = sign(dot(-camera_view_dir, line_up_dir));
  float half_height = 0.5 * height_width_angle.x;
  float half_width = 0.5 * height_width_angle.y;
  vec3 horizontal_dir = half_width * line_right_dir;
  vec3 vertical_dir = half_height * line_up_dir;
  float horizontal_sign = signs.x * view_right_sign;
  float vertical_sign = signs.y * view_top_sign;
  vec3 pos = endpoint_pos + horizontal_sign * horizontal_dir + vertical_sign * vertical_dir;
  if (vertex_id == 2 || vertex_id == 7) {
    float line_dir_sign = (vertex_id == 2) ? -1.0 : 1.0;
    if (height_width_angle.z == 0.0) {
#ifdef POINTY_CAPS
      // There I add a cap to lines that do not have a following line
      // (or they have one, but perfectly aligned, so the cap is hidden inside the next line).
      pos += line_dir_sign * line_dir * half_width;
#endif
    }
    else {
      pos += line_dir_sign * line_dir * half_width * sin(abs(height_width_angle.z) * 0.5);
      pos += sign(height_width_angle.z) * horizontal_dir * cos(abs(height_width_angle.z) * 0.5);
    }
  }
  vec3 eye_position = (viewMatrix * vec4(pos, 1.0)).xyz;
  vec3 eye_normal = (viewMatrix * vec4(normalize(pos - endpoint_pos), 0.0)).xyz;
  int color_id = vertex_id < 4 ? id_a : id_b;
  vec3 color_base = texelFetch(color_tex, tex_coord(color_tex, color_id), 0).rgb;
  float raw_alpha = texelFetch(color_tex, tex_coord(color_tex, id_a), 0).a;
  world_position = pos;
  shadow_normal = eye_normal;
  segment_id = id_a;
  if (!uRealistic) {
    color = color_base * lighting(eye_position, eye_normal);
    color_direct = vec3(0.0);
    alpha = raw_alpha;
  } else {
    if (raw_alpha < 1.0) {
      vec2 hw = texelFetch(height_width_angle_tex, tex_coord(height_width_angle_tex, id_a), 0).xy;
      float path = 1.0 / max(abs(dot(camera_view_dir, line_up_dir)) / hw.x + abs(dot(camera_view_dir, line_right_dir)) / hw.y, 1e-3);
      alpha = min(1.0 - pow(1.0 - raw_alpha, min(path / 0.4, 16.0)), 0.999);
    } else alpha = raw_alpha;
    color = color_base * (ambient + emission);
    color_direct = color_base * ((alpha < 1.0 || gloss_strength > 0.0) ? diffuse_lighting(eye_normal) : direct_lighting_real(eye_position, eye_normal));
  }
  gl_Position = projectionMatrix * vec4(eye_position, 1.0);
}
`;

// libvgcode `Segments_Fragment_Shader_ES` (`ShadersES.hpp:303-460`): the legacy
// path is the old fragment output; realistic adds shadows, tone, gloss and
// premultiplied translucency.
export const fragmentShader = /* glsl */ `
precision highp sampler2D;
uniform bool uRealistic;
uniform int uPass;
uniform vec3 light_top_dir;
uniform float gloss_strength;
uniform sampler2D shadow_map;
uniform mat4 shadow_light_vp;
uniform float shadow_intensity;
uniform float shadow_map_texel;
uniform float exposure;
uniform float saturation;
uniform sampler2D position_tex;
uniform sampler2D height_width_angle_tex;
const vec3 UP = vec3(0, 0, 1);
const vec3 LUMA = vec3(0.2126, 0.7152, 0.0722);
in vec3 color;
in vec3 color_direct;
in vec3 world_position;
in vec3 shadow_normal;
flat in int segment_id;
flat in float alpha;
out vec4 fragment_color;

float shadow_shade(vec3 position, vec3 normal) {
  if (shadow_intensity <= 0.0)
    return 1.0;
  vec4 lp = shadow_light_vp * vec4(position, 1.0);
  vec3 proj = lp.xyz / lp.w;
  proj = proj * 0.5 + 0.5;
  if (proj.z > 1.0)
    return 1.0;
  float NdotL = dot(normalize(normal), light_top_dir);
  float bias = mix(0.0004, 0.004, clamp(1.0 - NdotL, 0.0, 1.0));
  float sum = 0.0;
  for (int x = -2; x <= 2; ++x) {
    for (int y = -2; y <= 2; ++y) {
      float closest = texture(shadow_map, proj.xy + vec2(float(x), float(y)) * shadow_map_texel).r;
      sum += (proj.z - bias > closest) ? 1.0 : 0.0;
    }
  }
  return 1.0 - shadow_intensity * (sum / 25.0);
}

vec4 fetch(sampler2D sampler, int id) {
  ivec2 tex_size = textureSize(sampler, 0);
  return texelFetch(sampler, (tex_size.y == 1) ? ivec2(id, 0) : ivec2(id % tex_size.x, id / tex_size.x), 0);
}

void main() {
  if (!uRealistic) {
    fragment_color = vec4(color, alpha);
    return;
  }
  if (uPass == 1 && alpha < 1.0) discard;
  if (uPass == 2 && alpha >= 1.0) discard;
  float shade = shadow_shade(world_position, shadow_normal);
  vec3 c = color + color_direct * shade;
  c *= exposure;
  c = mix(vec3(dot(c, LUMA)), c, saturation);
  float gloss = 0.0;
  if (gloss_strength > 0.0) {
    vec3 across = normalize(shadow_normal);
    vec3 start = fetch(position_tex, segment_id).xyz;
    vec3 line = fetch(position_tex, segment_id + 1).xyz - start;
    float length_sq = dot(line, line);
    if (length_sq > 1e-8) {
      float t = clamp(dot(world_position - start, line) / length_sq, 0.0, 1.0);
      vec2 half_height_width = 0.5 * mix(fetch(height_width_angle_tex, segment_id).xy, fetch(height_width_angle_tex, segment_id + 1).xy, t);
      vec3 radial = world_position - start - t * line;
      vec3 n = vec3(radial.xy / (half_height_width.y * half_height_width.y), radial.z / (half_height_width.x * half_height_width.x));
      n = dot(n, n) > 1e-12 ? normalize(n) : UP;
      across = mat3(viewMatrix) * (n - dot(n, line) / length_sq * line);
    }
    vec3 v = -normalize((viewMatrix * vec4(world_position, 1.0)).xyz);
    gloss = dot(across, across) > 1e-8 ? gloss_strength * dot(across, across) * pow(max(dot(v, reflect(-light_top_dir, normalize(across))), 0.0), 80.0) * shade : 0.0;
  }
  if (alpha == 1.0) {
    fragment_color = vec4(clamp(c + gloss, 0.0, 1.0), 1.0);
    return;
  }
  fragment_color = vec4(clamp(c, 0.0, 1.0) * alpha + gloss, alpha);
}
`;
