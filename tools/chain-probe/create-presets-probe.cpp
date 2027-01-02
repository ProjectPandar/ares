// Upstream CreatePresetsDialog/Preset.cpp oracle. Creates list and id rules
// are cut unchanged by name from the pinned CreatePresetsDialog.cpp; only
// window classes and get_curr_time are stand-ins.
#include "libslic3r/AppConfig.hpp"
#include "libslic3r/Config.hpp"
#include "libslic3r/Preset.hpp"
#include "libslic3r/PresetBundle.hpp"
#include "libslic3r/PrintConfig.hpp"
#include "libslic3r/Semver.hpp"
#include "libslic3r/Utils.hpp"
#include <nlohmann/json.hpp>
#include <openssl/evp.h>
#include <openssl/md5.h>
#include <algorithm>
#include <cassert>
#include <cmath>
#include <filesystem>
#include <fstream>
#include <iostream>
#include <map>
#include <memory>
#include <set>
#include <string>
#include <unordered_map>
#include <unordered_set>
#include <vector>
#include <unistd.h>

using namespace Slic3r;
using Json = nlohmann::json;
using json = nlohmann::json;
#ifdef BOOST_LOG_TRIVIAL
#undef BOOST_LOG_TRIVIAL
#endif
#define BOOST_LOG_TRIVIAL(level) if (false) std::cerr
#define _L(x) wxString(x)
#define FromDIP(x) (x)
static const int wxEXPAND = 0, wxALL = 0, wxTOP = 0, wxLEFT = 0, wxRIGHT = 0;
using wxString = std::string;
static std::string into_u8(const wxString &s) { return s; }
static wxString from_u8(const std::string &s) { return s; }
struct wxArrayString {
    std::vector<wxString> v;
    void Add(const wxString &s) { v.push_back(s); }
    wxString back() const { return v.back(); }
};
struct wxBoxSizer;
class wxWindow {
public:
    void Freeze() {}
    void Thaw() {}
    void SetSizerAndFit(wxBoxSizer *) {}
};
class wxPanel : public wxWindow {};
class wxScrolledWindow : public wxWindow {};
struct wxColour {};
static wxColour wxBLACK_storage;
static wxColour *wxBLACK = &wxBLACK_storage;
struct wxBoxSizer {
    explicit wxBoxSizer(int = 0) {}
    template <class... A> void Add(A &&...) {}
};
struct wxGridSizer {
    template <class... A> void Add(A &&...) {}
    void Clear(bool) {}
};
struct wxCommandEvent { void Skip() {} };
class ComboBox {
public:
    std::string label;
    std::string selection;
    wxString GetLabel() { return wxString(label); }
    wxString GetStringSelection() { return wxString(selection); }
    void SetLabel(const wxString &s) { label = s; }
    void Set(const wxArrayString &) {}
    template <class... A> void SetLabelColor(A &&...) {}
    template <class... A> void SetBackgroundColor(A &&...) {}
    template <class... A> void SetBorderColor(A &&...) {}
    template <class F> void Bind(int, F &&) {}
};
class CheckBox {};
class ProbeApp {
public:
    AppConfig storage;
    AppConfig *app_config = &storage;
    PresetBundle *preset_bundle = nullptr;
};
static ProbeApp &wxGetApp() { static ProbeApp app; return app; }
static std::string g_time;
static std::string get_curr_time(const char * = nullptr) { return g_time; }
static std::vector<Json> g_combo_rows;
static std::vector<Json> g_by_rows;
static wxBoxSizer *create_checkbox(wxWindow *, std::string &printer, Preset *preset,
    std::unordered_map<CheckBox *, std::pair<std::string, Preset *>> &) {
    g_combo_rows.push_back(Json{{"printer", printer}, {"preset", preset->name}});
    return nullptr;
}
static wxBoxSizer *create_select_filament_preset_checkbox(wxWindow *, std::string &printer,
    std::vector<Preset *> presets,
    std::unordered_map<CheckBox *, std::pair<std::string, Preset *>> &) {
    Json names = Json::array();
    for (Preset *preset : presets) names.push_back(preset->name);
    g_by_rows.push_back(Json{{"printer", printer}, {"presets", names}});
    return nullptr;
}
class CreateFilamentPresetDialog {
public:
    std::unordered_map<CheckBox *, std::pair<std::string, Preset *>> m_filament_preset;
    std::unordered_map<CheckBox *, std::pair<std::string, Preset *>> m_machint_filament_preset;
    std::unordered_map<std::string, std::vector<Preset *>> m_filament_choice_map;
    std::unordered_map<wxString, std::string> m_public_name_to_filament_id_map;
    std::unordered_map<std::string, Preset *> m_all_presets_map;
    std::unordered_set<std::string> m_system_filament_types_set;
    std::set<std::string> m_visible_printers;
    ComboBox *m_filament_type_combobox = new ComboBox;
    ComboBox *m_filament_preset_combobox = new ComboBox;
    wxGridSizer *m_filament_presets_sizer = new wxGridSizer;
    wxPanel *m_filament_preset_panel = new wxPanel;
    wxScrolledWindow *m_scrolled_preset_panel = new wxScrolledWindow;
    wxBoxSizer *m_scrolled_sizer = new wxBoxSizer;
    void combo_refresh();
    void update_dialog_size() {}
    wxArrayString get_filament_preset_choices();
    void get_filament_presets_by_machine();
    void get_all_filament_presets();
    void get_all_visible_printer_name();
    void clear_filament_preset_map();
    template <typename T> void sort_printer_by_nozzle(std::vector<std::pair<std::string, T>> &);
};
namespace Slic3r {
#include "CreatePresetHelpers.inc"
}
using namespace Slic3r;
#include "OriginalChoices.inc"
#include "CustomFilaments.inc"
namespace page2probe {
static bool is_decimal_separator_point() { return true; }
class CreatePrinterPresetDialog {
public:
    std::unordered_map<std::string, std::shared_ptr<Preset>> m_printer_name_to_preset;
    ComboBox *m_select_printer = new ComboBox;
    wxArrayString printer_preset_sort_with_nozzle_diameter(const VendorProfile &vendor_profile, float nozzle_diameter);
};
#include "PrinterPage2.inc"
}

static DynamicPrintConfig load_config(const Json &object) {
    static int serial = 0;
    std::filesystem::path path = std::filesystem::temp_directory_path() /
        ("create-presets-config-" + std::to_string(++serial) + ".json");
    std::ofstream out(path, std::ios::binary);
    out << object.dump();
    out.close();
    DynamicPrintConfig config;
    std::map<std::string, std::string> key_values;
    std::string reason;
    config.load_from_json(path.string(), ForwardCompatibilitySubstitutionRule::Enable, key_values, reason);
    if (!reason.empty()) throw std::runtime_error("config load failed: " + reason);
    return config;
}

static void generate_process_presets_data(std::vector<Preset const *> presets, float nozzle_dia) {
#include "CreateProcess.inc"
}

struct ProbeFilaments final : PresetCollection {
    using PresetCollection::PresetCollection;
    ~ProbeFilaments() = default;
    void refresh() { update_map_alias_to_profile_name(); }
};
static Json probe_clone(const Json &input) {
    char tmpl[] = "/tmp/create-presets-clone-XXXXXX";
    char *dir = mkdtemp(tmpl);
    if (!dir) throw std::runtime_error("mkdtemp failed");
    std::string root(dir);
    std::filesystem::create_directories(root + "/filament");
    auto collection = std::make_unique<ProbeFilaments>(Preset::TYPE_FILAMENT, Preset::filament_options(),
        static_cast<const PrintRegionConfig &>(FullPrintConfig::defaults()), "Default Filament");
    int serial = 0;
    for (const Json &item : input.at("presets")) {
        std::string name = item.at("name").get<std::string>();
        std::string path = root + "/filament/" + std::to_string(++serial) + ".json";
        std::ofstream out(path, std::ios::binary);
        out << item.at("config").dump();
        out.close();
        DynamicPrintConfig config;
        std::map<std::string, std::string> kv;
        std::string reason;
        config.load_from_json(path, ForwardCompatibilitySubstitutionRule::Enable, kv, reason);
        if (!reason.empty()) throw std::runtime_error("config load failed: " + reason);
        Preset &p = collection->load_preset(path, name, std::move(config), false, Semver());
        p.is_system = item.value("system", false);
        p.is_visible = true;
    }
    collection->refresh();
    Preset *source = collection->find_preset(input.at("source").get<std::string>(), false, true);
    if (!source) return Json{{"error", "source not found"}};
    DynamicPrintConfig dynamic;
    dynamic.set_key_value("filament_vendor", new ConfigOptionStrings({input.at("vendor").get<std::string>()}));
    dynamic.set_key_value("compatible_printers", new ConfigOptionStrings({input.at("printer").get<std::string>()}));
    dynamic.set_key_value("filament_type", new ConfigOptionStrings({input.at("filament_type").get<std::string>()}));
    std::vector<std::string> failures;
    bool ok = collection->clone_presets_for_filament(source, failures, input.at("name").get<std::string>(),
        input.at("filament_id").get<std::string>(), dynamic, input.at("printer").get<std::string>());
    if (!ok) return Json{{"failures", failures}};
    Preset *saved = collection->find_preset(input.at("name").get<std::string>() + " @" + input.at("printer").get<std::string>(), false, true);
    if (!saved) return Json{{"error", "saved not found"}};
    std::ifstream in(saved->file, std::ios::binary);
    std::string text((std::istreambuf_iterator<char>(in)), std::istreambuf_iterator<char>());
    return Json{{"document", Json::parse(text)}};
}

static Json probe_suite(const Json &input) {
    const std::string root = input.at("data_dir").get<std::string>();
    const std::string res = input.at("resources_dir").get<std::string>();
    g_time = input.value("time", "");
    set_data_dir(root);
    set_resources_dir(res);
    wxGetApp().storage.set("preset_folder", input.value("user_dir", ""));
    PresetBundle bundle;
    bundle.load_presets(wxGetApp().storage, ForwardCompatibilitySubstitutionRule::EnableSilent);
    wxGetApp().preset_bundle = &bundle;
    for (auto it = bundle.printers.begin(); it != bundle.printers.end(); ++it) it->is_visible = true;
    for (auto it = bundle.filaments.begin(); it != bundle.filaments.end(); ++it) it->is_visible = true;
    auto dialog = std::make_unique<CreateFilamentPresetDialog>();
    dialog->get_all_filament_presets();
    dialog->get_all_visible_printer_name();
    Json choices_out = Json::object();
    for (const Json &kind : input.at("types")) {
        std::string type = kind.get<std::string>();
        dialog->clear_filament_preset_map();
        dialog->m_filament_type_combobox->label = type;
        wxArrayString choices = dialog->get_filament_preset_choices();
        Json labels = Json::array();
        for (const auto &c : choices.v) labels.push_back(std::string(c));
        Json map = Json::array();
        std::vector<std::string> sorted_labels;
        for (const auto &entry : dialog->m_public_name_to_filament_id_map) {
            map.push_back(Json{{"label", std::string(entry.first)}, {"id", entry.second}});
            sorted_labels.push_back(entry.first);
        }
        std::sort(sorted_labels.begin(), sorted_labels.end());
        Json base_rows = Json::object();
        for (const std::string &label : sorted_labels) {
            dialog->m_filament_preset_combobox->selection = label;
            dialog->m_filament_preset.clear();
            g_combo_rows.clear();
            dialog->combo_refresh();
            base_rows[label] = g_combo_rows;
        }
        dialog->clear_filament_preset_map();
        dialog->m_filament_type_combobox->label = type;
        dialog->m_machint_filament_preset.clear();
        g_by_rows.clear();
        dialog->get_filament_presets_by_machine();
        choices_out[type] = Json{{"choices", labels}, {"map", map}, {"base_rows", base_rows}, {"by_printer", g_by_rows}};
    }
    PresetBundle temp;
    load_filament_id_sources(temp);
    Json ids = Json::array();
    for (const Json &n : input.at("names"))
        ids.push_back(get_filament_id(n.get<std::string>(), temp));
    return Json{{"choices", choices_out}, {"ids", ids}};
}

static Json probe_bundle_clone(const Json &input) {
    const std::string root = input.at("data_dir").get<std::string>();
    set_data_dir(root);
    set_resources_dir(input.at("resources_dir").get<std::string>());
    wxGetApp().storage.set("preset_folder", input.value("user_dir", "default"));
    PresetBundle bundle;
    bundle.load_presets(wxGetApp().storage, ForwardCompatibilitySubstitutionRule::EnableSilent);
    const std::string source_name = input.at("source").get<std::string>();
    Preset *source = bundle.filaments.find_preset(source_name, false, true);
    if (!source) return Json{{"error", "source not found"}};
    DynamicPrintConfig dynamic;
    dynamic.set_key_value("filament_vendor", new ConfigOptionStrings({input.at("vendor").get<std::string>()}));
    dynamic.set_key_value("compatible_printers", new ConfigOptionStrings({input.at("printer").get<std::string>()}));
    dynamic.set_key_value("filament_type", new ConfigOptionStrings({input.at("filament_type").get<std::string>()}));
    std::vector<std::string> failures;
    const std::string name = input.at("name").get<std::string>();
    const std::string printer = input.at("printer").get<std::string>();
    bool ok = bundle.filaments.clone_presets_for_filament(source, failures, name,
        input.at("filament_id").get<std::string>(), dynamic, printer, input.value("force", false));
    if (!ok) return Json{{"failures", failures}};
    Preset *saved = bundle.filaments.find_preset(name + " @" + printer, false, true);
    if (!saved) return Json{{"error", "saved not found"}};
    std::ifstream in(saved->file, std::ios::binary);
    std::string text((std::istreambuf_iterator<char>(in)), std::istreambuf_iterator<char>());
    return Json{{"text", text}, {"document", Json::parse(text)}};
}

static Json probe_custom_filaments(const Json &input) {
    set_data_dir(input.at("data_dir").get<std::string>());
    set_resources_dir(input.at("resources_dir").get<std::string>());
    wxGetApp().storage.set("preset_folder", input.value("user_dir", "default"));
    PresetBundle bundle;
    bundle.load_presets(wxGetApp().storage, ForwardCompatibilitySubstitutionRule::EnableSilent);
    wxGetApp().preset_bundle = &bundle;
    return Json::parse(update_custom_filaments());
}

static Json probe_printer_page2(const Json &input) {
    set_data_dir(input.at("data_dir").get<std::string>());
    set_resources_dir(input.at("resources_dir").get<std::string>());
    wxGetApp().storage.set("preset_folder", input.value("user_dir", "default"));
    PresetBundle models_bundle;
    models_bundle.load_system_models_from_json(ForwardCompatibilitySubstitutionRule::EnableSystemSilent);
    VendorProfile profile;
    bool found = false;
    const std::string vendor_id = input.at("vendor").get<std::string>();
    for (const auto &entry : models_bundle.vendors) {
        if (entry.second.id == vendor_id) { profile = entry.second; found = true; break; }
    }
    if (!found) return Json{{"error", "vendor not found"}};
    PresetBundle bundle;
    bundle.load_presets(wxGetApp().storage, ForwardCompatibilitySubstitutionRule::EnableSilent);
    bundle.load_installed_printers(wxGetApp().storage);
    for (auto it = bundle.printers.begin(); it != bundle.printers.end(); ++it) it->is_visible = true;
    wxGetApp().preset_bundle = &bundle;
    auto dialog = std::make_unique<page2probe::CreatePrinterPresetDialog>();
    for (auto it = bundle.printers.begin(); it != bundle.printers.end(); ++it) {
        const Preset &preset = *it;
        if (!preset.is_visible) continue;
        if (!(preset.is_system || preset.is_default || preset.inherits().empty())) continue;
        auto *model = dynamic_cast<const ConfigOptionString *>(const_cast<Preset &>(preset).config.option("printer_model", false));
        if (!model) continue;
        if (dialog->m_printer_name_to_preset.find(model->value) == dialog->m_printer_name_to_preset.end())
            dialog->m_printer_name_to_preset[model->value] = std::make_shared<Preset>(preset);
    }
    dialog->m_select_printer->selection = input.value("selected_printer", "");
    wxArrayString labels = dialog->printer_preset_sort_with_nozzle_diameter(profile, input.at("nozzle").get<float>());
    Json list = Json::array();
    for (const auto &label : labels.v) list.push_back(std::string(label));
    return Json{{"models", list}};
}

int main(int argc, char **argv) {
    if (argc < 2) return 2;
    Json input = Json::parse(std::ifstream(argv[1]));
    Json output;
    try {
        std::string command = input.at("command").get<std::string>();
        if (command == "helpers") {
            std::string vendor = input.value("vendor", "");
            std::string serial = input.value("serial", "");
            std::string type = input.value("type", "PLA");
            std::string vendor2 = vendor, serial2 = serial;
            std::string tv = remove_special_key(vendor2), ts = remove_special_key(serial2);
            std::string ty = type == "PLA-AERO" ? "PLA Aero" : type;
            std::string name = tv + " " + ty + " " + ts;
            std::string preset_at = name + " @Acme M 0.4 nozzle";
            output = {{"vendor", tv}, {"serial", ts}, {"digits", str_is_all_digit(tv)}, {"name", name},
                {"md5", calculate_md5(name)}, {"filament_name", get_filament_name(preset_at)},
                {"machine_name", get_machine_name(preset_at)}, {"vendor_name", get_vendor_name(name)},
                {"nozzle", get_printer_nozzle_diameter("Acme M 0.6 nozzle")}};
        } else if (command == "suite") output = probe_suite(input);
        else if (command == "clone") output = probe_clone(input);
        else if (command == "bundle-clone") output = probe_bundle_clone(input);
        else if (command == "custom-filaments") output = probe_custom_filaments(input);
        else if (command == "printer-page2") output = probe_printer_page2(input);
        else if (command == "process") {
            std::vector<Preset> owned;
            std::vector<Preset const *> presets;
            for (const Json &item : input.at("presets")) {
                Preset preset(Preset::TYPE_PRINT, item.at("name").get<std::string>(), false);
                preset.config = load_config(item.at("config"));
                owned.push_back(std::move(preset));
            }
            for (const Preset &preset : owned) presets.push_back(&preset);
            generate_process_presets_data(presets, input.at("nozzle").get<float>());
            Json result = Json::array();
            for (const Preset *preset : presets) {
                Json keys = Json::object();
                for (const std::string &key : {"layer_height", "initial_layer_print_height", "line_width",
                        "initial_layer_line_width", "outer_wall_line_width", "inner_wall_line_width",
                        "top_surface_line_width", "sparse_infill_line_width", "internal_solid_infill_line_width",
                        "support_line_width", "wall_loops", "top_shell_layers", "bottom_shell_layers"})
                    keys[key] = preset->config.option(key)->serialize();
                result.push_back(keys);
            }
            output = result;
        } else output = Json{{"error", "unknown command"}};
    } catch (const std::exception &e) {
        output = Json{{"error", e.what()}};
    }
    std::cout << output.dump() << '\n';
    return 0;
}
