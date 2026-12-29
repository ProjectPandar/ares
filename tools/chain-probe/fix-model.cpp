#define NANOSVG_IMPLEMENTATION
#include "nanosvg/nanosvg.h"

// Window-only Fix Model rules cut from OrcaSlicer 2.5.5:
// Utils/FixModelByCgal.cpp:35-111, GUI_ObjectList.cpp:619-679,6439-6589,
// Model.cpp:3042-3059, Plater.cpp:22354-22360.
#include "libslic3r/Format/bbs_3mf.hpp"
#include "libslic3r/Model.hpp"
#include "libslic3r/MeshRepair.hpp"
#include "libslic3r/Preset.hpp"
#include "libslic3r/Utils.hpp"
#include <cstdlib>
#include <boost/uuid/detail/sha1.hpp>
#include <algorithm>
#include <cstdint>
#include <cstring>
#include <fstream>
#include <iomanip>
#include <iostream>
#include <iterator>
#include <sstream>
#include <stdexcept>
#include <string>
#include <vector>
#include <nlohmann/json.hpp>

using namespace Slic3r;
using Json = nlohmann::json;
static const char *PIN = "3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a";

static std::string sha1_mesh(const indexed_triangle_set &mesh) {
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
    for (const auto &tri : mesh.indices)
        for (int axis = 0; axis < 3; ++axis)
            word(static_cast<uint32_t>(tri[axis]));
    boost::uuids::detail::sha1::digest_type digest;
    hash.get_digest(digest);
    std::ostringstream out;
    out << std::hex << std::setfill('0');
    for (auto part : digest)
        out << std::setw(2) << static_cast<unsigned int>(part);
    return out.str();
}

static std::string plural(size_t n, const char *one, const char *many) { return n == 1 ? one : many; }

// GUI_ObjectList.cpp:619-679.
static std::pair<std::string, std::string> errors_info(size_t obj_idx, int vol_idx, Model &model, bool sidebar) {
    const ModelObject *object = model.objects[obj_idx];
    const TriangleMeshStats &stats = vol_idx < 0 ? object->get_object_stl_stats() : object->volumes[vol_idx]->mesh().stats();
    if (!stats.repaired() && stats.manifold()) return {"", ""};
    std::string repaired, remaining;
    if (stats.repaired()) {
        int errors = object->get_repaired_errors_count(vol_idx);
        repaired = std::to_string(errors) + " " + plural(size_t(errors), "error", "errors") + " repaired";
    }
    if (!stats.manifold()) {
        remaining = "Error: " + std::to_string(stats.open_edges) + " non-manifold " + plural(size_t(stats.open_edges), "edge", "edges") + ".";
    }
    std::string tooltip;
    if (stats.repaired()) tooltip += repaired + "\n";
    if (!stats.manifold()) {
        tooltip += "Remaining errors:\n\t" + std::to_string(stats.open_edges) + " non-manifold " + plural(size_t(stats.open_edges), "edge", "edges") + "\n";
    }
    std::string info = stats.manifold() ? repaired : (remaining + (stats.repaired() ? "\n" + repaired : ""));
    if (sidebar) return {tooltip, info};
    tooltip += "\nClick the icon to repair model object";
    return {tooltip, info};
}

static Json object_state(const Model &model, size_t object_index) {
    const ModelObject &object = *model.objects[object_index];
    Json volumes = Json::array();
    for (const ModelVolume *volume : object.volumes) {
        const auto stats = volume->mesh().stats();
        const auto &re = stats.repaired_errors;
        int painted = 0;
        for (const auto *a : {&volume->supported_facets, &volume->seam_facets, &volume->mmu_segmentation_facets, &volume->fuzzy_skin_facets})
            painted += a->get_data().bitstream.empty() ? 0 : 1;
        volumes.push_back({
            {"name", volume->name},
            {"vertices", volume->mesh().its.vertices.size()},
            {"triangles", volume->mesh().its.indices.size()},
            {"mesh_sha1", sha1_mesh(volume->mesh().its)},
            {"painted", painted},
            {"any_painted", volume->is_any_painted()},
            {"open_edges", stats.open_edges},
            {"repaired_errors", re.degenerate_facets + re.edges_fixed + re.facets_removed + re.facets_reversed + re.backwards_edges},
            {"mesh_stat", {{"edges_fixed", re.edges_fixed}, {"degenerate_facets", re.degenerate_facets},
                           {"facets_removed", re.facets_removed}, {"facets_reversed", re.facets_reversed},
                           {"backwards_edges", re.backwards_edges}}},
        });
    }
    auto object_info = errors_info(int(object_index), -1, const_cast<Model &>(model), false);
    Json info = Json::array();
    for (size_t i = 0; i < object.volumes.size(); ++i) {
        auto volume_info = errors_info(int(object_index), int(i), const_cast<Model &>(model), false);
        info.push_back({volume_info.first, volume_info.second});
    }
    return {
        {"name", object.name},
        {"auto_drop", object.auto_drop},
        {"min_z", object.min_z()},
        {"cut", object.is_cut()},
        {"mesh_health", {{"open_edges", object.get_object_stl_stats().open_edges}, {"repaired_errors", object.get_repaired_errors_count()}}},
        {"tooltip", object_info.first}, {"info_errors", object_info.second},
        {"volumes", volumes},
        {"volume_info", info},
        {"instances", object.instances.size()},
    };
}

static Model load_model(const char *path, DynamicPrintConfig &config) {
    ConfigSubstitutionContext substitutions{ForwardCompatibilitySubstitutionRule::Enable};
    PlateDataPtrs plates;
    std::vector<Preset *> presets;
    En3mfType origin; Semver version;
    Model model = Model::read_from_archive(path, &config, &substitutions, origin,
        LoadStrategy::LoadModel | LoadStrategy::LoadConfig | LoadStrategy::CheckVersion, &plates, &presets, &version);
    for (Preset *p : presets) delete p;
    for (PlateData *p : plates) delete p;
    return model;
}

static void store_path(const char *path, Model &model, DynamicPrintConfig &config) {
    PlateData plate;
    plate.plate_index = 0;
    for (int obj = 0; obj < int(model.objects.size()); ++obj)
        for (int inst = 0; inst < int(model.objects[obj]->instances.size()); ++inst)
            plate.objects_and_instances.emplace_back(obj, inst);
    StoreParams params;
    params.path = path;
    params.model = &model;
    params.config = &config;
    params.plate_data_list = {&plate};
    params.strategy = SaveStrategy::Silence | SaveStrategy::SplitModel;
    if (!store_bbs_3mf(params)) throw std::runtime_error("store_bbs_3mf failed");
}

int main(int argc, char **argv) {
    const char *tmp = std::getenv("TMPDIR");
    set_temporary_dir(tmp != nullptr && *tmp != 0 ? tmp : "/tmp");
    if (argc != 6) { std::cerr << "usage: fix-model <object|volume|all> <keep_painting> <fixture> <out.3mf> <manifest.json>\n"; return 2; }
    const std::string mode = argv[1];
    const bool keep = std::string(argv[2]) == "1";
    DynamicPrintConfig config;
    Model model = load_model(argv[3], config);
    if (model.objects.empty()) throw std::runtime_error("no objects");
    Json before = Json::array();
    for (size_t i = 0; i < model.objects.size(); ++i) before.push_back(object_state(model, i));

    std::vector<int> obj_idxs, vol_idxs;
    if (mode == "volume") { obj_idxs = {0}; vol_idxs = {0}; }
    else if (mode == "object") obj_idxs = {0};
    else if (mode == "all") for (int i = 0; i < int(model.objects.size()); ++i) obj_idxs.push_back(i);
    else throw std::runtime_error("bad mode");

    std::vector<std::string> success, failed_model, failed_reason;
    size_t unchanged = 0;
    bool painting_removed = false;
    auto model_names = [&]() {
        std::vector<std::string> names;
        if (vol_idxs.empty()) for (int idx : obj_idxs) names.push_back(model.objects[idx]->name);
        else for (int idx : vol_idxs) names.push_back(model.objects[obj_idxs.front()]->volumes[idx]->name);
        return names;
    }();
    auto fix_one = [&](int obj_idx, int vol_idx, int model_idx) {
        ModelObject *mo = model.objects[obj_idx];
        const std::string &model_name = model_names[model_idx];
        auto count_painted = [mo]() {
            return std::count_if(mo->volumes.begin(), mo->volumes.end(), [](const ModelVolume *mv) { return mv->is_any_painted(); });
        };
        const auto painted_before = count_painted();
        bool modified = false;
        std::string error;
        MeshRepairStats stats;
        std::vector<ModelVolume *> volumes;
        if (vol_idx < 0) volumes = mo->volumes;
        else volumes.push_back(mo->volumes[vol_idx]);
        for (ModelVolume *volume : volumes) {
            MeshRepairStats volume_stats;
            std::string volume_error;
            if (!volume->repair(keep, &volume_stats, &volume_error)) {
                if (!error.empty()) error += "\n";
                if (volumes.size() > 1) error += volume->name + ": ";
                error += volume_error;
            }
            modified = modified || volume_stats.modified;
        }
        if (modified) {
            painting_removed = painting_removed || count_painted() < painted_before;
            mo->ensure_on_bed();
        }
        if (!error.empty()) { failed_model.push_back(model_name); failed_reason.push_back(error); }
        else if (modified) success.push_back(model_name);
        else ++unchanged;
    };
    if (vol_idxs.empty()) {
        for (size_t i = 0; i < obj_idxs.size(); ++i) fix_one(obj_idxs[i], -1, int(i));
    } else {
        for (size_t i = 0; i < vol_idxs.size(); ++i) fix_one(obj_idxs.front(), vol_idxs[i], int(i));
    }
    std::vector<std::string> blocks;
    if (!success.empty()) {
        std::string block = success.size() == 1 ? "The following model object has been repaired:" : "The following model objects have been repaired:";
        for (auto &name : success) block += "\n   - " + name;
        blocks.push_back(block);
    }
    if (!failed_model.empty()) {
        std::string block = failed_model.size() == 1 ? "Failed to repair the following model object:" : "Failed to repair the following model objects:";
        for (size_t i = 0; i < failed_model.size(); ++i) block += "\n   - " + failed_model[i] + ": " + failed_reason[i];
        blocks.push_back(block);
    }
    if (unchanged > 0)
        blocks.push_back(std::to_string(unchanged) + " model " + plural(unchanged, "object", "objects") + " needed no repair.");
    std::string msg;
    for (auto &block : blocks) msg += (msg.empty() ? "" : "\n\n") + block;
    if (msg.empty()) msg = "Repairing was canceled";
    for (auto *obj : model.objects) obj->invalidate_bounding_box();

    store_path(argv[4], model, config);
    DynamicPrintConfig reopened_config;
    Model reopened = load_model(argv[4], reopened_config);
    Json after = Json::array();
    for (size_t i = 0; i < model.objects.size(); ++i) after.push_back(object_state(model, i));
    Json re = Json::array();
    for (size_t i = 0; i < reopened.objects.size(); ++i) re.push_back(object_state(reopened, i));
    Json manifest = {
        {"source_pin", PIN}, {"mode", mode}, {"keep_painting", keep},
        {"outcomes", {{"repaired", success}, {"failed", Json::array()}, {"unchanged", unchanged}, {"painting_removed", painting_removed}}},
        {"failed", Json::array()}, {"message", msg},
        {"painting_notice", painting_removed ? "Custom supports and color painting were removed before repairing." : ""},
        {"before", before}, {"after", after}, {"reopened", re},
    };
    for (size_t i = 0; i < failed_model.size(); ++i)
        manifest["failed"].push_back({{"model", failed_model[i]}, {"reason", failed_reason[i]}});
    std::ofstream out(argv[5]);
    out << manifest.dump(2) << "\n";
    return 0;
}
