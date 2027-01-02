import { KIND_OPTION } from "@ares-slicer/wasm";

// libvgcode `Segments_Vertex_Shader_ES` (`ShadersES.hpp:13-230`, POINTY_CAPS and
// FIX_TWISTING): instance `n` is the enabled segment `id_a = aSegment[n]` to
// `id_b = id_a + 1` (`segment_index_tex`, `ShadersES.hpp:94-97`), whose ends are
// fetched from the per-vertex textures. The `w` of the position texel holds the
// vertex layer plus 0.5 at a joint, and that of the heights/widths/angles texel
// the role or option kind, for the layer and visibility filter. The template
// vertex id arrives as `position.x`. A plate's moves are in its own coordinates;
// the mesh translation, the plate origin, moves them into world space
// (`GCodeProcessor::set_xy_offset`) like `cameraPosition` and `viewMatrix`; the
// model matrix is otherwise identity (`ViewerImpl.cpp:1300-1302`).
export const vertexShader = /* glsl */ `
#define POINTY_CAPS
#define FIX_TWISTING
uniform vec3 light_top_dir;
uniform float gloss_strength;
const float light_top_diffuse = 0.6 * 0.8;
const float light_top_specular = 0.6 * 0.25;
const float light_top_shininess = 20.0;
const vec3  light_front_dir = vec3(0.6985074, 0.1397015, 0.6985074);
const float light_front_diffuse = 0.6 * 0.2;
const float ambient = 0.2;
const float emission = 0.15;
const float REFERENCE_THICKNESS = 0.4;
const vec3 UP = vec3(0, 0, 1);
uniform sampler2D position_tex;
uniform sampler2D height_width_angle_tex;
uniform sampler2D color_tex;
// ORCA: section view (Shaders.hpp:40,60,235-237)
uniform vec4 clipping_plane;
in uint aSegment;
uniform vec2 uLayers;
uniform int uHiddenRoles;
uniform int uOptions;
out vec3 color;
out vec3 color_direct;
out vec3 cut_color_direct;
out vec3 world_position;
out vec3 shadow_normal;
flat out int segment_id;
flat out float alpha;

float direct_lighting(vec3 eye_position, vec3 eye_normal) {
  float top_diffuse = light_top_diffuse * max(dot(eye_normal, light_top_dir), 0.0);
  float front_diffuse = light_front_diffuse * max(dot(eye_normal, light_front_dir), 0.0);
  float top_specular = light_top_specular * pow(max(dot(-normalize(eye_position), reflect(-light_top_dir, eye_normal)), 0.0), light_top_shininess);
  return top_diffuse + front_diffuse + top_specular;
}

float diffuse_lighting(vec3 eye_normal) {
  return light_top_diffuse * max(dot(eye_normal, light_top_dir), 0.0) + light_front_diffuse * max(dot(eye_normal, light_front_dir), 0.0);
}

ivec2 tex_coord(sampler2D sampler, int id) {
  ivec2 tex_size = textureSize(sampler, 0);
  return (tex_size.y == 1) ? ivec2(id, 0) : ivec2(id % tex_size.x, id / tex_size.x);
}

vec4 fetch(sampler2D sampler, int id) {
  return texelFetch(sampler, tex_coord(sampler, id), 0);
}

bool hidden(float layer_with_joint, int kind) {
  float layer = floor(layer_with_joint);
  if (layer < uLayers.x || layer > uLayers.y) return true;
  if (kind >= ${KIND_OPTION}) return ((uOptions >> (kind - ${KIND_OPTION})) & 1) == 0;
  return ((uHiddenRoles >> kind) & 1) == 1;
}

void main() {
  int id_a = int(aSegment);
  int id_b = id_a + 1;
  vec4 position_layer_b = fetch(position_tex, id_b);
  vec4 height_width_angle_kind_b = fetch(height_width_angle_tex, id_b);
  if (hidden(position_layer_b.w, int(height_width_angle_kind_b.w))) {
    gl_Position = vec4(2.0, 2.0, 2.0, 1.0);
    return;
  }
  int vertex_id = int(position.x);
  vec3 origin = modelMatrix[3].xyz;
  vec3 local_a = fetch(position_tex, id_a).xyz;
  vec3 local_b = position_layer_b.xyz;
  vec3 pos_a = local_a + origin;
  vec3 pos_b = local_b + origin;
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
  // the direction of the path across each joint, for the caps below; the fragment shader cuts the
  // segment at its joints. The w of a position carries 0.5 at a joint, see extract_pos_and_or_hwa().
  float raw_alpha = fetch(color_tex, id_a).a;
  vec3 joint_prev = vec3(0.0);
  vec3 joint_next = vec3(0.0);
  int tex_count = textureSize(position_tex, 0).x * textureSize(position_tex, 0).y;
  if (raw_alpha < 1.0 || gloss_strength > 0.0) {
    if (id_a > 0 && fract(fetch(position_tex, id_a).w) > 0.25) {
      vec3 prev = local_a - fetch(position_tex, id_a - 1).xyz;
      // past the vertex repeated in place that starts a split path
      if (dot(prev, prev) < 1e-4 && id_a > 1)
        prev = local_a - fetch(position_tex, id_a - 2).xyz;
      vec3 n = dot(prev, prev) > 1e-8 ? normalize(prev) + line_dir : vec3(0.0);
      if (dot(n, n) > 1e-4)
        joint_prev = prev;
    }
    if (id_b + 1 < tex_count && fract(fetch(position_tex, id_b).w) > 0.25) {
      vec3 next = fetch(position_tex, id_b + 1).xyz - local_b;
      if (dot(next, next) < 1e-4 && id_b + 2 < tex_count)
        next = fetch(position_tex, id_b + 2).xyz - local_b;
      vec3 n = dot(next, next) > 1e-8 ? line_dir + normalize(next) : vec3(0.0);
      if (dot(n, n) > 1e-4)
        joint_next = next;
    }
  }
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
  vec3 endpoint_pos = vertex_id < 4 ? pos_a : pos_b;
  vec3 hwa_a = fetch(height_width_angle_tex, id_a).xyz;
  vec3 hwa_b = height_width_angle_kind_b.xyz;
  vec3 height_width_angle = vertex_id < 4 ? hwa_a : hwa_b;
  // across the vertex repeated in place that starts a split path, a cut joint keeps no angle. The
  // caps take it from the joint, to fill the outside of the turn as at any other joint.
  vec3 joint_other = vertex_id < 4 ? joint_prev : joint_next;
  if (height_width_angle.z == 0.0 && dot(joint_other, joint_other) > 0.0) {
    vec3 into = vertex_id < 4 ? joint_other : line;
    vec3 onto = vertex_id < 4 ? line : joint_other;
    height_width_angle.z = atan(into.x * onto.y - into.y * onto.x, dot(into, onto));
  }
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
  // a filament's opacity is that of REFERENCE_THICKNESS mm of it, here the path of the view ray through the extrusion
  float alpha_out = raw_alpha;
  if (alpha_out < 1.0) {
    vec2 hw = fetch(height_width_angle_tex, id_a).xy;
    float path = 1.0 / max(abs(dot(camera_view_dir, line_up_dir)) / hw.x + abs(dot(camera_view_dir, line_right_dir)) / hw.y, 1e-3);
    alpha_out = min(1.0 - pow(1.0 - alpha_out, min(path / REFERENCE_THICKNESS, 16.0)), 0.999);
  }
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
  vec3 color_base = fetch(color_tex, color_id).rgb;
  color = color_base * (ambient + emission);
  color_direct = color_base * ((alpha_out < 1.0 || gloss_strength > 0.0) ? diffuse_lighting(eye_normal) : direct_lighting(eye_position, eye_normal));
  cut_color_direct = clipping_plane.xyz == vec3(0.0) ? vec3(0.0) :
    color_base * ((alpha_out < 1.0 || gloss_strength > 0.0) ? diffuse_lighting(mat3(viewMatrix) * -clipping_plane.xyz) :
                                direct_lighting(eye_position, mat3(viewMatrix) * -clipping_plane.xyz));
  world_position = pos;
  shadow_normal = eye_normal;
  segment_id = id_a;
  alpha = alpha_out;
  gl_Position = projectionMatrix * vec4(eye_position, 1.0);
}
`;

// libvgcode `Segments_Fragment_Shader_ES` (`ShadersES.hpp:303-460`): one path for
// both modes; the caller's uniforms (tone, shadow, gloss) only change its input.
export const fragmentShader = /* glsl */ `
precision highp sampler2D;
// ORCA: section view - only camera-facing faces are drawn, so cut faces are ray cast
// (Shaders.hpp:320,378-450).
uniform int uPass;
uniform vec4 clipping_plane;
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
const float GLOSS_SHININESS = 80.0;
in vec3 color;
in vec3 color_direct;
in vec3 cut_color_direct;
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

// ORCA: section view - where the view ray meets the plane, if inside the extrusion's diamond section
bool find_cut(out vec3 cut) {
  // parallel rays for an orthographic projection
  vec3 ray = isOrthographic ? -vec3(viewMatrix[0][2], viewMatrix[1][2], viewMatrix[2][2]) : normalize(world_position - cameraPosition);
  float approach = dot(clipping_plane.xyz, ray);
  if (approach <= 0.0)
    return false;
  cut = world_position - dot(vec4(world_position, 1.0), clipping_plane) / approach * ray;
  vec3 pos_a = fetch(position_tex, segment_id).xyz;
  vec3 line = fetch(position_tex, segment_id + 1).xyz - pos_a;
  float length_sq = dot(line, line);
  float along = length_sq < 1e-8 ? -1.0 : dot(cut - pos_a, line) / length_sq;
  if (along < 0.0 || along > 1.0)
    return false;
  vec3 line_dir = line * inversesqrt(length_sq);
  vec3 right_dir = abs(dot(line_dir, UP)) > 0.9 ? normalize(cross(vec3(1, 0, 0), line_dir)) : normalize(cross(line_dir, UP));
  vec3 offset = cut - pos_a - along * line;
  vec2 half_height_width = 0.5 * mix(fetch(height_width_angle_tex, segment_id).xy, fetch(height_width_angle_tex, segment_id + 1).xy, along);
  return abs(dot(offset, right_dir)) / half_height_width.y + abs(dot(offset, cross(right_dir, line_dir))) / half_height_width.x <= 1.0;
}

bool beyond_joint(int id, vec3 pos, vec3 line_dir, int step) {
  int size = textureSize(position_tex, 0).x * textureSize(position_tex, 0).y;
  if (id + step < 0 || id + step >= size || fract(fetch(position_tex, id).w) <= 0.25)
    return false;
  vec3 dir = float(step) * (fetch(position_tex, id + step).xyz - pos);
  if (dot(dir, dir) < 1e-4 && id + 2 * step >= 0 && id + 2 * step < size)
    dir = float(step) * (fetch(position_tex, id + 2 * step).xyz - pos);
  vec3 n = dot(dir, dir) > 1e-8 ? normalize(dir) + line_dir : vec3(0.0);
  return dot(n, n) > 1e-4 && float(step) * dot(normalize(n), world_position - pos) > 0.02;
}

void main() {
  if (uPass == 1 && alpha < 1.0) discard;
  if (uPass == 2 && alpha >= 1.0) discard;
  if (alpha < 1.0 || gloss_strength > 0.0) {
    vec3 pos_a = fetch(position_tex, segment_id).xyz;
    vec3 pos_b = fetch(position_tex, segment_id + 1).xyz;
    vec3 line_dir = normalize(pos_b - pos_a);
    if (beyond_joint(segment_id, pos_a, line_dir, -1) || beyond_joint(segment_id + 1, pos_b, line_dir, 1))
      discard;
  }
  vec3 c;
  vec3 position = world_position;
  vec3 normal = shadow_normal;
  bool cut_face = false;
  float shade;
  if (dot(vec4(world_position, 1.0), clipping_plane) >= 0.0) {
    shade = shadow_shade(position, normal);
    c = color + color_direct * shade;
  } else {
    if (!find_cut(position))
      discard;
    cut_face = true;
    normal = mat3(viewMatrix) * -clipping_plane.xyz;
    shade = shadow_shade(position, normal);
    c = color + cut_color_direct * shade;
  }
  c *= exposure;
  c = mix(vec3(dot(c, LUMA)), c, saturation);
  float gloss = 0.0;
  if (gloss_strength > 0.0) {
    vec3 across = normalize(normal);
    vec3 start = fetch(position_tex, segment_id).xyz;
    vec3 line = fetch(position_tex, segment_id + 1).xyz - start;
    float length_sq = dot(line, line);
    if (!cut_face && length_sq > 1e-8) {
      float t = clamp(dot(position - start, line) / length_sq, 0.0, 1.0);
      vec2 half_height_width = 0.5 * mix(fetch(height_width_angle_tex, segment_id).xy, fetch(height_width_angle_tex, segment_id + 1).xy, t);
      vec3 radial = position - start - t * line;
      vec3 n = vec3(radial.xy / (half_height_width.y * half_height_width.y), radial.z / (half_height_width.x * half_height_width.x));
      n = dot(n, n) > 1e-12 ? normalize(n) : UP;
      across = mat3(viewMatrix) * (n - dot(n, line) / length_sq * line);
    }
    vec3 v = isOrthographic ? vec3(0.0, 0.0, 1.0) : -normalize((viewMatrix * vec4(position, 1.0)).xyz);
    gloss = dot(across, across) > 1e-8 ? gloss_strength * dot(across, across) * pow(max(dot(v, reflect(-light_top_dir, normalize(across))), 0.0), GLOSS_SHININESS) * shade : 0.0;
  }
  if (alpha == 1.0) {
    fragment_color = vec4(clamp(c + gloss, 0.0, 1.0), 1.0);
    return;
  }
  fragment_color = vec4(clamp(c, 0.0, 1.0) * alpha + gloss, alpha);
}
`;
