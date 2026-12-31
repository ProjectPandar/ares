#pragma once
#include "libslic3r/Config.hpp"
#include "libslic3r/PrintConfig.hpp"
#include "Plater.hpp"
#include "DeviceCore/DevConfigUtil.h"
#include <string>
#include <vector>
namespace Slic3r { namespace GUI {
struct AppConfig { std::string get(const std::string&) const; void set(const std::string&, const std::string&); };
struct Preset { DynamicPrintConfig config; std::string type; std::string get_printer_type(void* b) const; };
struct PresetCollection { Preset edited; Preset selected; Preset& get_edited_preset(){return edited;} const Preset& get_edited_preset() const {return edited;} const Preset& get_selected_preset() const {return selected;} };
struct FilamentPreset { Preset* p=nullptr; };
struct FilamentCollection { std::vector<std::string> presets; Preset* find_preset(const std::string&); };
struct PresetBundle {
 PresetCollection printers;
 std::vector<std::string> filament_presets;
 FilamentCollection filaments;
 bool is_mixed_filament(int) const;
};
struct ModelObjectStub { struct Profile { std::vector<double> v; const std::vector<double>& get() const {return v;} } layer_height_profile; };
struct Model { std::vector<ModelObjectStub> stubs; std::vector<ModelObjectStub*> objects; };
struct App {
 PresetBundle* preset_bundle=nullptr;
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
};
App& wxGetApp();
bool is_support_filament(int extruder_id, bool strict_check = true);
bool is_soluble_filament(int extruder_id);
bool has_filaments(const std::vector<std::string>& model_filaments);
}}
namespace Slic3r { using Preset = GUI::Preset; }
