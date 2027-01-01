#pragma once
#include "libslic3r/TriangleMesh.hpp"
#include <array>
#include <cstdint>
#include <functional>
#include <memory>
#include <string>
#include <utility>
#include <vector>

namespace Slic3r {

using Vec2f = Eigen::Matrix<float, 2, 1, Eigen::DontAlign>;
using Vec2d = Eigen::Matrix<double, 2, 1, Eigen::DontAlign>;

static constexpr size_t TEXTURE_DISPLACEMENT_MAX_LAYERS = 8;
static constexpr float TRIPLANAR_BLEND_SHARPNESS = 4.f;

enum class TextureTileMethod : int { Repeat = 0, MirroredRepeat = 1 };
enum class TextureProjectionMethod : int {
    Triplanar = 0,
    Cylindrical = 1,
    Spherical = 2,
    LSCM = 3,
    ViewProjected = 4,
    ModelUV = 5,
};
enum class TextureBlendMode : int { Add = 0, Subtract = 1, Multiply = 2, Divide = 3, Override = 4 };

struct TextureAdjustments {
    float brightness = 0.f;
    float contrast = 0.f;
    float sharpness = 0.f;
    float blur = 0.f;
    float hue_deg = 0.f;
    bool identity() const {
        return brightness == 0.f && contrast == 0.f && sharpness == 0.f && blur == 0.f && hue_deg == 0.f;
    }
    bool operator==(const TextureAdjustments &o) const {
        return brightness == o.brightness && contrast == o.contrast && sharpness == o.sharpness &&
               blur == o.blur && hue_deg == o.hue_deg;
    }
    bool operator!=(const TextureAdjustments &o) const { return !(*this == o); }
};

struct TextureIsland {
    Vec2f offset = Vec2f::Zero();
    float rotation_deg = 0.f;
    float scale = 1.f;
};

struct TextureDisplacementLayer {
    int slot = -1;
    std::string name;
    std::string path;
    std::string path_in_3mf;
    std::shared_ptr<std::vector<unsigned char>> image_data;
    float depth_mm = 0.4f;
    float tiling_scale = 12.5f;
    float rotation_deg = 0.f;
    Vec2f offset = Vec2f::Zero();
    bool invert = false;
    float midlevel = 0.f;
    float smoothing = 0.f;
    bool edge_smoothing = false;
    float edge_smoothing_amount = 0.5f;
    bool auto_connect_islands = true;
    bool tile_enabled = true;
    TextureTileMethod tile_method = TextureTileMethod::Repeat;
    TextureProjectionMethod projection_method = TextureProjectionMethod::Triplanar;
    float lscm_seam_angle_deg = 30.f;
    float island_padding_mm = -1.f;
    std::vector<std::pair<int, int>> lscm_seam_edges;
    Vec3f view_project_right = Vec3f::UnitX();
    Vec3f view_project_up = Vec3f::UnitY();
    bool view_project_projective = false;
    std::array<float, 12> view_project_matrix{};
    std::vector<TextureIsland> islands;
    std::vector<int> island_groups;
    std::vector<std::pair<int, Vec2f>> lscm_uv_overrides;
    TextureAdjustments preview_adjust;
    TextureBlendMode blend_mode = TextureBlendMode::Add;
    bool color_enabled = false;
    bool empty() const { return !image_data || image_data->empty(); }
};

struct TextureDisplacementOptions {
    bool displace_border = true;
    bool smooth_enabled = false;
    float smooth_strength = 0.3f;
    int smooth_iterations = 2;
    bool smooth_skip_border = true;
    bool pipeline_v2 = true;
    float v2_refine_mm = 0.f;
    bool v2_regularize = false;
    int v2_max_triangles_k = -1;
    bool v2_relocate = false;
    bool v2_flip_edges = true;
    bool color_mix_enabled = true;
    int color_despeckle = 2;
    int color_mix_count = 8;
    int active_slot = 0;
    int panel_mode = 0;
};

struct TextureDetail {
    float mean_gradient = 0.f;
    float sharp_fraction = 0.f;
    float pixels_per_edge = 4.f;
    float flat_share = 0.f;
    bool flat_colors = false;
};

struct V2Resolution {
    float edge_mm = 0.f;
    int budget_k = 0;
    float texel_mm = 0.f;
    float pixels_per_edge = 0.f;
    bool budget_bound = false;
};

struct DecodedHeightTexture {
    std::vector<uint8_t> pixels;
    std::vector<uint8_t> rgb;
    int width = 0;
    int height = 0;
    bool empty() const { return width <= 0 || height <= 0 || pixels.empty(); }
    bool has_color() const { return !empty() && rgb.size() == size_t(width) * size_t(height) * 3; }
    float sample(const Vec2f &uv, bool tile_enabled = true, TextureTileMethod tile_method = TextureTileMethod::Repeat) const;
    Vec3f sample_color(const Vec2f &uv, bool tile_enabled = true, TextureTileMethod tile_method = TextureTileMethod::Repeat) const;
    struct TexelTap { int x0 = 0, y0 = 0, x1 = 0, y1 = 0; float tx = 0.f, ty = 0.f; };
    bool texel_tap(const Vec2f &uv, bool tile_enabled, TextureTileMethod tile_method, TexelTap &out) const;
};

struct ModelInstance { Transform3d matrix = Transform3d::Identity(); Transform3d get_matrix() const { return matrix; } };
struct ModelObject { std::vector<const ModelInstance *> instances; };
struct ModelVolume {
    const ModelObject *object = nullptr;
    Transform3d matrix = Transform3d::Identity();
    const ModelObject *get_object() const { return object; }
    Transform3d get_matrix() const { return matrix; }
};

bool height_texture_has_color(const TextureDisplacementLayer &layer);
DecodedHeightTexture decode_height_texture(const TextureDisplacementLayer &layer, bool keep_decoded = true);
DecodedHeightTexture apply_texture_adjustments(const DecodedHeightTexture &src, const TextureAdjustments &adj);
float adjustment_blur_radius(float blur, int width, int height);
DecodedHeightTexture downscale_height_texture(const DecodedHeightTexture &src, int max_px);
TextureDetail analyze_texture_detail(const TextureDisplacementLayer &layer);
V2Resolution recommend_v2_resolution(const indexed_triangle_set &mesh,
                                     const std::vector<TextureDisplacementLayer> &layers,
                                     const Transform3d &volume_to_world = Transform3d::Identity());
Vec2f project_planar(const Vec3f &position, const Vec3f &normal);
Vec2f apply_uv_transform(const Vec2f &planar, const TextureDisplacementLayer &layer, float aspect, bool normalized_uv);
float blend_displacement(float accumulated, float value, TextureBlendMode mode);
bool project_uv_projective(const std::array<float, 12> &m, const Vec3f &position, Vec2f &uv);
float sample_layer_height(const DecodedHeightTexture &texture, const TextureDisplacementLayer &layer,
                          const Vec3f &position, const Vec3f &normal,
                          const Vec3f &patch_center, const Vec3f &patch_axis, const Vec2f *lscm_uv);
bool sample_layer_color(const DecodedHeightTexture &texture, const TextureDisplacementLayer &layer,
                        const Vec3f &position, const Vec3f &normal, Vec3f &out, const Vec3f &patch_center,
                        const Vec3f &patch_axis, const Vec2f *lscm_uv);
std::vector<Vec3f> texture_displacement_vertex_normals(const indexed_triangle_set &its);
void texture_displacement_patch_frame(const indexed_triangle_set &patch, const std::vector<Vec3f> &vertex_normals,
                                      Vec3f &center, Vec3f &axis, Vec3f &average_normal);
Transform3d texture_displacement_bake_frame(const Transform3d &volume_to_world, const Vec3d &anchor);
Transform3d texture_displacement_bake_frame(const Transform3d &volume_to_world);
Transform3d texture_displacement_volume_to_world(const ModelVolume &volume);

} // namespace Slic3r
