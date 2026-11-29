#define NANOSVG_IMPLEMENTATION
#include "nanosvg/nanosvg.h"
#include "libslic3r/Model.hpp"
#include "libslic3r/Preset.hpp"
#include "libslic3r/PrintConfig.hpp"
#include "libslic3r/Utils.hpp"
#include "libslic3r/Format/ProjectStrategy.hpp"
#include <boost/uuid/detail/sha1.hpp>
#include <nlohmann/json.hpp>
#include <cstdint>
#include <cstring>
#include <fstream>
#include <iomanip>
#include <iostream>
#include <sstream>
#include <stdexcept>

using namespace Slic3r;
using Json = nlohmann::json;

static const char *origin_name(En3mfType origin)
{
    switch (origin) {
    case En3mfType::From_Orca: return "From_Orca";
    case En3mfType::From_BBS: return "From_BBS";
    case En3mfType::From_Prusa: return "From_Prusa";
    case En3mfType::From_Other: return "From_Other";
    }
    throw std::logic_error("unexpected origin");
}

static Json matrix_json(const Transform3d &transform)
{
    Json rows = Json::array();
    for (int row = 0; row < 4; ++row) {
        Json values = Json::array();
        for (int column = 0; column < 4; ++column)
            values.push_back(transform.matrix()(row, column));
        rows.push_back(values);
    }
    return rows;
}

static std::string mesh_sha1(const indexed_triangle_set &mesh)
{
    boost::uuids::detail::sha1 hash;
    auto word = [&](uint32_t value) {
        for (int shift = 0; shift < 32; shift += 8)
            hash.process_byte(static_cast<unsigned char>(value >> shift));
    };
    for (const auto &vertex : mesh.vertices)
        for (int axis = 0; axis < 3; ++axis) {
            uint32_t bits;
            float value = vertex[axis];
            std::memcpy(&bits, &value, sizeof(bits));
            word(bits);
        }
    for (const auto &triangle : mesh.indices)
        for (int axis = 0; axis < 3; ++axis)
            word(static_cast<uint32_t>(triangle[axis]));
    boost::uuids::detail::sha1::digest_type digest;
    hash.get_digest(digest);
    std::ostringstream out;
    out << std::hex << std::setfill('0');
    for (auto part : digest) out << std::setw(2) << static_cast<unsigned int>(part);
    return out.str();
}

static Json config_values(const ConfigBase &config)
{
    Json values = Json::object();
    for (const auto &key : config.keys()) values[key] = config.opt_serialize(key);
    return values;
}

int main(int argc, char **argv)
{
    if (argc != 6) {
        std::cerr << "usage: three-mf-import project|geometry|mask:N input.3mf resources-dir data-dir output.json\n";
        return 2;
    }
    Json result = {{"source_pin", "40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19"},
                   {"entry", "Model::read_from_archive"},
                   {"gui_policy_executed", false}};
    try {
        const std::string mode = argv[1];
        if (mode != "project" && mode != "geometry" && mode.rfind("mask:", 0) != 0)
            throw std::runtime_error("unknown strategy");
        set_resources_dir(argv[3]);
        set_data_dir(argv[4]);
        set_temporary_dir(argv[4]);
        auto strategy = LoadStrategy::LoadModel;
        if (mode == "project")
            strategy = strategy | LoadStrategy::LoadConfig | LoadStrategy::CheckVersion | LoadStrategy::LoadAuxiliary;
        if (mode.rfind("mask:", 0) == 0)
            strategy = static_cast<LoadStrategy>(std::stoul(mode.substr(5)));
        result["strategy"] = mode;
        result["strategy_mask"] = static_cast<int>(strategy);
        DynamicPrintConfig config;
        ConfigSubstitutionContext substitutions{ForwardCompatibilitySubstitutionRule::Enable};
        En3mfType origin = En3mfType::From_BBS;
        Semver version;
        PlateDataPtrs plates;
        std::vector<Preset *> presets;
        Model model = Model::read_from_archive(argv[2], &config, &substitutions, origin,
                                               strategy, &plates, &presets, &version);
        result["origin"] = origin_name(origin);
        result["origin_value"] = static_cast<int>(origin);
        result["is_bbl_3mf"] = origin == En3mfType::From_BBS || origin == En3mfType::From_Orca;
        result["is_bbl_3mf_observation"] = "derived from returned origin; raw importer flag not exposed by this entry";
        result["file_version"] = version.to_string();
        result["config_empty"] = config.empty();
        result["config_keys"] = config.keys();
        result["config_values"] = config_values(config);
        result["objects"] = Json::array();
        size_t volumes = 0, instances = 0;
        for (const auto *object : model.objects) {
            Json entry = {{"name", object->name}, {"volumes", Json::array()}, {"instances", Json::array()}};
            entry["config_keys"] = object->config.get().keys();
            entry["config_values"] = config_values(object->config.get());
            for (const auto *volume : object->volumes) {
                const auto &mesh = volume->mesh().its;
                Json vertices = Json::array(), indices = Json::array();
                for (const auto &v : mesh.vertices) vertices.push_back({v[0], v[1], v[2]});
                for (const auto &t : mesh.indices) indices.push_back({t[0], t[1], t[2]});
                entry["volumes"].push_back({{"name", volume->name},
                    {"vertices", mesh.vertices.size()}, {"triangles", mesh.indices.size()},
                    {"mesh_vertices_f32", vertices}, {"mesh_indices_u32", indices},
                    {"mesh_sha1_f32le_indices_u32le", mesh_sha1(mesh)},
                    {"transform", matrix_json(volume->get_matrix())},
                    {"config_keys", volume->config.get().keys()},
                    {"config_values", config_values(volume->config.get())}});
                ++volumes;
            }
            for (const auto *instance : object->instances) {
                entry["instances"].push_back(matrix_json(instance->get_matrix()));
                ++instances;
            }
            result["objects"].push_back(entry);
        }
        result["object_count"] = model.objects.size();
        result["volume_count"] = volumes;
        result["instance_count"] = instances;
        result["plate_count"] = plates.size();
        result["embedded_preset_count"] = presets.size();
        for (auto *preset : presets) delete preset;
        result["ok"] = true;
        std::ofstream(argv[5]) << result.dump(2) << '\n';
        return 0;
    } catch (const std::exception &error) {
        result["ok"] = false;
        result["exception"] = error.what();
        std::ofstream(argv[5]) << result.dump(2) << '\n';
        return 1;
    }
}
