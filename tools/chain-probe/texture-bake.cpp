// Reference oracle for TextureBake weld/mesh conversion/displacement (original libslic3r source).
#include "libslic3r/TextureBake/TextureBakeIndex.hpp"
#include "libslic3r/TextureBake/TextureBakeMesh.hpp"
#include "libslic3r/TextureBake/TextureBakeDisplace.hpp"
#include "libslic3r/TextureBake/TextureBakeSubdivide.hpp"
#include "libslic3r/TextureBake/TextureBakeRegularize.hpp"
#include "libslic3r/TextureBake/TextureBakeRelocate.hpp"
#include "libslic3r/TextureBake/TextureBakeFlip.hpp"
#include "libslic3r/TextureBake/TextureBakeRepair.hpp"
#include "libslic3r/TextureBake/TextureBakeDecimate.hpp"
#include "libslic3r/TextureBake/TextureBakePipeline.hpp"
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
int slice3_mode(int argc, char **argv);
using namespace Slic3r::TextureBake;
static uint32_t read_u32(std::istream &in) {
    uint32_t v = 0;
    in.read(reinterpret_cast<char *>(&v), 4);
    return v;
}
static int32_t read_i32(std::istream &in) {
    int32_t v = 0;
    in.read(reinterpret_cast<char *>(&v), 4);
    return v;
}
static uint64_t read_u64(std::istream &in) {
    uint64_t v = 0;
    in.read(reinterpret_cast<char *>(&v), 8);
    return v;
}
static float bits_to_float(const char *s) {
    uint32_t b = static_cast<uint32_t>(std::strtoul(s, nullptr, 16));
    float f;
    std::memcpy(&f, &b, 4);
    return f;
}
static float bits_to_float_u32(uint32_t b) {
    float f;
    std::memcpy(&f, &b, 4);
    return f;
}
static double bits_to_double_u64(uint64_t b) {
    double d;
    std::memcpy(&d, &b, 8);
    return d;
}
static double bits_to_double(const char *s) {
    uint64_t b = static_cast<uint64_t>(std::strtoull(s, nullptr, 16));
    double d;
    std::memcpy(&d, &b, 8);
    return d;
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
    if (mode.rfind("s3_", 0) == 0 || mode.rfind("s4_", 0) == 0)
        return slice3_mode(argc, argv);
    std::ifstream in(argv[2], std::ios::binary);
    if (!in) return 3;
    std::ofstream out(argv[3], std::ios::binary);
    if (!out) return 3;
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
    if (mode == "subdivide") {
        if (argc != 10) return 2;
        TriSoup soup = read_soup(in);
        const size_t nt = soup.pos.size() / 3;
        bool have_excluded = std::strtoul(argv[6], nullptr, 10) != 0;
        std::vector<uint8_t> face_excluded(have_excluded ? nt : 0);
        if (have_excluded && !in.read(reinterpret_cast<char *>(face_excluded.data()), nt)) return 3;
        double max_edge = bits_to_double(argv[4]);
        bool fast = std::strtoul(argv[5], nullptr, 10) != 0;
        int safety_cap = static_cast<int>(std::strtol(argv[7], nullptr, 10));
        int within_mode = static_cast<int>(std::strtol(argv[8], nullptr, 10));
        int progress_mode = static_cast<int>(std::strtol(argv[9], nullptr, 10));
        SubdivideProgressFn progress;
        int progress_calls = 0;
        if (progress_mode != 0) {
            progress = [&](double, size_t, double) {
                ++progress_calls;
                if (progress_mode == 1) return true;
                if (progress_mode == 2) return false;
                return progress_calls < 2;
            };
        }
        SubdivideWithinFn within;
        if (within_mode != 0) {
            within = [&](const Vec3d &p, double r) {
                if (within_mode == 1) return p.x() < 4.0 + r * 0.1;
                return p.z() > 2.0 - r * 0.05;
            };
        }
        SubdivideResult result = subdivide(soup, max_edge, face_excluded, fast, safety_cap,
                                           progress_mode != 0 ? progress : SubdivideProgressFn{},
                                           within_mode != 0 ? within : SubdivideWithinFn{});
        write_soup(out, result.geometry);
        write_u32(out, static_cast<uint32_t>(result.face_parent_id.size()));
        for (int id : result.face_parent_id) write_i32(out, id);
        write_u32(out, result.safety_cap_hit ? 1 : 0);
        return 0;
    }
    if (mode == "regularize") {
        if (argc != 14) return 2;
        TriSoup soup = read_soup(in);
        const size_t nt = soup.pos.size() / 3;
        std::vector<int> parent;
        uint32_t np = 0;
        if (in.read(reinterpret_cast<char *>(&np), 4)) {
            parent.resize(np);
            for (int &id : parent) in.read(reinterpret_cast<char *>(&id), 4);
        }
        double max_edge = bits_to_double(argv[4]);
        RegularizeOptions opts;
        opts.aspect_threshold = bits_to_double(argv[5]);
        opts.slack = bits_to_double(argv[6]);
        opts.aggressive_slack = bits_to_double(argv[7]);
        opts.extreme_sliver_aspect = bits_to_double(argv[8]);
        opts.max_normal_delta_cos = bits_to_double(argv[9]);
        opts.aggressive_normal_delta_cos = bits_to_double(argv[10]);
        opts.sharp_edge_cos = bits_to_double(argv[11]);
        opts.maxrounds = static_cast<int>(std::strtol(argv[12], nullptr, 10));
        opts.preserve_excluded = std::strtoul(argv[13], nullptr, 10) != 0;
        (void)nt;
        RegularizeResult result = regularize_mesh(soup, parent, max_edge, opts);
        write_soup(out, result.geometry);
        write_u32(out, static_cast<uint32_t>(result.face_parent_id.size()));
        for (int id : result.face_parent_id) write_i32(out, id);
        write_u32(out, static_cast<uint32_t>(result.collapse_count));
        write_u32(out, static_cast<uint32_t>(result.reject_stats.frozen));
        write_u32(out, static_cast<uint32_t>(result.reject_stats.wing_count));
        write_u32(out, static_cast<uint32_t>(result.reject_stats.link_condition));
        write_u32(out, static_cast<uint32_t>(result.reject_stats.edge_cap));
        write_u32(out, static_cast<uint32_t>(result.reject_stats.normal_change));
        write_u32(out, static_cast<uint32_t>(result.reject_stats.degenerate));
        write_u32(out, static_cast<uint32_t>(result.reject_stats.folded_apex));
        return 0;
    }

    if (mode == "relocate") {
        if (argc != 11) return 2;
        TriSoup soup = read_soup(in);
        const size_t nt = soup.pos.size() / 3;
        std::vector<uint8_t> locked;
        if (std::strtoul(argv[9], nullptr, 10) != 0) {
            locked.resize(nt);
            if (!in.read(reinterpret_cast<char *>(locked.data()), nt)) return 3;
        }
        RelocateSettings settings;
        settings.iterations = static_cast<int>(std::strtol(argv[4], nullptr, 10));
        settings.max_move_fraction = bits_to_double(argv[5]);
        settings.min_gradient_fraction = bits_to_double(argv[6]);
        settings.contour_level = bits_to_double(argv[7]);
        settings.gradient_step_fraction = bits_to_double(argv[8]);
        int sample_mode = static_cast<int>(std::strtol(argv[10], nullptr, 10));
        HeightSampleFn sample = [&](const Vec3f &p, const Vec3f &sn, const Vec3f &bn) {
            if (sample_mode == 1) return 0.5f;
            return probe_sample(p, sn, bn);
        };
        RelocateResult result = relocate_to_contours(soup, sample, settings, locked);
        write_soup(out, result.geometry);
        write_u32(out, static_cast<uint32_t>(result.moved));
        write_u32(out, static_cast<uint32_t>(result.rejected));
        return 0;
    }
    if (mode == "flip") {
        if (argc != 9) return 2;
        TriSoup soup = read_soup(in);
        const size_t nt = soup.pos.size() / 3;
        std::vector<int> parent;
        uint32_t np = read_u32(in);
        parent.resize(np);
        for (int &id : parent) id = read_i32(in);
        std::vector<uint8_t> locked;
        if (std::strtoul(argv[7], nullptr, 10) != 0) {
            locked.resize(nt);
            if (!in.read(reinterpret_cast<char *>(locked.data()), nt)) return 3;
        }
        FlipSettings settings;
        settings.passes = static_cast<int>(std::strtol(argv[4], nullptr, 10));
        settings.min_gain_fraction = bits_to_double(argv[5]);
        settings.min_planar_cos = bits_to_double(argv[6]);
        int sample_mode = static_cast<int>(std::strtol(argv[8], nullptr, 10));
        HeightSampleFn sample = [&](const Vec3f &p, const Vec3f &sn, const Vec3f &bn) {
            if (sample_mode == 1) return 0.5f;
            return probe_sample(p, sn, bn);
        };
        FlipResult result = flip_edges_to_height(soup, parent, sample, settings, locked);
        write_soup(out, result.geometry);
        write_u32(out, static_cast<uint32_t>(result.face_parent_id.size()));
        for (int id : result.face_parent_id) write_i32(out, id);
        write_u32(out, static_cast<uint32_t>(result.flipped));
        return 0;
    }
    if (mode == "defects" || mode == "slivers") {
        if (mode == "defects" && argc != 5) return 2;
        if (mode == "slivers" && argc != 4) return 2;
        TriSoup soup = read_soup(in);
        if (mode == "defects") {
            double quant = bits_to_double(argv[4]);
            EdgeDefects d = count_edge_defects(soup, quant);
            write_u32(out, static_cast<uint32_t>(d.open));
            write_u32(out, static_cast<uint32_t>(d.non_manifold));
            write_u32(out, static_cast<uint32_t>(d.triangles));
        } else {
            write_u32(out, static_cast<uint32_t>(count_area_slivers(soup)));
        }
        return 0;
    }
    if (mode == "repair") {
        if (argc != 8) return 2;
        TriSoup soup = read_soup(in);
        std::vector<int> color;
        bool color_present = std::strtoul(argv[7], nullptr, 10) != 0;
        if (color_present) {
            uint32_t nc = read_u32(in);
            color.resize(nc);
            for (int &c : color) c = read_i32(in);
        }
        RepairOptions opts;
        opts.weld_quant = bits_to_double(argv[4]);
        opts.on_seg_tol = bits_to_double(argv[5]);
        opts.max_iters = static_cast<int>(std::strtol(argv[6], nullptr, 10));
        TriSoup result = resolve_t_junctions(soup, opts, color_present ? &color : nullptr);
        write_soup(out, result);
        write_u32(out, static_cast<uint32_t>(color_present ? color.size() : 0));
        if (color_present) for (int c : color) write_i32(out, c);
        return 0;
    }
    if (mode == "decimate") {
        if (argc != 10) return 2;
        TriSoup soup = read_soup(in);
        const size_t nt = soup.pos.size() / 3;
        std::vector<uint8_t> locked;
        if (std::strtoul(argv[7], nullptr, 10) != 0) {
            locked.resize(nt);
            if (!in.read(reinterpret_cast<char *>(locked.data()), nt)) return 3;
        }
        std::vector<int> color;
        if (std::strtoul(argv[8], nullptr, 10) != 0) {
            uint32_t nc = read_u32(in);
            color.resize(nc);
            for (int &c : color) c = read_i32(in);
        }
        size_t target = static_cast<size_t>(std::strtoull(argv[4], nullptr, 10));
        bool harvest_flat = std::strtoul(argv[5], nullptr, 10) != 0;
        double harvest_tol = bits_to_double(argv[6]);
        int progress_mode = static_cast<int>(std::strtol(argv[9], nullptr, 10));
        int calls = 0;
        DecimateProgressFn progress;
        if (progress_mode != 0) {
            progress = [&](double) {
                ++calls;
                if (progress_mode == 1) return true;
                if (progress_mode == 2) return false;
                return calls < 2;
            };
        }
        DecimateResult result = decimate(soup, target, harvest_flat, harvest_tol, locked,
                                         progress_mode != 0 ? progress : DecimateProgressFn{}, color);
        write_soup(out, result.geometry);
        write_u32(out, static_cast<uint32_t>(result.face_color.size()));
        for (int c : result.face_color) write_i32(out, c);
        write_u32(out, result.locked_over_budget ? 1 : 0);
        write_u32(out, result.target_cost_detail ? 1 : 0);
        return 0;
    }
    if (mode == "clamp") {
        if (argc != 5) return 2;
        TriSoup soup = read_soup(in);
        clamp_below_bottom(soup, bits_to_float(argv[4]));
        write_soup(out, soup);
        return 0;
    }
    if (mode == "snap") {
        if (argc != 6) return 2;
        TriSoup soup = read_soup(in);
        size_t dirty = snap_bottom_to_flat(soup, bits_to_float(argv[4]), bits_to_double(argv[5]));
        write_soup(out, soup);
        write_u32(out, static_cast<uint32_t>(dirty));
        return 0;
    }
    if (mode == "pipeline") {
        if (argc != 5) return 2;
        TriSoup soup = read_soup(in);
        const size_t nt = soup.pos.size() / 3;
        bool excluded_present = std::strtoul(argv[4], nullptr, 10) != 0;
        std::vector<uint8_t> excluded(excluded_present ? nt : 0);
        if (excluded_present && !in.read(reinterpret_cast<char *>(excluded.data()), nt)) return 3;
        PipelineSettings settings;
        uint32_t pipeline_mode = read_u32(in);
        uint64_t refine_bits = read_u64(in);
        uint32_t regularize = read_u32(in);
        uint64_t reg_mul_bits = read_u64(in);
        uint32_t relocate = read_u32(in);
        uint32_t flip = read_u32(in);
        uint32_t amplitude_bits = read_u32(in);
        uint32_t symmetric = read_u32(in);
        uint32_t bottom_bits = read_u32(in);
        uint32_t top_bits = read_u32(in);
        uint32_t no_downward = read_u32(in);
        uint32_t falloff_bits = read_u32(in);
        int32_t blend_smoothing = read_i32(in);
        uint32_t bounds_min_z_bits = read_u32(in);
        uint32_t bounds_max_z_bits = read_u32(in);
        uint64_t max_triangles = read_u64(in);
        uint32_t harvest_flat = read_u32(in);
        uint64_t harvest_tol_bits = read_u64(in);
        uint32_t preserve_untextured = read_u32(in);
        uint32_t clamp_below = read_u32(in);
        uint64_t bottom_snap_bits = read_u64(in);
        int32_t safety_cap = read_i32(in);
        uint32_t painted_mode = read_u32(in);
        uint32_t within_mode = read_u32(in);
        uint32_t color_mode = read_u32(in);
        uint32_t sample_mode = read_u32(in);
        uint32_t progress_mode = read_u32(in);
        if (!in) return 3;
        settings.refine_length = bits_to_double_u64(refine_bits);
        settings.regularize = regularize != 0;
        settings.regularize_second_pass_mul = bits_to_double_u64(reg_mul_bits);
        settings.relocate = relocate != 0;
        settings.flip_edges = flip != 0;
        settings.displace.amplitude = bits_to_float_u32(amplitude_bits);
        settings.displace.symmetric = symmetric != 0;
        settings.displace.bottom_angle_limit = bits_to_float_u32(bottom_bits);
        settings.displace.top_angle_limit = bits_to_float_u32(top_bits);
        settings.displace.no_downward_z = no_downward != 0;
        settings.displace.boundary_falloff = bits_to_float_u32(falloff_bits);
        settings.displace.blend_normal_smoothing = blend_smoothing;
        DisplaceBounds bounds;
        bounds.min = Vec3f(0.f, 0.f, bits_to_float_u32(bounds_min_z_bits));
        bounds.max = Vec3f(0.f, 0.f, bits_to_float_u32(bounds_max_z_bits));
        settings.max_triangles = static_cast<size_t>(max_triangles);
        settings.harvest_flat = harvest_flat != 0;
        settings.harvest_tol = bits_to_double_u64(harvest_tol_bits);
        settings.preserve_untextured = preserve_untextured != 0;
        settings.clamp_below_plate = clamp_below != 0;
        settings.bottom_snap_tol = bits_to_double_u64(bottom_snap_bits);
        settings.safety_cap = safety_cap;
        HeightSampleFn sample = [&](const Vec3f &p, const Vec3f &sn, const Vec3f &bn) {
            if (sample_mode == 1) return 0.5f;
            if (sample_mode == 2) return float(p.z()) / 10.0f;
            return probe_sample(p, sn, bn);
        };
        if (painted_mode != 0) {
            settings.painted = [&](const Vec3f &centroid) {
                if (painted_mode == 1) return centroid.x() < 5.0f;
                return true;
            };
        }
        if (within_mode != 0) {
            settings.paint_within = [&](const Vec3d &p, double r) {
                if (within_mode == 1) return p.x() < 4.0 + r * 0.1;
                return p.z() > 2.0 - r * 0.05;
            };
        }
        ColorSampleFn color_sample;
        if (color_mode != 0) {
            color_sample = [&](const Vec3f &centroid, const Vec3f &) {
                if (color_mode == 1) return centroid.x() > 5.0f ? 1 : -1;
                return 2;
            };
        }
        int progress_calls = 0;
        PipelineProgressFn progress;
        if (progress_mode != 0) {
            progress = [&](const char *stage, double fraction) {
                ++progress_calls;
                if (progress_mode == 1) return true;
                if (progress_mode == 2) return !(std::string(stage) == "subdivide" && fraction > 0.0);
                if (progress_mode == 3) return std::string(stage) != "regularize";
                if (progress_mode == 4) return std::string(stage) != "align edges";
                if (progress_mode == 5) return std::string(stage) != "decimate";
                return progress_calls < 3;
            };
        }
        PipelineResult result = run_pipeline(
            soup, sample, settings, bounds, pipeline_mode != 0 ? PipelineMode::Export : PipelineMode::Bake,
            excluded, progress_mode != 0 ? progress : PipelineProgressFn{},
            nullptr, color_mode != 0 ? color_sample : ColorSampleFn{});
        write_soup(out, result.geometry);
        write_u32(out, static_cast<uint32_t>(result.face_color.size()));
        for (int c : result.face_color) write_i32(out, c);
        write_u32(out, static_cast<uint32_t>(result.face_parent_id.size()));
        for (int id : result.face_parent_id) write_i32(out, id);
        write_u32(out, result.safety_cap_hit ? 1 : 0);
        write_u32(out, result.locked_over_budget ? 1 : 0);
        write_u32(out, static_cast<uint32_t>(result.collapse_count));
        write_u32(out, result.canceled ? 1 : 0);
        write_u32(out, static_cast<uint32_t>(result.triangles_refined));
        write_u32(out, static_cast<uint32_t>(result.triangles_budget));
        write_u32(out, result.budget_limited ? 1 : 0);
        write_u32(out, result.simplified ? 1 : 0);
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
