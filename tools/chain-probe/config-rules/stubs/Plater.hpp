#pragma once
#include "libslic3r/Config.hpp"
namespace Slic3r { namespace GUI { struct PlaterSidebar { void auto_calc_flushing_volumes(int, int=-1) {} }; struct Plater { const DynamicPrintConfig* cfg=nullptr; PlaterSidebar sidebar_obj; const DynamicPrintConfig* config() const { return cfg; } PlaterSidebar& sidebar() { return sidebar_obj; } void update(){} }; }}
