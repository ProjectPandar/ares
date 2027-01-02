#pragma once
#include "libslic3r/Config.hpp"
#include "libslic3r/PrintConfig.hpp"
#include "Plater.hpp"
#include "DeviceCore/DevConfigUtil.h"
#include <string>
#include <vector>
namespace Slic3r { namespace GUI {
struct AppConfig { std::string get(const std::string&) const; void set(const std::string&, const std::string&); };
struct Preset { enum Type { TYPE_PRINT = 0, TYPE_FILAMENT, TYPE_PRINTER, TYPE_PLATE, TYPE_MODEL, TYPE_COUNT }; DynamicPrintConfig config; std::string type; PrinterTechnology tech = ptFFF; PrinterTechnology printer_technology() const { return tech; } std::string get_printer_type(void* b) const; static std::string plugin_overrides_key(Type) { return ""; } static double convert_pellet_flow_to_filament_diameter(double pellet_flow_coefficient); static double convert_filament_diameter_to_pellet_flow(double filament_diameter); };
struct ConfigOptionsGroup;
struct SidebarStub {
    void show_SEMM_buttons() {}
    void auto_calc_flushing_volumes(int, int=-1) {}
    void add_custom_filament(int) {}
    void delete_filament(int) {}
    ConfigOptionsGroup* og_freq_chng_params(bool) { return nullptr; }
    void update_presets(Preset::Type) {}
    void enable_purge_mode_btn(bool) {}
    void enable_nozzle_count_edit(bool) {}
    void reset_fila_switch() {}
};
struct PluginOverride {};
using Sidebar = PlaterSidebar;
inline int support_combo_value_for_config(const DynamicPrintConfig&, bool) { return 0; }
inline int pad_combo_value_for_config(const DynamicPrintConfig&) { return 0; }
struct TabStub { void update() {} };
struct PresetCollection {
    Preset edited;
    Preset selected;
    Preset& get_edited_preset() { return edited; }
    const Preset& get_edited_preset() const { return edited; }
    const Preset& get_selected_preset() const { return selected; }
    const Preset* get_preset_base(const Preset& p) const { return &p; }
};
struct FilamentPreset { Preset* p=nullptr; };
struct FilamentCollection { std::vector<std::string> presets; Preset* find_preset(const std::string&); };
struct PresetBundle {
 PresetCollection printers;
 PresetCollection prints;
 DynamicPrintConfig project_config;
 std::vector<std::string> filament_presets;
 FilamentCollection filaments;
 bool bbl_vendor=false;
 bool is_bbl_vendor() const { return bbl_vendor; }
 bool is_mixed_filament(int) const;
 int get_printer_extruder_count() const {
   const auto* nd = printers.get_edited_preset().config.option<ConfigOptionFloats>("nozzle_diameter");
   if (!nd || nd->values.empty()) return 1;
   return (int)nd->values.size();
 }
 size_t num_physical_filaments() const { return filament_presets.size(); }
 DynamicPrintConfig full_config() const { return printers.get_edited_preset().config; }
 void on_extruders_count_changed(size_t count) { printers.get_edited_preset().config.set_num_extruders((unsigned int)count); }
 void update_multi_material_filament_presets() {}
 void update_compatible(int) {}
};
struct ModelObjectStub { struct Profile { std::vector<double> v; const std::vector<double>& get() const {return v;} } layer_height_profile; };
struct Model { std::vector<ModelObjectStub> stubs; std::vector<ModelObjectStub*> objects; };
struct MainframeStub { void on_config_changed(DynamicPrintConfig*) {} };
struct App {
 PresetBundle* preset_bundle=nullptr;
 int unused=0;
 MainframeStub mainframe_obj;
 MainframeStub* mainframe=&mainframe_obj;
 AppConfig* app_config=nullptr;
 Plater* plater_ptr=nullptr;
 std::string printer_type;
 bool config_flag_support_wrapping=true;
 std::vector<bool> mixed;
 std::vector<std::string> model_materials;
 Plater* plater(){return plater_ptr;}
 Plater* plater() const {return plater_ptr;}
 Model& model(){return model_obj;}
 Model model_obj;
 SidebarStub sidebar_obj;
 TabStub tab_stub;
 SidebarStub& sidebar(){return sidebar_obj;}
 TabStub* get_tab(Preset::Type){return &tab_stub;}
};
App& wxGetApp();
bool is_support_filament(int extruder_id, bool strict_check = true);
bool is_soluble_filament(int extruder_id);
bool has_filaments(const std::vector<std::string>& model_filaments);
}}
namespace Slic3r { using Preset = GUI::Preset; }
