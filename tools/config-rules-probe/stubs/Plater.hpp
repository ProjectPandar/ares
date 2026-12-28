#pragma once
#include "libslic3r/Config.hpp"
namespace Slic3r { namespace GUI { struct Plater { const DynamicPrintConfig* cfg=nullptr; const DynamicPrintConfig* config() const { return cfg; } void update(){} }; }}
