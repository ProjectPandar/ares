#ifndef ARES_PRESET_SELECT_COLOUR_WITNESS_HPP
#define ARES_PRESET_SELECT_COLOUR_WITNESS_HPP

#include "PresetSelectAmsProbe.hpp"
#include <string>
#include <wx/colour.h>

namespace Slic3r::PresetSelectProbe {
// Plater.cpp:6120 spells a tray colour as into_u8(wxColour("#" + tray.color)
// .GetAsString(wxC2S_HTML_SYNTAX)) while the GUI builds the tray map this action receives
// already built. Installing the call here answers with the build's own wx and keeps wx out of
// the AMS header, which libslic3r also compiles.
inline const bool colour_spelling_installed = [] {
    colour_spelling = [](const std::string &colour) {
        return std::string(wxColour("#" + colour).GetAsString(wxC2S_HTML_SYNTAX).ToUTF8());
    };
    return true;
}();
} // namespace Slic3r::PresetSelectProbe
#endif
