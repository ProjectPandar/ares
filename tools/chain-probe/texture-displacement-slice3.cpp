// Slice 3 oracle modes: PNG decode + height-texture decode (original PNGReadWrite.cpp and
// TextureDisplacement.cpp functions extracted from the pinned 2.5.5 source at build time).
#include <mutex>
#include <tbb/blocked_range.h>
#include <tbb/parallel_for.h>
#include <tbb/parallel_sort.h>
#include "texture-displacement-slice3.hpp"
#include "libslic3r/PNGReadWrite.hpp"
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <fstream>
#include <iostream>
#include <string>
#include <vector>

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
