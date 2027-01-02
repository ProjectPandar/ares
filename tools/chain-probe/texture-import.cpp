#define NANOSVG_IMPLEMENTATION
#include "nanosvg/nanosvg.h"

#include <algorithm>
#include <array>
#include <cmath>
#include <cstddef>
#include <fstream>
#include <iostream>
#include <map>
#include <memory>
#include <set>
#include <sstream>
#include <string>
#include <vector>

#include <nlohmann/json.hpp>

#include "libslic3r/Format/AssimpImport.hpp"
#include "libslic3r/Format/OBJ.hpp"
#include "libslic3r/Model.hpp"
#include "libslic3r/TexturePainting.hpp"
#include "libslic3r/MeshRepair.hpp"
#include "libslic3r/TriangleMesh.hpp"
#include "libslic3r/TriangleSelector.hpp"
#include "libslic3r/TextureToColor/ColorUtils.hpp"

using namespace Slic3r;
using Json = nlohmann::json;

static std::string arg_value(int argc, char **argv, const std::string &key, const std::string &fallback = "")
{
    for (int i = 1; i + 1 < argc; ++i)
        if (key == argv[i])
            return argv[i + 1];
    return fallback;
}

static bool has_arg(int argc, char **argv, const std::string &key)
{
    for (int i = 1; i < argc; ++i)
        if (key == argv[i])
            return true;
    return false;
}

static Json vec3(const std::array<float, 3> &v) { return {v[0], v[1], v[2]}; }
static Json vec2(const std::array<float, 2> &v) { return {v[0], v[1]}; }
static Json vec4(const std::array<float, 4> &v) { return {v[0], v[1], v[2], v[3]}; }
static Json rgb(const std::array<std::size_t, 3> &c) { return {c[0], c[1], c[2]}; }

static Json dump_textured(const TexturedMesh &m)
{
    Json j;
    j["vertices"] = Json::array();
    for (const auto &v : m.vertices) j["vertices"].push_back(vec3(v));
    j["indices"] = m.indices;
    j["uvs"] = Json::array();
    for (const auto &v : m.uvs) j["uvs"].push_back(vec2(v));
    j["uv_coords"] = Json::array();
    for (const auto &v : m.uv_coords) j["uv_coords"].push_back(vec2(v));
    j["uv_indices"] = m.uv_indices;
    j["material_ids"] = m.material_ids;
    j["material_texture_map"] = m.material_texture_map;
    j["material_colors"] = Json::array();
    for (const auto &c : m.material_colors) j["material_colors"].push_back(vec4(c));
    j["precomputed_face_colors"] = Json::array();
    for (const auto &c : m.precomputed_face_colors) j["precomputed_face_colors"].push_back(rgb(c));
    j["precomputed_vertex_colors"] = Json::array();
    for (const auto &c : m.precomputed_vertex_colors) j["precomputed_vertex_colors"].push_back(vec4(c));
    j["textures"] = Json::array();
    for (const auto &t : m.textures)
        j["textures"].push_back({{"width", t.width}, {"height", t.height}, {"channels", t.channels}, {"size", t.data.size()}});
    return j;
}

static Json dump_painted(const PaintedMesh &p)
{
    Json j;
    j["vertices"] = Json::array();
    for (const auto &v : p.vertices) j["vertices"].push_back(vec3(v));
    j["indices"] = p.indices;
    j["face_colors"] = Json::array();
    for (const auto &c : p.face_colors) j["face_colors"].push_back(rgb(c));
    j["cluster_colors"] = Json::array();
    for (const auto &c : p.cluster_colors) j["cluster_colors"].push_back(rgb(c));
    return j;
}

static std::array<std::size_t, 3> parse_hex(const std::string &hex)
{
    std::string s = hex;
    if (!s.empty() && s[0] == '#') s.erase(0, 1);
    unsigned long v = std::strtoul(s.c_str(), nullptr, 16);
    return {(v >> 16) & 255, (v >> 8) & 255, v & 255};
}

static std::string to_hex(const std::array<std::size_t, 3> &c)
{
    char buf[16];
    std::snprintf(buf, sizeof(buf), "#%02X%02X%02X", (unsigned) c[0], (unsigned) c[1], (unsigned) c[2]);
    return buf;
}

static std::vector<std::array<float, 4>> parse_filaments(const std::string &text)
{
    std::vector<std::array<float, 4>> out;
    std::stringstream in(text);
    std::string item;
    while (std::getline(in, item, ',')) {
        if (item.empty()) continue;
        auto c = parse_hex(item);
        out.push_back({c[0] / 255.f, c[1] / 255.f, c[2] / 255.f, 1.f});
    }
    return out;
}

struct MatchState {
    std::vector<FilamentMatch> matches;
    std::vector<std::array<float, 4>> colors;
    std::vector<std::string> hexes;
    size_t existing_count = 0;
    bool dropped = false;
};

static MatchState auto_match(const PaintedMesh &painted,
                             const std::vector<std::array<float, 4>> &existing,
                             bool auto_merge)
{
    MatchState s;
    s.existing_count = existing.size();
    s.colors = existing;
    for (const auto &c : existing) s.hexes.push_back(to_hex(parse_hex("")));
    // Rebuild hex strings from the exact existing colors.
    for (size_t i = 0; i < existing.size(); ++i) {
        const auto &c = existing[i];
        s.hexes[i] = to_hex({
            (size_t) std::lround(c[0] * 255.f),
            (size_t) std::lround(c[1] * 255.f),
            (size_t) std::lround(c[2] * 255.f)});
    }
    auto add_virtual = [&](const std::array<std::size_t, 3> &color) -> int {
        if (s.colors.size() >= (size_t) EnforcerBlockerType::ExtruderMax) {
            s.dropped = true;
            return -1;
        }
        int idx = (int) s.colors.size();
        s.colors.push_back({color[0] / 255.f, color[1] / 255.f, color[2] / 255.f, 1.f});
        s.hexes.push_back(to_hex(color));
        return idx;
    };
    auto closest = [&](const std::array<std::size_t, 3> &color) -> int {
        int best = -1;
        double best_d = 1e300;
        for (size_t i = 0; i < s.colors.size() && i < (size_t) EnforcerBlockerType::ExtruderMax; ++i) {
            double d = compute_delta_e(color, s.colors[i]);
            if (d < best_d) { best_d = d; best = (int) i; }
        }
        return best;
    };
    if (auto_merge && !existing.empty()) {
        std::vector<std::string> names(existing.size());
        for (size_t i = 0; i < names.size(); ++i) names[i] = "Filament " + std::to_string(i + 1);
        s.matches = match_clusters_to_filaments(painted.cluster_colors, existing, names);
        std::map<std::array<std::size_t, 3>, int> by_color;
        for (auto &m : s.matches) {
            if (m.delta_e <= 5.0) continue;
            int idx;
            auto it = by_color.find(m.cluster_color);
            if (it != by_color.end()) idx = it->second;
            else {
                idx = add_virtual(m.cluster_color);
                if (idx >= 0) by_color[m.cluster_color] = idx;
                idx = idx >= 0 ? idx : closest(m.cluster_color);
            }
            m.filament_index = idx;
            if (idx >= 0) {
                m.filament_color = s.colors[idx];
                m.delta_e = idx >= (int) s.existing_count ? 0.0 : compute_delta_e(m.cluster_color, m.filament_color);
            }
        }
    } else {
        for (size_t i = 0; i < painted.cluster_colors.size(); ++i) {
            const auto &cc = painted.cluster_colors[i];
            FilamentMatch fm;
            fm.cluster_index = (int) i;
            fm.cluster_color = cc;
            int idx = add_virtual(cc);
            fm.filament_index = idx >= 0 ? idx : closest(cc);
            if (fm.filament_index >= 0) {
                fm.filament_color = s.colors[fm.filament_index];
                fm.delta_e = fm.filament_index >= (int) s.existing_count ? 0.0 : compute_delta_e(cc, fm.filament_color);
            }
            s.matches.push_back(fm);
        }
    }
    return s;
}

static Json dump_matches(const MatchState &s)
{
    Json j;
    j["existing_count"] = s.existing_count;
    j["dropped"] = s.dropped;
    j["colors"] = Json::array();
    for (const auto &c : s.colors) j["colors"].push_back(vec4(c));
    j["hexes"] = s.hexes;
    j["matches"] = Json::array();
    for (const auto &m : s.matches)
        j["matches"].push_back({
            {"cluster_index", m.cluster_index}, {"filament_index", m.filament_index},
            {"delta_e", m.delta_e}, {"cluster_color", rgb(m.cluster_color)},
            {"filament_color", vec4(m.filament_color)}});
    return j;
}

static TexturePaintingSettings::MeshRepairDecision repair_decision(const std::string &s)
{
    if (s == "ask") return TexturePaintingSettings::MeshRepairDecision::Ask;
    if (s == "repair") return TexturePaintingSettings::MeshRepairDecision::RepairAndImport;
    return TexturePaintingSettings::MeshRepairDecision::ImportWithoutRepair;
}

static std::string repair_mode(int argc, char **argv)
{
    return arg_value(argc, argv, "--repair", "none");
}

static bool paint_model(const TexturedMesh &mesh, TexturePaintingSettings settings,
                        PaintedMesh &painted, bool &repair_required)
{
    if (!mesh.precomputed_face_colors.empty())
        return face_colors_to_painting(mesh, painted, settings);
    return texture_to_painting(mesh, painted, settings);
}

static int run_load(int argc, char **argv)
{
    std::string input = arg_value(argc, argv, "--input");
    Model model = Model::read_from_file(input);
    if (!model.texture_mesh) { std::cerr << "no texture_mesh\n"; return 2; }
    Json j;
    j["texture_mesh"] = dump_textured(*model.texture_mesh);
    j["objects"] = Json::array();
    for (ModelObject *obj : model.objects) {
        Json jo;
        jo["name"] = obj->name;
        jo["volumes"] = Json::array();
        for (ModelVolume *vol : obj->volumes) {
            Json jv;
            jv["vertices"] = vol->mesh().its.vertices;
            jv["indices"] = vol->mesh().its.indices;
            jv["mesh_offset"] = {vol->source.mesh_offset.x(), vol->source.mesh_offset.y(), vol->source.mesh_offset.z()};
            jo["volumes"].push_back(jv);
        }
        j["objects"].push_back(jo);
    }
    std::string out = arg_value(argc, argv, "--output");
    if (out.empty()) std::cout << j.dump() << "\n";
    else { std::ofstream f(out); f << j.dump() << "\n"; }
    return 0;
}

static int run_paint(int argc, char **argv, bool apply)
{
    std::string input = arg_value(argc, argv, "--input");
    std::string output = arg_value(argc, argv, "--output");
    Model model = Model::read_from_file(input);
    if (!model.texture_mesh) { std::cerr << "no texture_mesh\n"; return 2; }
    TexturePaintingSettings settings;
    settings.target_colors_num = (size_t) std::stoul(arg_value(argc, argv, "--colors", "0"));
    settings.smooth_weight = std::stod(arg_value(argc, argv, "--smooth", "5")) / 10.0;
    settings.mesh_repair_decision = repair_decision(repair_mode(argc, argv));
    bool repair_required = false;
    settings.mesh_repair_decision_required = &repair_required;
    settings.mesh_repair_callback = [](const indexed_triangle_set &its, indexed_triangle_set &out,
                                       std::function<void(const char *, unsigned)> progress,
                                       std::function<bool()> cancel, std::string *err) {
        TriangleMesh tm(its);
        struct Canceled {};
        try {
            if (!repair_mesh(tm, nullptr, err, [&cancel](int) {
                    if (cancel && cancel()) throw Canceled();
                }))
                return false;
        } catch (const Canceled &) {
            return false;
        }
        if (progress) progress("Repairing mesh", 100);
        out = tm.its;
        return true;
    };
    PaintedMesh painted;
    bool ok = paint_model(*model.texture_mesh, settings, painted, repair_required);
    Json j;
    j["ok"] = ok;
    j["repair_required"] = repair_required;
    j["cluster_count"] = painted.cluster_colors.size();
    j["painted"] = dump_painted(painted);
    MatchState ms = auto_match(painted, parse_filaments(arg_value(argc, argv, "--filaments", "#26A69A")),
                               arg_value(argc, argv, "--auto-merge", "1") == "1");
    j["match"] = dump_matches(ms);
    if (apply && ok && !model.objects.empty()) {
        ModelObject *obj = model.objects.front();
        ModelVolume *target = nullptr;
        for (ModelVolume *v : obj->volumes) if (v->is_model_part()) { target = v; break; }
        std::vector<FilamentMatch> remapped = ms.matches;
        std::map<std::array<std::size_t, 3>, int> color_to_filament;
        for (auto &m : remapped) {
            if (m.cluster_index < 0 || m.cluster_index >= (int) painted.cluster_colors.size()) continue;
            m.filament_index = m.filament_index < 0 ? -1 : m.filament_index;
            if (m.filament_index >= 0)
                color_to_filament[painted.cluster_colors[m.cluster_index]] = m.filament_index + 1;
        }
        int min_extruder = -1;
        for (const auto &fc : painted.face_colors) {
            auto it = color_to_filament.find(fc);
            if (it != color_to_filament.end() && (min_extruder < 0 || it->second < min_extruder))
                min_extruder = it->second;
        }
        bool applied = target && apply_painted_mesh_to_volume(painted, remapped, *target);
        if (applied) {
            target->config.set("extruder", min_extruder);
            obj->config.set("extruder", min_extruder);
            obj->ensure_on_bed();
        }
        Json ja;
        ja["applied"] = applied;
        ja["extruder"] = min_extruder;
        ja["filaments"] = ms.hexes;
        ja["new_physicals"] = Json::array();
        for (size_t i = ms.existing_count; i < ms.hexes.size(); ++i) ja["new_physicals"].push_back(ms.hexes[i]);
        ja["facet_states"] = Json::array();
        if (applied) {
            for (const auto &fc : painted.face_colors) {
                auto it = color_to_filament.find(fc);
                ja["facet_states"].push_back(it == color_to_filament.end() ? 0 : it->second);
            }
            ja["vertices"] = target->mesh().its.vertices;
            ja["indices"] = target->mesh().its.indices;
            ja["volume_offset"] = {target->source.mesh_offset.x(), target->source.mesh_offset.y(), target->source.mesh_offset.z()};
        }
        j["apply"] = ja;
    }
    if (output.empty()) std::cout << j.dump() << "\n";
    else { std::ofstream f(output); f << j.dump() << "\n"; }
    return 0;
}

static int run_match(int argc, char **argv)
{
    PaintedMesh painted;
    std::stringstream in(arg_value(argc, argv, "--clusters"));
    std::string item;
    while (std::getline(in, item, ';')) {
        if (item.empty()) continue;
        painted.cluster_colors.push_back(parse_hex(item));
    }
    MatchState ms = auto_match(painted, parse_filaments(arg_value(argc, argv, "--filaments", "#26A69A")),
                               arg_value(argc, argv, "--auto-merge", "1") == "1");
    std::cout << dump_matches(ms).dump() << "\n";
    return 0;
}

static int run_delta(int argc, char **argv)
{
    auto rgb1 = parse_hex(arg_value(argc, argv, "--rgb"));
    std::string rgba_text = arg_value(argc, argv, "--rgba");
    std::stringstream in(rgba_text);
    std::vector<float> values;
    std::string tok;
    while (std::getline(in, tok, ',')) values.push_back(std::stof(tok));
    std::array<float, 4> rgba = {values[0], values[1], values[2], values.size() > 3 ? values[3] : 1.f};
    Json j = {{"delta_e", compute_delta_e(rgb1, rgba)}};
    std::cout << j.dump() << "\n";
    return 0;
}

int main(int argc, char **argv)
{
    try {
        std::string mode = argc > 1 ? argv[1] : "";
        if (mode == "load") return run_load(argc, argv);
        if (mode == "paint") return run_paint(argc, argv, false);
        if (mode == "apply") return run_paint(argc, argv, true);
        if (mode == "match") return run_match(argc, argv);
        if (mode == "delta") return run_delta(argc, argv);
        std::cerr << "unknown mode\n";
        return 64;
    } catch (const std::exception &e) {
        std::cerr << "error: " << e.what() << "\n";
        return 1;
    }
}
