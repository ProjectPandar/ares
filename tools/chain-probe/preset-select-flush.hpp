// Test-only: the flushing volume recalculation Plater::priv::on_select_preset runs after a printer pick
// (Plater.cpp:13035-13036), at 40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19. The GUI code below is copied verbatim
// from the cited lines; the only changes replace `wxGetApp().preset_bundle` and `wxGetApp().app_config` with the
// probe's bundle and AppConfig, and drop the sidebar's UI refresh. Included only by src/OrcaSlicer.cpp, which links
// the GUI (get_min_flush_volumes, Plater.cpp:1252) and wxWidgets (wxColour).
#ifndef ARES_PRESET_SELECT_FLUSH_PROBE_HPP
#define ARES_PRESET_SELECT_FLUSH_PROBE_HPP

#include "libslic3r/AppConfig.hpp"
#include "libslic3r/FlushVolCalc.hpp"
#include "libslic3r/PresetBundle.hpp"
#include "libslic3r/PrintConfig.hpp"
#include <cmath>
#include <numeric>
#include <string>
#include <vector>
#include <wx/colour.h>

namespace Slic3r::GUI {
// Plater.hpp:1149.
std::vector<int> get_min_flush_volumes(const DynamicPrintConfig &full_config, size_t nozzle_id);
} // namespace Slic3r::GUI

namespace Slic3r::PresetSelectProbe {
namespace flush {

// is_support_filament (GUI_App.cpp:10491-10515). auto_calc_flushing_volumes_internal calls it with the default
// strict_check = true (GUI_App.hpp:934), which never takes the strict_check = false branch (10505-10513); that
// branch is not copied.
static bool is_support_filament(PresetBundle *preset_bundle, int extruder_id)
{
    auto &filament_presets = preset_bundle->filament_presets;
    auto &filaments        = preset_bundle->filaments;

    if (extruder_id >= filament_presets.size()) return false;

    Slic3r::Preset *filament = filaments.find_preset(filament_presets[extruder_id]);
    if (filament == nullptr) return false;

    Slic3r::ConfigOptionBools *support_option = dynamic_cast<Slic3r::ConfigOptionBools *>(filament->config.option("filament_is_support"));

    if (support_option == nullptr) return false;
    return support_option->get_at(0);
}

// Plater::get_extruder_colors_from_plater_config (Plater.cpp:21869-21882) outside the G-code viewer.
static std::vector<std::string> get_extruder_colors_from_plater_config(PresetBundle *preset_bundle)
{
    const Slic3r::DynamicPrintConfig* config = &preset_bundle->project_config;
    std::vector<std::string> filament_colors;
    if (!config->has("filament_colour")) // in case of a SLA print
        return filament_colors;

    filament_colors = (config->option<ConfigOptionStrings>("filament_colour"))->values;
    return filament_colors;
}

// Sidebar::auto_calc_flushing_volumes_internal (Plater.cpp:7029-7128).
static void auto_calc_flushing_volumes_internal(PresetBundle *preset_bundle, const int modify_id, const int extruder_id)
{
    // A mixed-colour slot is virtual and is never flushed to or from: leave its row and column
    // alone (the flushing dialog hides them and only compares physical slots).
    if (modify_id >= 0 && preset_bundle->is_mixed_filament((size_t)modify_id))
        return;
    auto& project_config = preset_bundle->project_config;
    const auto& full_config = preset_bundle->full_config();
    auto& ams_multi_color_filament = preset_bundle->ams_multi_color_filment;
    size_t extruder_nums = preset_bundle->get_printer_extruder_count();
    int nozzle_flush_dataset = full_config.option<ConfigOptionIntsNullable>("nozzle_flush_dataset")->values[extruder_id];
    std::vector<double> init_matrix = get_flush_volumes_matrix((project_config.option<ConfigOptionFloats>("flush_volumes_matrix"))->values, extruder_id, extruder_nums);

    const std::vector<int>& min_flush_volumes = GUI::get_min_flush_volumes(full_config, extruder_id);

    const auto* flush_multi_opt = project_config.option<ConfigOptionFloats>("flush_multiplier");
    float flush_multiplier = flush_multi_opt ? (float)flush_multi_opt->get_at(extruder_id) : 1.f;
    std::vector<double> matrix = init_matrix;
    int m_max_flush_volume = Slic3r::g_max_flush_volume;
    unsigned int m_number_of_extruders = (int)(sqrt(init_matrix.size()) + 0.001);

    const std::vector<std::string> extruder_colours = get_extruder_colors_from_plater_config(preset_bundle);
    std::vector<std::vector<wxColour>> multi_colours;

    // Support for multi-color filament
    for (int i = 0; i < extruder_colours.size(); ++i) {
        std::vector<wxColour> single_filament;
        if (i < ams_multi_color_filament.size()) {
            if (!ams_multi_color_filament[i].empty()) {
                std::vector<std::string> colors = ams_multi_color_filament[i];
                for (int j = 0; j < colors.size(); ++j) {
                    single_filament.push_back(wxColour(colors[j]));
                }
                multi_colours.push_back(single_filament);
                continue;
            }
        }

        single_filament.push_back(wxColour(extruder_colours[i]));
        multi_colours.push_back(single_filament);
    }

    if (modify_id >= 0 && modify_id < multi_colours.size()) {
        for (int i = 0; i < multi_colours.size(); ++i) {
            if (preset_bundle->is_mixed_filament((size_t)i))
                continue;
            // from to modify
            int from_idx = i;
            if (from_idx != modify_id) {
                Slic3r::FlushVolCalculator calculator(min_flush_volumes[from_idx], m_max_flush_volume, nozzle_flush_dataset);
                int flushing_volume = 0;
                bool is_from_support = is_support_filament(preset_bundle, from_idx);
                bool is_to_support = is_support_filament(preset_bundle, modify_id);
                if (is_to_support) {
                    flushing_volume = Slic3r::g_flush_volume_to_support;
                }
                else {
                    for (int j = 0; j < multi_colours[from_idx].size(); ++j) {
                        const wxColour& from = multi_colours[from_idx][j];
                        for (int k = 0; k < multi_colours[modify_id].size(); ++k) {
                            const wxColour& to = multi_colours[modify_id][k];
                            int volume = calculator.calc_flush_vol(from.Alpha(), from.Red(), from.Green(), from.Blue(), to.Alpha(), to.Red(), to.Green(), to.Blue());
                            flushing_volume = std::max(flushing_volume, volume);
                        }
                    }
                    if (is_from_support)
                        flushing_volume = std::max(flushing_volume, Slic3r::g_min_flush_volume_from_support);
                }
                matrix[m_number_of_extruders * from_idx + modify_id] = flushing_volume;
            }

            // modify to to
            int to_idx = i;
            if (to_idx != modify_id) {
                Slic3r::FlushVolCalculator calculator(min_flush_volumes[modify_id], m_max_flush_volume, nozzle_flush_dataset);
                bool is_from_support = is_support_filament(preset_bundle, modify_id);
                bool is_to_support = is_support_filament(preset_bundle, to_idx);
                int flushing_volume = 0;
                if (is_to_support) {
                    flushing_volume = Slic3r::g_flush_volume_to_support;
                }
                else {
                    for (int j = 0; j < multi_colours[modify_id].size(); ++j) {
                        const wxColour& from = multi_colours[modify_id][j];
                        for (int k = 0; k < multi_colours[to_idx].size(); ++k) {
                            const wxColour& to = multi_colours[to_idx][k];
                            int volume = calculator.calc_flush_vol(from.Alpha(), from.Red(), from.Green(), from.Blue(), to.Alpha(), to.Red(), to.Green(), to.Blue());
                            flushing_volume = std::max(flushing_volume, volume);
                        }
                    }
                    if (is_from_support)
                        flushing_volume = std::max(flushing_volume, Slic3r::g_min_flush_volume_from_support);

                    matrix[m_number_of_extruders * modify_id + to_idx] = flushing_volume;
                }
            }
        }
    }
    set_flush_volumes_matrix((project_config.option<ConfigOptionFloats>("flush_volumes_matrix"))->values, matrix, extruder_id, extruder_nums);
}

} // namespace flush

// Sidebar::auto_calc_flushing_volumes (Plater.cpp:6988-7020). Its sidebar refresh (7021-7026: the project dirty
// flag, the background process event, the flushing volume warning and Plater::update) changes no config.
void auto_calc_flushing_volumes(PresetBundle &presets, AppConfig &app, const int filament_idx, const int extruder_id)
{
    std::vector<int> filament_indices;
    std::vector<int> extruder_indices;

    auto preset_bundle = &presets;
    auto filament_ptr = preset_bundle->project_config.option<ConfigOptionStrings>("filament_colour");
    int filament_count = filament_ptr ? filament_ptr->size() : 0;
    int extruder_count = preset_bundle->get_printer_extruder_count();

    if (filament_idx < 0) {
        filament_indices.resize(filament_count);
        std::iota(filament_indices.begin(), filament_indices.end(), 0);
    }
    else {
        filament_indices.emplace_back(filament_idx);
    }

    if (extruder_id < 0) {
        extruder_indices.resize(extruder_count);
        std::iota(extruder_indices.begin(), extruder_indices.end(), 0);
    }
    else {
        extruder_indices.emplace_back(extruder_id);
    }

    for (auto eidx : extruder_indices) {
        for (auto fidx : filament_indices) {
            flush::auto_calc_flushing_volumes_internal(preset_bundle, fidx, eidx);
        }
    }

    preset_bundle->export_selections(app);
}

} // namespace Slic3r::PresetSelectProbe
#endif
