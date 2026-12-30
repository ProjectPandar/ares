#define NANOSVG_IMPLEMENTATION
#include "nanosvg/nanosvg.h"
#include "libslic3r/libslic3r.h"
#include "libslic3r/Utils.hpp"
#include "libslic3r/LocalesUtils.hpp"
#include "libslic3r/GCode/GCodeProcessor.hpp"
#include "slic3r/GUI/LibVGCode/LibVGCodeWrapper.hpp"
#include "libvgcode/include/Viewer.hpp"

#include <boost/filesystem.hpp>
#include <boost/nowide/cstdio.hpp>
#include <nlohmann/json.hpp>

#include <cstdint>
#include <fstream>
#include <iostream>
#include <iterator>
#include <stdexcept>
#include <string>
#include <vector>

float FullyTransparentMaterialThreshold = 0.1f;
float FullTransparentModdifiedToFixAlpha = 0.3f;
static constexpr float kFullBlackThreshold = 0.2f;

Slic3r::ColorRGBA adjust_color_for_rendering(const Slic3r::ColorRGBA &colors)
{
    const float alpha = std::max(colors.a(), FullyTransparentMaterialThreshold);
    if (colors.r() < kFullBlackThreshold && colors.g() < kFullBlackThreshold && colors.b() < kFullBlackThreshold) {
        const float grey = kFullBlackThreshold + 0.3f * (1.0f - alpha);
        return {grey, grey, grey, alpha};
    }
    return {colors.r(), colors.g(), colors.b(), alpha};
}

using namespace Slic3r;
using Json = nlohmann::json;

#include "toolpaths_obj_exporter.inc"

namespace {

libvgcode::EViewType parse_view_type(const std::string &name)
{
    static const char *names[] = {
        "Summary", "FeatureType", "ColorPrint", "Speed", "ActualSpeed", "Height", "Width",
        "VolumetricFlowRate", "ActualVolumetricFlowRate", "LayerTimeLinear", "LayerTimeLogarithmic",
        "FanSpeed", "Temperature", "PressureAdvance", "Acceleration", "Jerk", "Tool"
    };
    for (size_t i = 0; i < std::size(names); ++i)
        if (name == names[i])
            return static_cast<libvgcode::EViewType>(i);
    throw std::runtime_error("unknown view type " + name);
}

std::string read_file(const char *path)
{
    std::ifstream stream(path, std::ios::binary);
    if (!stream)
        throw std::runtime_error(std::string("cannot open ") + path);
    return {std::istreambuf_iterator<char>(stream), std::istreambuf_iterator<char>()};
}

void apply_options(libvgcode::Viewer &viewer, const Json &options)
{
    const bool top_layer_only = options.value("top_layer_only", true);
    if (viewer.is_top_layer_only_view_range() != top_layer_only)
        viewer.toggle_top_layer_only_view_range();
    if (options.contains("layers")) {
        const auto &layers = options["layers"];
        viewer.set_layers_view_range(layers[0].get<size_t>(), layers[1].get<size_t>());
    }
    if (options.contains("visible_range")) {
        const auto &range = options["visible_range"];
        viewer.set_view_visible_range(range[0].get<size_t>(), range[1].get<size_t>());
    }
    if (options.contains("hide_roles"))
        for (const auto &id : options["hide_roles"])
            viewer.toggle_extrusion_role_visibility(static_cast<libvgcode::EGCodeExtrusionRole>(id.get<size_t>()));
    if (options.contains("hide_options"))
        for (const auto &id : options["hide_options"])
            viewer.toggle_option_visibility(static_cast<libvgcode::EOptionType>(id.get<size_t>()));
    if (options.contains("view_type"))
        viewer.set_view_type(parse_view_type(options["view_type"].get<std::string>()));
    viewer.render({}, {});
}

libvgcode::GCodeInputData synthetic_input(const Json &root)
{
    libvgcode::GCodeInputData data;
    data.spiral_vase_mode = root.value("spiral_vase", false);
    for (const auto &color : root.value("tools_colors", Json::array())) {
        const auto &c = color.at(0);
        if (c.is_number())
            data.tools_colors.push_back({static_cast<uint8_t>(c.get<int>()), static_cast<uint8_t>(color[1].get<int>()),
                static_cast<uint8_t>(color[2].get<int>()), 255});
        else
            data.tools_colors.push_back({static_cast<uint8_t>(color[0].get<int>()), static_cast<uint8_t>(color[1].get<int>()),
                static_cast<uint8_t>(color[2].get<int>()), static_cast<uint8_t>(color[3].get<int>())});
    }
    for (const auto &vertex : root["vertices"]) {
        libvgcode::PathVertex v;
        v.position = {vertex.value("x", 0.f), vertex.value("y", 0.f), vertex.value("z", 0.f)};
        v.width = vertex.value("width", 0.f);
        v.height = vertex.value("height", 0.f);
        v.gcode_id = vertex.value("gcode_id", 0u);
        v.layer_id = vertex.value("layer_id", 0u);
        v.type = static_cast<libvgcode::EMoveType>(vertex.value("type", int(libvgcode::EMoveType::Extrude)));
        v.role = static_cast<libvgcode::EGCodeExtrusionRole>(vertex.value("role", int(libvgcode::EGCodeExtrusionRole::Perimeter)));
        v.extruder_id = static_cast<uint8_t>(vertex.value("extruder_id", 0));
        v.color_id = static_cast<uint8_t>(vertex.value("color_id", 0));
        data.vertices.push_back(v);
    }
    return data;
}

int run(const std::string &mode, const std::string &input_path, const std::string &obj_path, const std::string &options_path, const std::string &config_path)
{
    CNumericLocalesSetter locale;
    Json options = Json::object();
    if (!options_path.empty())
        options = Json::parse(read_file(options_path.c_str()));

    libvgcode::GCodeInputData converted;
    std::vector<std::string> tool_colors;
    if (mode == "synthetic") {
        const Json root = Json::parse(read_file(input_path.c_str()));
        converted = synthetic_input(root);
        if (root.contains("options"))
            options = root["options"];
    } else if (mode == "gcode") {
        DynamicPrintConfig loaded;
        loaded.load_from_gcode_file(input_path, ForwardCompatibilitySubstitutionRule::Disable);
        PrintConfig config;
        config.apply(loaded, true);
        if (const auto *colors = loaded.option<ConfigOptionStrings>("filament_colour"))
            tool_colors = colors->values;
        if (!config_path.empty()) {
            DynamicPrintConfig applied;
            applied.apply(config);
            applied.save_to_json(config_path, "toolpaths-obj-applied-config", "project", "2.5.5");
        }
        GCodeProcessor processor;
        processor.process_file(input_path);
        const GCodeProcessorResult &result = processor.get_result();
        Transform3d belt = Transform3d::Identity();
        const Transform3d *belt_ptr = nullptr;
        if (options.contains("belt_xform")) {
            const auto &values = options["belt_xform"];
            for (int r = 0; r < 4; ++r)
                for (int c = 0; c < 4; ++c)
                    belt(r, c) = values[r * 4 + c].get<double>();
            belt_ptr = &belt;
        }
        if (tool_colors.empty())
            tool_colors = result.extruder_colors;
        libvgcode::Viewer const_converter_viewer;
        converted = libvgcode::convert(result, tool_colors, {}, const_converter_viewer, belt_ptr);
        if (options.contains("spiral_vase"))
            converted.spiral_vase_mode = options["spiral_vase"].get<bool>();
    } else {
        throw std::runtime_error("unknown mode " + mode);
    }

    libvgcode::Viewer viewer;
    viewer.init("");
    viewer.load(std::move(converted));
    if (viewer.get_extrusion_roles_count() == 0)
        throw std::runtime_error("no extrusion data");
    apply_options(viewer, options);
    ToolpathsObjExporter exporter(viewer);
    exporter.export_to(obj_path);
    return 0;
}

} // namespace

int main(int argc, char **argv)
{
    try {
        if (argc != 5 && argc != 6) {
            std::cerr << "usage: toolpaths-obj-actions gcode|synthetic <input> <output.obj> <options.json> [config.json]\n";
            return 2;
        }
        return run(argv[1], argv[2], argv[3], argv[4], argc == 6 ? argv[5] : "");
    } catch (const std::exception &error) {
        std::cerr << error.what() << '\n';
        return 1;
    }
}
