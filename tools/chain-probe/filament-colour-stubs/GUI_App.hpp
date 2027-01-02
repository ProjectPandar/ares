#pragma once
#include <wx/string.h>
namespace Slic3r::GUI {
struct ProbeAppConfig {
    wxString language;
    wxString get(const std::string &key) const {
        return key == "language" ? language : wxString();
    }
};
struct ProbeApp {
    ProbeAppConfig config;
    ProbeAppConfig *app_config = &config;
};
ProbeApp &wxGetApp();
}
