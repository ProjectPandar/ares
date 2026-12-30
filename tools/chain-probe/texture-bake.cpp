// Reference oracle for TextureBake weld/mesh conversion/displacement (original libslic3r source).
#include "libslic3r/TextureBake/TextureBakeIndex.hpp"
#include "libslic3r/TextureBake/TextureBakeMesh.hpp"
#include "libslic3r/TextureBake/TextureBakeDisplace.hpp"
#include <tbb/global_control.h>
#include <cmath>
#include <cstdint>
#include <cstdlib>
#include <cstring>
#include <fstream>
#include <iostream>
#include <string>
#include <vector>
using namespace Slic3r;
using namespace Slic3r::TextureBake;
static float bits_to_float(const char *s) {
    uint32_t b = static_cast<uint32_t>(std::strtoul(s, nullptr, 16));
    float f;
    std::memcpy(&f, &b, 4);
    return f;
}
static void write_u32(std::ostream &o, uint32_t v) { o.write(reinterpret_cast<const char *>(&v), 4); }
static void write_i32(std::ostream &o, int32_t v) { o.write(reinterpret_cast<const char *>(&v), 4); }
static void write_f32(std::ostream &o, float v) { o.write(reinterpret_cast<const char *>(&v), 4); }
static void write_soup(std::ostream &o, const TriSoup &s) {
    write_u32(o, static_cast<uint32_t>(s.pos.size()));
    for (const Vec3f &v : s.pos) for (int k = 0; k < 3; ++k) write_f32(o, v[k]);
    for (const Vec3f &v : s.nrm) for (int k = 0; k < 3; ++k) write_f32(o, v[k]);
    write_u32(o, static_cast<uint32_t>(s.exclude_weight.size()));
    for (float w : s.exclude_weight) write_f32(o, w);
}
static TriSoup read_soup(std::istream &in) {
    TriSoup s;
    uint32_t n = 0;
    in.read(reinterpret_cast<char *>(&n), 4);
    s.pos.resize(n);
    for (Vec3f &v : s.pos) for (int k = 0; k < 3; ++k) in.read(reinterpret_cast<char *>(&v[k]), 4);
    s.nrm.resize(n);
    for (Vec3f &v : s.nrm) for (int k = 0; k < 3; ++k) in.read(reinterpret_cast<char *>(&v[k]), 4);
    uint32_t w = 0;
    in.read(reinterpret_cast<char *>(&w), 4);
    s.exclude_weight.resize(w);
    for (float &v : s.exclude_weight) in.read(reinterpret_cast<char *>(&v), 4);
    return s;
}
static float probe_sample(const Vec3f &position, const Vec3f &smooth_normal, const Vec3f &blend_normal) {
    uint32_t a, b, c;
    float x = position.x(), y = smooth_normal.y(), z = blend_normal.z();
    std::memcpy(&a, &x, 4);
    std::memcpy(&b, &y, 4);
    std::memcpy(&c, &z, 4);
    uint32_t h = a ^ (b << 1) ^ (c >> 1);
    return float(h & 0x3f) / 63.0f;
}
int main(int argc, char **argv) {
    if (argc < 4) return 2;
    std::string mode = argv[1];
    std::ifstream in(argv[2], std::ios::binary);
    if (!in) return 3;
    std::ofstream out(argv[3], std::ios::binary);
    if (!out) return 3;
    tbb::global_control lanes(tbb::global_control::max_allowed_parallelism, 1);
    if (mode == "weld") {
        if (argc != 5) return 2;
        uint64_t qb = std::strtoull(argv[4], nullptr, 16);
        double quant;
        std::memcpy(&quant, &qb, 8);
        uint32_t n = 0;
        in.read(reinterpret_cast<char *>(&n), 4);
        std::vector<Vec3f> pos(n);
        for (Vec3f &v : pos) for (int k = 0; k < 3; ++k) in.read(reinterpret_cast<char *>(&v[k]), 4);
        WeldResult r = weld_vertices(pos, quant);
        write_u32(out, static_cast<uint32_t>(r.unique_count));
        for (int id : r.vertex_id) write_i32(out, id);
        return 0;
    }
    if (mode == "soup") {
        if (argc != 5) return 2;
        uint32_t excluded = static_cast<uint32_t>(std::strtoul(argv[4], nullptr, 10));
        uint32_t nv = 0, nt = 0;
        in.read(reinterpret_cast<char *>(&nv), 4);
        indexed_triangle_set its;
        its.vertices.resize(nv);
        for (stl_vertex &v : its.vertices) for (int k = 0; k < 3; ++k) in.read(reinterpret_cast<char *>(&v[k]), 4);
        in.read(reinterpret_cast<char *>(&nt), 4);
        its.indices.resize(nt);
        for (stl_triangle_vertex_indices &t : its.indices) for (int k = 0; k < 3; ++k) in.read(reinterpret_cast<char *>(&t[k]), 4);
        std::vector<uint8_t> face_excluded(excluded ? nt : 0);
        if (excluded) in.read(reinterpret_cast<char *>(face_excluded.data()), nt);
        write_soup(out, to_soup(its, face_excluded));
        return 0;
    }
    if (mode == "indexed") {
        if (argc != 4) return 2;
        TriSoup soup = read_soup(in);
        std::vector<int> color;
        uint32_t nc = 0;
        if (in.read(reinterpret_cast<char *>(&nc), 4)) {
            color.resize(nc);
            for (int &c : color) in.read(reinterpret_cast<char *>(&c), 4);
        }
        bool track = !color.empty();
        indexed_triangle_set out_set = to_indexed_triangle_set(soup, track ? &color : nullptr);
        write_u32(out, static_cast<uint32_t>(out_set.vertices.size()));
        for (const stl_vertex &v : out_set.vertices) for (int k = 0; k < 3; ++k) write_f32(out, v[k]);
        write_u32(out, static_cast<uint32_t>(out_set.indices.size()));
        for (const stl_triangle_vertex_indices &t : out_set.indices) for (int k = 0; k < 3; ++k) write_i32(out, t[k]);
        write_u32(out, track ? static_cast<uint32_t>(color.size()) : 0);
        if (track) for (int c : color) write_i32(out, c);
        return 0;
    }
    if (mode == "displace") {
        if (argc != 14) return 2;
        DisplaceSettings settings;
        settings.amplitude = bits_to_float(argv[4]);
        settings.symmetric = std::strtoul(argv[5], nullptr, 10) != 0;
        settings.bottom_angle_limit = bits_to_float(argv[6]);
        settings.top_angle_limit = bits_to_float(argv[7]);
        settings.no_downward_z = std::strtoul(argv[8], nullptr, 10) != 0;
        settings.boundary_falloff = bits_to_float(argv[9]);
        settings.blend_normal_smoothing = static_cast<int>(std::strtol(argv[10], nullptr, 10));
        DisplaceBounds bounds;
        bounds.min = Vec3f(0.f, 0.f, bits_to_float(argv[11]));
        bounds.max = Vec3f(0.f, 0.f, 0.f);
        int sample_mode = static_cast<int>(std::strtol(argv[12], nullptr, 10));
        TriSoup soup = read_soup(in);
        int calls = 0;
        HeightSampleFn sample = [&](const Vec3f &p, const Vec3f &sn, const Vec3f &bn) {
            ++calls;
            if (sample_mode == 1) return 0.5f;
            return probe_sample(p, sn, bn);
        };
        int cancel_after = static_cast<int>(std::strtol(argv[13], nullptr, 10));
        TriSoup result = apply_displacement(soup, sample, settings, bounds, [&](double) {
            return cancel_after == 0 || calls < cancel_after;
        });
        write_soup(out, result);
        std::cerr << "calls=" << calls << "\n";
        return 0;
    }
    return 2;
}
