#define NANOSVG_IMPLEMENTATION
#include "nanosvg/nanosvg.h"
#include "libslic3r/AppConfig.hpp"
#include "libslic3r/CustomGCode.hpp"
#include "libslic3r/Format/DRC.hpp"
#include "libslic3r/Format/STL.hpp"
#include "libslic3r/Format/bbs_3mf.hpp"
#include "libslic3r/CutUtils.hpp"
#include "libslic3r/Flow.hpp"
#include "libslic3r/Geometry.hpp"
#include "libslic3r/Model.hpp"
#include "libslic3r/ParameterUtils.hpp"
#include "libslic3r/Point.hpp"
#include "libslic3r/Preset.hpp"
#include "libslic3r/PresetBundle.hpp"
#include "libslic3r/Print.hpp"
#include "libslic3r/PrintConfig.hpp"
#include "libslic3r/TriangleMesh.hpp"
#include "libslic3r/Utils.hpp"
#include "libslic3r/Arrange.hpp"
#include "libslic3r/calib.hpp"
#include "libslic3r/GCode/GCodeProcessor.hpp"
#include "slic3r/GUI/GUI_Geometry.hpp"
#include <boost/iterator/counting_iterator.hpp>
#include <clocale>
#include <boost/filesystem.hpp>
#include <boost/log/trivial.hpp>
#include <nlohmann/json.hpp>
#include <tbb/global_control.h>
#include <algorithm>
#include <cmath>
#include <cstdlib>
#include <fstream>
#include <iostream>
#include <iterator>
#include <stdexcept>
#include <string>
#include <vector>

using namespace Slic3r;
using Json = nlohmann::json;

struct wxWindow {};
struct wxBusyCursor {};
struct WxString : std::string {
    using std::string::string;
    WxString(const std::string &text) : std::string(text) {}
    WxString utf8_string() const { return *this; }
    static WxString Format(const WxString &format, int value) {
        std::string text = format;
        const size_t at = text.find("%d");
        if (at != std::string::npos) text.replace(at, 2, std::to_string(value));
        return WxString(text);
    }
};
inline WxString operator+(const WxString &a, const char *b) {
    return WxString(static_cast<const std::string &>(a) + b);
}
inline WxString operator+(const WxString &a, const WxString &b) {
    return WxString(static_cast<const std::string &>(a) + static_cast<const std::string &>(b));
}
using wxString = WxString;
#define _L(text) WxString(text)
#ifndef wxCHECK_RET
#define wxCHECK_RET(condition, message) do { if (!(condition)) return; } while (0)
#endif

namespace Slic3r { namespace GUI {

inline constexpr int wxICON_ERROR = 0;
inline constexpr int wxICON_WARNING = 1;
inline constexpr int wxOK = 0;
inline constexpr int TAB_ID_PREPARE = 0;
inline constexpr int wxID_CANCEL = 1;
inline constexpr const char *wxEmptyString = "";

template <typename... Args>
static wxString format_wxstr(const std::string &text, Args &&...) {
    return wxString(text);
}

struct MessageDialog {
    template <typename... Args>
    explicit MessageDialog(Args &&...) {}
    int ShowModal() { return 0; }
};

struct MainFrameStub : wxWindow {
    void select_tab(int) {}
    void update_title() {}
};

struct TabStub {
    void update_dirty() {}
    void update_ui_from_settings() {}
    void reload_config() {}
    void update() {}
};

struct ObjListStub {
    Model *model = nullptr;
    void delete_object_from_list(size_t) {}
    void update_info_items(size_t) {}
    void update_selections() {}
    void add_object_to_list(size_t) {}
    void add_objects_to_list(const std::vector<size_t> &, bool = false) {}
    void update_name_for_items() {}
    void load_generic_subobject(const std::string &type_name, ModelVolumeType, bool);
};

struct SidebarStub {
    ObjListStub *obj_list() { return &list; }
    ObjListStub list;
};

struct Selection {
    Model *model = nullptr;
    void clear() {}
    void add_object(int, bool) {}
    void notify_instance_update(int, int) {}
    void setup_cache() {}
    void scale(const Vec3d &scale, TransformationType) {
        if (model == nullptr || model->objects.empty()) return;
        BoundingBoxf3 bounds;
        for (ModelObject *object : model->objects)
            for (size_t index = 0; index < object->instances.size(); ++index)
                bounds.merge(object->instance_bounding_box(index, false));
        const Vec3d pivot = bounds.center();
        const Transform3d around = Geometry::translation_transform(pivot) *
                                   Geometry::scale_transform(scale) *
                                   Geometry::translation_transform(-pivot);
        for (ModelObject *object : model->objects) {
            for (ModelInstance *instance : object->instances)
                instance->set_transformation(
                    Geometry::Transformation(around * instance->get_transformation().get_matrix()));
            object->invalidate_bounding_box();
        }
    }
};

struct GizmosStub {
    bool is_enabled() const { return false; }
    void update_gizmos_on_off_state() {}
};

struct Canvas3DStub {
    Selection selection;
    GizmosStub gizmos;
    Model *model = nullptr;
    void update_instance_printable_state_for_objects(const std::vector<size_t> &) {}
    Selection &get_selection() {
        selection.model = model;
        return selection;
    }
    GizmosStub &get_gizmos_manager() { return gizmos; }
    void update_gizmos_on_off_state() {}
    void do_scale(const std::string &) {}
};

struct View3DStub {
    void reload_scene(bool) {}
    Canvas3DStub *get_canvas3d() { return &canvas; }
    Canvas3DStub canvas;
};

struct PlateStub {
    Vec3d origin = Vec3d::Zero();
    std::vector<size_t> objects;
    Model *model = nullptr;
    Vec3d get_origin() { return origin; }
    bool empty() const { return objects.empty(); }
    std::vector<ModelObject *> get_objects_on_this_plate() {
        std::vector<ModelObject *> result;
        if (model == nullptr) return result;
        for (size_t index : objects)
            if (index < model->objects.size()) result.push_back(model->objects[index]);
        return result;
    }
};

struct PartPlateListStub {
    Model *model = nullptr;
    PlateStub plate;
    std::vector<PlateStub> plates{PlateStub()};
    int curr = 0;
    int get_curr_plate_index() const { return curr; }
    void notify_instance_removed(size_t, int) {}
    void invalidate_exclusion_volume_previews() {}
    PlateStub *get_plate(int index) {
        if (index < 0) return nullptr;
        if (static_cast<size_t>(index) >= plates.size()) plates.resize(index + 1);
        plates[index].model = model;
        return &plates[index];
    }
    PlateStub *get_curr_plate() { return get_plate(curr); }
    int create_plate() {
        plates.emplace_back();
        return static_cast<int>(plates.size()) - 1;
    }
    void add_to_plate(size_t object_idx, int, int plate_idx) {
        PlateStub *p = get_plate(plate_idx);
        if (p != nullptr && std::find(p->objects.begin(), p->objects.end(), object_idx) == p->objects.end())
            p->objects.push_back(object_idx);
    }
};

struct NotificationManagerStub {
    void push_notification(const std::string &) {}
};

inline NotificationManagerStub *get_notification_manager() {
    static NotificationManagerStub manager;
    return &manager;
}

struct CalibrationSink {
    Calib_Params params;
    bool has_params = false;
    void set_calib_params(const Calib_Params &params_) {
        params = params_;
        has_params = true;
    }
};

struct BackgroundProcessStub {
    CalibrationSink *fff_print() { return &sink; }
    CalibrationSink sink;
};

struct LifecycleEventContext {
    std::string name;
    std::string id;
    int index = 0;
    const char *source = "";
};

enum class LifecycleEvent { ObjectChanged };

class Plater;

struct AppStub {
    PresetBundle *preset_bundle = nullptr;
    AppConfig *app_config = nullptr;
    MainFrameStub *mainframe = nullptr;
    Plater *plater_ptr = nullptr;
    TabStub tab;
    ObjListStub obj_list_stub;
    TabStub *get_tab(Preset::Type) { return &tab; }
    ObjListStub *obj_list() { return &obj_list_stub; }
    Plater *plater() { return plater_ptr; }
};

static AppStub &wxGetApp() {
    static AppStub app;
    return app;
}

void update_speed_parameter(const std::string &key);

static BoundingBoxf bed_extents(const DynamicPrintConfig &config) {
    const auto *points = config.option<ConfigOptionPoints>("printable_area");
    return points == nullptr ? BoundingBoxf(Vec2d(0.0, 0.0), Vec2d(200.0, 200.0))
                             : get_extents(points->values);
}

void ObjListStub::load_generic_subobject(const std::string &type_name, ModelVolumeType, bool) {
    if (type_name != "Cube" || model == nullptr) return;
    const DynamicPrintConfig &full = wxGetApp().preset_bundle->full_config();
    BoundingBoxf bed = bed_extents(full);
    double side = 0.1 * std::max(bed.size().x(), bed.size().y());
    ModelObject *object = model->add_object();
    object->name = "Cube";
    object->add_instance();
    TriangleMesh mesh = make_cube(side, side, side);
    ModelVolume *volume = object->add_volume(mesh);
    volume->name = "Cube";
    object->config.set_key_value("extruder", new ConfigOptionInt(1));
    object->invalidate_bounding_box();
    object->translate(-mesh.bounding_box().center());
    object->instances[0]->set_offset(Vec3d(bed.center().x(), bed.center().y(), 0.0));
    object->ensure_on_bed();
    Geometry::Transformation t = object->instances[0]->get_transformation();
    object->instances[0]->set_assemble_transformation(t);
}

class Plater {
public:
    struct priv {
        Model model;
        PartPlateListStub partplate_list;
        BackgroundProcessStub background_process;
        View3DStub *view3D = nullptr;
        Selection selection;
        SidebarStub *sidebar = nullptr;
        PrinterTechnology printer_technology = ptFFF;

        Selection &get_selection() { return selection; }
        void schedule_background_process() {}
        unsigned int update_restart_background_process(bool, bool) { return 0; }
        void load_model_objects(const ModelObjectPtrs &objects, bool allow_negative_z = false,
                                bool split_object = false, bool auto_drop = true);
    };

    Model &model() { return p->model; }
    const Model &model() const { return p->model; }
    PartPlateListStub &get_partplate_list() { return p->partplate_list; }
    SidebarStub &sidebar() { return sidebar_stub; }
    Canvas3DStub *canvas3D() {
        canvas_stub.model = p != nullptr ? &p->model : nullptr;
        return &canvas_stub;
    }
    void update() {}
    bool is_loading_project() const { return false; }
    void fire_lifecycle_event(LifecycleEvent, const LifecycleEventContext &) {}
    std::string get_project_name() const { return project_name; }
    void set_project_name(const std::string &name) { project_name = name; }

    int new_project(bool skip_confirm, bool silent, const wxString &project_name,
                    bool reload_presets = true);
    bool add_model(bool imperial_units, std::string fname);
    void calib_temp(const Calib_Params &params);
    void _calib_temp_belt_sectioned(const Calib_Params &params, double belt_angle_rad);
    void _calib_apply_belt_mode();
    void calib_pa(const Calib_Params &params);
    void _calib_pa_tower(const Calib_Params &params);
    void _calib_pa_pattern(const Calib_Params &params);
    void _calib_pa_pattern_gen_gcode();
    void _calib_pa_select_added_objects();
    void calib_flowrate(bool is_linear, int pass, InfillPattern pattern = ipArchimedeanChords);
    void calib_retraction(const Calib_Params &params);
    void calib_max_vol_speed(const Calib_Params &params);
    void calib_VFA(const Calib_Params &params);
    void calib_input_shaping_freq(const Calib_Params &params);
    void Calib_Cornering(const Calib_Params &params);
    void calib_input_shaping_damp(const Calib_Params &params);
    void cut_horizontal(size_t obj_idx, size_t instance_idx, double z,
                        ModelObjectCutAttributes attributes);
    void apply_cut_object_to_model(size_t obj_idx, const ModelObjectPtrs &new_objects);
    void changed_objects(const std::vector<size_t> &object_idxs);
    void mark_plate_toolbar_image_dirty() {}

    priv *p = nullptr;
    std::string project_name = "Untitled";
    SidebarStub sidebar_stub;
    Canvas3DStub canvas_stub;
};

// Plater::priv::load_model_objects model-only stand-in: the GUI object-list,
// dialogs and view updates are omitted; the model operations follow
// Plater.cpp:10339-10426 (model.add_object/sort_volumes, default instance
// placement at the bed centre, auto_drop/ensure_on_bed, assemble setup).
void Plater::priv::load_model_objects(const ModelObjectPtrs &objects, bool allow_negative_z,
                                      bool split_object, bool auto_drop) {
    for (ModelObject *model_object : objects) {
        ModelObject *object = model.add_object(*model_object);
        object->sort_volumes(true);
        if (object->instances.empty()) {
            object->center_around_origin();
            ModelInstance *instance = object->add_instance();
            const BoundingBoxf bed = bed_extents(
                wxGetApp().preset_bundle->printers.get_edited_preset().config);
            instance->set_offset(
                Vec3d(bed.center().x(), bed.center().y(), -object->origin_translation(2)));
        }
        if (!auto_drop) {
            object->auto_drop = false;
            const double dist_to_bed = std::min(object->min_z(), double(0));
            object->translate_instances(Vec3d(0, 0, -dist_to_bed));
        } else {
            object->ensure_on_bed(allow_negative_z);
        }
        if (!split_object) {
            for (ModelObject *item : model.objects)
                for (ModelInstance *instance : item->instances)
                    if (!instance->is_assemble_initialized())
                        instance->set_assemble_transformation(instance->get_transformation());
        }
    }
}

// Plater::new_project stand-in: clears the current model, custom G-codes and
// calibration object as Plater.cpp:16114-16118,16146-16161,16171-16175 do;
// the selected presets stay untouched.
int Plater::new_project(bool, bool, const wxString &name, bool) {
    p->model = Model();
    p->model.calib_pa_pattern.reset(nullptr);
    p->model.plates_custom_gcodes.clear();
    p->model.curr_plate_index = 0;
    p->background_process.sink = CalibrationSink();
    project_name = name;
    return 0;
}

// Plater::add_model model-only stand-in following Plater.cpp:9835-9855
// (Model::read_from_file with LoadModel), :10045-10055 (load_model_objects)
// and :16692-16701 (add_model result/title).
bool Plater::add_model(bool imperial_units, std::string fname) {
    LoadStrategy strategy = LoadStrategy::LoadModel;
    if (imperial_units)
        strategy = strategy | LoadStrategy::ImperialUnits;
    Model loaded = Model::read_from_file(fname, nullptr, nullptr, strategy);
    if (loaded.objects.empty())
        return false;
    // Plater.cpp:10031-10035: a single 3MF geometry file is centered on the bed
    // center before its objects are handed to load_model_objects.
    const BoundingBoxf bed = bed_extents(
        wxGetApp().preset_bundle->printers.get_edited_preset().config);
    loaded.center_instances_around_point(bed.center());
    p->load_model_objects(loaded.objects, false, false, true);
    return true;
}

#include "calibration-extracted.inc"

}} // namespace Slic3r::GUI

using namespace Slic3r;
using namespace Slic3r::GUI;

static std::string read_bytes(const char *path) {
    std::ifstream input(path, std::ios::binary);
    return std::string(std::istreambuf_iterator<char>(input), std::istreambuf_iterator<char>());
}

static Model load_model(const char *path, DynamicPrintConfig &config) {
    ConfigSubstitutionContext substitutions{ForwardCompatibilitySubstitutionRule::Enable};
    PlateDataPtrs plates;
    std::vector<Preset *> presets;
    En3mfType origin = En3mfType::From_Other;
    Semver version;
    Model model = Model::read_from_archive(
        path, &config, &substitutions, origin,
        LoadStrategy::LoadModel | LoadStrategy::LoadConfig | LoadStrategy::CheckVersion,
        &plates, &presets, &version);
    for (Preset *preset : presets)
        delete preset;
    for (PlateData *plate : plates)
        delete plate;
    return model;
}

// --- Prepared state dump ---------------------------------------------------

static Json json_vec3(const Vec3d &v) {
    return Json::array({v.x(), v.y(), v.z()});
}

static Json json_bbox(const double mn[3], const double mx[3]) {
    return Json::array({mn[0], mn[1], mn[2], mx[0], mx[1], mx[2]});
}

static Json geometry_json(const Model &model) {
    Json objects = Json::array();
    for (const ModelObject *object : model.objects) {
        Json entry = {{"name", object->name}, {"instances", object->instances.size()}};
        if (!object->instances.empty()) {
            const ModelInstance *instance = object->instances.front();
            entry["offset"] = json_vec3(instance->get_offset());
            entry["rotation"] = json_vec3(instance->get_rotation());
            entry["scaling"] = json_vec3(instance->get_scaling_factor());
            if (!object->volumes.empty()) {
                entry["volume_offset"] = json_vec3(object->volumes.front()->get_offset());
                entry["volume_scaling"] = json_vec3(object->volumes.front()->get_scaling_factor());
            }
        }
        double mn[3] = {1e300, 1e300, 1e300};
        double mx[3] = {-1e300, -1e300, -1e300};
        double area = 0.0, volume = 0.0;
        size_t triangles = 0, vertices = 0;
        if (!object->instances.empty()) {
            const Transform3d instance_matrix = object->instances.front()->get_matrix();
            for (const ModelVolume *vol : object->volumes) {
                if (!vol->is_model_part())
                    continue;
                const Transform3d matrix = instance_matrix * vol->get_matrix();
                const indexed_triangle_set &its = vol->mesh().its;
                std::vector<Vec3d> world;
                world.reserve(its.vertices.size());
                for (const Vec3f &v : its.vertices) {
                    Vec3d p = matrix * Vec3d(v.x(), v.y(), v.z());
                    world.emplace_back(p);
                    for (int axis = 0; axis < 3; ++axis) {
                        mn[axis] = std::min(mn[axis], p(axis));
                        mx[axis] = std::max(mx[axis], p(axis));
                    }
                }
                vertices += world.size();
                for (const auto &tri : its.indices) {
                    const Vec3d &a = world[tri(0)];
                    const Vec3d &b = world[tri(1)];
                    const Vec3d &c = world[tri(2)];
                    area += 0.5 * (b - a).cross(c - a).norm();
                    volume += a.dot(b.cross(c)) / 6.0;
                    ++triangles;
                }
            }
        }
        entry["bbox"] = json_bbox(mn, mx);
        entry["triangles"] = triangles;
        entry["vertices"] = vertices;
        entry["area"] = area;
        entry["volume"] = std::abs(volume);
        objects.push_back(std::move(entry));
    }
    return objects;
}

static Json prepared_config_settings(const DynamicPrintConfig &config) {
    auto b = [&](const char *key) { return config.option<ConfigOptionBool>(key)->value; };
    auto f = [&](const char *key) { return config.option<ConfigOptionFloat>(key)->value; };
    auto ints = [&](const char *key) {
        Json out = Json::array();
        if (const auto *option = config.option<ConfigOptionInts>(key))
            for (int value : option->values)
                out.push_back(value);
        return out;
    };
    return {
        {"resonance_avoidance", b("resonance_avoidance")},
        {"nozzle_temperature_initial_layer", ints("nozzle_temperature_initial_layer")},
        {"nozzle_temperature", ints("nozzle_temperature")},
        {"enable_wrapping_detection", b("enable_wrapping_detection")},
        {"initial_layer_print_height", f("initial_layer_print_height")},
    };
}

static Json config_tokens(const DynamicPrintConfig &config) {
    Json out = Json::object();
    for (const char *key : {"enable_wrapping_detection", "slow_down_layer_time",
                            "max_volumetric_extrusion_rate_slope", "outer_wall_speed",
                            "inner_wall_speed", "wipe_inward", "overhang_reverse",
                            "precise_z_height", "resonance_avoidance",
                            "filament_retract_when_changing_layer", "filament_wipe",
                            "wipe", "retract_when_changing_layer", "print_sequence",
                            "outer_wall_acceleration", "default_jerk", "outer_wall_jerk",
                            "inner_wall_jerk", "top_surface_jerk", "infill_jerk",
                            "travel_jerk", "default_junction_deviation",
                            "initial_layer_speed", "line_width",
                            "initial_layer_line_width", "skirt_loops", "wall_loops",
                            "brim_type"}) {
        if (config.has(key))
            out[key] = config.opt_serialize(key);
    }
    return out;
}

static Json object_config_json(const ModelObject &object) {
    Json out = Json::object();
    for (const char *key : {"layer_height", "brim_type", "brim_width", "brim_object_gap",
                            "alternate_extra_wall", "seam_position", "wall_loops",
                            "top_shell_layers", "bottom_shell_layers", "sparse_infill_density",
                            "brim_ears_max_angle", "seam_slope_type", "overhang_reverse",
                            "precise_z_height", "enable_support", "support_type",
                            "support_style", "support_on_build_plate_only",
                            "support_base_pattern", "outer_wall_speed",
                            "outer_wall_acceleration"}) {
        if (object.config.has(key))
            out[key] = object.config.opt_serialize(key);
    }
    return out;
}

static Json custom_gcodes_json(const Model &model) {
    Json out = Json::array();
    const auto it = model.plates_custom_gcodes.find(model.curr_plate_index);
    if (it == model.plates_custom_gcodes.end())
        return out;
    for (const CustomGCode::Item &item : it->second.gcodes) {
        out.push_back({
            {"print_z", item.print_z},
            {"type", "Custom"},
            {"extruder", item.extruder},
            {"color", item.color},
            {"extra", item.extra},
        });
    }
    return out;
}

static Json prepare_result(const Model &model, const DynamicPrintConfig &config) {
    Json objects_config = Json::array();
    for (const ModelObject *object : model.objects)
        objects_config.push_back(object_config_json(*object));
    return {
        {"settings", prepared_config_settings(config)},
        {"config", config_tokens(config)},
        {"object_config", model.objects.empty() ? Json::object() : objects_config.front()},
        {"object_configs", objects_config},
        {"geometry", geometry_json(model)},
        {"custom_gcodes", custom_gcodes_json(model)},
    };
}

static Json flow_object_config_json(const ModelObject &object) {
    Json config = Json::object();
    for (const char *key : {
             "wall_loops", "only_one_wall_top", "thick_internal_bridges",
             "enable_extra_bridge_layer", "internal_bridge_density",
             "sparse_infill_density", "min_width_top_surface", "bottom_shell_layers",
             "top_shell_layers", "top_shell_thickness", "bottom_shell_thickness",
             "detect_thin_wall", "filter_out_gap_fill", "sparse_infill_pattern",
             "fill_multiline", "top_surface_line_width", "internal_solid_infill_line_width",
             "top_surface_pattern", "top_solid_infill_flow_ratio", "infill_direction",
             "solid_infill_direction", "center_of_surface_pattern", "separated_infills",
             "align_infill_direction_to_model", "ironing_type", "internal_solid_infill_speed",
             "top_surface_speed", "seam_slope_type", "gap_fill_target",
             "calib_flowrate_topinfill_special_order", "top_surface_fill_order",
             "print_flow_ratio"}) {
        if (object.config.has(key))
            config[key] = object.config.opt_serialize(key);
    }
    return config;
}

static Json flow_rate_json(const Model &model, const std::string &project_name,
                           const DynamicPrintConfig &config) {
    Json objects = Json::array();
    for (const ModelObject *object : model.objects) {
        Json entry = {{"name", object->name}, {"config", flow_object_config_json(*object)}};
        if (!object->instances.empty()) {
            const ModelInstance *instance = object->instances.front();
            entry["offset"] = json_vec3(instance->get_offset());
            entry["rotation"] = json_vec3(instance->get_rotation());
            entry["scaling"] = json_vec3(instance->get_scaling_factor());
            const Transform3d matrix = instance->get_transformation().get_matrix();
            Json values = Json::array();
            for (int col = 0; col < 4; ++col)
                for (int row = 0; row < 4; ++row)
                    values.push_back(matrix(row, col));
            entry["matrix"] = values;
        }
        objects.push_back(std::move(entry));
    }
    Json process = Json::object();
    for (const char *key : {"layer_height", "initial_layer_print_height",
                            "alternate_extra_wall", "reduce_crossing_wall",
                            "enable_wrapping_detection",
                            "max_volumetric_extrusion_rate_slope"})
        if (config.has(key)) process[key] = config.opt_serialize(key);
    Json printer = Json::object();
    for (const char *key : {"resonance_avoidance", "nozzle_diameter", "extruder_type",
                            "nozzle_volume_type", "printer_structure"})
        if (config.has(key)) printer[key] = config.opt_serialize(key);
    Json filament = Json::object();
    for (const char *key : {"filament_flow_ratio", "filament_max_volumetric_speed"})
        if (config.has(key)) filament[key] = config.opt_serialize(key);
    return {{"project_name", project_name},
            {"objects", objects},
            {"process", process},
            {"printer", printer},
            {"filament", filament}};
}

static void select_presets(PresetBundle &bundle, const DynamicPrintConfig &saved) {
    const std::string printer = saved.opt_string("printer_settings_id");
    if (!printer.empty())
        bundle.printers.select_preset_by_name(printer, true);
    const std::string process = saved.opt_string("print_settings_id");
    if (!process.empty())
        bundle.prints.select_preset_by_name(process, true);
    const auto *filaments = saved.option<ConfigOptionStrings>("filament_settings_id");
    if (filaments != nullptr && !filaments->values.empty()) {
        bundle.filament_presets.clear();
        for (const std::string &name : filaments->values) {
            bundle.filaments.select_preset_by_name(name, true);
            bundle.filament_presets.push_back(name);
        }
        // PresetBundle selection keeps the first filament as the edited preset.
        bundle.filaments.select_preset_by_name(bundle.filament_presets.front(), true);
    }
}

static void apply_calibration_overrides(PresetBundle &bundle) {
    const char *path = std::getenv("ORCA_CALIBRATION_OVERRIDES");
    if (path == nullptr || *path == '\0') return;
    std::ifstream input(path);
    if (!input) throw std::runtime_error(std::string("cannot read overrides: ") + path);
    Json overrides;
    input >> overrides;
    if (!overrides.is_object()) throw std::runtime_error("overrides must be an object");
    auto scalar = [](const Json &value) -> std::string {
        if (value.is_string()) return value.get<std::string>();
        if (value.is_boolean()) return value.get<bool>() ? "1" : "0";
        if (value.is_number_integer()) return std::to_string(value.get<long long>());
        if (value.is_number_unsigned()) return std::to_string(value.get<unsigned long long>());
        return value.dump();
    };
    auto token = [&](const Json &value) -> std::string {
        if (!value.is_array()) return scalar(value);
        std::string joined;
        bool first = true;
        for (const auto &entry : value) {
            if (!first) joined.push_back(',');
            first = false;
            if (!entry.is_array()) {
                joined += scalar(entry);
                continue;
            }
            bool nested_first = true;
            for (const auto &inner : entry) {
                if (!nested_first) joined.push_back(',');
                nested_first = false;
                joined += scalar(inner);
            }
        }
        return joined;
    };
    auto apply = [&](DynamicPrintConfig &config, const std::string &key, const std::string &value) {
        if (config.option(key) == nullptr) return false;
        ConfigSubstitutionContext substitutions{ForwardCompatibilitySubstitutionRule::Enable};
        config.set_deserialize(key, value, substitutions);
        return true;
    };
    for (const auto &item : overrides.items()) {
        const std::string value = token(item.value());
        if (apply(bundle.printers.get_edited_preset().config, item.key(), value)) continue;
        if (apply(bundle.prints.get_edited_preset().config, item.key(), value)) continue;
        if (apply(bundle.filaments.get_edited_preset().config, item.key(), value)) continue;
        if (!apply(bundle.project_config, item.key(), value))
            throw std::runtime_error("unknown override option: " + item.key());
    }
}

// Headless Print::set_calib_params + Print::apply/validate/process/export_gcode.
// The input is the same 3MF the CLIs load; the parameters enter only the live
// Print, never the project settings.
int main(int argc, char **argv) {
    if (argc < 9 || argc > 13) {
        std::cerr << "usage: calibration-probe none|temp_tower|temp_prepare|belt_standard|belt_overhang|pa_prepare|pa_line_prepare|pa_pattern_prepare|pa_pattern_reslice|pa_pattern_object_edit|pa_pattern_plate|flow_rate|pa_tower start end input.3mf resources data-dir output.gcode result.json [resize|step] [print_numbers] [accelerations] [speeds] [flow_rate: linear pass pattern [no_gcode]]\n";
        return 2;
    }
    const tbb::global_control lanes(tbb::global_control::max_allowed_parallelism, 4);
    const std::string mode = argv[1];
    const double start = std::stod(argv[2]);
    const double end = std::stod(argv[3]);
    Json result = {{"schema", 1}, {"source_pin", "3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a"},
                   {"mode", mode}, {"start", start}, {"end", end}, {"ok", false}};
    try {
        if (mode != "none" && mode != "temp_tower" && mode != "temp_prepare" &&
            mode != "belt_standard" && mode != "belt_overhang" && mode != "pa_prepare" &&
            mode != "pa_line_prepare" && mode != "pa_pattern_prepare" &&
            mode != "pa_pattern_reslice" && mode != "pa_pattern_object_edit" &&
            mode != "pa_pattern_plate" && mode != "flow_rate" &&
            mode != "retraction_prepare" && mode != "max_flow_prepare" &&
            mode != "vfa_prepare" && mode != "input_shaping_prepare" &&
            mode != "cornering_prepare" && mode != "pa_tower")
            throw std::runtime_error("unsupported calibration mode: " + mode);
        set_resources_dir(argv[5]);
        set_data_dir(argv[6]);
        set_temporary_dir(argv[6]);

        DynamicPrintConfig saved;
        Model model = load_model(argv[4], saved);
        if (mode == "temp_prepare" || mode == "belt_standard" || mode == "belt_overhang" ||
            mode == "pa_prepare" || mode == "pa_line_prepare" ||
            mode == "pa_pattern_prepare" || mode == "pa_pattern_reslice" ||
            mode == "pa_pattern_object_edit" || mode == "pa_pattern_plate" ||
            mode == "flow_rate" || mode == "retraction_prepare" ||
            mode == "max_flow_prepare" || mode == "vfa_prepare" ||
            mode == "input_shaping_prepare" || mode == "cornering_prepare") {
            const boost::filesystem::path profiles =
                boost::filesystem::path(argv[5]) / "profiles";
            const boost::filesystem::path data_dir(argv[6]);
            boost::filesystem::create_directories(data_dir);
            // PresetBundle reads installed vendors from data_dir/system; the test
            // data directory is fresh, so expose the pinned profiles there.
            boost::filesystem::path system_dir = data_dir / "system";
            if (boost::filesystem::exists(system_dir) && boost::filesystem::is_empty(system_dir))
                boost::filesystem::remove(system_dir);
            if (!boost::filesystem::exists(system_dir))
                boost::filesystem::create_directory_symlink(profiles, system_dir);
            AppConfig app_config;
            if (const auto *installed = saved.option<ConfigOptionStrings>("filament_settings_id"))
                for (const std::string &name : installed->values)
                    app_config.set(AppConfig::SECTION_FILAMENTS, name, "true");
            if (const auto *printer_model = saved.option<ConfigOptionString>("printer_model");
                printer_model != nullptr && !printer_model->value.empty())
                for (boost::filesystem::directory_iterator it(profiles);
                     it != boost::filesystem::directory_iterator(); ++it)
                    if (boost::filesystem::is_directory(it->path()) &&
                        boost::filesystem::exists(it->path() / "machine" /
                                                  (saved.opt_string("printer_settings_id") + ".json"))) {
                        app_config.set_variant(it->path().filename().string(), printer_model->value,
                                               saved.opt_string("printer_variant"), true);
                        break;
                    }
            PresetBundle bundle;
            bundle.setup_directories();
            std::string errors;
            bundle.load_presets(app_config, ForwardCompatibilitySubstitutionRule::Enable,
                                PresetBundle::PresetPreferences(), &errors, true);
            if (!errors.empty())
                throw std::runtime_error("preset load: " + errors);
            // The GUI loads the project configuration (colors, bed type, purge
            // volumes) before calibration replaces the model.
            for (const char *key : {
                     "flush_volumes_vector", "flush_volumes_matrix", "filament_colour",
                     "filament_colour_type", "filament_multi_colour", "wipe_tower_x",
                     "wipe_tower_y", "curr_bed_type", "flush_multiplier",
                     "flush_multiplier_fast", "prime_volume_mode", "nozzle_volume_type",
                     "filament_map_mode", "filament_map", "filament_volume_map",
                     "filament_nozzle_map", "has_filament_switcher",
                     "enable_filament_dynamic_map", "filament_is_mixed",
                     "filament_mixed_components", "filament_mixed_sublayer_ratios",
                     "filament_mixed_gradient", "filament_mixed_gradient_range",
                     "filament_mixed_gradient_curve", "filament_mixed_gradient_per_part",
                 })
            {
                if (const ConfigOption *option = saved.option(key))
                    bundle.project_config.set_key_value(key, option->clone());
            }
            // PresetBundle.cpp:6590-6604: the window fills its AMS counts from the project on open.
            bundle.extruder_ams_counts = get_extruder_ams_count(
                saved.option<ConfigOptionStrings>("extruder_ams_count", true)->values);
            if (!saved.has("filament_multi_colour")) {
                auto *colours = bundle.project_config.option<ConfigOptionStrings>("filament_colour");
                auto *multi = bundle.project_config.option<ConfigOptionStrings>("filament_multi_colour", true);
                if (colours != nullptr && multi != nullptr)
                    multi->values = colours->values;
            }
            select_presets(bundle, saved);
            apply_calibration_overrides(bundle);
            MainFrameStub mainframe;
            View3DStub view3d;
            Plater plater;
            Plater::priv priv;
            priv.view3D = &view3d;
            plater.p = &priv;
            wxGetApp().preset_bundle = &bundle;
            wxGetApp().app_config = &app_config;
            wxGetApp().mainframe = &mainframe;
            wxGetApp().plater_ptr = &plater;

            priv.sidebar = &plater.sidebar_stub;
            plater.sidebar_stub.list.model = &priv.model;
            priv.partplate_list.model = &priv.model;
            priv.partplate_list.plates[0].model = &priv.model;
            Calib_Params params;
            if (mode == "flow_rate") {
                if (argc < 12)
                    throw std::runtime_error("flow_rate requires linear pass pattern");
                const bool linear = std::stoi(argv[9]) != 0;
                const int pass = std::stoi(argv[10]);
                const std::string pattern_name = argv[11];
                const InfillPattern pattern =
                    pattern_name == "monotonic" ? ipMonotonic : ipArchimedeanChords;
                plater.calib_flowrate(linear, pass, pattern);
            } else if (mode == "pa_prepare" || mode == "pa_line_prepare" ||
                mode == "pa_pattern_prepare" || mode == "pa_pattern_reslice" ||
            mode == "pa_pattern_object_edit" || mode == "pa_pattern_plate") {
                if (mode == "pa_prepare") params.mode = CalibMode::Calib_PA_Tower;
                else if (mode == "pa_line_prepare") params.mode = CalibMode::Calib_PA_Line;
                else params.mode = CalibMode::Calib_PA_Pattern;
                params.start = start;
                params.end = end;
                params.step = argc >= 10 ? std::stod(argv[9]) : 0.1;
                if (mode == "pa_line_prepare")
                    params.print_numbers = argc >= 11 ? std::stoi(argv[10]) != 0 : true;
                if (mode == "pa_pattern_prepare" || mode == "pa_pattern_reslice" ||
                    mode == "pa_pattern_object_edit" || mode == "pa_pattern_plate") {
                    auto parse = [](const std::string &text) {
                        std::vector<double> values;
                        std::string replaced = text;
                        std::replace(replaced.begin(), replaced.end(), ',', ' ');
                        std::istringstream stream(replaced);
                        double value;
                        while (stream >> value)
                            if (value > 0) values.push_back(value);
                        return values;
                    };
                    params.accelerations = argc >= 12 ? parse(argv[11]) : std::vector<double>{};
                    params.speeds = argc >= 13 ? parse(argv[12]) : std::vector<double>{};
                }
                plater.calib_pa(params);
                if (mode == "pa_pattern_prepare" || mode == "pa_pattern_reslice" ||
                    mode == "pa_pattern_object_edit" || mode == "pa_pattern_plate")
                    plater._calib_pa_pattern_gen_gcode();
            } else if (mode == "retraction_prepare") {
                params.mode = CalibMode::Calib_Retraction_tower;
                params.start = start;
                params.end = end;
                params.step = argc >= 10 ? std::stod(argv[9]) : 0.1;
                plater.calib_retraction(params);
            } else if (mode == "max_flow_prepare") {
                params.mode = CalibMode::Calib_Vol_speed_Tower;
                params.start = start;
                params.end = end;
                params.step = argc >= 10 ? std::stod(argv[9]) : 0.5;
                plater.calib_max_vol_speed(params);
            } else if (mode == "vfa_prepare") {
                params.mode = CalibMode::Calib_VFA_Tower;
                params.start = start;
                params.end = end;
                params.step = argc >= 10 ? std::stod(argv[9]) : 10.0;
                if (argc >= 11) params.vfa_layer_height = std::stod(argv[10]);
                if (argc >= 12) params.nozzle_based_resize = std::stoi(argv[11]) != 0;
                plater.calib_VFA(params);
            } else if (mode == "cornering_prepare") {
                params.mode = CalibMode::Calib_Cornering;
                params.start = start;
                params.end = end;
                params.test_model = argc >= 10 ? std::stoi(argv[9]) : 0;
                plater.Calib_Cornering(params);
            } else if (mode == "input_shaping_prepare") {
                if (argc < 10)
                    throw std::runtime_error("input_shaping_prepare requires the packed parameters");
                std::vector<std::string> extra;
                {
                    std::stringstream stream(argv[9]);
                    std::string item;
                    while (std::getline(stream, item, ';'))
                        extra.push_back(item);
                }
                if (extra.size() < 7)
                    throw std::runtime_error("input_shaping_prepare requires 7 packed values");
                const bool damping = std::stoi(extra[0]) != 0;
                params.start = start;
                params.end = end;
                params.freqStartX = std::stod(extra[1]);
                params.freqEndX = std::stod(extra[2]);
                params.freqStartY = std::stod(extra[3]);
                params.freqEndY = std::stod(extra[4]);
                params.test_model = std::stoi(extra[5]);
                params.shaper_type = extra[6];
                if (damping) {
                    params.mode = CalibMode::Calib_Input_shaping_damp;
                    plater.calib_input_shaping_damp(params);
                } else {
                    params.mode = CalibMode::Calib_Input_shaping_freq;
                    plater.calib_input_shaping_freq(params);
                }
            } else {
                const bool resize =
                    mode != "temp_prepare" || argc < 10 || std::stoi(argv[9]) != 0;
                params.mode = CalibMode::Calib_Temp_Tower;
                params.start = start;
                params.end = end;
                params.nozzle_based_resize = resize;
                params.test_model = mode == "belt_overhang" ? 1 : 0;
                plater.calib_temp(params);
            }

            DynamicPrintConfig full_config = bundle.full_config();
            result["prepare"] = prepare_result(priv.model, full_config);
            if (mode == "flow_rate") {
                result["flow"] = flow_rate_json(priv.model, plater.get_project_name(), full_config);
                if (argc >= 13 && std::string(argv[12]) == "no_gcode") {
                    result["ok"] = true;
                    std::ofstream(argv[8]) << result.dump(2) << '\n';
                    return 0;
                }
            }
            if (mode == "pa_pattern_reslice") {
                const double line_width = argc >= 11 ? std::stod(argv[10]) : 0.5;
                bundle.prints.get_edited_preset().config.set_key_value(
                    "line_width", new ConfigOptionFloatOrPercent(line_width, false));
                plater._calib_pa_pattern_gen_gcode();
                full_config = bundle.full_config();
                result["resliced"] = prepare_result(priv.model, full_config);
            } else if (mode == "pa_pattern_object_edit") {
                if (!priv.model.objects.empty())
                    priv.model.objects.front()->config.set_key_value("wall_loops", new ConfigOptionInt(4));
                plater._calib_pa_pattern_gen_gcode();
                result["resliced"] = prepare_result(priv.model, full_config);
            } else if (mode == "pa_pattern_plate") {
                const int plate = argc >= 11 ? std::stoi(argv[10]) : 1;
                const int index = plate > 0 ? plate - 1 : 0;
                priv.partplate_list.curr = index;
                priv.model.curr_plate_index = index;
                plater._calib_pa_pattern_gen_gcode();
                result["resliced"] = prepare_result(priv.model, full_config);
                const auto *target = priv.partplate_list.get_plate(index);
                for (size_t object_index = 0; object_index < priv.model.objects.size(); ++object_index) {
                    const bool on_plate = target != nullptr &&
                        std::find(target->objects.begin(), target->objects.end(), object_index) != target->objects.end();
                    if (on_plate) continue;
                    for (ModelInstance *instance : priv.model.objects[object_index]->instances)
                        instance->printable = false;
                }
            }

            Print print;
            for (ModelObject *object : priv.model.objects) {
                print.auto_assign_extruders(object);
                for (ModelInstance *instance : object->instances)
                    instance->use_loaded_id_for_label = true;
            }
            print.apply(priv.model, full_config);
            const std::string printer_model =
                bundle.printers.get_edited_preset().config.opt_string("printer_model");
            print.is_BBL_printer() = printer_model.compare(0, 9, "Bambu Lab") == 0;
            if (priv.background_process.sink.has_params)
                print.set_calib_params(priv.background_process.sink.params);
            std::vector<StringObjectException> warnings;
            const StringObjectException validation = print.validate(&warnings);
            for (const auto &warning : warnings)
                std::cerr << warning.string << '\n';
            if (!validation.string.empty())
                throw std::runtime_error(validation.string);
            print.set_status_silent();
            print.process();
            GCodeProcessorResult processed;
            const std::string gcode_path = print.export_gcode(argv[7], &processed, nullptr);
            const std::string gcode = read_bytes(gcode_path.c_str());
            if (gcode.empty())
                throw std::runtime_error("Print::export_gcode produced an empty file");
            result["gcode"] = gcode_path;
            result["bytes"] = gcode.size();
            result["ok"] = true;
            std::ofstream(argv[8]) << result.dump(2) << '\n';
            return 0;
        }
        DynamicPrintConfig config = DynamicPrintConfig::full_print_config();
        config.apply(saved);
        Print print;
        for (ModelObject *object : model.objects) {
            print.auto_assign_extruders(object);
            for (ModelInstance *instance : object->instances)
                instance->use_loaded_id_for_label = true;
        }
        print.apply(model, config);
        const std::string printer_model = config.opt_string("printer_model");
        print.is_BBL_printer() = printer_model.compare(0, 9, "Bambu Lab") == 0;
        std::vector<StringObjectException> warnings;
        const StringObjectException validation = print.validate(&warnings);
        for (const auto &warning : warnings)
            std::cerr << warning.string << '\n';
        if (!validation.string.empty())
            throw std::runtime_error(validation.string);
        if (mode == "temp_tower") {
            Calib_Params params;
            params.mode = CalibMode::Calib_Temp_Tower;
            params.start = start;
            params.end = end;
            print.set_calib_params(params);
        } else if (mode == "pa_tower") {
            Calib_Params params;
            params.mode = CalibMode::Calib_PA_Tower;
            params.start = start;
            params.end = end;
            params.step = argc >= 10 ? std::stod(argv[9]) : 0.1;
            print.set_calib_params(params);
        }
        print.set_status_silent();
        print.process();
        GCodeProcessorResult processed;
        const std::string gcode_path = print.export_gcode(argv[7], &processed, nullptr);
        const std::string gcode = read_bytes(gcode_path.c_str());
        if (gcode.empty())
            throw std::runtime_error("Print::export_gcode produced an empty file");
        result["gcode"] = gcode_path;
        result["bytes"] = gcode.size();
        result["ok"] = true;
    } catch (const std::exception &error) {
        result["exception"] = error.what();
        std::cerr << error.what() << '\n';
        std::ofstream(argv[8]) << result.dump(2) << '\n';
        return 1;
    }
    std::ofstream(argv[8]) << result.dump(2) << '\n';
    return 0;
}
