#define NANOSVG_IMPLEMENTATION
#include "nanosvg/nanosvg.h"
#include "libslic3r/BoundingBox.hpp"
#include "libslic3r/BuildVolume.hpp"
#include "libslic3r/Format/ProjectStrategy.hpp"
#include "libslic3r/Format/bbs_3mf.hpp"
#include "libslic3r/GCode/GCodeProcessor.hpp"
#include "libslic3r/Geometry.hpp"
#include "libslic3r/Model.hpp"
#include "libslic3r/Preset.hpp"
#include "libslic3r/PrintConfig.hpp"
#include "libslic3r/Utils.hpp"
#include <nlohmann/json.hpp>
#include <boost/format.hpp>
#include <boost/log/trivial.hpp>
#include <filesystem>
#include <fstream>
#include <iostream>
#include <iterator>
#include <stdexcept>
#include <string>
#include <vector>

using namespace Slic3r;
using Json = nlohmann::json;
namespace fs = std::filesystem;

namespace Slic3r {
struct ShimPrinterPreset {
    DynamicPrintConfig config;
};
struct ShimPrinters {
    ShimPrinterPreset preset;
    ShimPrinterPreset &get_edited_preset() { return preset; }
    const ShimPrinterPreset &get_edited_preset() const { return preset; }
};
struct PresetBundle {
    ShimPrinters printers;
    DynamicPrintConfig project_config;
    int get_printer_extruder_count() const
    {
        const auto *nozzle = printers.get_edited_preset().config.option<ConfigOptionFloats>("nozzle_diameter");
        if (nozzle == nullptr || nozzle->values.empty())
            return 1;
        return int(nozzle->values.size());
    }
};
} // namespace Slic3r

static bool s_nozzle_stats_from_machine = false;
#include "export-3mf-extracted/export-3mf-seed-count.inc"
#include "export-3mf-extracted/export-3mf-seed-stats.inc"

// Source-level oracle for Plater::export_core_3mf (Plater.cpp:19788-19794)
// at 3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a: the GUI file dialog is
// replaced by an output directory, the GUI load sequence is kept, and the
// export calls the original Slicer::store_bbs_3mf with
// SaveStrategy::Silence (export_3mf adds Zip64) and the picture-free
// StoreParams (slice 4 supplies rendered thumbnails separately).

static std::string read_bytes(const char *path)
{
    std::ifstream stream(path, std::ios::binary);
    if (!stream)
        throw std::runtime_error(std::string("cannot open ") + path);
    return {std::istreambuf_iterator<char>(stream), std::istreambuf_iterator<char>()};
}

struct Loaded {
    Model model;
    DynamicPrintConfig config;
    PlateDataPtrs plates;
    std::vector<Preset *> presets;
};

static void seed_nozzle_stats(DynamicPrintConfig &config)
{
    Slic3r::PresetBundle bundle;
    bundle.printers.get_edited_preset().config = config;
    bundle.project_config = config;
    seedExtruderNozzleStats(&bundle);
    config = bundle.printers.get_edited_preset().config;
}

static void finish_loaded_objects(Model &model)
{
    bool type_3mf = true;
    bool type_any_amf = false;
    bool is_project_file = true;
    bool allow_negative_z = true;
    for (ModelObject *model_object : model.objects) {
#include "export-3mf-extracted/export-stl-load-center.inc"
#include "export-3mf-extracted/export-stl-load-ensure.inc"
    }
    for (ModelObject *model_object : model.objects) {
        ModelObject *object = model_object;
#include "export-3mf-extracted/export-stl-load-sort.inc"
        if (!object->instances.empty()) {
#include "export-3mf-extracted/export-stl-load-ensure-model.inc"
        }
    }
}

static Loaded load_gui_model(const std::string &input)
{
    DynamicPrintConfig config;
    PlateDataPtrs plates;
    std::vector<Preset *> presets;
    ConfigSubstitutionContext substitutions{ForwardCompatibilitySubstitutionRule::Enable};
    En3mfType origin = En3mfType::From_Other;
    Semver version;
    Model model = Model::read_from_archive(
        input, &config, &substitutions, origin,
        LoadStrategy::LoadModel | LoadStrategy::LoadConfig | LoadStrategy::CheckVersion,
        &plates, &presets, &version);
    finish_loaded_objects(model);
    // PresetBundle::full_config_secure (PresetBundle.cpp:5769-5781) and
    // Config.cpp:1592-1601 with no plugin manifest resolved.
    for (const char *key : {"print_host", "print_host_webui", "printhost_apikey",
                            "printhost_cafile", "printhost_user", "printhost_password",
                            "printhost_port"})
        config.erase(key);
    if (config.option("plugins"))
        config.erase("plugins");
    seed_nozzle_stats(config);
    return Loaded{std::move(model), std::move(config), std::move(plates), std::move(presets)};
}

static PlateDataPtrs build_plates(const Model &model, const DynamicPrintConfig &config, PlateDataPtrs loaded)
{
    // PartPlateList::load_from_3mf_structure -> reload_all_objects
    // (PartPlate.cpp:7594-7638, 8641-8795): each instance goes to the first
    // plate whose build volume intersects its convex-hull bounding box;
    // instances outside every plate stay on the unprintable plate and are
    // not written to model_settings.config.
    PlateDataPtrs plates;
    if (loaded.empty())
        plates.push_back(new PlateData());
    else
        plates = std::move(loaded);
    const auto *area = config.option<ConfigOptionPoints>("printable_area");
    if (!area || area->values.empty())
        throw std::runtime_error("project config has no printable_area");
    Vec2d shape_min = area->values.front();
    Vec2d shape_max = shape_min;
    for (const Vec2d &point : area->values) {
        shape_min = shape_min.cwiseMin(point);
        shape_max = shape_max.cwiseMax(point);
    }
    const int plate_width = static_cast<int>(shape_max.x() - shape_min.x());
    const int plate_depth = static_cast<int>(shape_max.y() - shape_min.y());
    const auto *height_option = config.option<ConfigOptionFloat>("printable_height");
    const double plate_height = height_option ? height_option->value : 0.0;
    const size_t plate_count = plates.size();
    const double root = std::sqrt(static_cast<double>(plate_count));
    const size_t cols = static_cast<size_t>(std::ceil(root));
    const double gap = 1.0 + 1.0 / 5.0;
    const double epsilon = 1e-4;
    const auto origin = [&](size_t index) -> Vec2d {
        const size_t row = index / cols;
        const size_t col = index % cols;
        return Vec2d(static_cast<double>(col) * (static_cast<double>(plate_width) * gap),
                     -static_cast<double>(row) * (static_cast<double>(plate_depth) * gap));
    };
    for (size_t p = 0; p < plates.size(); ++p) {
        PlateData *plate = plates[p];
        plate->plate_index = static_cast<int>(p);
        if (!plate->config.has("filament_map_mode"))
            plate->config.set_key_value(
                "filament_map_mode",
                new ConfigOptionEnum<FilamentMapMode>(FilamentMapMode::fmmAutoForFlush));
        plate->objects_and_instances.clear();
        plate->thumbnail_file.clear();
        plate->no_light_thumbnail_file.clear();
        plate->top_file.clear();
        plate->pick_file.clear();
        plate->pattern_bbox_file.clear();
        plate->plate_thumbnail = ThumbnailData();
        plate->gcode_file.clear();
        plate->gcode_file_md5.clear();
        plate->statistics.clear();
        plate->is_sliced_valid = false;
        plate->filament_change_sequence.clear();
        plate->nozzle_change_sequence.clear();
        plate->optimal_assignment.clear();
        plate->limit_filament_maps.clear();
        plate->nozzle_group_result.reset();
    }
    struct PlateShim {
        PlateData *data;
        BoundingBoxf3 volume;
        bool intersect_instance(int, int, const BoundingBoxf3 *bbox) const { return volume.intersects(*bbox); }
        void add_instance(int object, int instance, bool, const BoundingBoxf3 *)
        {
            data->objects_and_instances.emplace_back(object, instance);
        }
    };
    using PartPlate = PlateShim;
    std::vector<PlateShim> plate_shims;
    plate_shims.reserve(plates.size());
    for (size_t p = 0; p < plates.size(); ++p) {
        const Vec2d plate_origin = origin(p);
        const Vec3d min(shape_min.x() + plate_origin.x() - epsilon,
                        shape_min.y() + plate_origin.y() - epsilon,
                        -epsilon);
        const Vec3d max(shape_max.x() + plate_origin.x() + epsilon,
                        shape_max.y() + plate_origin.y() + epsilon,
                        plate_height + epsilon);
        plate_shims.push_back(PlateShim{plates[p], BoundingBoxf3(min, max)});
    }
    std::vector<PartPlate *> m_plate_list;
    for (PlateShim &plate : plate_shims)
        m_plate_list.push_back(&plate);
    PartPlate unprintable_plate{nullptr, BoundingBoxf3()};
    Model *m_model = const_cast<Model *>(&model);
    unsigned int i, j, k;
#include "export-3mf-extracted/export-3mf-reload-loop.inc"
    return plates;
}
int main(int argc, char **argv)
{
    try {
        if (argc != 7) {
            std::cerr << "usage: export-3mf-actions generic <input.3mf> <resources> <data-dir> <out-dir> <manifest.json>\n";
            return 2;
        }
        std::string mode = argv[1];
        if (mode != "generic")
            throw std::runtime_error("unknown mode " + mode);
        std::string input = argv[2];
        fs::create_directories(argv[4]);
        fs::create_directories(argv[5]);
        Slic3r::set_temporary_dir(fs::absolute(argv[4]).string());
        Slic3r::set_resources_dir(fs::absolute(argv[3]).string());
        fs::path out_dir = argv[5];
        std::string output = (out_dir / "export.3mf").string();
        Loaded loaded = load_gui_model(input);
        PlateDataPtrs plates = build_plates(loaded.model, loaded.config, std::move(loaded.plates));
        BBLProject project;
        StoreParams params;
        params.path = output;
        params.model = &loaded.model;
        params.plate_data_list = plates;
        params.project_presets = loaded.presets;
        params.config = &loaded.config;
        params.strategy = SaveStrategy::Silence | SaveStrategy::Zip64;
        params.project = &project;
        bool ok = store_bbs_3mf(params);
        Json result = {{"mode", mode}, {"ok", ok}, {"path", output}, {"bytes", ok ? fs::file_size(output) : 0}};
        std::ofstream(argv[6]) << result.dump(1) << "\n";
        for (Preset *preset : loaded.presets)
            delete preset;
        for (PlateData *plate : plates)
            delete plate;
        return ok ? 0 : 1;
    } catch (const std::exception &e) {
        std::cerr << e.what() << "\n";
        return 1;
    }
}
