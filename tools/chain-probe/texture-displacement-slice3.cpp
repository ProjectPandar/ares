// Slice 3 oracle modes: PNG decode + height-texture decode (original PNGReadWrite.cpp and
// TextureDisplacement.cpp functions extracted from the pinned 2.5.5 source at build time).
#include <mutex>
#include <tbb/blocked_range.h>
#include <tbb/parallel_for.h>
#include <tbb/parallel_sort.h>
#include "texture-displacement-slice3.hpp"
#include "libslic3r/PNGReadWrite.hpp"
#include "libslic3r/TextureBake/TextureBakePipeline.hpp"
#include "libslic3r/TextureBake/TextureBakeMesh.hpp"
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <fstream>
#include <iostream>
#include <string>
#include <vector>
#include <algorithm>
#include <utility>
#include <functional>
#include <memory>
#include <cmath>
#include <numeric>

#include "oracle-deltae.inc"

namespace Slic3r { std::string blend_color_multi(const std::vector<std::string> &, const std::vector<int> &); }
namespace Slic3r::GUI {
using Vec3f = Slic3r::Vec3f;
struct PrintableColor {
    Vec3f rgb = Vec3f::Zero();
    int a = 0, b = 0, num = 1, den = 1;
    bool is_mix() const { return a != b; }
    int a_percent() const { return int(std::lround(100.0 * double(num) / double(den))); }
};
using PaletteEntry = PrintableColor;
using ColorQuantizeFn = std::function<int(const Vec3f &)>;
constexpr int PALETTE_LUT_EDGE = 24;
constexpr float PREFER_PURE_DE = 2.f;
constexpr size_t MIX_TARGET_SAMPLES = size_t(1) << 20;
constexpr size_t MIX_TARGET_BINS = 256;
constexpr float MIN_MIX_GAIN = 0.05f;
struct ColorRGB {
    float r_ = 0.f, g_ = 0.f, b_ = 0.f;
    ColorRGB() = default;
    ColorRGB(float r, float g, float b) : r_(r), g_(g), b_(b) {}
    float r() const { return r_; }
    float g() const { return g_; }
    float b() const { return b_; }
};
struct ColorRGBA {
    float r_ = 1.f, g_ = 1.f, b_ = 1.f, a_ = 1.f;
    ColorRGBA() = default;
    ColorRGBA(float r, float g, float b, float a) : r_(r), g_(g), b_(b), a_(a) {}
    float r() const { return r_; }
    float g() const { return g_; }
    float b() const { return b_; }
    float a() const { return a_; }
    unsigned char r_uchar() const { return static_cast<unsigned char>(r_ * 255.0f); }
    unsigned char g_uchar() const { return static_cast<unsigned char>(g_ * 255.0f); }
    unsigned char b_uchar() const { return static_cast<unsigned char>(b_ * 255.0f); }
};
inline std::string encode_color(const ColorRGBA &c) {
    char buf[16];
    std::snprintf(buf, sizeof(buf), "#%02X%02X%02X", c.r_uchar(), c.g_uchar(), c.b_uchar());
    return buf;
}
inline bool decode_color(const std::string &text, ColorRGB &out) {
    if (text.size() != 7 || text[0] != '#') return false;
    auto digit = [](char ch) -> int {
        if (ch >= '0' && ch <= '9') return ch - '0';
        if (ch >= 'A' && ch <= 'F') return ch - 'A' + 10;
        if (ch >= 'a' && ch <= 'f') return ch - 'a' + 10;
        return -1;
    };
    float values[3];
    for (int i = 0; i < 3; ++i) {
        const int hi = digit(text[size_t(1 + i * 2)]);
        const int lo = digit(text[size_t(2 + i * 2)]);
        if (hi < 0 || lo < 0) return false;
        values[i] = float(hi * 16 + lo) * (1.0f / 255.0f);
    }
    out = ColorRGB(values[0], values[1], values[2]);
    return true;
}
struct MixTarget {
    Vec3f lab = Vec3f::Zero();
    float weight = 0.f;
};
struct GLGizmoTextureDisplacement {
    using PaletteEntry = GUI::PrintableColor;
    using MixTarget = GUI::MixTarget;
    static ColorQuantizeFn make_palette_quantizer(const std::vector<PaletteEntry> &palette);
    static std::vector<MixTarget> mix_targets(const std::vector<TextureDisplacementLayer> &layers);
    static std::vector<PaletteEntry> rank_mixes(const std::vector<ColorRGBA> &filaments, const std::vector<MixTarget> &targets, int limit);
    static std::vector<PaletteEntry> pick_mixes(const std::vector<PaletteEntry> &ranking, int count, int free_slots,
                                                const std::function<bool(const PaletteEntry &)> &reusable);
};
#include "oracle-palette.inc"
}

namespace Slic3r {
std::vector<Vec3i32> its_face_neighbors(const indexed_triangle_set &its)
{
    const auto &indices = its.indices;
    if (indices.empty()) return {};
    std::vector<std::vector<uint32_t>> vertex_faces(its.vertices.size());
    for (size_t f = 0; f < indices.size(); ++f)
        for (int k = 0; k < 3; ++k) {
            if (indices[f][k] >= 0 && size_t(indices[f][k]) < vertex_faces.size())
                vertex_faces[size_t(indices[f][k])].push_back(uint32_t(f));
        }
    const int no_value = -1;
    std::vector<Vec3i32> neighbors(indices.size(), Vec3i32(no_value, no_value, no_value));
    for (size_t f = 0; f < indices.size(); ++f) {
        for (int e = 0; e < 3; ++e) {
            if (neighbors[f][e] != no_value) continue;
            const int e0 = indices[f][e];
            const int e1 = indices[f][(e + 1) % 3];
            for (uint32_t other : vertex_faces[size_t(e0)]) {
                if (other <= f) continue;
                const auto &of = indices[other];
                int vi = -1;
                for (int k = 0; k < 3; ++k) if (of[k] == e1) vi = k;
                if (vi < 0) continue;
                if (e0 != of[(vi + 1) % 3]) continue;
                if (neighbors[other][vi] != no_value) continue;
                neighbors[f][e] = int(other);
                neighbors[other][vi] = int(f);
                break;
            }
        }
    }
    return neighbors;
}
std::vector<Vec3f> its_face_normals(const indexed_triangle_set &its)
{
    std::vector<Vec3f> out;
    out.reserve(its.indices.size());
    for (const auto &t : its.indices) {
        const Vec3f &a = its.vertices[size_t(t[0])];
        const Vec3f &b = its.vertices[size_t(t[1])];
        const Vec3f &c = its.vertices[size_t(t[2])];
        Vec3f n = (b - a).cross(c - b).normalized();
        out.push_back(n.normalized());
    }
    return out;
}
}

namespace Slic3r {
#include "oracle-functions.inc"
}

static void write_u32(std::ostream &o, uint32_t v) { o.write(reinterpret_cast<const char *>(&v), 4); }
static uint32_t as_u32(const char *s) { return static_cast<uint32_t>(std::strtoul(s, nullptr, 16)); }
static float as_f32(const char *s) {
    uint32_t b = as_u32(s);
    float f;
    std::memcpy(&f, &b, 4);
    return f;
}
static bool read_file(const char *path, std::vector<unsigned char> &bytes) {
    std::ifstream in(path, std::ios::binary);
    if (!in) return false;
    in.seekg(0, std::ios::end);
    const auto n = in.tellg();
    in.seekg(0, std::ios::beg);
    bytes.resize(static_cast<size_t>(n));
    if (n > 0) in.read(reinterpret_cast<char *>(bytes.data()), n);
    return true;
}


using namespace Slic3r;

struct PaintStringInput {
    uint32_t triangle;
    const char *text;
    uint32_t length;
};
struct PaintPiecesOut {
    float *vertices;
    uint32_t vertex_count;
    uint32_t *indices;
    int32_t *sources;
    uint32_t index_count;
};
struct PaintTreeOpaque;
extern "C" PaintPiecesOut *texture_paint_strict_pieces(const float *, uint32_t, const uint32_t *, uint32_t, const PaintStringInput *, uint32_t);
extern "C" void texture_paint_free(PaintPiecesOut *);
extern "C" PaintTreeOpaque *texture_paint_tree_build(const float *, uint32_t, const uint32_t *, uint32_t);
extern "C" float texture_paint_tree_closest(const PaintTreeOpaque *, const float *, uint32_t *, float *);
extern "C" int texture_paint_tree_any_in_radius(const PaintTreeOpaque *, const float *, float);
extern "C" void texture_paint_tree_free(PaintTreeOpaque *);

static int compactify_vertices(indexed_triangle_set &its)
{
    std::vector<int> vertex_map(its.vertices.size(), 0);
    for (const stl_triangle_vertex_indices &face : its.indices)
        for (int i = 0; i < 3; ++i)
            vertex_map[size_t(face(i))] = 1;
    int last = 0;
    for (int i = 0; i < int(vertex_map.size()); ++i)
        if (vertex_map[size_t(i)]) {
            if (last < i)
                its.vertices[size_t(last)] = its.vertices[size_t(i)];
            vertex_map[size_t(i)] = last++;
        }
    const int removed = int(its.vertices.size()) - last;
    if (removed) {
        its.vertices.erase(its.vertices.begin() + last, its.vertices.end());
        for (stl_triangle_vertex_indices &face : its.indices)
            for (int i = 0; i < 3; ++i)
                face(i) = vertex_map[size_t(face(i))];
        its.vertices.shrink_to_fit();
    }
    return removed;
}

int slice3_mode(int argc, char **argv) {
    if (argc < 4) return 2;
    const std::string mode = argv[1];
    std::vector<unsigned char> bytes;
    if (!read_file(argv[2], bytes)) return 3;
    std::ofstream out(argv[3], std::ios::binary);
    if (!out) return 3;
    using namespace Slic3r;
    const png::ReadBuf rb{bytes.data(), bytes.size()};
    if (mode == "s3_decodable") {
        write_u32(out, png::is_decodable_8bit_png(rb) ? 1u : 0u);
        return 0;
    }
    if (mode == "s3_is_png") {
        write_u32(out, png::is_png(rb) ? 1u : 0u);
        return 0;
    }
    if (mode == "s3_gray") {
        png::ImageGreyscale img;
        const bool ok = png::decode_png(rb, img);
        write_u32(out, ok ? 1u : 0u);
        if (ok) {
            write_u32(out, static_cast<uint32_t>(img.cols));
            write_u32(out, static_cast<uint32_t>(img.rows));
            write_u32(out, static_cast<uint32_t>(img.buf.size()));
            out.write(reinterpret_cast<const char *>(img.buf.data()), static_cast<std::streamsize>(img.buf.size()));
        }
        return 0;
    }
    if (mode == "s3_colored") {
        png::ImageColorscale img;
        const bool ok = png::decode_colored_png(rb, img);
        write_u32(out, ok ? 1u : 0u);
        if (ok) {
            write_u32(out, static_cast<uint32_t>(img.cols));
            write_u32(out, static_cast<uint32_t>(img.rows));
            write_u32(out, static_cast<uint32_t>(img.bytes_per_pixel));
            write_u32(out, static_cast<uint32_t>(img.buf.size()));
            out.write(reinterpret_cast<const char *>(img.buf.data()), static_cast<std::streamsize>(img.buf.size()));
        }
        return 0;
    }
    if (mode == "s3_v2_resolution") {
        size_t pos = 0;
        auto read_u32 = [&]() -> uint32_t {
            uint32_t v = 0;
            if (pos + 4 <= bytes.size()) std::memcpy(&v, bytes.data() + pos, 4);
            pos += 4;
            return v;
        };
        auto read_f32 = [&]() -> float {
            uint32_t b = read_u32();
            float v;
            std::memcpy(&v, &b, 4);
            return v;
        };
        auto read_f64 = [&]() -> double {
            uint64_t b = 0;
            if (pos + 8 <= bytes.size()) std::memcpy(&b, bytes.data() + pos, 8);
            pos += 8;
            double v;
            std::memcpy(&v, &b, 8);
            return v;
        };
        const uint32_t nv = read_u32();
        indexed_triangle_set mesh;
        mesh.vertices.resize(nv);
        for (Vec3f &v : mesh.vertices) {
            const float x = read_f32(), y = read_f32(), z = read_f32();
            v = Vec3f(x, y, z);
        }
        const uint32_t nl = read_u32();
        std::vector<TextureDisplacementLayer> layers(nl);
        for (TextureDisplacementLayer &layer : layers) {
            const uint32_t n = read_u32();
            if (pos + n > bytes.size()) return 3;
            auto data = std::make_shared<std::vector<unsigned char>>(bytes.begin() + pos, bytes.begin() + pos + n);
            pos += n;
            layer.image_data = data;
            layer.tiling_scale = read_f32();
        }
        const uint32_t has_t = read_u32();
        Transform3d t = Transform3d::Identity();
        if (has_t != 0) {
            Eigen::Matrix4d m;
            for (int r = 0; r < 4; ++r)
                for (int c = 0; c < 4; ++c)
                    m(r, c) = read_f64();
            t.matrix() = m;
        }
        const V2Resolution r = recommend_v2_resolution(mesh, layers, t);
        out.write(reinterpret_cast<const char *>(&r.edge_mm), 4);
        write_u32(out, static_cast<uint32_t>(r.budget_k));
        out.write(reinterpret_cast<const char *>(&r.texel_mm), 4);
        out.write(reinterpret_cast<const char *>(&r.pixels_per_edge), 4);
        write_u32(out, r.budget_bound ? 1u : 0u);
        return 0;
    }
    if (mode == "s3_texture_sample") {
        size_t pos = 0;
        auto u32 = [&]() -> uint32_t {
            uint32_t v = 0;
            if (pos + 4 <= bytes.size()) std::memcpy(&v, bytes.data() + pos, 4);
            pos += 4;
            return v;
        };
        auto f32 = [&]() -> float {
            uint32_t b = u32();
            float v;
            std::memcpy(&v, &b, 4);
            return v;
        };
        auto i32 = [&]() -> int32_t { return static_cast<int32_t>(u32()); };
        auto vec2 = [&]() -> Vec2f { const float x = f32(), y = f32(); return Vec2f(x, y); };
        auto wf = [&](float v) { out.write(reinterpret_cast<const char *>(&v), 4); };
        auto wi = [&](int32_t v) { out.write(reinterpret_cast<const char *>(&v), 4); };
        const uint32_t n = u32();
        if (pos + n > bytes.size()) return 3;
        std::vector<unsigned char> png(bytes.begin() + static_cast<long>(pos), bytes.begin() + static_cast<long>(pos + n));
        pos += n;
        auto data = std::make_shared<std::vector<unsigned char>>(png.begin(), png.end());
        TextureDisplacementLayer layer;
        layer.image_data = data;
        const DecodedHeightTexture tex = decode_height_texture(layer, false);
        const uint32_t count = u32();
        for (uint32_t i = 0; i < count; ++i) {
            const Vec2f uv = vec2();
            const bool tile = u32() != 0;
            const auto method = static_cast<TextureTileMethod>(u32());
            DecodedHeightTexture::TexelTap tap{};
            const bool ok = tex.texel_tap(uv, tile, method, tap);
            write_u32(out, ok ? 1u : 0u);
            wi(ok ? tap.x0 : 0);
            wi(ok ? tap.y0 : 0);
            wi(ok ? tap.x1 : 0);
            wi(ok ? tap.y1 : 0);
            wf(ok ? tap.tx : 0.f);
            wf(ok ? tap.ty : 0.f);
            wf(tex.sample(uv, tile, method));
            const Vec3f color = tex.sample_color(uv, tile, method);
            wf(color.x());
            wf(color.y());
            wf(color.z());
        }
        (void)i32;
        return 0;
    }
    if (mode == "s3_projections") {
        size_t pos = 0;
        auto u32 = [&]() -> uint32_t {
            uint32_t v = 0;
            if (pos + 4 <= bytes.size()) std::memcpy(&v, bytes.data() + pos, 4);
            pos += 4;
            return v;
        };
        auto f32 = [&]() -> float {
            uint32_t b = u32();
            float v;
            std::memcpy(&v, &b, 4);
            return v;
        };
        auto vec3 = [&]() -> Vec3f { const float x = f32(), y = f32(), z = f32(); return Vec3f(x, y, z); };
        auto wf = [&](float v) { out.write(reinterpret_cast<const char *>(&v), 4); };
        auto wv2 = [&](const Vec2f &v) { wf(v.x()); wf(v.y()); };
        auto wv3 = [&](const Vec3f &v) { wf(v.x()); wf(v.y()); wf(v.z()); };
        const uint32_t count = u32();
        for (uint32_t i = 0; i < count; ++i) {
            const Vec3f p = vec3();
            const Vec3f n = vec3();
            const Vec3f c = vec3();
            const Vec3f a = vec3();
            wv2(project_planar(p, n));
            wv2(project_cylindrical(p, c, a));
            wv2(project_spherical(p, c));
            wv3(triplanar_weights(n));
            Vec3f u_axis, v_axis;
            box_projection_axes(n, u_axis, v_axis);
            wv3(u_axis);
            wv3(v_axis);
        }
        return 0;
    }
    if (mode == "s3_uv") {
        size_t pos = 0;
        auto u32 = [&]() -> uint32_t {
            uint32_t v = 0;
            if (pos + 4 <= bytes.size()) std::memcpy(&v, bytes.data() + pos, 4);
            pos += 4;
            return v;
        };
        auto f32 = [&]() -> float {
            uint32_t b = u32();
            float v;
            std::memcpy(&v, &b, 4);
            return v;
        };
        auto vec2 = [&]() -> Vec2f { const float x = f32(), y = f32(); return Vec2f(x, y); };
        auto wf = [&](float v) { out.write(reinterpret_cast<const char *>(&v), 4); };
        TextureDisplacementLayer layer;
        layer.tiling_scale = f32();
        layer.rotation_deg = f32();
        layer.offset = vec2();
        const float aspect = f32();
        const bool normalized = u32() != 0;
        const uint32_t count = u32();
        for (uint32_t i = 0; i < count; ++i) {
            const Vec2f planar = vec2();
            const Vec2f r = apply_uv_transform(planar, layer, aspect, normalized);
            wf(r.x());
            wf(r.y());
        }
        return 0;
    }
    if (mode == "s3_blend") {
        size_t pos = 0;
        auto u32 = [&]() -> uint32_t {
            uint32_t v = 0;
            if (pos + 4 <= bytes.size()) std::memcpy(&v, bytes.data() + pos, 4);
            pos += 4;
            return v;
        };
        auto f32 = [&]() -> float {
            uint32_t b = u32();
            float v;
            std::memcpy(&v, &b, 4);
            return v;
        };
        auto wf = [&](float v) { out.write(reinterpret_cast<const char *>(&v), 4); };
        const uint32_t count = u32();
        for (uint32_t i = 0; i < count; ++i) {
            const float acc = f32();
            const float value = f32();
            const auto mode_v = static_cast<TextureBlendMode>(u32());
            wf(blend_displacement(acc, value, mode_v));
        }
        return 0;
    }
    if (mode == "s3_layer_sample") {
        size_t pos = 0;
        auto u32 = [&]() -> uint32_t {
            uint32_t v = 0;
            if (pos + 4 <= bytes.size()) std::memcpy(&v, bytes.data() + pos, 4);
            pos += 4;
            return v;
        };
        auto f32 = [&]() -> float {
            uint32_t b = u32();
            float v;
            std::memcpy(&v, &b, 4);
            return v;
        };
        auto vec3 = [&]() -> Vec3f { const float x = f32(), y = f32(), z = f32(); return Vec3f(x, y, z); };
        auto vec2 = [&]() -> Vec2f { const float x = f32(), y = f32(); return Vec2f(x, y); };
        auto wf = [&](float v) { out.write(reinterpret_cast<const char *>(&v), 4); };
        const uint32_t n = u32();
        if (pos + n > bytes.size()) return 3;
        std::vector<unsigned char> png(bytes.begin() + static_cast<long>(pos), bytes.begin() + static_cast<long>(pos + n));
        pos += n;
        auto data = std::make_shared<std::vector<unsigned char>>(png.begin(), png.end());
        TextureDisplacementLayer layer;
        layer.image_data = data;
        layer.tiling_scale = f32();
        layer.rotation_deg = f32();
        layer.offset = vec2();
        layer.tile_enabled = u32() != 0;
        layer.tile_method = static_cast<TextureTileMethod>(u32());
        layer.projection_method = static_cast<TextureProjectionMethod>(u32());
        layer.view_project_right = vec3();
        layer.view_project_up = vec3();
        layer.view_project_projective = u32() != 0;
        for (int i = 0; i < 12; ++i) layer.view_project_matrix[size_t(i)] = f32();
        layer.smoothing = f32();
        layer.preview_adjust.brightness = f32();
        layer.preview_adjust.contrast = f32();
        layer.preview_adjust.sharpness = f32();
        layer.preview_adjust.blur = f32();
        layer.preview_adjust.hue_deg = f32();
        const DecodedHeightTexture tex = decode_height_texture(layer, false);
        const uint32_t count = u32();
        for (uint32_t i = 0; i < count; ++i) {
            const Vec3f p = vec3();
            const Vec3f normal = vec3();
            const Vec3f center = vec3();
            const Vec3f axis = vec3();
            const bool has_lscm = u32() != 0;
            const Vec2f lscm = vec2();
            const Vec2f *lscm_ptr = has_lscm ? &lscm : nullptr;
            const float h = sample_layer_height(tex, layer, p, normal, center, axis, lscm_ptr);
            wf(h);
            Vec3f color = Vec3f::Zero();
            const bool covered = sample_layer_color(tex, layer, p, normal, color, center, axis, lscm_ptr);
            write_u32(out, covered ? 1u : 0u);
            wf(covered ? color.x() : 0.f);
            wf(covered ? color.y() : 0.f);
            wf(covered ? color.z() : 0.f);
        }
        return 0;
    }
    if (mode == "s4_normals") {
        size_t pos = 0;
        auto u32 = [&]() -> uint32_t {
            uint32_t v = 0;
            if (pos + 4 <= bytes.size()) std::memcpy(&v, bytes.data() + pos, 4);
            pos += 4;
            return v;
        };
        auto f32 = [&]() -> float {
            uint32_t b = u32();
            float v;
            std::memcpy(&v, &b, 4);
            return v;
        };
        const uint32_t nv = u32();
        indexed_triangle_set mesh;
        mesh.vertices.resize(nv);
        for (Vec3f &v : mesh.vertices) {
            const float x = f32(), y = f32(), z = f32();
            v = Vec3f(x, y, z);
        }
        const uint32_t nt = u32();
        for (uint32_t i = 0; i < nt; ++i) {
            const int a = int(u32()), b = int(u32()), c = int(u32());
            mesh.indices.emplace_back(a, b, c);
        }
        const std::vector<Vec3f> normals = texture_displacement_vertex_normals(mesh);
        write_u32(out, static_cast<uint32_t>(normals.size()));
        for (const Vec3f &n : normals) {
            out.write(reinterpret_cast<const char *>(&n[0]), 4);
            out.write(reinterpret_cast<const char *>(&n[1]), 4);
            out.write(reinterpret_cast<const char *>(&n[2]), 4);
        }
        return 0;
    }
    if (mode == "s4_patch_frame") {
        size_t pos = 0;
        auto u32 = [&]() -> uint32_t {
            uint32_t v = 0;
            if (pos + 4 <= bytes.size()) std::memcpy(&v, bytes.data() + pos, 4);
            pos += 4;
            return v;
        };
        auto f32 = [&]() -> float {
            uint32_t b = u32();
            float v;
            std::memcpy(&v, &b, 4);
            return v;
        };
        const uint32_t nv = u32();
        indexed_triangle_set mesh;
        mesh.vertices.resize(nv);
        for (Vec3f &v : mesh.vertices) {
            const float x = f32(), y = f32(), z = f32();
            v = Vec3f(x, y, z);
        }
        const uint32_t nt = u32();
        for (uint32_t i = 0; i < nt; ++i) {
            const int a = int(u32()), b = int(u32()), c = int(u32());
            mesh.indices.emplace_back(a, b, c);
        }
        const uint32_t nn = u32();
        std::vector<Vec3f> normals(nn);
        for (Vec3f &n : normals) {
            const float x = f32(), y = f32(), z = f32();
            n = Vec3f(x, y, z);
        }
        Vec3f center = Vec3f::Zero(), axis = Vec3f::Zero(), avg = Vec3f::Zero();
        texture_displacement_patch_frame(mesh, normals, center, axis, avg);
        for (int k = 0; k < 3; ++k) out.write(reinterpret_cast<const char *>(&center[k]), 4);
        for (int k = 0; k < 3; ++k) out.write(reinterpret_cast<const char *>(&axis[k]), 4);
        for (int k = 0; k < 3; ++k) out.write(reinterpret_cast<const char *>(&avg[k]), 4);
        return 0;
    }
    if (mode == "s4_frames") {
        size_t pos = 0;
        auto u32 = [&]() -> uint32_t {
            uint32_t v = 0;
            if (pos + 4 <= bytes.size()) std::memcpy(&v, bytes.data() + pos, 4);
            pos += 4;
            return v;
        };
        auto f64 = [&]() -> double {
            uint64_t b = 0;
            if (pos + 8 <= bytes.size()) std::memcpy(&b, bytes.data() + pos, 8);
            pos += 8;
            double v;
            std::memcpy(&v, &b, 8);
            return v;
        };
        auto read_matrix = [&]() -> Transform3d {
            Eigen::Matrix4d m;
            for (int r = 0; r < 4; ++r)
                for (int c = 0; c < 4; ++c)
                    m(r, c) = f64();
            Transform3d t;
            t.matrix() = m;
            return t;
        };
        auto write_matrix = [&](const Transform3d &t) {
            for (int r = 0; r < 4; ++r)
                for (int c = 0; c < 4; ++c) {
                    const double v = t.matrix()(r, c);
                    out.write(reinterpret_cast<const char *>(&v), 8);
                }
        };
        const Transform3d vtw = read_matrix();
        const bool has_anchor = u32() != 0;
        const double ax = f64(), ay = f64(), az = f64();
        const Transform3d local = read_matrix();
        const bool has_instance = u32() != 0;
        const Transform3d instance = read_matrix();
        const Transform3d frame = has_anchor ? texture_displacement_bake_frame(vtw, Vec3d(ax, ay, az))
                                             : texture_displacement_bake_frame(vtw);
        write_matrix(frame);
        ModelInstance inst;
        inst.matrix = instance;
        ModelObject obj;
        if (has_instance)
            obj.instances.push_back(&inst);
        ModelVolume mv;
        mv.matrix = local;
        mv.object = &obj;
        const Transform3d vol_world = texture_displacement_volume_to_world(mv);
        write_matrix(vol_world);
        return 0;
    }
    if (mode == "s4_palette") {
        size_t pos = 0;
        auto u32 = [&]() -> uint32_t {
            uint32_t v = 0;
            if (pos + 4 <= bytes.size()) std::memcpy(&v, bytes.data() + pos, 4);
            pos += 4;
            return v;
        };
        auto i32 = [&]() -> int32_t { return static_cast<int32_t>(u32()); };
        auto f32 = [&]() -> float {
            uint32_t b = u32();
            float v;
            std::memcpy(&v, &b, 4);
            return v;
        };
        const uint32_t nf = u32();
        std::vector<GUI::ColorRGBA> filaments;
        for (uint32_t i = 0; i < nf; ++i) {
            const float r = f32(), g = f32(), b = f32();
            filaments.emplace_back(r, g, b, 1.f);
        }
        const uint32_t nl = u32();
        std::vector<TextureDisplacementLayer> layers;
        for (uint32_t i = 0; i < nl; ++i) {
            const uint32_t n = u32();
            if (pos + n > bytes.size()) return 3;
            std::vector<unsigned char> png(bytes.begin() + static_cast<long>(pos), bytes.begin() + static_cast<long>(pos + n));
            pos += n;
            TextureDisplacementLayer layer;
            layer.image_data = std::make_shared<std::vector<unsigned char>>(png.begin(), png.end());
            layer.color_enabled = u32() != 0;
            layers.push_back(layer);
        }
        const int limit = i32();
        const int mix_count = i32();
        const int free_slots = i32();
        const auto targets = GUI::GLGizmoTextureDisplacement::mix_targets(layers);
        write_u32(out, static_cast<uint32_t>(targets.size()));
        for (const auto &t : targets) {
            out.write(reinterpret_cast<const char *>(&t.lab[0]), 4);
            out.write(reinterpret_cast<const char *>(&t.lab[1]), 4);
            out.write(reinterpret_cast<const char *>(&t.lab[2]), 4);
            out.write(reinterpret_cast<const char *>(&t.weight), 4);
        }
        const auto ranking = GUI::GLGizmoTextureDisplacement::rank_mixes(filaments, targets, limit);
        auto write_entries = [&](const std::vector<GUI::PaletteEntry> &entries) {
            write_u32(out, static_cast<uint32_t>(entries.size()));
            for (const auto &e : entries) {
                out.write(reinterpret_cast<const char *>(&e.rgb[0]), 4);
                out.write(reinterpret_cast<const char *>(&e.rgb[1]), 4);
                out.write(reinterpret_cast<const char *>(&e.rgb[2]), 4);
                const int32_t vals[4] = { e.a, e.b, e.num, e.den };
                out.write(reinterpret_cast<const char *>(vals), 16);
            }
        };
        write_entries(ranking);
        const auto picked = GUI::GLGizmoTextureDisplacement::pick_mixes(
            ranking, mix_count, free_slots, [](const GUI::PaletteEntry &) { return false; });
        write_entries(picked);
        return 0;
    }
    if (mode == "s4_build") {
        size_t pos = 0;
        auto u32 = [&]() -> uint32_t {
            uint32_t v = 0;
            if (pos + 4 <= bytes.size()) std::memcpy(&v, bytes.data() + pos, 4);
            pos += 4;
            return v;
        };
        auto i32 = [&]() -> int32_t { return static_cast<int32_t>(u32()); };
        auto f32 = [&]() -> float {
            uint32_t b = u32();
            float v;
            std::memcpy(&v, &b, 4);
            return v;
        };
        auto f64 = [&]() -> double {
            uint64_t b = 0;
            if (pos + 8 <= bytes.size()) std::memcpy(&b, bytes.data() + pos, 8);
            pos += 8;
            double v;
            std::memcpy(&v, &b, 8);
            return v;
        };
        auto vec2 = [&]() -> Vec2f { const float x = f32(), y = f32(); return Vec2f(x, y); };
        auto vec3 = [&]() -> Vec3f { const float x = f32(), y = f32(), z = f32(); return Vec3f(x, y, z); };
        const uint32_t nv = u32();
        indexed_triangle_set mesh;
        mesh.vertices.resize(nv);
        for (Vec3f &v : mesh.vertices) v = vec3();
        const uint32_t nt = u32();
        mesh.indices.reserve(nt);
        for (uint32_t i = 0; i < nt; ++i) {
            const int a = int(u32()), b = int(u32()), c = int(u32());
            mesh.indices.emplace_back(a, b, c);
        }
        using PaintEntry = std::pair<uint32_t, std::string>;
        std::array<std::vector<PaintEntry>, 8> paint_strings;
        for (int slot = 0; slot < 8; ++slot) {
            const uint32_t n_entries = u32();
            for (uint32_t i = 0; i < n_entries; ++i) {
                const uint32_t triangle = u32();
                const uint32_t len = u32();
                if (pos + len > bytes.size()) return 3;
                paint_strings[slot].emplace_back(
                    triangle, std::string(reinterpret_cast<const char *>(bytes.data() + pos), len));
                pos += len;
            }
        }
        const uint32_t nl = u32();
        std::vector<TextureDisplacementLayer> layers;
        for (uint32_t li = 0; li < nl; ++li) {
            const uint32_t n = u32();
            if (pos + n > bytes.size()) return 3;
            std::vector<unsigned char> png(bytes.begin() + static_cast<long>(pos), bytes.begin() + static_cast<long>(pos + n));
            pos += n;
            auto data = std::make_shared<std::vector<unsigned char>>(png.begin(), png.end());
            TextureDisplacementLayer layer;
            layer.image_data = data;
            layer.slot = i32();
            layer.depth_mm = f32();
            layer.midlevel = f32();
            layer.invert = u32() != 0;
            layer.tiling_scale = f32();
            layer.rotation_deg = f32();
            layer.offset = vec2();
            layer.tile_enabled = u32() != 0;
            layer.tile_method = static_cast<TextureTileMethod>(u32());
            layer.projection_method = static_cast<TextureProjectionMethod>(u32());
            layer.view_project_right = vec3();
            layer.view_project_up = vec3();
            layer.view_project_projective = u32() != 0;
            for (int i = 0; i < 12; ++i) layer.view_project_matrix[size_t(i)] = f32();
            layer.blend_mode = static_cast<TextureBlendMode>(u32());
            layer.color_enabled = u32() != 0;
            layer.smoothing = f32();
            layer.preview_adjust.brightness = f32();
            layer.preview_adjust.contrast = f32();
            layer.preview_adjust.sharpness = f32();
            layer.preview_adjust.blur = f32();
            layer.preview_adjust.hue_deg = f32();
            layers.push_back(layer);
        }
        const uint32_t has_regularize = u32() != 0, has_relocate = u32() != 0, has_flip = u32() != 0;
        const float refine = f32();
        const int32_t max_k = i32();
        const float resting_drop = f32();
        Transform3d vtw;
        {
            Eigen::Matrix4d m;
            for (int r = 0; r < 4; ++r)
                for (int c = 0; c < 4; ++c)
                    m(r, c) = f64();
            vtw.matrix() = m;
        }
        const bool has_anchor = u32() != 0;
        const double anchor_x = f64(), anchor_y = f64(), anchor_z = f64();
        const bool want_color = u32() != 0;
        auto read_palette = [&]() {
            std::vector<GUI::PaletteEntry> out;
            const uint32_t count = u32();
            out.reserve(count);
            for (uint32_t i = 0; i < count; ++i) {
                GUI::PaletteEntry entry;
                const float r = f32(), g = f32(), b = f32();
                entry.rgb = Vec3f(r, g, b);
                entry.a = i32();
                entry.b = i32();
                entry.num = i32();
                entry.den = i32();
                out.push_back(entry);
            }
            return out;
        };
        std::vector<GUI::PaletteEntry> palette;
        std::vector<GUI::PaletteEntry> palette_pure;
        int despeckle_passes = 0;
        float min_color_region_mm2 = 0.f;
        if (want_color) {
            palette = read_palette();
            const uint32_t has_pure = u32();
            if (has_pure) palette_pure = read_palette();
            despeckle_passes = i32();
            min_color_region_mm2 = f32();
        }
        GUI::ColorQuantizeFn quantize = want_color ? GUI::GLGizmoTextureDisplacement::make_palette_quantizer(palette) : GUI::ColorQuantizeFn{};
        GUI::ColorQuantizeFn quantize_pure = want_color && !palette_pure.empty() ? GUI::GLGizmoTextureDisplacement::make_palette_quantizer(palette_pure) : GUI::ColorQuantizeFn{};
        struct Prepared {
            DecodedHeightTexture tex;
            TextureDisplacementLayer layer;
            Vec3f center, axis;
            PaintTreeOpaque *region = nullptr;
        };
        struct ColorPrepared {
            DecodedHeightTexture tex;
            TextureDisplacementLayer layer;
            Vec3f center, axis;
            PaintTreeOpaque *region = nullptr;
            bool pure = false;
        };
        uint64_t out_refined = 0, out_budget = 0;
        uint32_t out_limited = 0;
        std::vector<uint8_t> out_color;
        struct SlotData {
            bool has_data = false;
            indexed_triangle_set patch;
            std::vector<int> source;
        };
        auto build_in_place = [&](const indexed_triangle_set &input_mesh, bool flip_normals) -> indexed_triangle_set {
            indexed_triangle_set base = input_mesh;
            compactify_vertices(base);
            if (base.vertices.empty() || base.indices.empty())
                return base;
            const uint32_t base_nv = uint32_t(base.vertices.size());
            const uint32_t base_nt = uint32_t(base.indices.size());
            std::vector<float> flat_vertices;
            flat_vertices.reserve(size_t(base_nv) * 3);
            for (const Vec3f &v : base.vertices) {
                flat_vertices.push_back(v.x());
                flat_vertices.push_back(v.y());
                flat_vertices.push_back(v.z());
            }
            std::vector<uint32_t> flat_indices;
            flat_indices.reserve(size_t(base_nt) * 3);
            for (const auto &t : base.indices) {
                flat_indices.push_back(uint32_t(t[0]));
                flat_indices.push_back(uint32_t(t[1]));
                flat_indices.push_back(uint32_t(t[2]));
            }
            SlotData slot_data[8];
            for (int slot = 0; slot < 8; ++slot) {
                if (paint_strings[slot].empty())
                    continue;
                slot_data[slot].has_data = true;
                std::vector<PaintStringInput> strings;
                strings.reserve(paint_strings[slot].size());
                for (const auto &[triangle, text] : paint_strings[slot])
                    strings.push_back({ triangle, text.data(), uint32_t(text.size()) });
                PaintPiecesOut *pieces = texture_paint_strict_pieces(
                    flat_vertices.data(), base_nv, flat_indices.data(), base_nt, strings.data(), uint32_t(strings.size()));
                SlotData &sd = slot_data[slot];
                sd.patch.vertices.resize(pieces->vertex_count);
                for (uint32_t i = 0; i < pieces->vertex_count; ++i)
                    sd.patch.vertices[i] = Vec3f(
                        pieces->vertices[i * 3], pieces->vertices[i * 3 + 1], pieces->vertices[i * 3 + 2]);
                sd.patch.indices.resize(pieces->index_count);
                for (uint32_t i = 0; i < pieces->index_count; ++i)
                    sd.patch.indices[i] = Vec3i32(
                        int(pieces->indices[i * 3]), int(pieces->indices[i * 3 + 1]), int(pieces->indices[i * 3 + 2]));
                sd.source.resize(pieces->index_count);
                for (uint32_t i = 0; i < pieces->index_count; ++i)
                    sd.source[i] = pieces->sources[i];
                texture_paint_free(pieces);
            }
            std::vector<const TextureDisplacementLayer *> ordered;
            for (const auto &l : layers)
                if (!l.empty() && l.slot >= 0 && l.slot < TEXTURE_DISPLACEMENT_MAX_LAYERS)
                    ordered.push_back(&l);
            std::sort(ordered.begin(), ordered.end(),
                      [](const TextureDisplacementLayer *a, const TextureDisplacementLayer *b) { return a->slot < b->slot; });
            const std::vector<Vec3f> vn = texture_displacement_vertex_normals(base);
            const float mesh_area = area_3d(base);
            std::vector<Prepared> prepared;
            for (const TextureDisplacementLayer *l : ordered) {
                if (!slot_data[l->slot].has_data)
                    continue;
                const SlotData &sd = slot_data[l->slot];
                if (sd.patch.indices.empty())
                    continue;
                DecodedHeightTexture tex = decode_height_texture(*l);
                if (tex.empty()) continue;
                Vec3f center, axis, avg;
                texture_displacement_patch_frame(sd.patch, vn, center, axis, avg);
                Prepared pr{ tex, *l, center, axis, nullptr };
                if (area_3d(sd.patch) < 0.9999f * mesh_area) {
                    const float *pv = reinterpret_cast<const float *>(sd.patch.vertices.data());
                    std::vector<uint32_t> pi;
                    pi.reserve(sd.patch.indices.size() * 3);
                    for (const auto &t : sd.patch.indices) {
                        pi.push_back(uint32_t(t[0]));
                        pi.push_back(uint32_t(t[1]));
                        pi.push_back(uint32_t(t[2]));
                    }
                    pr.region = texture_paint_tree_build(pv, uint32_t(sd.patch.vertices.size()), pi.data(), uint32_t(sd.patch.indices.size()));
                }
                prepared.push_back(pr);
            }
            if (prepared.empty()) {
                for (Prepared &pr : prepared)
                    if (pr.region) texture_paint_tree_free(pr.region);
                return base;
            }
            std::vector<ColorPrepared> color_prepared;
            if (want_color) {
                for (const TextureDisplacementLayer *l : ordered) {
                    if (!l->color_enabled) continue;
                    if (!slot_data[l->slot].has_data) continue;
                    const SlotData &sd = slot_data[l->slot];
                    if (sd.patch.indices.empty()) continue;
                    DecodedHeightTexture tex = decode_height_texture(*l);
                    if (tex.empty() || !tex.has_color()) continue;
                    Vec3f center, axis, avg;
                    texture_displacement_patch_frame(sd.patch, vn, center, axis, avg);
                    ColorPrepared cp{ tex, *l, center, axis, nullptr, false };
                    if (area_3d(sd.patch) < 0.9999f * mesh_area) {
                        const float *pv = reinterpret_cast<const float *>(sd.patch.vertices.data());
                        std::vector<uint32_t> pi;
                        pi.reserve(sd.patch.indices.size() * 3);
                        for (const auto &t : sd.patch.indices) {
                            pi.push_back(uint32_t(t[0]));
                            pi.push_back(uint32_t(t[1]));
                            pi.push_back(uint32_t(t[2]));
                        }
                        cp.region = texture_paint_tree_build(pv, uint32_t(sd.patch.vertices.size()), pi.data(), uint32_t(sd.patch.indices.size()));
                    }
                    if (!quantize_pure && false) cp.pure = false;
                    cp.pure = quantize_pure && analyze_texture_detail(*l).flat_colors;
                    color_prepared.push_back(cp);
                }
            }
            const auto color_sampler = [&](const Vec3f &p, const Vec3f &n) -> int {
                int result = -1;
                for (const ColorPrepared &cp : color_prepared) {
                    const float pf[3] = { p.x(), p.y(), p.z() };
                    if (cp.region) {
                        uint32_t hit = 0;
                        float foot[3];
                        const float d2 = texture_paint_tree_closest(cp.region, pf, &hit, foot);
                        if (!(d2 >= 0.f && d2 <= 0.05f * 0.05f)) continue;
                    }
                    Vec3f rgb;
                    if (sample_layer_color(cp.tex, cp.layer, p, n, rgb, cp.center, cp.axis, nullptr)) {
                        const GUI::ColorQuantizeFn &q = (cp.pure && quantize_pure) ? quantize_pure : quantize;
                        const int idx = q(rgb);
                        if (idx >= 0) result = idx;
                    }
                }
                return result;
            };
            const auto combined = [&](const Vec3f &p, const Vec3f &n) -> float {
                float total = 0.f;
                bool any = false;
                for (const Prepared &pr : prepared) {
                    const float pf[3] = { p.x(), p.y(), p.z() };
                    if (pr.region) {
                        uint32_t hit = 0;
                        float foot[3];
                        const float d2 = texture_paint_tree_closest(pr.region, pf, &hit, foot);
                        if (!(d2 >= 0.f && d2 <= 0.05f * 0.05f))
                            continue;
                    }
                    const float h = sample_layer_height(pr.tex, pr.layer, p, n, pr.center, pr.axis, nullptr);
                    const float sign = pr.layer.invert ? -1.f : 1.f;
                    const float signed_h = (h - pr.layer.midlevel) * pr.layer.depth_mm * sign;
                    total = blend_displacement(total, signed_h, any ? pr.layer.blend_mode : TextureBlendMode::Add);
                    any = true;
                }
                return total;
            };
            std::vector<uint8_t> excluded(base_nt, 1);
            indexed_triangle_set painted_pieces;
            for (int slot = 0; slot < 8; ++slot) {
                if (!slot_data[slot].has_data)
                    continue;
                const SlotData &sd = slot_data[slot];
                for (int src : sd.source)
                    if (src >= 0 && size_t(src) < excluded.size())
                        excluded[size_t(src)] = 0;
                std::vector<int> unused;
                const indexed_triangle_set compact = compact_patch_with_map(sd.patch, unused);
                const int offset = int(painted_pieces.vertices.size());
                painted_pieces.vertices.insert(
                    painted_pieces.vertices.end(), compact.vertices.begin(), compact.vertices.end());
                for (const stl_triangle_vertex_indices &t : compact.indices)
                    painted_pieces.indices.emplace_back(t[0] + offset, t[1] + offset, t[2] + offset);
            }
            if (std::all_of(excluded.begin(), excluded.end(), [](uint8_t e) { return e != 0; })
                || painted_pieces.indices.empty()) {
                for (Prepared &pr : prepared)
                    if (pr.region) texture_paint_tree_free(pr.region);
                return base;
            }
            std::vector<float> pp_vertices;
            for (const Vec3f &v : painted_pieces.vertices) {
                pp_vertices.push_back(v.x());
                pp_vertices.push_back(v.y());
                pp_vertices.push_back(v.z());
            }
            std::vector<uint32_t> pp_indices;
            for (const auto &t : painted_pieces.indices) {
                pp_indices.push_back(uint32_t(t[0]));
                pp_indices.push_back(uint32_t(t[1]));
                pp_indices.push_back(uint32_t(t[2]));
            }
            PaintTreeOpaque *painted_tree = texture_paint_tree_build(
                pp_vertices.data(), uint32_t(painted_pieces.vertices.size()), pp_indices.data(), uint32_t(painted_pieces.indices.size()));
            const auto painted_closest = [&](const Vec3f &p, Vec3f *foot, Vec3f *normal) -> float {
                uint32_t hit = 0;
                float foot_f[3] = { 0.f, 0.f, 0.f };
                const float pf[3] = { p.x(), p.y(), p.z() };
                const float d2 = texture_paint_tree_closest(painted_tree, pf, &hit, foot_f);
                if (foot) *foot = Vec3f(foot_f[0], foot_f[1], foot_f[2]);
                if (normal && hit < painted_pieces.indices.size()) {
                    const stl_triangle_vertex_indices &t = painted_pieces.indices[hit];
                    const Vec3f &a = painted_pieces.vertices[size_t(t[0])];
                    const Vec3f &b = painted_pieces.vertices[size_t(t[1])];
                    const Vec3f &c = painted_pieces.vertices[size_t(t[2])];
                    Vec3f n = (b - a).cross(c - a);
                    const float l = n.norm();
                    *normal = (l > 0.f) ? Vec3f(n / l) : Vec3f::UnitZ();
                }
                return d2;
            };
            const auto painted_dist2 = [&painted_closest](const Vec3f &p) { return painted_closest(p, nullptr, nullptr); };
            constexpr float paint_tol = 0.05f;
            const auto painted_at = [&painted_dist2](const Vec3f &p) { return painted_dist2(p) < paint_tol * paint_tol; };
            const bool auto_edge = refine <= 0.f, auto_budget = max_k < 0;
            const V2Resolution rec = (auto_edge || auto_budget) ? recommend_v2_resolution(base, layers, Transform3d::Identity()) : V2Resolution{};
            TextureBake::PipelineSettings settings;
            settings.refine_length = auto_edge ? std::max(0.05, double(rec.edge_mm)) : std::max(0.01f, refine);
            settings.regularize = has_regularize;
            settings.max_triangles = size_t(auto_budget ? std::max(0, rec.budget_k) : max_k) * 1000;
            settings.harvest_tol = std::clamp(settings.refine_length / 32.0, 0.005, 0.05);
            settings.preserve_untextured = true;
            settings.clamp_below_plate = true;
            settings.relocate = has_relocate;
            settings.flip_edges = has_flip;
            settings.displace.amplitude = 1.f;
            settings.displace.symmetric = false;
            settings.displace.bottom_angle_limit = 0.f;
            settings.displace.top_angle_limit = 0.f;
            settings.displace.blend_normal_smoothing = 32;
            {
                const auto area_of = [](const indexed_triangle_set &its) {
                    double a = 0.0;
                    for (const stl_triangle_vertex_indices &t : its.indices)
                        a += 0.5 * double((its.vertices[size_t(t[1])] - its.vertices[size_t(t[0])])
                                              .cross(its.vertices[size_t(t[2])] - its.vertices[size_t(t[0])]).norm());
                    return a;
                };
                double included_area = 0.0;
                for (size_t t = 0; t < base.indices.size(); ++t)
                    if (excluded[t] == 0) {
                        const stl_triangle_vertex_indices &f = base.indices[t];
                        included_area += 0.5 * double((base.vertices[size_t(f[1])] - base.vertices[size_t(f[0])])
                                                          .cross(base.vertices[size_t(f[2])] - base.vertices[size_t(f[0])]).norm());
                    }
                const double pieces_area = area_of(painted_pieces);
                if (pieces_area < included_area * (1.0 - 1e-4))
                    settings.painted = painted_at;
            }
            const bool all_painted = std::none_of(excluded.begin(), excluded.end(), [](uint8_t e) { return e != 0; });
            if (settings.painted || !all_painted)
                settings.paint_within = [painted_tree](const Vec3d &p, double radius) {
                    const float r2 = float(radius * radius);
                    const Vec3f p32 = p.cast<float>();
                    const float pf[3] = { p32.x(), p32.y(), p32.z() };
                    return texture_paint_tree_any_in_radius(painted_tree, pf, r2) != 0;
                };
            TextureBake::DisplaceBounds bounds;
            bounds.min = bounds.max = base.vertices.empty() ? Vec3f::Zero() : base.vertices.front();
            for (const Vec3f &v : base.vertices) {
                bounds.min = bounds.min.cwiseMin(v);
                bounds.max = bounds.max.cwiseMax(v);
            }
            bounds.min.z() -= resting_drop;
            const auto sample = [&combined](const Vec3f &p, const Vec3f &, const Vec3f &bn) { return combined(p, bn); };
            const TextureBake::PipelineMode pmode = settings.max_triangles > 0 ? TextureBake::PipelineMode::Export : TextureBake::PipelineMode::Bake;
            indexed_triangle_set oriented = base;
            if (flip_normals)
                for (auto &t : oriented.indices) std::swap(t[1], t[2]);
            TextureBake::ColorSampleFn color_fn;
            if (want_color) color_fn = [&color_sampler](const Vec3f &p, const Vec3f &n) { return color_sampler(p, n); };
            TextureBake::PipelineResult result = TextureBake::run_pipeline(
                TextureBake::to_soup(oriented, excluded), sample, settings, bounds, pmode, excluded,
                TextureBake::PipelineProgressFn{}, nullptr, color_fn);
            if (result.canceled || result.geometry.pos.empty()) {
                texture_paint_tree_free(painted_tree);
                for (Prepared &pr : prepared)
                    if (pr.region) texture_paint_tree_free(pr.region);
                for (ColorPrepared &cp : color_prepared)
                    if (cp.region) texture_paint_tree_free(cp.region);
                return indexed_triangle_set{};
            }
            out_refined = result.triangles_refined;
            out_budget = result.triangles_budget;
            out_limited = result.budget_limited ? 1u : 0u;
            indexed_triangle_set out_mesh = TextureBake::to_indexed_triangle_set(
                result.geometry, want_color ? &result.face_color : nullptr);
            if (out_mesh.indices.empty()) {
                texture_paint_tree_free(painted_tree);
                for (Prepared &pr : prepared)
                    if (pr.region) texture_paint_tree_free(pr.region);
                for (ColorPrepared &cp : color_prepared)
                    if (cp.region) texture_paint_tree_free(cp.region);
                return base;
            }
            if (flip_normals)
                for (auto &t : out_mesh.indices) std::swap(t[1], t[2]);
            if (want_color) {
                out_color.assign(out_mesh.indices.size(), 0);
                float max_depth = 0.f;
                for (const TextureDisplacementLayer &l : layers) max_depth = std::max(max_depth, std::abs(l.depth_mm));
                const float relief_tol = max_depth + paint_tol;
                std::vector<int> palette_indices(out_mesh.indices.size(), -1);
                const std::vector<int> &face_mask = result.face_color;
                const bool have_face_mask = face_mask.size() == out_mesh.indices.size();
                for (size_t i = 0; i < out_mesh.indices.size(); ++i) {
                    const stl_triangle_vertex_indices &t = out_mesh.indices[i];
                    const Vec3f &a = out_mesh.vertices[size_t(t[0])];
                    const Vec3f &b = out_mesh.vertices[size_t(t[1])];
                    const Vec3f &c = out_mesh.vertices[size_t(t[2])];
                    const Vec3f centroid = (a + b + c) / 3.f;
                    Vec3f foot = centroid, base_n = Vec3f::UnitZ();
                    const float d2 = painted_closest(centroid, &foot, &base_n);
                    if (have_face_mask) {
                        if (face_mask[i] == TextureBake::FACE_UNPAINTED) continue;
                    } else if (!all_painted && d2 >= relief_tol * relief_tol) continue;
                    palette_indices[i] = color_sampler(foot, base_n);
                }
                despeckle_triangle_colors(out_mesh, palette_indices, result.simplified ? 0 : despeckle_passes);
                merge_small_color_regions(out_mesh, palette_indices, min_color_region_mm2);
                for (size_t i = 0; i < out_mesh.indices.size(); ++i)
                    if (palette_indices[i] >= 0)
                        out_color[i] = uint8_t(std::min(palette_indices[i] + 1, 255));
            }
            texture_paint_tree_free(painted_tree);
            for (Prepared &pr : prepared)
                if (pr.region) texture_paint_tree_free(pr.region);
            for (ColorPrepared &cp : color_prepared)
                if (cp.region) texture_paint_tree_free(cp.region);
            return out_mesh;
        };
        const Transform3d frame = has_anchor ? texture_displacement_bake_frame(vtw, Vec3d(anchor_x, anchor_y, anchor_z))
                                                  : texture_displacement_bake_frame(vtw);
        indexed_triangle_set result;
        if (frame.matrix().isApprox(Transform3d::Identity().matrix())) {
            result = build_in_place(mesh, false);
        } else {
            const Transform3d to_local = frame.inverse();
            const bool mirrored = frame.linear().determinant() < 0.0;
            indexed_triangle_set world = mesh;
            for (Vec3f &v : world.vertices) v = (frame * v.cast<double>()).cast<float>();
            result = build_in_place(world, mirrored);
            if (!result.vertices.empty())
                for (Vec3f &v : result.vertices) v = (to_local * v.cast<double>()).cast<float>();
        }
        write_u32(out, static_cast<uint32_t>(result.vertices.size()));
        for (const Vec3f &v : result.vertices) {
            out.write(reinterpret_cast<const char *>(&v[0]), 4);
            out.write(reinterpret_cast<const char *>(&v[1]), 4);
            out.write(reinterpret_cast<const char *>(&v[2]), 4);
        }
        write_u32(out, static_cast<uint32_t>(result.indices.size()));
        for (const auto &t : result.indices) {
            write_u32(out, static_cast<uint32_t>(t[0]));
            write_u32(out, static_cast<uint32_t>(t[1]));
            write_u32(out, static_cast<uint32_t>(t[2]));
        }
        if (want_color) {
            out.write(reinterpret_cast<const char *>(&out_refined), 8);
            out.write(reinterpret_cast<const char *>(&out_budget), 8);
            write_u32(out, out_limited);
            write_u32(out, static_cast<uint32_t>(out_color.size()));
            out.write(reinterpret_cast<const char *>(out_color.data()), static_cast<std::streamsize>(out_color.size()));
        }
        return 0;
    }
    if (mode == "s3_decode_height" || mode == "s3_detail") {
        TextureDisplacementLayer layer;
        layer.image_data = std::make_shared<std::vector<unsigned char>>(bytes);
        TextureAdjustments adj;
        if (argc >= 10) {
            layer.smoothing = as_f32(argv[4]);
            adj.brightness = as_f32(argv[5]);
            adj.contrast = as_f32(argv[6]);
            adj.sharpness = as_f32(argv[7]);
            adj.blur = as_f32(argv[8]);
            adj.hue_deg = as_f32(argv[9]);
            layer.preview_adjust = adj;
        }
        if (mode == "s3_decode_height") {
            const DecodedHeightTexture tex = decode_height_texture(layer);
            write_u32(out, static_cast<uint32_t>(tex.width));
            write_u32(out, static_cast<uint32_t>(tex.height));
            write_u32(out, static_cast<uint32_t>(tex.pixels.size()));
            out.write(reinterpret_cast<const char *>(tex.pixels.data()), static_cast<std::streamsize>(tex.pixels.size()));
            write_u32(out, static_cast<uint32_t>(tex.rgb.size()));
            out.write(reinterpret_cast<const char *>(tex.rgb.data()), static_cast<std::streamsize>(tex.rgb.size()));
            write_u32(out, height_texture_has_color(layer) ? 1u : 0u);
        } else {
            const TextureDetail d = analyze_texture_detail(layer);
            float v;
            v = d.mean_gradient;
            out.write(reinterpret_cast<const char *>(&v), 4);
            v = d.sharp_fraction;
            out.write(reinterpret_cast<const char *>(&v), 4);
            v = d.pixels_per_edge;
            out.write(reinterpret_cast<const char *>(&v), 4);
            v = d.flat_share;
            out.write(reinterpret_cast<const char *>(&v), 4);
            write_u32(out, d.flat_colors ? 1u : 0u);
        }
        return 0;
    }
    return -1;
}
