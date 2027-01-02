// libvgcode `Segments_Shadow_Caster_Vertex_Shader_ES` (`ShadersES.hpp:232-272`):
// one light-facing ribbon (two triangles) per segment, drawn instanced with the
// template `position.x` as the source `gl_VertexID` 0..5.
export const CASTER_VERTEX = /* glsl */ `
const vec3 UP = vec3(0, 0, 1);
const int CORNERS[6] = int[](0, 1, 2, 0, 2, 3);
uniform sampler2D position_tex;
uniform sampler2D height_width_angle_tex;
uniform sampler2D color_tex;
in uint aSegment;
out vec3 world_position;
flat out float alpha;
flat out int segment_id;

ivec2 tex_coord(sampler2D sampler, int id) {
  ivec2 tex_size = textureSize(sampler, 0);
  return (tex_size.y == 1) ? ivec2(id, 0) : ivec2(id % tex_size.x, id / tex_size.x);
}

vec4 fetch(sampler2D sampler, int id) {
  return texelFetch(sampler, tex_coord(sampler, id), 0);
}

void main() {
  int corner = CORNERS[int(position.x)];
  int id_a = int(aSegment);
  int id = corner < 2 ? id_a : id_a + 1;
  alpha = fetch(color_tex, id_a).a;
  segment_id = id_a;
  vec3 pos_a = fetch(position_tex, id_a).xyz;
  vec3 pos_b = fetch(position_tex, id_a + 1).xyz;
  vec3 line = pos_b - pos_a;
  float line_len = length(line);
  vec3 line_dir = line_len < 1e-4 ? vec3(1.0, 0.0, 0.0) : line / line_len;
  vec3 line_right_dir = abs(dot(line_dir, UP)) > 0.9 ? normalize(cross(vec3(1, 0, 0), line_dir)) : normalize(cross(line_dir, UP));
  vec3 line_up_dir = normalize(cross(line_right_dir, line_dir));
  vec3 to_light = vec3(viewMatrix[0][2], viewMatrix[1][2], viewMatrix[2][2]);
  vec3 side_dir = cross(to_light, line_dir);
  side_dir = dot(side_dir, side_dir) < 1e-8 ? line_right_dir : normalize(side_dir);
  vec2 height_width = fetch(height_width_angle_tex, id).xy;
  float half_extent = 0.5 * (height_width.y * abs(dot(line_right_dir, side_dir)) + height_width.x * abs(dot(line_up_dir, side_dir)));
  float along = (corner < 2 ? -0.5 : 0.5) * height_width.y;
  float side = (corner == 0 || corner == 3) ? -1.0 : 1.0;
  vec3 pos = (corner < 2 ? pos_a : pos_b) + along * line_dir + side * half_extent * side_dir + modelMatrix[3].xyz;
  world_position = pos;
  gl_Position = projectionMatrix * (viewMatrix * vec4(pos, 1.0));
}
`;

// libvgcode `Segments_Shadow_Caster_Fragment_Shader_ES` (`ShadersES.hpp:285-301`):
// depth only, with the ordered Bayer discard for translucent segments.
export const CASTER_FRAGMENT = /* glsl */ `
precision highp float;
precision highp int;
uniform vec4 clipping_plane;
in vec3 world_position;
flat in float alpha;
flat in int segment_id;
out vec4 fragment_color;
const float BAYER[16] = float[](0.0, 8.0, 2.0, 10.0, 12.0, 4.0, 14.0, 6.0, 3.0, 11.0, 1.0, 9.0, 15.0, 7.0, 13.0, 5.0);
void main() {
  if (dot(vec4(world_position, 1.0), clipping_plane) < 0.0)
    discard;
  ivec2 cell = (ivec2(gl_FragCoord.xy) + ivec2(segment_id, segment_id >> 2)) & 3;
  if (alpha < 1.0 && (BAYER[4 * cell.y + cell.x] + 0.5) / 16.0 > alpha)
    discard;
  fragment_color = vec4(0.0);
}
`;
