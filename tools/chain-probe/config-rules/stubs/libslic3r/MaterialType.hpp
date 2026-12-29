#pragma once
#include <string>
#include <vector>
namespace Slic3r {
struct MaterialType {
 static bool get_temperature_range(const std::string&, int&, int&);
 static bool get_chamber_temperature_range(const std::string&, int&, int&);
};
}
