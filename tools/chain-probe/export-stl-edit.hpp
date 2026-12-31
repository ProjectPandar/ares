#pragma once
#include "libslic3r/BuildVolume.hpp"
#include "libslic3r/CutUtils.hpp"
#include "libslic3r/Geometry.hpp"
#include "libslic3r/Model.hpp"
#include "libslic3r/PrintConfig.hpp"
#include <algorithm>
#include <filesystem>
#include <functional>
#include <map>
#include <set>
#include <stdexcept>
#include <string>
#include <vector>

#ifndef _L
#define _L(x) std::string(x)
#define _u8L(x) std::string(x)
#endif
#ifndef wxICON_QUESTION
#define wxICON_QUESTION 0
#define wxYES_NO 0
#define wxID_YES 1
#define wxID_NO 2
#endif

namespace stl_probe {
namespace fs = std::filesystem;
using namespace Slic3r;
using namespace Slic3r::Geometry;

enum FileType { FT_3MF, FT_STL, FT_DRC };

struct BedBox {
    double min_x, min_y, max_x, max_y, height;
    double shape_min_x, shape_min_y, shape_max_x, shape_max_y;
};

struct BedVolumeShim {
    BoundingBoxf bbox;
    const BoundingBoxf &bounding_volume2d() const { return bbox; }
};
struct BedShim {
    BoundingBoxf bbox;
    BedVolumeShim build_volume() const { return {bbox}; }
};

struct PartPlateShim {
    BoundingBoxf3 volume;
    BoundingBoxf3 get_build_volume() const { return volume; }
    bool intersects(const BoundingBoxf3 &bbox) const { return volume.intersects(bbox); }
};
using PartPlate = PartPlateShim;

struct GLVolumeShim {
    int object = 0, instance = 0, volume = 0;
    int object_idx() const { return object; }
    int instance_idx() const { return instance; }
    int volume_idx() const { return volume; }
    double get_sla_shift_z() const { return 0.0; }
    const Geometry::Transformation &get_volume_transformation() const { return transform; }
    Geometry::Transformation transform;
};
using GLVolume = GLVolumeShim;

struct ClipboardShim;
struct CacheShim;
struct SelectionShim {
    enum Mode { Instance, Volume };
    Model *m_model = nullptr;
    ClipboardShim *m_clipboard = nullptr;
    CacheShim *m_cache = nullptr;
    std::vector<GLVolume *> m_volumes_vec;
    std::vector<GLVolume *> *m_volumes = &m_volumes_vec;
    std::vector<int> selected_objects;
    int single_idx = -1;
    int mode = Instance;
    int instance_id = 0;
    GLVolume *first_volume = nullptr;
    std::map<int, std::set<std::pair<int, int>>> selected_instances;

    Model *get_model() const { return m_model; }
    int get_object_idx() const { return single_idx; }
    bool is_single_full_object() const { return selected_objects.size() == 1 && selected_objects.front() == single_idx; }
    bool is_multiple_full_object() const { return selected_objects.size() > 1; }
    bool is_wipe_tower() const { return false; }
    int get_mode() const { return mode; }
    int get_instance_idx() const { return instance_id; }
    const GLVolume *get_first_volume() const { return first_volume; }
    const std::set<std::pair<int, int>> &get_selected_object_instances() const
    {
        static std::set<std::pair<int, int>> out;
        out.clear();
        if (m_model != nullptr)
            for (int index : selected_objects)
                if (0 <= index && index < int(m_model->objects.size()))
                    for (size_t instance = 0; instance < m_model->objects[index]->instances.size(); ++instance)
                        out.emplace(index, int(instance));
        return out;
    }
    void add_object(unsigned int, bool) {}
    void add(unsigned int, bool) {}
};
using Selection = SelectionShim;

struct ClipboardShim {
    Model clipboard;
    ModelObjectPtrs &get_objects() { return clipboard.objects; }
    const ModelObjectPtrs &get_objects() const { return clipboard.objects; }
    ModelObject *add_object() { return clipboard.add_object(); }
    void set_mode(int) {}
};

struct CacheShim {
    std::map<unsigned int, std::set<int>> content;
};
using ObjectIdxsToInstanceIdxsMap = std::map<unsigned int, std::set<int>>;

inline void selection_copy_to_clipboard(SelectionShim &self)
{
    ClipboardShim &m_clipboard = *self.m_clipboard;
    CacheShim &m_cache = *self.m_cache;
    Model *m_model = self.m_model;
    std::vector<GLVolume *> *m_volumes = self.m_volumes;
    int m_mode = self.mode;
    std::vector<unsigned int> selected_list;
    for (unsigned int index = 0; index < m_volumes->size(); ++index)
        selected_list.push_back(index);
#include "export-stl-extracted/export-stl-edit-copy.inc"
}

struct ObjListShim {
    void paste_objects_into_list(const std::vector<size_t> &) {}
    void paste_volumes_into_list(int, const ModelVolumePtrs &) {}
};

struct CanvasShim {
    Model *m_model = nullptr;
    PartPlateShim *plate = nullptr;
    BedShim m_bed;

    std::vector<Vec2f> get_empty_cells(const Vec2f start_point, const Vec2f step);
    double get_size_proportional_to_max_bed_size(double factor) const;
    Vec2f get_nearest_empty_cell(const Vec2f start_point, const Vec2f step);
};

struct PartPlateListShim {
    std::vector<PartPlateShim *> plates;
    int current = 0;
    PartPlateShim *get_curr_plate() { return plates.empty() ? nullptr : plates[current]; }
};

struct View3DShim {
    void update_instance_printable_state_for_objects(const std::vector<size_t> &) {}
};
struct PlaterModelShim {
    ModelObjectPtrs objects;
};
struct PlaterShim {
    PlaterModelShim model;
    PartPlateListShim partplate_list;
    CanvasShim canvas;
    ObjListShim obj_list;
    SelectionShim selection;
    View3DShim view3d;
    SelectionShim &get_selection() { return selection; }
    PartPlateListShim &get_partplate_list() { return partplate_list; }
    CanvasShim *canvas3D() { return &canvas; }
    View3DShim *get_view3D_canvas3D() { return &view3d; }
};

struct AppConfigShim {
    bool get_bool(const std::string &) const { return false; }
};

struct AppShim {
    AppConfigShim app_config_value;
    AppConfigShim *app_config = &app_config_value;
    PlaterShim plater_value;
    PlaterShim *plater() { return &plater_value; }
    ObjListShim *obj_list() { return &plater_value.obj_list; }
};

inline AppShim &wxGetApp()
{
    static AppShim app;
    return app;
}

inline std::vector<Vec2f> CanvasShim::get_empty_cells(const Vec2f start_point, const Vec2f step)
{
#include "export-stl-extracted/export-stl-edit-empty.inc"
}

inline double CanvasShim::get_size_proportional_to_max_bed_size(double factor) const
{
#include "export-stl-extracted/export-stl-edit-max-bed.inc"
}

inline Vec2f CanvasShim::get_nearest_empty_cell(const Vec2f start_point, const Vec2f step)
{
#include "export-stl-extracted/export-stl-edit-nearest.inc"
}

inline PartPlateShim *&current_plate()
{
    static PartPlateShim *plate = nullptr;
    return plate;
}

inline PartPlateShim *&current_input_plate()
{
    static PartPlateShim *plate = nullptr;
    return plate;
}

inline std::vector<PartPlateShim> &probe_plates()
{
    static std::vector<PartPlateShim> plates;
    return plates;
}

inline PartPlateListShim *current_plate_list()
{
    static PartPlateListShim list;
    return &list;
}

struct MessageDialogShim {
    MessageDialogShim(void *, const std::string &, const std::string &, int) {}
    int ShowModal() { return wxID_NO; }
};
using MessageDialog = MessageDialogShim;
struct BusyCursorShim {};
using wxBusyCursor = BusyCursorShim;
inline void *q = nullptr;

} // namespace stl_probe
using namespace stl_probe;

// Global GUI shims expected by the extracted verbatim blocks.
namespace Slic3r {
namespace GUI {
inline void warning_catcher(void *, const std::string &) {}
}
struct Plater {
    struct TakeSnapshot {
        TakeSnapshot(void *, const std::string &) {}
    };
};
struct SaveGuardShim {
    SaveGuardShim(ModelObject &) {}
};
}

namespace stl_probe {

inline void setup_app(Model &model, DynamicPrintConfig &config)
{
    auto &plates = probe_plates();
    if (plates.empty())
        plates.emplace_back();
    auto &box = plates.front();
    const Points bed = get_bed_shape(config);
    if (bed.empty())
        throw std::runtime_error("project config has no printable_area");
    BoundingBoxf shape;
    for (size_t index = 0; index < bed.size(); ++index) {
        const Vec2d point = unscale(bed[index]);
        if (index == 0)
            shape = BoundingBoxf(point, point);
        else {
            shape.min = shape.min.cwiseMin(point);
            shape.max = shape.max.cwiseMax(point);
        }
    }
    const double height = config.option<ConfigOptionFloat>("printable_height") ? config.option<ConfigOptionFloat>("printable_height")->value : 0.0;
    box.volume = BoundingBoxf3(Vec3d(shape.min.x(), shape.min.y(), 0.0), Vec3d(shape.max.x(), shape.max.y(), height));
    auto &app = wxGetApp();
    app.plater_value.partplate_list.plates = {&box};
    app.plater_value.partplate_list.current = 0;
    app.plater_value.canvas.m_model = &model;
    app.plater_value.canvas.plate = &box;
    app.plater_value.canvas.m_bed.bbox = shape;
    app.plater_value.selection.m_model = &model;
}

inline void load_model_object(ModelObject *object)
{
    object->sort_volumes(true);
    object->ensure_on_bed(false);
}

inline void cut_both_halves(Model &model, double z)
{
    const ModelObject *object = model.objects.at(0);
    ModelObject *cut_mo = model.objects.at(0);
    size_t instance_idx = 0;
    const Transform3d instance_matrix = object->instances.front()->get_matrix();
    BoundingBoxf3 box;
    for (const ModelVolume *volume : object->volumes) {
        if (!volume->is_model_part())
            continue;
        const Transform3d matrix = instance_matrix * volume->get_matrix();
        for (const Vec3f &vertex : volume->mesh().its.vertices)
            box.merge(matrix * vertex.cast<double>());
    }
    const Vec3d center = box.center();
    struct CutMatrixShim {
        Vec3d m_plane_center;
        Transform3d m_rotation_m = Transform3d::Identity();
        Transform3d get_cut_matrix(const Selection &selection)
        {
#include "export-stl-extracted/export-stl-edit-cut-matrix.inc"
        }
    } cut_shim;
    cut_shim.m_plane_center = Vec3d(center.x(), center.y(), z);
    GLVolumeShim first_volume;
    SelectionShim selection;
    selection.m_model = &model;
    selection.single_idx = 0;
    selection.instance_id = 0;
    selection.first_volume = &first_volume;
    Transform3d cut_matrix = cut_shim.get_cut_matrix(selection);
    const ModelObjectCutAttributes attributes = ModelObjectCutAttribute::KeepUpper |
        ModelObjectCutAttribute::KeepLower | ModelObjectCutAttribute::PlaceOnCutUpper |
        ModelObjectCutAttribute::InvalidateCutInfo;
    Cut cut(cut_mo, instance_idx, cut_matrix, attributes);
    const ModelObjectPtrs &new_objects = cut.perform_with_plane();
    model.delete_object(size_t(0));
    for (const ModelObject *item : new_objects)
        load_model_object(model.add_object(*item));
}

struct SplitShim {
    Model &model;
    SelectionShim selection;
    PlaterShim plater;
    std::vector<ModelObject *> saved;
    SplitShim(Model &input) : model(input) { selection.m_model = &model; }

    void remove(int obj_idx)
    {
        model.delete_object(size_t(obj_idx));
    }
    std::vector<size_t> load_model_objects(const ModelObjectPtrs &objects, bool allow_negative_z, bool split_object, bool auto_drop)
    {
        (void)split_object;
        std::vector<size_t> idxs;
        for (const ModelObject *item : objects) {
            ModelObject *added = model.add_object(*item);
            added->sort_volumes(true);
            if (auto_drop)
                added->ensure_on_bed(allow_negative_z);
            else {
                added->auto_drop = false;
                const double dist_to_bed = std::min(added->min_z(), 0.0);
                added->translate_instances(Vec3d(0, 0, -dist_to_bed));
            }
            idxs.push_back(model.objects.size() - 1);
        }
        return idxs;
    }
    SelectionShim &get_selection() { return selection; }
    void split_object(int obj_idx, bool auto_drop)
    {
#include "export-stl-extracted/export-stl-edit-split.inc"
    }
};

inline void split_to_objects(Model &model)
{
    SplitShim runner(model);
    runner.split_object(0, true);
}

#define SaveObjectGaurd SaveGuardShim
inline void assemble_objects(Model &model, const std::vector<size_t> &selected)
{
    ModelObjectPtrs *m_objects = &model.objects;
    std::vector<int> obj_idxs(selected.begin(), selected.end());
    {
#include "export-stl-extracted/export-stl-edit-assemble.inc"
    }
    for (auto item = selected.rbegin(); item != selected.rend(); ++item)
        model.delete_object(*item);
}
#undef SaveObjectGaurd

inline void setup_bed_for_empty_cells(Model &model, const BedBox &bed)
{
    auto &plates = probe_plates();
    if (plates.empty())
        plates.emplace_back();
    auto &box = plates.front();
    box.volume = BoundingBoxf3(Vec3d(bed.shape_min_x, bed.shape_min_y, 0.0),
                               Vec3d(bed.shape_max_x, bed.shape_max_y, 1000.0));
    auto &app = wxGetApp();
    app.plater_value.partplate_list.plates = {&box};
    app.plater_value.partplate_list.current = 0;
    app.plater_value.canvas.m_model = &model;
    app.plater_value.canvas.plate = &box;
    app.plater_value.canvas.m_bed.bbox = BoundingBoxf(Vec2d(bed.shape_min_x, bed.shape_min_y),
                                                      Vec2d(bed.shape_max_x, bed.shape_max_y));
    app.plater_value.selection.m_model = &model;
}

inline std::vector<Vec2f> empty_cells(const Model &model, const BedBox &bed,
                                      const Vec2f &start_point, const Vec2f &step)
{
    setup_bed_for_empty_cells(const_cast<Model &>(model), bed);
    return wxGetApp().plater()->canvas3D()->get_empty_cells(start_point, step);
}

inline Vec2f nearest_empty_cell(const Model &model, const BedBox &bed,
                                const Vec2f &start_point, const Vec2f &step)
{
    setup_bed_for_empty_cells(const_cast<Model &>(model), bed);
    return wxGetApp().plater()->canvas3D()->get_nearest_empty_cell(start_point, step);
}

inline PartPlateShim plate_from_config(const DynamicPrintConfig &config)
{
    const Points bed = get_bed_shape(config);
    if (bed.empty())
        throw std::runtime_error("project config has no printable_area");
    Vec2d lo = unscale(bed.front());
    Vec2d hi = lo;
    for (const Point &point : bed) {
        const Vec2d value = unscale(point);
        lo = lo.cwiseMin(value);
        hi = hi.cwiseMax(value);
    }
    const auto *height = config.option<ConfigOptionFloat>("printable_height");
    return PartPlateShim{BoundingBoxf3(Vec3d(lo.x(), lo.y(), 0.0),
                                       Vec3d(hi.x(), hi.y(), height ? height->value : 0.0))};
}

inline void paste_once(Model &model, DynamicPrintConfig &config)
{
    setup_app(model, config);
    PartPlateShim plate = plate_from_config(config);
    auto &app = wxGetApp();
    app.plater_value.partplate_list.plates = {&plate};
    app.plater_value.canvas.plate = &plate;
    std::vector<GLVolumeShim> selected_volumes(model.objects.front()->volumes.size());
    for (size_t index = 0; index < selected_volumes.size(); ++index)
        selected_volumes[index].volume = int(index);
    SelectionShim selection;
    selection.m_model = &model;
    selection.mode = SelectionShim::Instance;
    selection.instance_id = 0;
    for (GLVolumeShim &volume : selected_volumes)
        selection.m_volumes_vec.push_back(&volume);
    ClipboardShim clipboard;
    CacheShim cache;
    cache.content[0] = {0};
    selection.m_clipboard = &clipboard;
    selection.m_cache = &cache;
    selection_copy_to_clipboard(selection);
    app.plater_value.selection = selection;
    // Selection::paste_objects_from_clipboard on the current model.
    PartPlateShim *current = &plate;
    // Inline paste body needs member state; use a small owning shim.
    struct PasteOwner {
        Model *m_model;
        ClipboardShim m_clipboard;
        PartPlateShim *plate;
        void paste()
        {
#include "export-stl-extracted/export-stl-edit-paste.inc"
        }
    };
    PasteOwner owner{&model, clipboard, current};
    owner.paste();
}

inline fs::path into_path(const std::string &path)
{
    return fs::path(path);
}

struct ExportPathShim {
    Model &model;
    SelectionShim selection;
    std::string project_name;
    ExportPathShim(Model &input, const std::string &name) : model(input), project_name(name) {}
    void update_print_volume_state() {}
    const Selection &get_selection() const { return selection; }
    std::string get_project_filename(const std::string &) const { return project_name + ".3mf"; }
    std::string get_project_name() const { return project_name; }
    fs::path get_export_file_path(FileType file_type)
    {
#include "export-stl-extracted/export-stl-edit-export-path.inc"
    }
};

inline std::string suggested_stl_name(const Model &model, const std::string &input,
                                      const std::vector<int> &selection)
{
    ExportPathShim shim(const_cast<Model &>(model), fs::path(input).stem().string());
    shim.selection.m_model = const_cast<Model *>(&model);
    shim.selection.selected_objects = selection;
    shim.selection.single_idx = selection.size() == 1 ? selection.front() : -1;
    fs::path path = shim.get_export_file_path(FT_STL);
    path.replace_extension("stl");
    return path.filename().string();
}

inline std::string suggested_drc_name(const Model &model, const std::string &input,
                                      const std::vector<int> &selection)
{
    ExportPathShim shim(const_cast<Model &>(model), fs::path(input).stem().string());
    shim.selection.m_model = const_cast<Model *>(&model);
    shim.selection.selected_objects = selection;
    shim.selection.single_idx = selection.size() == 1 ? selection.front() : -1;
    fs::path path = shim.get_export_file_path(FT_DRC);
    path.replace_extension("drc");
    return path.filename().string();
}

} // namespace stl_probe
