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
#include <boost/format.hpp>
#include <functional>
#include <map>
#include <set>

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


struct wxString {
    std::string value;
    wxString() = default;
    wxString(const char *text) : value(text) {}
    wxString(const std::string &text) : value(text) {}
    wxString &operator+=(const wxString &other) { value += other.value; return *this; }
    wxString &operator+=(const char *other) { value += other; return *this; }
};
static inline wxString operator+(const char *left, const wxString &right) {
    return wxString(std::string(left) + right.value);
}
static inline wxString operator+(const wxString &left, const char *right) {
    return wxString(left.value + right);
}
static inline wxString operator+(const wxString &left, const wxString &right) {
    return wxString(left.value + right.value);
}
#define L(x) x
#define _L(x) wxString(x)

namespace Slic3r::GUI {
static inline std::string _utf8(const char *text) { return text; }
static inline std::string _utf8(const wxString &text) { return text.value; }
static inline std::string into_u8(const wxString &text) { return text.value; }

struct AppConfigInfo {
    std::string get(const char *key) const { return std::string(key) == "use_inches" ? "0" : ""; }
};

struct MeshErrorsInfo {
    wxString tooltip;
    std::string icon;
};

struct ObjectListInfo {
    Model *model = nullptr;
    int obj_idx = 0;
    int vol_idx = -1;
    std::vector<int> volumes;
    void get_selection_indexes(std::vector<int> &objs, std::vector<int> &vols) const {
        objs = {obj_idx};
        vols = volumes;
    }
    MeshErrorsInfo get_mesh_errors_info(wxString *info, int *non_manifold_edges) const {
        auto pair = errors_info(obj_idx, vol_idx, *model, false);
        if (info) *info = wxString(pair.second);
        if (non_manifold_edges) {
            const TriangleMeshStats &stats = vol_idx < 0
                ? model->objects[obj_idx]->get_object_stl_stats()
                : model->objects[obj_idx]->volumes[vol_idx]->mesh().stats();
            *non_manifold_edges = stats.open_edges;
        }
        return {wxString(pair.first), ""};
    }
};

struct GLVolume {
    int object_idx_value = 0;
    int instance_idx_value = 0;
    int volume_idx_value = 0;
    bool is_modifier = false;
    bool is_wipe_tower = false;
    int object_idx() const { return object_idx_value; }
    int instance_idx() const { return instance_idx_value; }
    int volume_idx() const { return volume_idx_value; }
};

#define ENABLE_SELECTION_DEBUG_OUTPUT 0

struct Selection {
    enum EMode : unsigned char { Volume, Instance };
    enum EType : unsigned char {
        Invalid,
        Empty,
        WipeTower,
        SingleModifier,
        MultipleModifier,
        SingleVolume,
        MultipleVolume,
        SingleFullObject,
        MultipleFullObject,
        SingleFullInstance,
        MultipleFullInstance,
        Mixed
    };
    using GLVolumePtrs = std::vector<GLVolume *>;
    using IndicesList = std::set<unsigned int>;
    using InstanceIdxsList = std::set<int>;
    using ObjectIdxsToInstanceIdxsMap = std::map<int, InstanceIdxsList>;
    struct Cache { ObjectIdxsToInstanceIdxsMap content; };
    GLVolumePtrs *m_volumes = nullptr;
    Model *m_model = nullptr;
    EMode m_mode = Instance;
    EType m_type = Empty;
    bool m_valid = false;
    IndicesList m_list;
    Cache m_cache;
    const IndicesList &get_volume_idxs() const { return m_list; }
    int get_object_idx() const {
        return (m_cache.content.size() == 1) ? m_cache.content.begin()->first : -1;
    }
    int get_instance_idx() const {
        if (m_cache.content.size() == 1) {
            const InstanceIdxsList &idxs = m_cache.content.begin()->second;
            if (idxs.size() == 1) return *idxs.begin();
        }
        return -1;
    }
    const ObjectIdxsToInstanceIdxsMap &get_content() const { return m_cache.content; }
    EMode get_mode() const { return m_mode; }
    bool is_single_full_object() const { return m_type == SingleFullObject; }
    bool is_single_volume() const { return m_type == SingleVolume; }
    void update_type() {
#include "selection_update_type.inc"
    }
    bool is_single_full_instance() const {
#include "selection_single_full_instance.inc"
    }
};

struct NotificationManager {
    std::string text;
    bool warning = false;
    bool hidden = false;
    void bbl_close_objectsinfo_notification() { text.clear(); warning = false; }
    void bbl_show_objectsinfo_notification(const std::string &value, bool is_warning, bool is_hidden) {
        text = value;
        warning = is_warning;
        hidden = is_hidden;
    }
};

struct GizmoObjectManipulation {
    static constexpr double mm_to_in = 1.0 / 25.4;
};

struct SidebarInfo {
    ObjectListInfo *list = nullptr;
    ObjectListInfo *obj_list() { return list; }
};

struct PrivInfo {
    SidebarInfo sidebar_obj;
    SidebarInfo *sidebar = &sidebar_obj;
    int current_panel = 0;
    int view3D = 1;
};

struct ModelView {
    ModelObjectPtrs objects;
};

struct GUIAppInfo {
    AppConfigInfo *app_config = nullptr;
    ObjectListInfo *list = nullptr;
    ObjectListInfo *obj_list() { return list; }
};
static AppConfigInfo g_app_config;
static GUIAppInfo g_app{&g_app_config, nullptr};
static GUIAppInfo &wxGetApp() { return g_app; }

struct PlaterInfo {
    Model *model_ptr = nullptr;
    Selection selection;
    NotificationManager notification;
    ObjectListInfo obj_list;
    PrivInfo priv;
    PrivInfo *p = &priv;
    ModelView model() { return {model_ptr->objects}; }
    const Selection &get_selection() const { return selection; }
    NotificationManager *get_notification_manager() { return &notification; }
    void show_object_info() {
#include "show_object_info_span.inc"
    }
};

}

static std::vector<int> selector_args(const std::string &token, size_t prefix) {
    std::vector<int> args;
    size_t start = prefix + 1;
    while (start < token.size()) {
        size_t end = token.find(':', start);
        args.push_back(std::stoi(token.substr(start, end == std::string::npos ? std::string::npos : end - start)));
        if (end == std::string::npos) break;
        start = end + 1;
    }
    return args;
}

static Json show_object_info_case(const Model &model, const std::string &selector) {
    GUI::PlaterInfo plater;
    plater.model_ptr = const_cast<Model *>(&model);
    plater.obj_list.model = plater.model_ptr;
    plater.priv.sidebar_obj.list = &plater.obj_list;
    GUI::wxGetApp().list = &plater.obj_list;
    std::vector<GUI::GLVolume> storage;
    for (size_t object = 0; object < model.objects.size(); ++object)
        for (size_t instance = 0; instance < model.objects[object]->instances.size(); ++instance)
            for (size_t volume = 0; volume < model.objects[object]->volumes.size(); ++volume) {
                GUI::GLVolume glv;
                glv.object_idx_value = int(object);
                glv.instance_idx_value = int(instance);
                glv.volume_idx_value = int(volume);
                glv.is_modifier = !model.objects[object]->volumes[volume]->is_model_part();
                storage.push_back(glv);
            }
    std::vector<GUI::GLVolume *> ptrs;
    for (GUI::GLVolume &volume : storage) ptrs.push_back(&volume);
    plater.selection.m_model = plater.model_ptr;
    plater.selection.m_volumes = &ptrs;
    plater.selection.m_valid = true;
    GUI::Selection::EMode mode = GUI::Selection::Volume;
    if (selector != "closed") {
        size_t pos = 0;
        while (pos < selector.size()) {
            size_t comma = selector.find(',', pos);
            std::string token = selector.substr(pos, comma == std::string::npos ? std::string::npos : comma - pos);
            if (token.rfind("object:", 0) == 0) {
                auto args = selector_args(token, 6);
                for (size_t index = 0; index < storage.size(); ++index)
                    if (storage[index].object_idx_value == args[0])
                        plater.selection.m_list.insert(unsigned(index));
                mode = GUI::Selection::Instance;
            } else if (token.rfind("instance:", 0) == 0) {
                auto args = selector_args(token, 8);
                for (size_t index = 0; index < storage.size(); ++index)
                    if (storage[index].object_idx_value == args[0] &&
                        storage[index].instance_idx_value == args[1])
                        plater.selection.m_list.insert(unsigned(index));
                mode = GUI::Selection::Instance;
            } else if (token.rfind("part:", 0) == 0) {
                auto args = selector_args(token, 4);
                for (size_t index = 0; index < storage.size(); ++index)
                    if (storage[index].object_idx_value == args[0] &&
                        storage[index].instance_idx_value == args[1] &&
                        storage[index].volume_idx_value == args[2])
                        plater.selection.m_list.insert(unsigned(index));
            } else {
                throw std::runtime_error("bad info selector " + selector);
            }
            if (comma == std::string::npos) break;
            pos = comma + 1;
        }
    }
    plater.selection.m_mode = mode;
    plater.selection.update_type();
    plater.obj_list.obj_idx = plater.selection.get_object_idx();
    plater.obj_list.vol_idx = -1;
    plater.obj_list.volumes.clear();
    if (plater.selection.is_single_volume() && !plater.selection.get_volume_idxs().empty()) {
        unsigned index = *plater.selection.get_volume_idxs().begin();
        plater.obj_list.vol_idx = ptrs[index]->volume_idx();
        plater.obj_list.volumes = {plater.obj_list.vol_idx};
    }
    plater.show_object_info();
    std::string raw = plater.notification.text;
    std::string text = raw;
    if (auto start = text.find("<Error>"); start != std::string::npos) {
        text.erase(start, std::string("<Error>").size());
        if (auto end = text.find("</Error>"); end != std::string::npos)
            text.erase(end, std::string("</Error>").size());
    }
    return {
        {"source_pin", PIN}, {"mode", "info"}, {"selector", selector}, {"ok", true},
        {"raw_text", raw}, {"text", text}, {"warning", plater.notification.warning},
        {"hidden", plater.notification.hidden},
    };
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
    if (mode == "info") {
        Json result = show_object_info_case(model, argv[2]);
        std::ofstream out(argv[5]);
        out << result.dump(2) << "\n";
        return 0;
    }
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
