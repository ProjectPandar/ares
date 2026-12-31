#define NANOSVG_IMPLEMENTATION
#include "nanosvg/nanosvg.h"
#include "libslic3r/Format/DRC.hpp"
#include "libslic3r/Format/bbs_3mf.hpp"
#include "libslic3r/CSGMesh/CSGMesh.hpp"
#include "libslic3r/CSGMesh/ModelToCSGMesh.hpp"
#include "libslic3r/CSGMesh/PerformCSGMeshBooleans.hpp"
#include "libslic3r/MeshBoolean.hpp"
#include "libslic3r/Model.hpp"
#include "libslic3r/Preset.hpp"
#include "libslic3r/PrintConfig.hpp"
#include "libslic3r/TriangleMesh.hpp"
#include "libslic3r/Utils.hpp"
#include <nlohmann/json.hpp>
#include <boost/algorithm/string.hpp>
#include <boost/filesystem.hpp>
#include <algorithm>
#include <cctype>
#include <cstdint>
#include <cstring>
#include <filesystem>
#include <fstream>
#include <iostream>
#include <iterator>
#include <set>
#include <sstream>
#include <stdexcept>
#include <string>
#include <vector>

using namespace Slic3r;
using Json = nlohmann::json;
namespace fs = std::filesystem;
#include "export-stl-edit.hpp"

// Source-level oracle for Plater::export_stl (Plater.cpp:20151-20412) at
// 3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a. The GUI file/directory dialogs and
// notification manager are replaced with an output directory and a JSON manifest;
// every mesh, transform, name, winding, boolean and writer operation is upstream.

static std::string read_bytes(const char *path)
{
    std::ifstream stream(path, std::ios::binary);
    if (!stream)
        throw std::runtime_error(std::string("cannot open ") + path);
    return {std::istreambuf_iterator<char>(stream), std::istreambuf_iterator<char>()};
}

static std::string source_region(const std::string &input)
{
    // 80-byte zero header + uint32 LE triangle count + 50-byte facets; used only
    // to make the manifest useful in diagnostics. Whole files are compared instead.
    if (input.size() < 84)
        return {};
    uint32_t count = 0;
    std::memcpy(&count, input.data() + 80, 4);
    return std::to_string(count);
}

static void finish_loaded_objects(Model &model)
{
    bool type_3mf = true;
    bool type_any_amf = false;
    bool is_project_file = true;
    bool allow_negative_z = true;
    for (ModelObject *model_object : model.objects) {
#include "export-stl-extracted/export-stl-load-center.inc"
#include "export-stl-extracted/export-stl-load-ensure.inc"
    }
    for (ModelObject *model_object : model.objects) {
        ModelObject *object = model_object;
#include "export-stl-extracted/export-stl-load-sort.inc"
        if (!object->instances.empty()) {
#include "export-stl-extracted/export-stl-load-ensure-model.inc"
        }
    }
}

static Model load_gui_model(const std::string &input, DynamicPrintConfig *config_out = nullptr)
{
    DynamicPrintConfig config;
    ConfigSubstitutionContext substitutions{ForwardCompatibilitySubstitutionRule::Enable};
    En3mfType origin = En3mfType::From_Other;
    PlateDataPtrs plates;
    std::vector<Preset *> presets;
    Semver version;
    Model model = Model::read_from_archive(
        input, &config, &substitutions, origin,
        LoadStrategy::LoadModel | LoadStrategy::LoadConfig | LoadStrategy::CheckVersion,
        &plates, &presets, &version);
    for (Preset *preset : presets)
        delete preset;
    for (PlateData *plate : plates)
        delete plate;
    finish_loaded_objects(model);
    if (config_out != nullptr)
        *config_out = std::move(config);
    return model;
}

struct ExportContext {
    std::vector<std::string> notices;
    Json written = Json::array();
    std::string out_dir;
};
static ExportContext *g_export_ctx = nullptr;
static void record_file(ExportContext &ctx, const std::string &path, const std::string &label);
static void probe_record_path(const char *path) { if (g_export_ctx) record_file(*g_export_ctx, path, fs::path(path).filename().string()); }
namespace Slic3r {
inline void probe_store_stl(const char *path, TriangleMesh *mesh, bool binary)
{
    store_stl(path, mesh, binary);
    probe_record_path(path);
}
inline void probe_store_drc(const char *path, TriangleMesh *mesh, int bits, int speed = 0)
{
    Slic3r::store_drc(path, mesh, bits, speed);
    probe_record_path(path);
}
}

struct NoticeManager {
    std::string notice;
    void push_plater_error_notification(const std::string &message) { notice = message; }
};
class MeshBuilder {
public:
    std::string notice;
    NoticeManager manager;
    NoticeManager *get_notification_manager() { return &manager; }
    TriangleMesh run(const ModelObject &mo, int instance_id)
    {
#include "export-stl-extracted/export-stl-mesh.inc"
        return mesh_to_export_fff_no_boolean(mo, instance_id);
    }
};

static TriangleMesh mesh_to_export_fff_no_boolean(const ModelObject &mo, int instance_id, ExportContext &ctx)
{
    MeshBuilder builder;
    TriangleMesh mesh = builder.run(mo, instance_id);
    if (!builder.manager.notice.empty())
        ctx.notices.push_back(builder.manager.notice);
    return mesh;
}

static void record_file(ExportContext &ctx, const std::string &path, const std::string &label)
{
    std::error_code ec;
    if (!fs::is_regular_file(path, ec))
        return;
    std::string bytes = read_bytes(path.c_str());
    ctx.written.push_back({
        {"path", path},
        {"name", fs::path(path).filename().string()},
        {"label", label},
        {"bytes", bytes.size()},
        {"triangles", source_region(bytes)},
    });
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

static Json object_state(const Model &model)
{
    Json objects = Json::array();
    for (const ModelObject *o : model.objects) {
        Json volumes = Json::array();
        for (const ModelVolume *v : o->volumes)
            volumes.push_back({{"name", v->name}, {"type", static_cast<int>(v->type())},
                               {"matrix", matrix_json(v->get_matrix())},
                               {"vertices", v->mesh().its.vertices.size()},
                               {"triangles", v->mesh().its.indices.size()}});
        Json instances = Json::array();
        for (const ModelInstance *i : o->instances)
            instances.push_back(matrix_json(i->get_matrix()));
        objects.push_back({{"name", o->name}, {"origin_translation", {o->origin_translation.x(), o->origin_translation.y(), o->origin_translation.z()}},
                           {"volumes", volumes}, {"instances", instances}});
    }
    return objects;
}

int main(int argc, char **argv)
{
    try {
        if (argc != 7) {
            std::cerr << "usage: export-stl-actions <mode> <input.3mf> <resources> <data-dir> <out-dir> <manifest.json>\n";
            return 2;
        }
        std::string mode = argv[1];
        std::string input = argv[2];
        std::string out_dir = argv[5];
        std::string manifest = argv[6];
        fs::create_directories(argv[4]);
        fs::create_directories(out_dir);
        Slic3r::set_temporary_dir(fs::absolute(argv[4]).string());
        Slic3r::set_resources_dir(fs::absolute(argv[3]).string());
        DynamicPrintConfig config;
        Model model = load_gui_model(input, &config);
        ExportContext ctx;
        ctx.out_dir = out_dir;

        std::vector<std::string> parts;
        {
            std::stringstream ss(mode);
            std::string item;
            while (std::getline(ss, item, ':'))
                parts.push_back(item);
        }
        size_t pos = 0;
        std::string kind = parts.at(pos++);
        bool drc = false;
        int drc_bits = 0;
        if (kind == "drc") {
            drc = true;
            kind = parts.at(pos++);
            drc_bits = std::stoi(parts.at(pos++));
        }
        if (kind.rfind("edit-", 0) == 0) {
            if (kind == "edit-cut") {
                stl_probe::cut_both_halves(model, std::stod(parts.at(pos++)));
            } else if (kind == "edit-split") {
                stl_probe::split_to_objects(model);
            } else if (kind == "edit-assemble") {
                stl_probe::assemble_objects(model, {0, 1});
            } else if (kind == "edit-paste" || kind == "edit-clone") {
                stl_probe::paste_once(model, config);
            } else {
                throw std::runtime_error("unknown edit " + kind);
            }
            kind = parts.at(pos++);
        }
        Json result = {{"mode", mode}, {"objects", object_state(model)}};

        bool selection_only = false;
        bool multi_stls = false;
        std::vector<int> selected;
        std::vector<int> naming_selection;
        if (kind == "all-one") {
            multi_stls = false;
        } else if (kind == "all-one-sel") {
            multi_stls = false;
            for (; pos < parts.size(); ++pos)
                naming_selection.push_back(std::stoi(parts[pos]));
        } else if (kind == "all-stls") {
            multi_stls = true;
        } else if (kind == "object-one") {
            selection_only = true;
            multi_stls = false;
            selected.push_back(std::stoi(parts.at(pos++)));
            naming_selection = selected;
        } else if (kind == "multi-one") {
            selection_only = true;
            multi_stls = false;
            for (; pos < parts.size(); ++pos)
                selected.push_back(std::stoi(parts[pos]));
            naming_selection = selected;
        } else if (kind == "multi-stls") {
            selection_only = true;
            multi_stls = true;
            for (; pos < parts.size(); ++pos)
                selected.push_back(std::stoi(parts[pos]));
            naming_selection = selected;
        } else if (kind == "single-instance" || kind == "multi-instance") {
            result["written"] = Json::array();
            result["notices"] = Json::array();
            result["unsupported_selection"] = kind;
            std::ofstream(manifest) << result.dump(1) << "\n";
            return 0;
        } else {
            throw std::runtime_error("unknown mode " + mode);
        }
        result["suggested_stl"] = stl_probe::suggested_stl_name(model, input, naming_selection);
        if (drc)
            result["suggested_drc"] = stl_probe::suggested_drc_name(model, input, naming_selection);
        stl_probe::setup_app(model, config);
        g_export_ctx = &ctx;
        stl_probe::SelectionShim selection;
        selection.m_model = &model;
        selection.mode = stl_probe::SelectionShim::Instance;
        selection.instance_id = 0;
        if (kind == "object-one") {
            selection.selected_objects = selected;
            selection.single_idx = selected.at(0);
        } else if (kind == "multi-one" || kind == "multi-stls") {
            selection.selected_objects = selected;
            selection.single_idx = -1;
        }
        auto &plater = stl_probe::wxGetApp().plater_value;
        plater.model.objects = model.objects;
        plater.selection = selection;
        auto run_dispatch = [&](FileType file_type_arg, const std::string &path_u8) {
            FileType file_type = file_type_arg;
            int quality = drc_bits;
            auto *p = &plater;
            const auto &selection = p->get_selection();
            std::function<TriangleMesh(const ModelObject &, int)> mesh_to_export =
                [&](const ModelObject &mo, int instance) { return mesh_to_export_fff_no_boolean(mo, instance, ctx); };
#include "export-stl-extracted/export-stl-save.inc"
#define store_stl probe_store_stl
#define store_drc probe_store_drc
#include "export-stl-extracted/export-stl-dispatch.inc"
#undef store_drc
#undef store_stl
            (void)quality;
        };
        const FileType file_type = drc ? FT_DRC : FT_STL;
        const char *extension = drc ? ".drc" : ".stl";
        if (kind == "object-one" || kind == "multi-one") {
            run_dispatch(file_type, ctx.out_dir + "/export" + extension);
        } else if (multi_stls) {
            run_dispatch(file_type, ctx.out_dir + "/");
        } else {
            run_dispatch(file_type, ctx.out_dir + "/export" + extension);
        }
        result["written"] = ctx.written;
        result["notices"] = ctx.notices;
        std::ofstream(manifest) << result.dump(1) << "\n";
        return 0;
    } catch (const std::exception &e) {
        std::cerr << e.what() << "\n";
        return 1;
    }
}
