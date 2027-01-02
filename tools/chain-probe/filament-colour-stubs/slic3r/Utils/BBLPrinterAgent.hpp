#pragma once
#include <string>
namespace Slic3r {
class BBLPrinterAgent {
public:
    static std::string bambu_filament_id(const std::string &orca_filament_id);
};
}
