#include "ConfigManipulation.hpp"
#include "GUI_App.hpp"
#include "I18N.hpp"
#include "MsgDialog.hpp"
#include "libslic3r/PrintConfig.hpp"
#include <nlohmann/json.hpp>
#include <boost/algorithm/string/erase.hpp>
#include <algorithm>
#include <cmath>
#include <iostream>
#include <map>
#include <memory>
#include <vector>
#include <string>
using json = nlohmann::json;
static json events = json::array();
struct CallRecord { std::string key, call, reason, label; bool enabled; int index; bool checked=false; bool has_checked=false; };
static std::vector<CallRecord> call_records;
std::vector<DialogRecord> g_dialogs;
std::vector<int> g_answers;
std::vector<bool> g_checkboxes;
static void record_config_change();
static bool g_printer_imex_gantry = false;

static std::string button_kind_stub(int style) {
    bool ok = style & wxOK, yes = style & wxYES, no = style & wxNO;
    if (yes || no) return "yesno";
    if (ok) return "ok";
    return "none";
}
static std::string answer_name(int a) {
    if (a == wxID_YES) return "yes";
    if (a == wxID_NO) return "no";
    if (a == wxID_OK) return "ok";
    if (a == wxID_CANCEL) return "cancel";
    return "other_" + std::to_string(a);
}
void record_dialog(const DialogRecord& r) {
    events.push_back({{"kind", "dialog"}, {"text", r.text}, {"title", r.title},
                      {"style", r.style}, {"buttons", button_kind_stub(r.style)},
                      {"answer", answer_name(r.answer)}, {"ok_label", r.okay_label},
                      {"yes_label", r.yes_label}, {"no_label", r.no_label},
                      {"dsa", r.dsa}, {"checkbox", r.checkbox}});
}
namespace Slic3r { namespace GUI {
struct AppConfigImpl : AppConfig { std::map<std::string, std::string> vals; };
static App g_app;
static AppConfigImpl g_app_config;
static PresetBundle g_bundle;
static Plater g_plater;
static std::map<std::string, Preset*> g_filaments;
static std::vector<Preset*> g_owned_filaments;
static std::map<std::string, std::string> g_app_config_before;
App& wxGetApp() { return g_app; }
std::string AppConfig::get(const std::string& k) const {
    auto* p = (AppConfigImpl*)this;
    auto it = p->vals.find(k);
    return it == p->vals.end() ? std::string() : it->second;
}
void AppConfig::set(const std::string& k, const std::string& v) {
    ((AppConfigImpl*)this)->vals[k] = v;
    events.push_back({{"kind", "app_config"}, {"key", k}, {"value", v}});
}
bool DevPrinterConfigUtil::support_wrapping_detection(const std::string&) { return g_app.config_flag_support_wrapping; }
std::string Preset::get_printer_type(void*) const { return g_app.printer_type; }
bool PresetBundle::is_mixed_filament(int i) const { return i >= 0 && i < (int)g_app.mixed.size() && g_app.mixed[i]; }
Preset* FilamentCollection::find_preset(const std::string& n) {
    auto it = g_filaments.find(n);
    return it == g_filaments.end() ? nullptr : it->second;
}
bool is_soluble_filament(int extruder_id) {
    auto& filament_presets = g_bundle.filament_presets;
    if (extruder_id < 0 || (size_t)extruder_id >= filament_presets.size()) return false;
    Preset* filament = g_filaments.find(filament_presets[(size_t)extruder_id]) == g_filaments.end()
                           ? nullptr : g_filaments[filament_presets[(size_t)extruder_id]];
    if (!filament) return false;
    auto* opt = dynamic_cast<ConfigOptionBools*>(filament->config.option("filament_soluble"));
    if (!opt || opt->values.empty()) return false;
    return opt->get_at(0);
}
bool has_filaments(const std::vector<std::string>& model_filaments) {
    for (const auto& name : g_app.model_materials)
        for (const auto& target : model_filaments)
            if (name == target) return true;
    return false;
}
bool is_support_filament(int extruder_id, bool strict_check) {
    auto& filament_presets = g_bundle.filament_presets;
    if (extruder_id < 0 || (size_t)extruder_id >= filament_presets.size()) return false;
    auto it = g_filaments.find(filament_presets[(size_t)extruder_id]);
    if (it == g_filaments.end() || !it->second) return false;
    Preset* filament = it->second;
    auto* type_opt = filament->config.option<ConfigOptionStrings>("filament_type");
    std::string filament_type = type_opt && !type_opt->values.empty() ? type_opt->values[0] : "";
    auto* support_opt = dynamic_cast<ConfigOptionBools*>(filament->config.option("filament_is_support"));
    if (!strict_check && (filament_type == "PETG" || filament_type == "PLA")) {
        std::vector<std::string> model_filaments;
        if (filament_type == "PETG")
            model_filaments.emplace_back("PLA");
        else
            model_filaments = {"PETG", "TPU", "TPU-AMS"};
        if (has_filaments(model_filaments)) return true;
    }
    if (!support_opt || support_opt->values.empty()) return false;
    return support_opt->get_at(0);
}
}}

using namespace Slic3r;
using namespace Slic3r::GUI;

extern "C" void* scalable_malloc(size_t n) { return std::malloc(n); }
extern "C" void scalable_free(void* p) { std::free(p); }
double SCALING_FACTOR = 0.000001;
namespace Slic3r {
int imex_cfg_int(const ConfigBase& cfg, const std::string& key) {
    const auto* opt = dynamic_cast<const ConfigOptionInt*>(cfg.option(key));
    return opt ? opt->value : 1;
}
template <typename T> T imex_cfg_enum(const ConfigBase& cfg, const std::string& key) {
    if (const auto* opt = dynamic_cast<const ConfigOptionEnum<T>*>(cfg.option(key)))
        return opt->value;
    const auto* opt = dynamic_cast<const ConfigOptionEnumsGeneric*>(cfg.option(key));
    return static_cast<T>(opt ? opt->getInt() : 0);
}
struct BeltTransformPipeline {
    struct PhysicalTilt { double tilt_x_deg = 0.; double tilt_y_deg = 0.; };
    static PhysicalTilt physical_tilt(BeltRotationAxis axis, double angle_deg) {
        PhysicalTilt t;
        const double mag = std::abs(angle_deg);
        if (axis == BeltRotationAxis::X) t.tilt_x_deg = mag;
        else if (axis == BeltRotationAxis::Y) t.tilt_y_deg = mag;
        return t;
    }
};
}

namespace Slic3r { namespace GUI {

void change_opt_value(DynamicPrintConfig& config, const t_config_option_key& opt_key, const boost::any& value, int opt_index) {
    auto* opt = config.option<ConfigOptionPercents>(opt_key);
    if (opt != nullptr) {
        auto vec_new = std::make_unique<ConfigOptionPercent>(boost::any_cast<double>(value));
        opt->set_at(vec_new.get(), opt_index, opt_index);
    }
}

struct wxArrayString { void Add(const wxString&) {} };
struct Field {
    std::string key;
    DynamicPrintConfig* config = nullptr;
    virtual ~Field() = default;
    void toggle(bool enabled);
    void update_na_value(const boost::any&) {}
    void set_value(const boost::any&, bool) {}
    void set_value(const wxString& value, bool) {
        if (config != nullptr)
            try { config->set_deserialize_strict(key, value.s); } catch (...) {}
    }
    void set_na_value() {}
    void set_last_meaningful_value() {}
    void propagate_value() {}
};

struct ConfigOptionsGroup {
    wxString title;
    std::map<std::string, Field*> fields;
    Field* get_fieldc(const std::string& key, int) {
        auto it = fields.find(key);
        return it == fields.end() ? nullptr : it->second;
    }
    boost::any get_config_value(const DynamicPrintConfig&, const std::string&, int) const { return boost::any(); }
};
using ConfigOptionsGroupShp = std::shared_ptr<ConfigOptionsGroup>;

struct Page {
    wxString title_;
    std::vector<ConfigOptionsGroupShp> m_optgroups;
    std::map<std::string, Field*> fields;
    wxString title() const { return title_; }
    Field* get_field(const std::string& key, int) {
        auto it = fields.find(key);
        return it == fields.end() ? nullptr : it->second;
    }
};

struct ComboBox { void Clear() {} void Append(const wxString&, int, void*) {} int GetCount() { return 1; } };
inline const int wxNullBitmap = 0;
struct wxWindowUpdateLocker { explicit wxWindowUpdateLocker(ComboBox*) {} };
struct Choice : Field {
    ComboBox combo;
    void set_values(const wxArrayString&) {}
    void set_value(int, bool) {}
    void set_value(const boost::any&, bool) {}
    ComboBox* getWindow() { return &combo; }
};

struct CheckBox {
    std::string key;
    bool enabled = false;
    void Enable(bool value) { enabled = value; }
    void SetValue(bool value);
};

void probe_registry_enabled(const std::string& key, bool enabled, const std::string& reason);

struct OptionStateRegistryStub {
    void set_enabled(const std::string& key, bool enabled, const wxString& reason) {
        probe_registry_enabled(key, enabled, reason.s);
    }
    void set_visible(const std::string&, bool, const wxString&) {}
    wxString description(const std::string&) const { return wxString(); }
    void clear() {}
};

void update_option_tooltip(Field*, const wxString&) {}

struct Tab {
    DynamicPrintConfig* m_config = nullptr;
    PresetBundle* m_preset_bundle = nullptr;
    ConfigOptionMode m_mode = comSimple;
    std::string opt_key;
    boost::any value;
    virtual ~Tab() = default;
    virtual void update() {}
    virtual void tab_value_change(const std::string& key, const boost::any& v) {
        opt_key = key;
        value = v;
        {
#include "filament_tab_diameter_span.inc"
        }
        {
#include "filament_tab_long_retractions_span.inc"
        }
        update();
    }
    void on_value_change(const std::string& key, const boost::any& v) {
        tab_value_change(key, v);
    }
};

struct TabFilamentRuleContext : Tab {
    struct ParentStub { void Layout() {} };
    struct VariantCombo { int selection = 0; int GetSelection() const { return selection; } };
    Page* m_active_page = nullptr;
    ConfigManipulation& m_config_manipulation;
    std::map<std::string, CheckBox*> m_overrides_options;
    OptionStateRegistryStub m_option_state_registry;
    bool m_postpone_update_ui = false;
    int m_update_cnt = 0;
    ParentStub parent_obj;
    ParentStub* m_parent = &parent_obj;
    VariantCombo combo_obj;
    VariantCombo* m_variant_combo = &combo_obj;

    explicit TabFilamentRuleContext(ConfigManipulation& cm) : m_config_manipulation(cm) {}
    unsigned int selected_variant_index() const {
        return m_variant_combo ? std::max(0, m_variant_combo->GetSelection()) : 0;
    }
    void toggle_option(const std::string& key, bool enabled, int index, const wxString& reason) {
        call_records.push_back({key, "field", reason.s, {}, enabled, index});
    }
    void toggle_line(const std::string& key, bool enabled, int index, const wxString& reason) {
        call_records.push_back({key, "line", reason.s, {}, enabled, index});
    }
    void update_dirty() {}
    void update_tab_ui() {}
    void update_description_lines() {}
    void reload_config() {
        if (m_active_page)
            update_filament_overrides_page(&m_preset_bundle->printers.get_edited_preset().config);
    }
    void update_filament_overrides_page(const DynamicPrintConfig* printers_config) {
#include "filament_overrides_span.inc"
    }
    void toggle_options() {
#include "filament_toggle_span.inc"
    }
    void update() override {
#include "filament_update_span.inc"
    }
    void on_value_change(const std::string& opt_key, const boost::any& value) {
#include "filament_on_value_change_span.inc"
    }
};

struct TabPrinter : Tab {
    virtual void on_gcode_flavor_changed() {}
    virtual void update_input_shaper_menu(GCodeFlavor) {}
};

struct ConfigManipulationStub {
    bool applying = false;
    bool is_applying() const { return applying; }
    void apply(DynamicPrintConfig* config, const DynamicPrintConfig* next) {
        *config = *next;
        record_config_change();
    }
};

void show_error(Plater*, const wxString& message);
void show_error(Plater*, const wxString& message, bool has_code_excerpts);
std::vector<InputShaperType> input_shaper_types_for_flavor(GCodeFlavor flavor);

struct TabPrinterRuleContext : TabPrinter {
    struct ParentStub { void Layout() {} };
    struct IMEXModesCtrlStub { void set_applicable(bool) {} };
    Page page;
    Page* m_active_page = nullptr;
    PresetCollection* m_presets = nullptr;
    ConfigManipulationStub m_config_manipulation;
    OptionStateRegistryStub m_option_state_registry;
    Preset::Type m_type = Preset::TYPE_PRINTER;
    bool m_postpone_update_ui = false;
    int m_update_cnt = 0;
    ParentStub parent_obj;
    ParentStub* m_parent = &parent_obj;
    IMEXModesCtrlStub imex_obj;
    IMEXModesCtrlStub* m_imex_modes_ctrl = nullptr;
    size_t m_extruders_count = 1;
    int active_extruder = 0;
    int variant_index = 0;
    bool m_was_belt_printer = false;
    double m_belt_synced_tilt_x = 0.;
    double m_belt_synced_tilt_y = 0.;
    Choice shaper_choice;
    Choice imex_choice;
    Field bed_exclude_field;
    void toggle_option(const std::string& key, bool enabled, int index = -1, const wxString& reason = {}) {
        if (key == "bbl_calib_mark_logo" || key == "retract_length")
            return;
        call_records.push_back({key, "field", reason.s, {}, enabled, index});
    }
    void toggle_line(const std::string& key, bool enabled, int index = -1, const wxString& reason = {}) {
        if (key == "bbl_calib_mark_logo" || key == "retract_length")
            return;
        call_records.push_back({key, "line", reason.s, {}, enabled, index});
    }
    int get_current_active_extruder() { return active_extruder; }
    int extruder_variant_index(int) { return variant_index; }
    int extruder_page_data_index(const std::string&) const { return -1; }
    void update_dirty() {}
    void update_tab_ui() {}
    void reload_config() {}
    void load_config(const DynamicPrintConfig& next) {
        *m_config = next;
        record_config_change();
    }
    void on_presets_changed() {}
    void update_wiping_button_visibility() {}
    void update_all_extruder_variants(int) {}
    void* parent() { return nullptr; }
    Field* get_field(const std::string& key, Page** = nullptr) {
        if (key == "input_shaping_type") return &shaper_choice;
        if (key == "imex_tool_layout") return &imex_choice;
        if (key == "bed_exclude_area") return &bed_exclude_field;
        return nullptr;
    }
    void update() override {}
    void toggle_options() {
#include "printer_toggle_span.inc"
    }
    void update_input_shaper_menu(GCodeFlavor flavor) override {
#include "printer_update_input_shaper_span.inc"
    }
    void on_gcode_flavor_changed() override {
#include "printer_on_gcode_flavor_changed_span.inc"
    }
    void tab_value_change(const std::string& opt_key, const boost::any& value) override {
#include "printer_tab_change_span.inc"
    }
    void on_value_change(const std::string& opt_key, const boost::any& value) {
#include "printer_on_value_change_span.inc"
    }
    void update_fff_belt() {
#include "printer_update_fff_span.inc"
    }

};

std::vector<InputShaperType> input_shaper_types_for_flavor(GCodeFlavor flavor) {
#include "printer_input_shaper_types_span.inc"
}
void show_error(Plater*, const wxString& message, bool) {
    DialogRecord rec;
    rec.text = message.s;
    rec.style = wxOK | 0x10;
    rec.answer = wxID_OK;
    record_dialog(rec);
}
void show_error(Plater* parent, const wxString& message) { show_error(parent, message, false); }

wxColour Plater::get_next_color_for_filament() { return wxColour{}; }

double Preset::convert_pellet_flow_to_filament_diameter(double pellet_flow_coefficient) {
    return std::sqrt(4.0 / (3.14159265358979323846 * pellet_flow_coefficient));
}
double Preset::convert_filament_diameter_to_pellet_flow(double filament_diameter) {
    return 4.0 / (filament_diameter * filament_diameter * 3.14159265358979323846);
}
}}

static void probe_field_toggle(const std::string& key, bool enabled) {
    call_records.push_back({key, "field", {}, {}, enabled, -1});
}
static void probe_override(const std::string& key, bool enabled, bool checked) {
    call_records.push_back({key, "override", {}, {}, enabled, -1, checked, true});
}
namespace Slic3r { namespace GUI {
void Field::toggle(bool enabled) { probe_field_toggle(key, enabled); }
void CheckBox::SetValue(bool value) { probe_override(key, enabled, value); }
void probe_registry_enabled(const std::string& key, bool enabled, const std::string& reason) {
    if (enabled)
        return;
    for (auto it = call_records.rbegin(); it != call_records.rend(); ++it) {
        if (it->key == key && it->call == "field") {
            it->reason = reason;
            break;
        }
    }
}
}}

static std::string filament_page_title(const std::string& token) {
    if (token == "cooling") return "Cooling";
    if (token == "setting_overrides") return "Setting Overrides";
    if (token == "multimaterial") return "Multimaterial";
    return "Filament";
}

struct FilamentHarness {
    Page page;
    std::vector<ConfigOptionsGroupShp> groups;
    std::map<std::string, Field> fields;
    std::map<std::string, CheckBox> checks;
    void build(const std::string& title) {
        page.title_ = wxString(title);
        auto retraction = std::make_shared<ConfigOptionsGroup>();
        retraction->title = wxString("Retraction");
        auto toolchange = std::make_shared<ConfigOptionsGroup>();
        toolchange->title = wxString("Retraction when switching material");
        auto ironing = std::make_shared<ConfigOptionsGroup>();
        ironing->title = wxString("Ironing");
        const std::vector<std::string> retraction_keys = {
            "filament_retraction_length", "filament_z_hop", "filament_z_hop_types",
            "filament_retract_lift_above", "filament_retract_lift_below", "filament_retract_lift_enforce",
            "filament_retraction_speed", "filament_deretraction_speed", "filament_retract_restart_extra",
            "filament_retraction_minimum_travel", "filament_retract_when_changing_layer", "filament_wipe",
            "filament_wipe_distance", "filament_retract_before_wipe", "filament_retract_after_wipe",
            "filament_long_retractions_when_cut", "filament_retraction_distances_when_cut",
            "filament_retract_length_toolchange", "filament_retract_restart_extra_toolchange"};
        const std::vector<std::string> ironing_keys = {
            "filament_ironing_flow", "filament_ironing_spacing", "filament_ironing_inset", "filament_ironing_speed"};
        auto add = [&](ConfigOptionsGroupShp& group, const std::string& key) {
            auto& field = fields[key];
            field.key = key;
            group->fields[key] = &field;
            page.fields[key] = &field;
            auto& check = checks[key];
            check.key = key;
        };
        for (const auto& key : retraction_keys) add(retraction, key);
        add(toolchange, "filament_retract_length_toolchange");
        add(toolchange, "filament_retract_restart_extra_toolchange");
        for (const auto& key : ironing_keys) add(ironing, key);
        groups = {retraction, toolchange, ironing};
        page.m_optgroups = groups;
    }
};

static void run_filament_pre_checks(ConfigManipulation& cm, DynamicPrintConfig& cfg, const std::string& opt_key, int variant) {
    std::string base = opt_key.substr(0, opt_key.find('#'));
    if (base == "nozzle_temperature_range_low" || base == "nozzle_temperature_range_high")
        cm.check_nozzle_recommended_temperature_range(&cfg, (unsigned)variant);
    if (base == "adaptive_pressure_advance_model")
        cm.check_adaptive_pressure_advance_model(&cfg, (unsigned)variant);
    if (opt_key == "chamber_temperature") {
        cm.check_chamber_temperature(&cfg);
        cm.check_chamber_minimal_temperature(&cfg);
    } else if (opt_key == "chamber_minimal_temperature") {
        cm.check_chamber_minimal_temperature(&cfg);
    }
    if (base == "nozzle_temperature")
        cm.check_nozzle_temperature_range(&cfg, (unsigned)variant);
    else if (base == "nozzle_temperature_initial_layer")
        cm.check_nozzle_temperature_initial_layer_range(&cfg, (unsigned)variant);
}

static double json_number_or_percent(const json& v) {
    if (v.is_number()) return v.get<double>();
    if (v.is_string()) {
        std::string text = v.get<std::string>();
        if (text == "nil") return std::numeric_limits<double>::quiet_NaN();
        if (!text.empty() && text.back() == '%') text.pop_back();
        return std::stod(text);
    }
    return v.get<double>();
}

static boost::any filament_any_value(const DynamicPrintConfig& cfg, const std::string& opt_key, const json& in) {
    if (opt_key == "filament_long_retractions_when_cut") {
        bool active = false;
        if (in.contains("value")) {
            const json& v = in["value"];
            if (v.is_boolean()) active = v.get<bool>();
            else if (v.is_number()) active = v.get<double>() != 0.0;
            else if (v.is_string()) {
                const std::string text = v.get<std::string>();
                active = text == "1" || text == "true";
            }
        }
        return boost::any((unsigned char)(active ? 1 : 0));
    }
    if (opt_key.find("filament_retract_after_wipe") == 0 || opt_key.find("filament_retract_before_wipe") == 0)
        return boost::any(in.contains("value") ? json_number_or_percent(in["value"]) : 0.0);
    if (opt_key == "pellet_flow_coefficient" || opt_key == "filament_diameter")
        return boost::any(in.contains("value") ? json_number_or_percent(in["value"]) : 0.0);
    if (in.contains("value")) {
        if (in["value"].is_boolean()) return boost::any(in["value"].get<bool>());
        if (in["value"].is_number_integer()) return boost::any(in["value"].get<int>());
        if (in["value"].is_number()) return boost::any(in["value"].get<double>());
        return boost::any(in["value"].get<std::string>());
    }
    return boost::any(0);
}

static DynamicPrintConfig* g_current_cfg = nullptr;
static DynamicPrintConfig g_snapshot;
struct SequenceState {
    DynamicPrintConfig cfg;
    DynamicPrintConfig plate_cfg;
    std::unique_ptr<ConfigManipulation> cm;
    bool is_global = true;
    bool is_plate = false;
    std::string last_sparse_rotate;
};
static std::map<int, std::unique_ptr<SequenceState>> g_sequences;
static void snapshot_config(const DynamicPrintConfig& c) { g_snapshot = c; }
static json diff_map(const DynamicPrintConfig& before, const DynamicPrintConfig& after) {
    json out = json::object();
    for (const auto& k : after.diff(before)) {
        const ConfigOption* o = after.option(k);
        if (o) out[k] = o->serialize();
    }
    return out;
}
static void record_config_change() {
    if (!g_current_cfg) return;
    auto d = diff_map(g_snapshot, *g_current_cfg);
    if (!d.empty()) {
        events.push_back({{"kind", "config"}, {"changes", d}});
        snapshot_config(*g_current_cfg);
    }
}
static DynamicPrintConfig defaults_dynamic() {
    static const DynamicPrintConfig base = []() {
        DynamicPrintConfig config = DynamicPrintConfig::full_print_config();
        for (const auto& kv : print_config_def.options) {
            if (!config.has(kv.first))
                config.set_key_value(kv.first, kv.second.create_default_option());
        }
        return config;
    }();
    return base;
}

static std::string scalar_token(const json& v) {
    if (v.is_string()) return v.get<std::string>();
    if (v.is_boolean()) return v.get<bool>() ? "1" : "0";
    if (v.is_null()) return "nil";
    return v.dump();
}
static void apply_overrides(DynamicPrintConfig& c, const json& j) {
    if (!j.is_object()) return;
    for (auto it = j.begin(); it != j.end(); ++it) {
        if (it.value().is_array()) {
            std::string token;
            for (size_t i = 0; i < it.value().size(); ++i) {
                if (i) token += ",";
                token += scalar_token(it.value()[i]);
            }
            c.set_deserialize_strict(it.key(), token);
        } else if (it.value().is_object()) {
            std::string token;
            for (auto o = it.value().begin(); o != it.value().end(); ++o) {
                if (!token.empty()) token += ",";
                token += o.key() + "=" + scalar_token(o.value());
            }
            c.set_deserialize_strict(it.key(), token);
        } else {
            c.set_deserialize_strict(it.key(), scalar_token(it.value()));
        }
    }
}

// The real Tab::on_value_change body span (2400-2480) is generated from the upstream
// Tab.cpp by build.sh and included verbatim inside a class carrying the same members.
struct TabRuleContext {
    std::string opt_key;
    boost::any value;
    DynamicPrintConfig* m_config = nullptr;
    Slic3r::GUI::PresetBundle* m_preset_bundle = nullptr;
    ConfigOptionMode m_mode = comSimple;
    ConfigManipulation& m_config_manipulation;
    TabRuleContext(ConfigManipulation& cm) : m_config_manipulation(cm) {}
    void on_value_change(const std::string& key, const boost::any& v) {
        TabRuleContext nested = *this;
        nested.opt_key = key;
        nested.value = v;
        nested.run_span();
    }
    std::string m_last_sparse_infill_rotate_template_value;
    void update_wiping_button_visibility() {}
    void run_span() {
#include "tab_change_span.inc"
    }
};

static std::string json_escape(const std::string& input) {
    std::string out;
    out.reserve(input.size() + 8);
    for (unsigned char c : input) {
        switch (c) {
            case '"': out += "\\\""; break;
            case '\\': out += "\\\\"; break;
            case '\n': out += "\\n"; break;
            case '\r': out += "\\r"; break;
            case '\t': out += "\\t"; break;
            default:
                if (c < 0x20) { char buf[8]; std::snprintf(buf, sizeof(buf), "\\u%04x", c); out += buf; }
                else out.push_back((char)c);
        }
    }
    return out;
}


static void emit_case_output(
    const DynamicPrintConfig& initial_cfg,
    const DynamicPrintConfig& cfg,
    const json& events,
    const std::vector<CallRecord>& call_records,
    const std::map<std::string, std::string>& app_before,
    bool trailer_ok) {
    json messages = json::array();
    for (const auto& e : events) {
        if (e.value("kind", "") == "dialog") {
            json m = e;
            m["changes"] = json::object();
            messages.push_back(m);
        } else if (e.value("kind", "") == "config") {
            if (!messages.empty()) {
                auto& m = messages.back();
                for (auto it = e["changes"].begin(); it != e["changes"].end(); ++it)
                    m["changes"][it.key()] = it.value();
            }
        }
    }
    json changed_app_config = json::object();
    for (auto& kv : g_app_config.vals)
        if (!app_before.count(kv.first) || app_before.at(kv.first) != kv.second)
            changed_app_config[kv.first] = kv.second;
    std::string calls_out;
    calls_out.reserve(call_records.size() * 180 + 4);
    calls_out += "[";
    for (size_t i = 0; i < call_records.size(); ++i) {
        const auto& c = call_records[i];
        if (i) calls_out += ",";
        calls_out += "{\"call\":\"";
        calls_out += c.call;
        calls_out += "\",\"index\":";
        calls_out += std::to_string(c.index);
        calls_out += ",\"key\":\"";
        calls_out += json_escape(c.key);
        calls_out += "\",";
        if (c.call == "label") {
            calls_out += "\"label\":\"";
            calls_out += json_escape(c.label);
            calls_out += "\"}";
        } else if (c.call == "override") {
            calls_out += "\"enabled\":";
            calls_out += c.enabled ? "true" : "false";
            calls_out += ",\"checked\":";
            calls_out += c.checked ? "true" : "false";
            calls_out += ",\"reason\":\"\"}";
        } else {
            calls_out += "\"enabled\":";
            calls_out += c.enabled ? "true" : "false";
            calls_out += ",\"reason\":\"";
            calls_out += json_escape(c.reason);
            calls_out += "\"}";
        }
    }
    calls_out += "]";
    json out = {
        {"calls", nullptr},
        {"events", events},
        {"messages", messages},
        {"changed", diff_map(initial_cfg, cfg)},
        {"changed_app_config", changed_app_config},
        {"trailer_ok", trailer_ok},
    };
    std::string serialized = out.dump();
    const std::string placeholder = "\"calls\":null";
    size_t pos = serialized.find(placeholder);
    serialized.replace(pos, placeholder.size(), "\"calls\":" + calls_out);
    serialized.push_back('\n');
    std::cout << serialized;
}

static void assign_ctx_value(TabRuleContext& ctx, DynamicPrintConfig& cfg, const std::string& key, const json& v) {
    if (key == "timelapse_type") {
        ctx.value = (int)cfg.opt_enum<TimelapseType>(key);
    } else if (const ConfigOption* opt = cfg.option(key)) {
        if (dynamic_cast<const ConfigOptionBool*>(opt)) ctx.value = cfg.opt_bool(key);
        else if (dynamic_cast<const ConfigOptionInt*>(opt)) ctx.value = cfg.opt_int(key);
        else if (dynamic_cast<const ConfigOptionFloat*>(opt)) ctx.value = cfg.opt_float(key);
        else if (dynamic_cast<const ConfigOptionString*>(opt)) ctx.value = cfg.opt_string(key);
        else if (v.is_boolean()) ctx.value = v.get<bool>();
        else if (v.is_number_integer()) ctx.value = v.get<int>();
        else ctx.value = v.get<std::string>();
    } else if (v.is_boolean()) ctx.value = v.get<bool>();
    else if (v.is_number_integer()) ctx.value = v.get<int>();
    else ctx.value = v.get<std::string>();
}

static int json_int_or_string(const json& value) {
    if (value.is_number()) return value.get<int>();
    if (value.is_string()) return std::stoi(value.get<std::string>());
    return 0;
}
static boost::any printer_any_value(const DynamicPrintConfig& cfg, const std::string& key, const json& in) {
    const std::string base = key.substr(0, key.find('#'));
    if (base == "extruders_count") return boost::any((size_t)(in.contains("value") ? json_int_or_string(in["value"]) : 1));
    if (base == "retract_before_wipe" || base == "retract_after_wipe")
        return boost::any(in.contains("value") ? json_number_or_percent(in["value"]) : 0.0);
    if (base == "parallel_printheads_count")
        return boost::any(in.contains("value") ? json_int_or_string(in["value"]) : 1);
    if (base == "bed_exclude_area")
        return boost::any(in.contains("value") ? in["value"].get<std::string>() : std::string());
    if (in.contains("value")) {
        if (in["value"].is_boolean()) return boost::any(in["value"].get<bool>());
        if (in["value"].is_number_integer()) return boost::any(in["value"].get<int>());
        if (in["value"].is_number()) return boost::any(in["value"].get<double>());
        return boost::any(in["value"].get<std::string>());
    }
    return boost::any(0);
}

static void run_sequence_step(const json& in) {
    int seq_id = in.at("sequence_id").get<int>();
    auto it = g_sequences.find(seq_id);
    bool fresh = it == g_sequences.end();
    if (fresh) {
        auto st = std::make_unique<SequenceState>();
        st->cfg = defaults_dynamic();
        apply_overrides(st->cfg, in.value("config", json::object()));
        st->plate_cfg = defaults_dynamic();
        apply_overrides(st->plate_cfg, in.value("plate_config", json::object()));
        SequenceState* raw = st.get();
        st->cm = std::make_unique<ConfigManipulation>(
            [raw]() {
                record_config_change();
                if (raw->cm && !raw->cm->is_applying())
                    raw->cm->update_print_fff_config(&raw->cfg, raw->is_global, raw->is_plate);
            },
            [](const std::string& k, bool en, int idx, const wxString& reason) {
                call_records.push_back({k, "field", reason.s, {}, en, idx});
            },
            [](const std::string& k, bool en, int idx, const wxString& reason) {
                call_records.push_back({k, "line", reason.s, {}, en, idx});
            },
            [](const std::string&, const boost::any&) {},
            nullptr, nullptr,
            [](const std::string& k, const wxString& label, int idx) {
                call_records.push_back({k, "label", {}, label.s, false, idx});
            });
        it = g_sequences.emplace(seq_id, std::move(st)).first;
    }
    SequenceState& st = *it->second;
    // Refresh the shared globals from the facts carried by the step.
    DynamicPrintConfig printer = defaults_dynamic();
    apply_overrides(printer, in.value("printer", json::object()));
    g_bundle.printers.edited.config = printer;
    g_bundle.printers.selected.config = printer;
    g_bundle.bbl_vendor = in.value("is_bbl", false);
    g_bundle.project_config = DynamicPrintConfig();
    if (in.contains("bed_type") && !in["bed_type"].is_null())
        g_bundle.project_config.set_deserialize_strict("curr_bed_type", in["bed_type"].get<std::string>());
    for (auto* p : g_owned_filaments) delete p;
    g_owned_filaments.clear();
    g_filaments.clear();
    g_bundle.filaments.presets.clear();
    g_bundle.filament_presets.clear();
    std::string call = in.value("call", "update_print_fff_config");
    bool needs_filaments = call != "toggle_print_fff_options" || in.contains("filament_types");
    if (needs_filaments) {
        int fcount = in.value("filament_count", 0);
        for (int i = 0; i < fcount; ++i) {
            std::string name = "f" + std::to_string(i);
            Preset* p = new Preset();
            g_owned_filaments.push_back(p);
            p->config = defaults_dynamic();
            if (in.contains("filament_types") && i < (int)in["filament_types"].size()) {
                auto* o = p->config.option<ConfigOptionStrings>("filament_type");
                if (o) { o->values.clear(); o->values.push_back(in["filament_types"][i].get<std::string>()); }
            }
            if (in.contains("filament_soluble") && i < (int)in["filament_soluble"].size()) {
                auto* o = p->config.option<ConfigOptionBools>("filament_soluble");
                if (o) { o->values.clear(); o->values.push_back(in["filament_soluble"][i].get<bool>()); }
            }
            if (in.contains("filament_is_support") && i < (int)in["filament_is_support"].size()) {
                auto* o = p->config.option<ConfigOptionBools>("filament_is_support");
                if (o) { o->values.clear(); o->values.push_back(in["filament_is_support"][i].get<bool>()); }
            }
            g_filaments[name] = p;
            g_bundle.filaments.presets.push_back(name);
            g_bundle.filament_presets.push_back(name);
        }
    }
    g_app.preset_bundle = &g_bundle;
    g_app.app_config = &g_app_config;
    g_app.plater_ptr = &g_plater;
    g_app.printer_type = in.value("printer_type", std::string());
    g_app.config_flag_support_wrapping = in.value("support_wrapping_detection", true);
    g_app.mixed = in.value("mixed_filaments", std::vector<bool>{});
    g_app.model_materials = in.value("model_materials", std::vector<std::string>{});
    if (fresh) {
        g_app_config.vals.clear();
        if (in.contains("app_config") && in["app_config"].is_object())
            for (auto it2 = in["app_config"].begin(); it2 != in["app_config"].end(); ++it2)
                g_app_config.vals[it2.key()] = scalar_token(it2.value());
    }
    g_app.model_obj.objects.clear();
    g_app.model_obj.stubs.clear();
    if (in.value("has_variable_layer", false)) {
        g_app.model_obj.stubs.resize(1);
        g_app.model_obj.stubs[0].layer_height_profile.v = {0, 1, 2, 3, 4};
        g_app.model_obj.objects.push_back(&g_app.model_obj.stubs[0]);
    }
    g_plater.cfg = &st.plate_cfg;
    g_answers.clear();
    g_checkboxes.clear();
    if (in.contains("answers")) {
        for (auto& a : in["answers"]) {
            if (a.is_number()) { g_answers.push_back(a.get<int>()); continue; }
            std::string s = a.get<std::string>();
            g_answers.push_back(s == "yes" ? wxID_YES : (s == "no" ? wxID_NO : (s == "cancel" ? wxID_CANCEL : wxID_OK)));
        }
    }
    if (in.contains("checkboxes"))
        for (auto& c : in["checkboxes"]) g_checkboxes.push_back(c.get<bool>());
    apply_overrides(st.cfg, in.value("config", json::object()));
    if ((call == "tab_on_value_change" || call == "change") && in.contains("value")) {
        std::string config_key = in.at("opt_key").get<std::string>();
        auto hash = config_key.find('#');
        if (hash != std::string::npos) config_key = config_key.substr(0, hash);
        st.cfg.set_deserialize_strict(config_key, scalar_token(in.at("value")));
    }
    st.is_global = in.value("page_kind", "global") == "global";
    st.is_plate = in.value("page_kind", "global") == "plate";
    st.cm->set_is_BBL_Printer(in.value("is_bbl", false));
    g_dialogs.clear();
    events = json::array();
    call_records.clear();
    g_app_config_before = g_app_config.vals;
    g_current_cfg = &st.cfg;
    snapshot_config(st.cfg);
    DynamicPrintConfig initial_cfg = st.cfg;
    bool trailer_ok = true;
    if (call == "update_print_fff_config")
        st.cm->update_print_fff_config(&st.cfg, st.is_global, st.is_plate);
    else if (call == "check_layer_height") {
        bool r = st.cm->check_layer_height(&st.cfg);
        events.push_back({{"kind", "result"}, {"bool", r}});
    } else if (call == "show_spiral_mode_settings_dialog") {
        int answer = st.cm->show_spiral_mode_settings_dialog(in.value("is_object_config", false));
        events.push_back({{"kind", "result"}, {"answer", answer_name(answer)}});
    } else if (call == "tab_on_value_change" || call == "change") {
        TabRuleContext ctx(*st.cm);
        ctx.opt_key = in.at("opt_key").get<std::string>();
        ctx.m_config = &st.cfg;
        ctx.m_preset_bundle = &g_bundle;
        ctx.m_last_sparse_infill_rotate_template_value = st.last_sparse_rotate;
        std::string mode = in.value("mode", "simple");
        ctx.m_mode = mode == "simple" ? comSimple : (mode == "advanced" ? comAdvanced : (mode == "expert" ? comExpert : comDevelop));
        json v = in.contains("value") ? in["value"] : json("0");
        assign_ctx_value(ctx, st.cfg, ctx.opt_key, v);
        ctx.run_span();
        st.last_sparse_rotate = ctx.m_last_sparse_infill_rotate_template_value;
        if (call == "change") {
            st.cm->update_print_fff_config(&st.cfg, st.is_global, st.is_plate);
            st.cm->toggle_print_fff_options(&st.cfg, in.value("variant_index", 0), st.is_global);
        }
    } else {
        trailer_ok = false;
        events.push_back({{"kind", "error"}, {"message", "unknown call " + call}});
    }
    emit_case_output(initial_cfg, st.cfg, events, call_records, g_app_config_before, trailer_ok);
}

static json run_case(const json& in) {
        if (in.contains("sequence_id")) { run_sequence_step(in); return json(); }
        std::string call = in.value("call", "toggle_print_fff_options");
        DynamicPrintConfig cfg = defaults_dynamic();
        apply_overrides(cfg, in.value("config", json::object()));
        DynamicPrintConfig printer = defaults_dynamic();
        apply_overrides(printer, in.value("printer", json::object()));
        g_bundle.printers.edited.config = printer;
        for (auto* p : g_owned_filaments) delete p;
        g_owned_filaments.clear();
        g_filaments.clear();
        g_bundle.filaments.presets.clear();
        g_bundle.filament_presets.clear();
        const bool needs_filaments = call != "toggle_print_fff_options"
            || in.contains("filament_presets") || in.contains("filament_configs")
            || in.contains("filament_types") || in.contains("filament_soluble")
            || in.contains("filament_is_support");
        if (!needs_filaments) {
            // toggle_print_fff_options reads no filament presets; leave them empty.
        } else if (in.contains("filament_presets") && in["filament_presets"].is_array()) {
            for (size_t i = 0; i < in["filament_presets"].size(); ++i) {
                std::string name = in["filament_presets"][i].get<std::string>();
                Preset* p = new Preset();
                g_owned_filaments.push_back(p);
                p->config = defaults_dynamic();
                if (in.contains("filament_configs") && in["filament_configs"].contains(name))
                    apply_overrides(p->config, in["filament_configs"][name]);
                if (in.contains("filament_types") && i < in["filament_types"].size()) {
                    auto* o = p->config.option<ConfigOptionStrings>("filament_type");
                    if (o) {
                        o->values.clear();
                        o->values.push_back(in["filament_types"][i].get<std::string>());
                    }
                }
                if (in.contains("filament_soluble") && i < in["filament_soluble"].size()) {
                    auto* o = p->config.option<ConfigOptionBools>("filament_soluble");
                    if (o) {
                        o->values.clear();
                        o->values.push_back(in["filament_soluble"][i].get<bool>());
                    }
                }
                if (in.contains("filament_is_support") && i < in["filament_is_support"].size()) {
                    auto* o = p->config.option<ConfigOptionBools>("filament_is_support");
                    if (o) {
                        o->values.clear();
                        o->values.push_back(in["filament_is_support"][i].get<bool>());
                    }
                }
                g_filaments[name] = p;
                g_bundle.filaments.presets.push_back(name);
                g_bundle.filament_presets.push_back(name);
            }
        }
        int fcount = needs_filaments ? in.value("filament_count", (int)g_bundle.filament_presets.size()) : 0;
        while ((int)g_bundle.filament_presets.size() < fcount) {
            int idx = (int)g_bundle.filament_presets.size();
            std::string name = "f" + std::to_string(idx);
            Preset* p = new Preset();
            g_owned_filaments.push_back(p);
            p->config = defaults_dynamic();
            if (in.contains("filament_types") && idx < in["filament_types"].size()) {
                auto* o = p->config.option<ConfigOptionStrings>("filament_type");
                if (o) {
                    o->values.clear();
                    o->values.push_back(in["filament_types"][idx].get<std::string>());
                }
            }
            if (in.contains("filament_soluble") && idx < in["filament_soluble"].size()) {
                auto* o = p->config.option<ConfigOptionBools>("filament_soluble");
                if (o) {
                    o->values.clear();
                    o->values.push_back(in["filament_soluble"][idx].get<bool>());
                }
            }
            if (in.contains("filament_is_support") && idx < in["filament_is_support"].size()) {
                auto* o = p->config.option<ConfigOptionBools>("filament_is_support");
                if (o) {
                    o->values.clear();
                    o->values.push_back(in["filament_is_support"][idx].get<bool>());
                }
            }
            g_filaments[name] = p;
            g_bundle.filaments.presets.push_back(name);
            g_bundle.filament_presets.push_back(name);
        }
        if (needs_filaments) {
            g_bundle.filament_presets.resize((size_t)fcount);
            g_bundle.filaments.presets.resize((size_t)fcount);
        }
        if (call != "toggle_print_fff_options")
            g_bundle.printers.selected.config = printer;
        g_bundle.bbl_vendor = in.value("is_bbl", false);
        g_bundle.project_config = DynamicPrintConfig();
        if (in.contains("bed_type") && !in["bed_type"].is_null())
            g_bundle.project_config.set_deserialize_strict("curr_bed_type", in["bed_type"].get<std::string>());
        g_app.preset_bundle = &g_bundle;
        g_app.app_config = &g_app_config;
        g_app.plater_ptr = &g_plater;
        g_app.printer_type = in.value("printer_type", std::string());
        g_app.config_flag_support_wrapping = in.value("support_wrapping_detection", true);
        g_app.mixed = in.value("mixed_filaments", std::vector<bool>{});
        g_app.model_materials = in.value("model_materials", std::vector<std::string>{});
        g_app_config.vals.clear();
        if (in.contains("app_config") && in["app_config"].is_object())
            for (auto it = in["app_config"].begin(); it != in["app_config"].end(); ++it)
                g_app_config.vals[it.key()] = scalar_token(it.value());
        g_app.model_obj.objects.clear();
        g_app.model_obj.stubs.clear();
        if (in.value("has_variable_layer", false)) {
            g_app.model_obj.stubs.resize(1);
            g_app.model_obj.stubs[0].layer_height_profile.v = {0, 1, 2, 3, 4};
            g_app.model_obj.objects.push_back(&g_app.model_obj.stubs[0]);
        }
        DynamicPrintConfig plate_cfg;
        if (call != "toggle_print_fff_options" || in.contains("plate_config")) {
            plate_cfg = defaults_dynamic();
            apply_overrides(plate_cfg, in.value("plate_config", json::object()));
            g_plater.cfg = &plate_cfg;
        } else {
            g_plater.cfg = nullptr;
        }
        g_answers.clear();
        g_checkboxes.clear();
        if (in.contains("answers")) {
            for (auto& a : in["answers"]) {
                if (a.is_number()) {
                    g_answers.push_back(a.get<int>());
                    continue;
                }
                std::string s = a.get<std::string>();
                g_answers.push_back(s == "yes" ? wxID_YES : (s == "no" ? wxID_NO : (s == "cancel" ? wxID_CANCEL : wxID_OK)));
            }
        }
        if (in.contains("checkboxes"))
            for (auto& c : in["checkboxes"]) g_checkboxes.push_back(c.get<bool>());
        bool tab_call = call == "tab_on_value_change" || call == "change" || call == "filament_change" || call == "printer_change";
        if (tab_call && in.contains("value")) {
            std::string config_key = in.at("opt_key").get<std::string>();
            auto hash = config_key.find('#');
            if (hash != std::string::npos) config_key = config_key.substr(0, hash);
            if (call != "printer_change" || (config_key != "extruders_count" && config_key != "bed_exclude_area"))
                cfg.set_deserialize_strict(config_key, scalar_token(in.at("value")));
        }
        g_dialogs.clear();
        events = json::array();
        call_records.clear();
        g_app_config_before = g_app_config.vals;
        g_current_cfg = &cfg;
        snapshot_config(cfg);
        DynamicPrintConfig initial_cfg = cfg;
        if (call == "update_print_fff_config") {
            // Reset the function-local mixed-sublayer warning latch between batch cases.
            DynamicPrintConfig reset_cfg = defaults_dynamic();
            ConfigManipulation quiet([]() {},
                [](const std::string&, bool, int, const wxString&) {},
                [](const std::string&, bool, int, const wxString&) {},
                [](const std::string&, const boost::any&) {});
            quiet.update_print_fff_config(&reset_cfg, true, false);
        }
        std::string page = in.value("page_kind", "global");
        bool is_global = page == "global";
        bool is_plate = page == "plate";
        ConfigManipulation* cm_ptr = nullptr;
        ConfigManipulation cm(
            [&]() {
                record_config_change();
                if (cm_ptr && !cm_ptr->is_applying())
                    cm_ptr->update_print_fff_config(&cfg, is_global, is_plate);
            },
            [&](const std::string& k, bool en, int idx, const wxString& reason) {
                call_records.push_back({k, "field", reason.s, {}, en, idx});
            },
            [&](const std::string& k, bool en, int idx, const wxString& reason) {
                call_records.push_back({k, "line", reason.s, {}, en, idx});
            },
            [](const std::string&, const boost::any&) {},
            nullptr, nullptr,
            [&](const std::string& k, const wxString& label, int idx) {
                call_records.push_back({k, "label", {}, label.s, false, idx});
            });
        cm_ptr = &cm;
        cm.set_is_BBL_Printer(in.value("is_bbl", false));
        int variant = in.value("variant_index", 0);
        bool trailer_ok = true;
        if (call == "toggle_print_fff_options")
            cm.toggle_print_fff_options(&cfg, variant, is_global);
        else if (call == "update_print_fff_config")
            cm.update_print_fff_config(&cfg, is_global, is_plate);
        else if (call == "check_layer_height") {
            bool r = cm.check_layer_height(&cfg);
            events.push_back({{"kind", "result"}, {"bool", r}});
        } else if (call == "show_spiral_mode_settings_dialog") {
            bool is_object = in.value("is_object_config", false);
            int answer = cm.show_spiral_mode_settings_dialog(is_object);
            events.push_back({{"kind", "result"}, {"answer", answer_name(answer)}});
        } else if (call == "tab_on_value_change" || call == "change") {
            TabRuleContext ctx(cm);
            ctx.opt_key = in.at("opt_key").get<std::string>();
            ctx.m_config = &cfg;
            ctx.m_preset_bundle = &g_bundle;
            std::string mode = in.value("mode", "simple");
            ctx.m_mode = mode == "simple" ? comSimple : (mode == "advanced" ? comAdvanced : (mode == "expert" ? comExpert : comDevelop));
            json v = in.contains("value") ? in["value"] : json("0");
            assign_ctx_value(ctx, cfg, ctx.opt_key, v);
            ctx.run_span();
            if (call == "change") {
                cm.update_print_fff_config(&cfg, is_global, is_plate);
                cm.toggle_print_fff_options(&cfg, variant, is_global);
            }
        } else if (call == "filament_toggle" || call == "filament_update" || call == "filament_change") {
            FilamentHarness harness;
            harness.build(filament_page_title(in.value("filament_page", std::string("filament"))));
            TabFilamentRuleContext fctx(cm);
            fctx.m_config = &cfg;
            fctx.m_preset_bundle = &g_bundle;
            fctx.m_active_page = &harness.page;
            fctx.combo_obj.selection = variant;
            for (auto& kv : harness.checks)
                fctx.m_overrides_options[kv.first] = &kv.second;
            if (call == "filament_toggle") {
                fctx.toggle_options();
            } else if (call == "filament_update") {
                fctx.update();
            } else {
                std::string key = in.at("opt_key").get<std::string>();
                run_filament_pre_checks(cm, cfg, key, variant);
                boost::any v = filament_any_value(cfg, key, in);
                fctx.on_value_change(key, v);
            }
        } else if (call == "printer_toggle" || call == "printer_update" || call == "printer_change") {
            g_bundle.printers.edited.config = cfg;
            g_bundle.printers.selected.config = cfg;
            TabPrinterRuleContext pctx;
            pctx.m_config = &cfg;
            pctx.m_preset_bundle = &g_bundle;
            pctx.m_presets = &g_bundle.printers;
            pctx.shaper_choice.key = "input_shaping_type";
            pctx.imex_choice.key = "imex_tool_layout";
            pctx.bed_exclude_field.key = "bed_exclude_area";
            pctx.bed_exclude_field.config = &cfg;
            std::string mode = in.value("mode", "simple");
            pctx.m_mode = mode == "simple" ? comSimple : (mode == "advanced" ? comAdvanced : (mode == "expert" ? comExpert : comDevelop));
            pctx.m_extruders_count = (size_t)g_bundle.get_printer_extruder_count();
            pctx.active_extruder = in.value("active_extruder", 0);
            pctx.variant_index = in.value("variant_index", 0);
            auto page_title = [](const std::string& page) -> const char* {
                if (page == "basic") return "Basic information";
                if (page == "machineGcode") return "Machine G-code";
                if (page == "multimaterial") return "Multimaterial";
                if (page == "extruder") return "Extruder";
                if (page == "motionAbility") return "Motion ability";
                return "Basic information";
            };
            auto run_pages = [&]() {
                if (call != "printer_toggle" && in.contains("printer_page")) {
                    pctx.page.title_ = wxString(page_title(in["printer_page"].get<std::string>()));
                    pctx.m_active_page = &pctx.page;
                    pctx.toggle_options();
                } else {
                    for (const char* title : {"Basic information", "Machine G-code", "Multimaterial", "Extruder", "Motion ability"}) {
                        pctx.page.title_ = wxString(title);
                        pctx.m_active_page = &pctx.page;
                        pctx.toggle_options();
                    }
                }
            };
            if (call == "printer_toggle") {
                run_pages();
            } else if (call == "printer_update") {
                pctx.update_fff_belt();
                run_pages();
            } else {
                std::string key = in.at("opt_key").get<std::string>();
                boost::any v = printer_any_value(cfg, key, in);
                pctx.on_value_change(key, v);
                pctx.update_fff_belt();
                run_pages();
            }
        } else {
            trailer_ok = false;
            events.push_back({{"kind", "error"}, {"message", "unknown call " + call}});
        }
        json messages = json::array();
        for (const auto& e : events) {
            if (e.value("kind", "") == "dialog") {
                json m = e;
                m["changes"] = json::object();
                messages.push_back(m);
            } else if (e.value("kind", "") == "config") {
                if (!messages.empty()) {
                    auto& m = messages.back();
                    for (auto it = e["changes"].begin(); it != e["changes"].end(); ++it)
                        m["changes"][it.key()] = it.value();
                }
            }
        }
        json changed_app_config = json::object();
        for (auto& kv : g_app_config.vals)
            if (!g_app_config_before.count(kv.first) || g_app_config_before[kv.first] != kv.second)
                changed_app_config[kv.first] = kv.second;
        std::string calls_out;
        calls_out.reserve(call_records.size() * 180 + 4);
        calls_out += "[";
        for (size_t i = 0; i < call_records.size(); ++i) {
            const auto& c = call_records[i];
            if (i) calls_out += ",";
            calls_out += "{\"call\":\"";
            calls_out += c.call;
            calls_out += "\",\"index\":";
            calls_out += std::to_string(c.index);
            calls_out += ",\"key\":\"";
            calls_out += json_escape(c.key);
            calls_out += "\",";
            if (c.call == "label") {
                calls_out += "\"label\":\"";
                calls_out += json_escape(c.label);
                calls_out += "\"}";
            } else if (c.call == "override") {
                calls_out += "\"enabled\":";
                calls_out += c.enabled ? "true" : "false";
                calls_out += ",\"checked\":";
                calls_out += c.checked ? "true" : "false";
                calls_out += ",\"reason\":\"\"}";
            } else {
                calls_out += "\"enabled\":";
                calls_out += c.enabled ? "true" : "false";
                calls_out += ",\"reason\":\"";
                calls_out += json_escape(c.reason);
                calls_out += "\"}";
            }
        }
        calls_out += "]";
        json out = {
            {"calls", nullptr},
            {"events", events},
            {"messages", messages},
            {"changed", diff_map(initial_cfg, cfg)},
            {"changed_app_config", changed_app_config},
            {"trailer_ok", trailer_ok},
        };
        std::string serialized = out.dump();
        // Replace the placeholder "calls":null with the prebuilt calls array.
        const std::string placeholder = "\"calls\":null";
        size_t pos = serialized.find(placeholder);
        serialized.replace(pos, placeholder.size(), "\"calls\":" + calls_out);
        serialized.push_back('\n');
        std::cout << serialized;
        return json();
}

int main() {
    std::ios::sync_with_stdio(false);
    std::cin.tie(nullptr);
    std::string line;
    while (std::getline(std::cin, line)) {
        if (line.find_first_not_of(" \t\r\n") == std::string::npos) continue;
        try {
            json in = json::parse(line);
            run_case(in);
        } catch (const std::exception& e) {
            std::cout << json({{"error", e.what()}}).dump() << "\n";
        }
        std::cout.flush();
    }
    return 0;
}

// Link stubs for libslic3r symbols outside the config-rule port.
#include "libslic3r/GCode/Thumbnails.hpp"
#include <string>
namespace Slic3r { namespace I18N { using translate_fn_type = std::string (*)(const char*); translate_fn_type translate_fn = nullptr; } }
namespace Slic3r::GCodeThumbnails {
std::string get_error_string(const ThumbnailErrors&) { return std::string(); }
std::pair<GCodeThumbnailDefinitionsList, ThumbnailErrors> make_and_check_thumbnail_list(const std::string&, const std::string_view) { return {}; }
}
