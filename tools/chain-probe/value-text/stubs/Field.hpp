#pragma once
#include "wx/string.h"
#include "wx/numformatter.h"
#include "libslic3r/Point.hpp"
#include <vector>
namespace Slic3r { namespace GUI {
wxString double_to_string(double const value, const int max_precision = 4);
wxString get_thumbnails_string(const std::vector<Vec2d>& values);
}}
