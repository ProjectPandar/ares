#pragma once

#include <algorithm>
#include <cassert>
#include <cmath>
#include <cstdlib>
#include <map>
#include <memory>
#include <sstream>
#include <string>
#include <utility>
#include <vector>

using coordf_t = double;
static constexpr double EPSILON = 1e-4;
static const int wxICON_WARNING = 0;
static const int wxOK = 1;
static const int wxID_OK = 1;

struct wxString {
    std::string value;
    wxString() = default;
    wxString(const char *text) : value(text ? text : "") {}
    wxString(const std::string &text) : value(text) {}
    bool operator==(const char *text) const { return value == (text ? text : ""); }
    bool operator==(const wxString &other) const { return value == other.value; }
    bool operator!=(const wxString &other) const { return value != other.value; }
    bool IsEmpty() const { return value.empty(); }
    int Replace(char from, char to, bool replace_all) {
        size_t position = value.find(from);
        if (position == std::string::npos)
            return 0;
        value[position] = to;
        if (replace_all) {
            for (position = value.find(from, position + 1); position != std::string::npos;
                 position = value.find(from, position + 1))
                value[position] = to;
        }
        return 1;
    }
    bool ToDouble(double *result) const {
        if (value.empty())
            return false;
        char *end = nullptr;
        const double parsed = std::strtod(value.c_str(), &end);
        if (end == value.c_str() || *end != '\0')
            return false;
        *result = parsed;
        return true;
    }
};

#define _L(x) wxString(x)
#define _u8L(x) std::string(x)

class ConfigOption {
public:
    virtual ~ConfigOption() = default;
    virtual double as_float() const = 0;
    virtual int as_int() const = 0;
    virtual std::string serialize() const = 0;
    virtual std::unique_ptr<ConfigOption> clone() const = 0;
};

class ConfigOptionFloat : public ConfigOption {
public:
    explicit ConfigOptionFloat(double value) : value(value) {}
    double as_float() const override { return value; }
    int as_int() const override { return static_cast<int>(value); }
    std::string serialize() const override {
        std::ostringstream out;
        out.precision(17);
        out << value;
        return out.str();
    }
    std::unique_ptr<ConfigOption> clone() const override { return std::make_unique<ConfigOptionFloat>(value); }
    double value;
};

class ConfigOptionInt : public ConfigOption {
public:
    explicit ConfigOptionInt(int value) : value(value) {}
    double as_float() const override { return static_cast<double>(value); }
    int as_int() const override { return value; }
    std::string serialize() const override { return std::to_string(value); }
    std::unique_ptr<ConfigOption> clone() const override { return std::make_unique<ConfigOptionInt>(value); }
    int value;
};

class ConfigOptionFloats : public ConfigOption {
public:
    explicit ConfigOptionFloats(std::vector<double> values) : values(std::move(values)) {}
    double as_float() const override { return values.empty() ? 0.0 : values.front(); }
    int as_int() const override { return static_cast<int>(as_float()); }
    std::string serialize() const override { return ""; }
    std::unique_ptr<ConfigOption> clone() const override { return std::make_unique<ConfigOptionFloats>(values); }
    double at(int index) const {
        return index >= 0 && static_cast<size_t>(index) < values.size() ? values[static_cast<size_t>(index)] : 0.0;
    }
    std::vector<double> values;
};

class ConfigOptionString : public ConfigOption {
public:
    explicit ConfigOptionString(std::string value) : value(std::move(value)) {}
    double as_float() const override { return 0.0; }
    int as_int() const override { return 0; }
    std::string serialize() const override { return value; }
    std::unique_ptr<ConfigOption> clone() const override { return std::make_unique<ConfigOptionString>(value); }
    std::string value;
};

class ConfigOptionBool : public ConfigOption {
public:
    explicit ConfigOptionBool(bool value) : value(value) {}
    double as_float() const override { return value ? 1.0 : 0.0; }
    int as_int() const override { return value ? 1 : 0; }
    std::string serialize() const override { return value ? "1" : "0"; }
    std::unique_ptr<ConfigOption> clone() const override { return std::make_unique<ConfigOptionBool>(value); }
    bool value;
};

class DynamicPrintConfig {
public:
    DynamicPrintConfig() = default;
    DynamicPrintConfig(const DynamicPrintConfig &other) {
        for (const auto &[key, option] : other.options)
            options[key] = option->clone();
    }
    DynamicPrintConfig &operator=(const DynamicPrintConfig &other) {
        if (this != &other) {
            options.clear();
            for (const auto &[key, option] : other.options)
                options[key] = option->clone();
        }
        return *this;
    }
    DynamicPrintConfig(DynamicPrintConfig &&) = default;
    DynamicPrintConfig &operator=(DynamicPrintConfig &&) = default;

    bool has(const std::string &key) const {
        if (options.empty() && key == "extruder")
            return true;
        return options.find(key) != options.end();
    }
    void set_key_value(const std::string &key, ConfigOption *option) {
        options[key] = std::shared_ptr<ConfigOption>(option);
    }
    void set_key_value(const std::string &key, const ConfigOption &option) {
        options[key] = std::shared_ptr<ConfigOption>(option.clone());
    }
    void erase(const std::string &key) { options.erase(key); }
    void reset() { options.clear(); }
    void assign_config(const DynamicPrintConfig &other) { *this = other; }
    void apply_only(const DynamicPrintConfig &, const std::vector<std::string> &, bool) {}

    double opt_float(const std::string &key, int index = 0) const {
        auto it = options.find(key);
        if (it == options.end())
            return 0.0;
        if (auto *floats = dynamic_cast<const ConfigOptionFloats *>(it->second.get()))
            return floats->at(index);
        return it->second->as_float();
    }
    int opt_int(const std::string &key, int index = 0) const {
        auto it = options.find(key);
        if (it == options.end())
            return 0;
        if (auto *floats = dynamic_cast<const ConfigOptionFloats *>(it->second.get()))
            return static_cast<int>(floats->at(index));
        return it->second->as_int();
    }
    bool opt_bool(const std::string &key) const {
        auto it = options.find(key);
        return it != options.end() && it->second->as_int() != 0;
    }
    const ConfigOption *option(const std::string &key) const {
        auto it = options.find(key);
        return it == options.end() ? nullptr : it->second.get();
    }
    std::map<std::string, std::string> serialized() const {
        std::map<std::string, std::string> result;
        for (const auto &[key, option] : options)
            result[key] = option->serialize();
        return result;
    }

private:
    std::map<std::string, std::shared_ptr<ConfigOption>> options;
};

class ModelConfig : public DynamicPrintConfig {
public:
    const DynamicPrintConfig &get() const { return *this; }
};

using t_layer_height_range = std::pair<double, double>;
using t_layer_config_ranges = std::map<t_layer_height_range, ModelConfig>;

class ModelObject {
public:
    ModelConfig config;
    t_layer_config_ranges layer_config_ranges;
};

struct wxDataViewItem {
    int id = 0;
    wxDataViewItem() = default;
    wxDataViewItem(std::nullptr_t) : id(0) {}
    wxDataViewItem(int id) : id(id) {}
    bool IsOk() const { return id != 0; }
    explicit operator bool() const { return id != 0; }
};

struct wxDataViewItemArray {
    std::vector<wxDataViewItem> items;
    size_t Count() const { return items.size(); }
    wxDataViewItem &front() { return items.front(); }
    wxDataViewItem &operator[](size_t index) { return items[index]; }
    void Add(wxDataViewItem item) { items.push_back(item); }
    auto begin() { return items.begin(); }
    auto end() { return items.end(); }
    auto begin() const { return items.begin(); }
    auto end() const { return items.end(); }
    void Remove(wxDataViewItem item) {
        items.erase(std::remove_if(items.begin(), items.end(), [&](wxDataViewItem current) { return current.id == item.id; }), items.end());
    }
    int Index(wxDataViewItem item) const {
        for (size_t index = 0; index < items.size(); ++index)
            if (items[index].id == item.id)
                return static_cast<int>(index);
        return -1;
    }
};

enum ItemType : unsigned {
    itUndef = 0,
    itObject = 1 << 0,
    itVolume = 1 << 1,
    itInstance = 1 << 2,
    itLayerRoot = 1 << 3,
    itLayer = 1 << 4,
    itSettings = 1 << 5,
    itInstanceRoot = 1 << 6,
    itInfo = 1 << 7,
    itPlate = 1 << 8,
};

enum class ModelVolumeType { MODEL_PART, NEGATIVE_VOLUME, PARAMETER_MODIFIER, SUPPORT_BLOCKER, SUPPORT_ENFORCER };

class ObjectDataViewModel {
public:
    struct Node {
        ItemType type = itUndef;
        int obj_idx = -1;
        t_layer_height_range range = {0, 0};
        int parent = 0;
        std::vector<int> children;
    };
    std::map<int, Node> nodes;
    int next_id = 1;

    int add_node(ItemType type, int obj_idx, int parent, t_layer_height_range range = {0, 0}) {
        const int id = next_id++;
        nodes[id] = Node{type, obj_idx, range, parent, {}};
        if (parent != 0)
            nodes[parent].children.push_back(id);
        return id;
    }
    int GetItemById(int obj_idx) const {
        for (const auto &[id, node] : nodes)
            if (node.type == itObject && node.obj_idx == obj_idx)
                return id;
        return 0;
    }
    int GetObject(wxDataViewItem item) const { return GetObject(item.id); }
    int GetObject(int id) const {
        auto it = nodes.find(id);
        if (it == nodes.end())
            return 0;
        if (it->second.type == itObject)
            return id;
        return GetObject(it->second.parent);
    }
    wxDataViewItem GetLayerRootItem(wxDataViewItem obj_item) const {
        auto it = nodes.find(obj_item.id);
        if (it == nodes.end())
            return {};
        for (int child : it->second.children)
            if (nodes.at(child).type == itLayerRoot)
                return wxDataViewItem(child);
        return {};
    }
    wxDataViewItem AddLayersRoot(wxDataViewItem obj_item) {
        if (!obj_item.IsOk())
            return {};
        return wxDataViewItem(add_node(itLayerRoot, nodes.at(obj_item.id).obj_idx, obj_item.id));
    }
    wxDataViewItem AddLayersChild(wxDataViewItem parent_item, t_layer_height_range range, int, int index = -1) {
        if (!parent_item.IsOk())
            return {};
        auto it = nodes.find(parent_item.id);
        if (it == nodes.end())
            return {};
        int root_id = it->second.type == itLayerRoot ? parent_item.id : GetLayerRootItem(wxDataViewItem(it->second.parent)).id;
        if (root_id == 0)
            return {};
        const int id = next_id++;
        nodes[id] = Node{itLayer, nodes.at(root_id).obj_idx, range, root_id, {}};
        auto &children = nodes[root_id].children;
        if (index >= 0 && static_cast<size_t>(index) <= children.size())
            children.insert(children.begin() + index, id);
        else
            children.push_back(id);
        return wxDataViewItem(id);
    }
    wxDataViewItem GetItemByLayerRange(int obj_idx, t_layer_height_range range) const {
        for (const auto &[id, node] : nodes)
            if (node.type == itLayer && node.obj_idx == obj_idx && node.range == range)
                return wxDataViewItem(id);
        return {};
    }
    int GetItemIdByLayerRange(int obj_idx, t_layer_height_range range) const {
        return GetItemByLayerRange(obj_idx, range).id;
    }
    t_layer_height_range GetLayerRangeByItem(wxDataViewItem item) const {
        auto it = nodes.find(item.id);
        return it == nodes.end() ? t_layer_height_range{0, 0} : it->second.range;
    }
    ItemType GetItemType(wxDataViewItem item) const {
        auto it = nodes.find(item.id);
        return it == nodes.end() ? itUndef : it->second.type;
    }
    int GetObjectIdByItem(wxDataViewItem item) const {
        auto it = nodes.find(item.id);
        return it == nodes.end() ? -1 : it->second.obj_idx;
    }
    int GetIdByItem(wxDataViewItem item) const {
        auto it = nodes.find(item.id);
        return it == nodes.end() ? -1 : it->second.obj_idx;
    }
    wxDataViewItem GetParent(wxDataViewItem item) const {
        auto it = nodes.find(item.id);
        return it == nodes.end() ? wxDataViewItem{} : wxDataViewItem(it->second.parent);
    }
    ModelVolumeType GetVolumeType(wxDataViewItem) const { return ModelVolumeType::MODEL_PART; }
    bool IsSettingsItem(wxDataViewItem) const { return false; }
    void ItemChanged(wxDataViewItem) {}
    void UpdateSettingsDigest(wxDataViewItem, const std::vector<std::string> &) {}
    wxDataViewItem AddSettingsChild(wxDataViewItem parent) { return parent; }
    wxDataViewItem GetSettingsItem(wxDataViewItem) const { return {}; }
    void erase_subtree(int id) {
        auto it = nodes.find(id);
        if (it == nodes.end())
            return;
        const std::vector<int> children = it->second.children;
        nodes.erase(id);
        for (int child : children)
            erase_subtree(child);
    }
    void DeleteChildren(wxDataViewItem item) {
        auto it = nodes.find(item.id);
        if (it == nodes.end())
            return;
        const std::vector<int> children = it->second.children;
        it->second.children.clear();
        for (int child : children)
            erase_subtree(child);
    }
    void Delete(wxDataViewItem item) {
        auto it = nodes.find(item.id);
        if (it == nodes.end())
            return;
        const int parent = it->second.parent;
        if (parent != 0) {
            auto &siblings = nodes[parent].children;
            siblings.erase(std::remove(siblings.begin(), siblings.end(), item.id), siblings.end());
        }
        const ItemType type = it->second.type;
        const std::vector<int> children = it->second.children;
        for (int child : children)
            Delete(wxDataViewItem(child));
        it = nodes.find(item.id);
        if (it == nodes.end())
            return;
        const int grandparent = it->second.parent;
        nodes.erase(item.id);
        if (type == itLayer && grandparent != 0) {
            auto root = nodes.find(grandparent);
            if (root != nodes.end() && root->second.type == itLayerRoot && root->second.children.empty()) {
                const int object_parent = root->second.parent;
                auto object = nodes.find(object_parent);
                if (object != nodes.end()) {
                    auto &siblings = object->second.children;
                    siblings.erase(std::remove(siblings.begin(), siblings.end(), grandparent), siblings.end());
                }
                nodes.erase(grandparent);
            }
        }
    }
    int selected_item = 0;
    void rebuild_selection(int item) { selected_item = item; }
};

class Selection {
public:
    int obj_idx = 0;
    int get_object_idx() const { return obj_idx; }
    bool is_single_full_object() const { return true; }
};

class ObjectLayers {
public:
    void reset_selection() {}
};

class LayerRangeEditor {
public:
    void *m_parent = nullptr;
    wxString m_valid_value;
    wxString m_value;
    coordf_t get_value();
    wxString GetValue() const { return m_value; }
    void SetValue(const wxString &value) { m_value = value; }
};

class Plater;

class MessageDialog {
public:
    MessageDialog(Plater *, const wxString &, const wxString &, int) {}
    void show_dsa_button() {}
    int ShowModal() { return wxID_OK; }
    bool get_checkbox_state() const { return false; }
};

class AppConfig {
public:
    std::map<std::string, std::string> values;
    std::string get(const std::string &key) const {
        auto it = values.find(key);
        return it == values.end() ? "" : it->second;
    }
    void set(const std::string &key, const std::string &value) { values[key] = value; }
};

class Preset {
public:
    DynamicPrintConfig config;
};

class PresetCollection {
public:
    Preset preset;
    const Preset &get_edited_preset() const { return preset; }
};

struct PresetBundle {
    PresetCollection prints;
    PresetCollection printers;
};

class Canvas3D {
public:
    void handle_sidebar_focus_event(const std::string &, bool) {}
};

class Plater {
public:
    class TakeSnapshot {
    public:
        TakeSnapshot(Plater *plater, const std::string &name) : plater(plater) {
            plater->take_snapshot(name);
            plater->suppress_snapshots();
        }
        ~TakeSnapshot() { plater->allow_snapshots(); }
    private:
        Plater *plater;
    };
    std::vector<std::string> snapshots;
    int prevented = 0;
    Canvas3D canvas;
    void take_snapshot(const std::string &name) {
        if (prevented == 0)
            snapshots.push_back(name);
    }
    void suppress_snapshots() { ++prevented; }
    void allow_snapshots() { --prevented; }
    Canvas3D *canvas3D() { return &canvas; }
};

class App {
public:
    PresetBundle preset_bundle_value;
    PresetBundle *preset_bundle = &preset_bundle_value;
    AppConfig app_config_value;
    AppConfig *app_config = &app_config_value;
    Plater plater_value;
    ObjectLayers layers;
    Plater *plater() { return &plater_value; }
    ObjectLayers *obj_layers() { return &layers; }
};

static App &wxGetApp() {
    static App app;
    return app;
}

static Selection &scene_selection() {
    static Selection selection;
    return selection;
}

enum PrinterTechnology { ptFFF = 0, ptSLA = 1 };
static PrinterTechnology printer_technology() { return ptFFF; }

inline std::vector<std::string> g_errors;
static void show_error(void *, const wxString &error) { g_errors.push_back(error.value); }

static bool is_decimal_separator_point() { return true; }

class ClipboardCache {
public:
    t_layer_config_ranges ranges;
    ItemType type = itUndef;
    t_layer_config_ranges &get_ranges_cache() { return ranges; }
    ItemType get_type() const { return type; }
    void set_type(ItemType value) { type = value; }
    void reset() {
        ranges.clear();
        type = itUndef;
    }
};

class ObjectList {
public:
    std::vector<ModelObject *> m_objects_storage;
    std::vector<ModelObject *> *m_objects = &m_objects_storage;
    ObjectDataViewModel model;
    ObjectDataViewModel *m_objects_model = &model;
    ClipboardCache m_clipboard;
    int m_selected_object_id = -1;
    bool m_prevent_list_events = false;
    wxDataViewItem selection;
    int changed_count = 0;

    ModelObject *object(const int obj_idx) const {
        return obj_idx >= 0 && static_cast<size_t>(obj_idx) < m_objects->size() ? (*m_objects)[obj_idx] : nullptr;
    }
    int get_selected_obj_idx() const { return m_selected_object_id; }
    wxDataViewItem GetSelection() const { return selection; }
    int GetSelectedItemsCount() const { return selection.IsOk() ? 1 : 0; }
    void GetSelections(wxDataViewItemArray &out) const {
        if (selection.IsOk())
            out.Add(selection);
    }
    void select_item(const wxDataViewItem item) { selection = item; }
    void changed_object(int = -1) { ++changed_count; }
    void take_snapshot(const std::string &name) { wxGetApp().plater()->take_snapshot(name); }
    void add_settings_item(wxDataViewItem, const DynamicPrintConfig *) {}
    void del_subobject_item(wxDataViewItem &item);
    void Expand(const wxDataViewItem &) {}
    void selection_changed() {}
    void print_state_changed() {}

    void copy_layers_to_clipboard();
    void paste_layers_into_list();
    void del_layer_from_object(const int obj_idx, const t_layer_height_range &layer_range);
    void del_layers_from_object(const int obj_idx);
    void layers_editing();
    wxDataViewItem add_layer_root_item(const wxDataViewItem obj_item);
    DynamicPrintConfig get_default_layer_config(const int obj_idx);
    void del_layer_range(const t_layer_height_range &range);
    void add_layer_range_after_current(const t_layer_height_range current_range);
    wxString can_add_new_range_after_current(const t_layer_height_range current_range);
    void add_layer_item(const t_layer_height_range &range, const wxDataViewItem layers_item, const int layer_idx = -1);
    bool edit_layer_range(const t_layer_height_range &range, coordf_t layer_height);
    bool edit_layer_range(const t_layer_height_range &range, const t_layer_height_range &new_range, bool dont_update_ui);
};
