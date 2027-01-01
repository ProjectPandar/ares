#pragma once
#include "libslic3r/Config.hpp"
namespace Slic3r { namespace GUI { struct wxColour {};
struct Sidebar {
 void show_SEMM_buttons() {}
 void auto_calc_flushing_volumes(int, int=-1) {}
 void add_custom_filament(wxColour, const std::string& = std::string(), bool = false) {}
 void delete_filament(size_t = size_t(-1), int = -1) {}
};
struct PlaterSidebar : Sidebar {};
struct Plater { const DynamicPrintConfig* cfg=nullptr; PlaterSidebar sidebar_obj; const DynamicPrintConfig* config() const { return cfg; } PlaterSidebar& sidebar() { return sidebar_obj; } void update(){} static wxColour get_next_color_for_filament(); }; } }
