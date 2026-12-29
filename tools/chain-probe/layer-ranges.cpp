#include "layer-ranges-source-pin.hpp"
#include "layer-ranges-stubs.hpp"
#include "layer-ranges-extracted.inc"
#include <nlohmann/json.hpp>

#include <fstream>
#include <iostream>
#include <vector>

using Json = nlohmann::json;

static void set_float_list(DynamicPrintConfig &config, const char *key, const Json &values) {
    std::vector<double> list;
    for (const Json &value : values)
        list.push_back(value.get<double>());
    config.set_key_value(key, new ConfigOptionFloats(std::move(list)));
}

static void set_option(ModelConfig &config, const std::string &key, const Json &value) {
    if (key == "layer_height") {
        config.set_key_value(key, new ConfigOptionFloat(value.get<double>()));
    } else if (key == "extruder") {
        config.set_key_value(key, new ConfigOptionInt(value.get<int>()));
    } else if (value.is_number()) {
        config.set_key_value(key, new ConfigOptionFloat(value.get<double>()));
    } else if (value.is_boolean()) {
        config.set_key_value(key, new ConfigOptionBool(value.get<bool>()));
    } else {
        config.set_key_value(key, new ConfigOptionString(value.get<std::string>()));
    }
}

static Json options_json(const ModelConfig &config) {
    Json out = Json::object();
    for (const auto &[key, value] : config.serialized())
        out[key] = value;
    return out;
}

static Json ranges_json(const t_layer_config_ranges &ranges) {
    Json out = Json::array();
    for (const auto &[range, config] : ranges)
        out.push_back({{"min", range.first}, {"max", range.second}, {"options", options_json(config)}});
    return out;
}

static void set_selection(ObjectList &list, const std::string &which, const t_layer_height_range &range) {
    if (which == "root") {
        list.selection = list.m_objects_model->GetLayerRootItem(wxDataViewItem(list.m_objects_model->GetItemById(0)));
        if (!list.selection.IsOk())
            list.selection = wxDataViewItem(list.m_objects_model->GetItemById(0));
    } else if (which == "layer") {
        list.selection = list.m_objects_model->GetItemByLayerRange(0, range);
        if (!list.selection.IsOk())
            list.selection = wxDataViewItem(list.m_objects_model->GetItemById(0));
    } else {
        list.selection = wxDataViewItem(list.m_objects_model->GetItemById(0));
    }
}

void ObjectList::del_subobject_item(wxDataViewItem &item) {
    const ItemType type = m_objects_model->GetItemType(item);
    const int obj_idx = m_objects_model->GetObjectIdByItem(item);
    if (type & itLayer)
        del_layer_from_object(obj_idx, m_objects_model->GetLayerRangeByItem(item));
    else if (type & itLayerRoot)
        del_layers_from_object(obj_idx);
    m_objects_model->Delete(item);
}

static Json run_sequence(const Json &sequence) {
    ObjectList list;
    wxGetApp().preset_bundle->printers.preset.config.reset();
    wxGetApp().preset_bundle->prints.preset.config.reset();
    wxGetApp().plater()->snapshots.clear();
    wxGetApp().plater()->prevented = 0;
    g_errors.clear();
    list.model = ObjectDataViewModel{};
    list.m_clipboard.reset();
    list.m_objects_storage.clear();
    list.selection = wxDataViewItem{};
    list.changed_count = 0;

    const Json &printer = sequence.at("printer");
    set_float_list(wxGetApp().preset_bundle->printers.preset.config, "min_layer_height", printer.at("min_layer_height"));
    set_float_list(wxGetApp().preset_bundle->printers.preset.config, "max_layer_height", printer.at("max_layer_height"));
    set_float_list(wxGetApp().preset_bundle->printers.preset.config, "nozzle_diameter", printer.at("nozzle_diameter"));
    wxGetApp().preset_bundle->prints.preset.config.set_key_value(
        "layer_height", new ConfigOptionFloat(sequence.value("global_layer_height", 0.2)));
    wxGetApp().preset_bundle->prints.preset.config.set_key_value(
        "enable_mixed_color_sublayer", new ConfigOptionBool(sequence.value("enable_mixed_color_sublayer", false)));

    auto object = std::make_unique<ModelObject>();
    if (sequence.contains("object_layer_height"))
        object->config.set_key_value("layer_height", new ConfigOptionFloat(sequence.at("object_layer_height").get<double>()));
    if (sequence.contains("object_extruder"))
        object->config.set_key_value("extruder", new ConfigOptionInt(sequence.at("object_extruder").get<int>()));
    for (const Json &range : sequence.at("ranges")) {
        t_layer_height_range bounds{range.at("min").get<double>(), range.at("max").get<double>()};
        for (auto it = range.at("options").begin(); it != range.at("options").end(); ++it)
            set_option(object->layer_config_ranges[bounds], it.key(), it.value());
    }
    list.m_objects_storage.push_back(object.get());
    const int object_item = list.m_objects_model->add_node(itObject, 0, 0);
    if (!object->layer_config_ranges.empty()) {
        const int root_item = list.m_objects_model->add_node(itLayerRoot, 0, object_item);
        for (const auto &[range, config] : object->layer_config_ranges)
            list.m_objects_model->add_node(itLayer, 0, root_item, range);
    }
    list.selection = wxDataViewItem(object_item);
    list.m_selected_object_id = 0;
    const Json initial_ranges = ranges_json(list.object(0)->layer_config_ranges);

    Json results = Json::array();
    for (const Json &op : sequence.at("ops")) {
        const std::string kind = op.at("op").get<std::string>();
        Json result = {{"op", kind}};
        if (kind == "layers_editing") {
            set_selection(list, "object", {0, 0});
            list.layers_editing();
            result["result"] = nullptr;
        } else if (kind == "edit_bounds") {
            const t_layer_height_range range{op.at("range")[0].get<double>(), op.at("range")[1].get<double>()};
            const t_layer_height_range next{op.at("new")[0].get<double>(), op.at("new")[1].get<double>()};
            list.m_selected_object_id = 0;
            set_selection(list, op.value("selection", "layer"), range);
            result["result"] = list.edit_layer_range(range, next, op.value("dont_update_ui", false));
        } else if (kind == "edit_height") {
            const t_layer_height_range range{op.at("range")[0].get<double>(), op.at("range")[1].get<double>()};
            list.m_selected_object_id = 0;
            set_selection(list, op.value("selection", "layer"), range);
            result["result"] = list.edit_layer_range(range, op.at("height").get<double>());
        } else if (kind == "add_after_current") {
            const t_layer_height_range range{op.at("range")[0].get<double>(), op.at("range")[1].get<double>()};
            list.m_selected_object_id = 0;
            set_selection(list, op.value("selection", "root"), range);
            list.add_layer_range_after_current(range);
            result["result"] = nullptr;
        } else if (kind == "delete") {
            const t_layer_height_range range{op.at("range")[0].get<double>(), op.at("range")[1].get<double>()};
            list.m_selected_object_id = 0;
            set_selection(list, op.value("selection", "layer"), range);
            list.del_layer_range(range);
            result["result"] = nullptr;
        } else if (kind == "delete_all") {
            list.del_layers_from_object(0);
            list.m_objects_model->Delete(wxDataViewItem(list.m_objects_model->GetLayerRootItem(wxDataViewItem(object_item))));
            result["result"] = nullptr;
        } else if (kind == "can_add") {
            const t_layer_height_range range{op.at("range")[0].get<double>(), op.at("range")[1].get<double>()};
            list.m_selected_object_id = 0;
            set_selection(list, "root", range);
            result["result"] = list.can_add_new_range_after_current(range).value;
        } else if (kind == "copy") {
            const t_layer_height_range range{op.at("range")[0].get<double>(), op.at("range")[1].get<double>()};
            set_selection(list, op.value("selection", "root"), range);
            list.copy_layers_to_clipboard();
            result["result"] = nullptr;
        } else if (kind == "paste") {
            set_selection(list, "object", {0, 0});
            list.paste_layers_into_list();
            result["result"] = nullptr;
        } else if (kind == "parse") {
            LayerRangeEditor editor;
            editor.m_valid_value = op.at("valid").get<std::string>();
            editor.m_value = op.at("text").get<std::string>();
            const double value = editor.get_value();
            result["value"] = value;
            result["text"] = editor.m_value.value;
            result["errors"] = g_errors;
            g_errors.clear();
        }
        result["ranges"] = ranges_json(list.object(0)->layer_config_ranges);
        results.push_back(result);
    }
    Json out = {
        {"initial_ranges", initial_ranges},
        {"ranges", ranges_json(list.object(0)->layer_config_ranges)},
        {"snapshots", wxGetApp().plater()->snapshots},
        {"results", results},
    };
    return out;
}

int main(int argc, char **argv) {
    if (argc != 3) {
        std::cerr << "usage: layer-ranges-probe input.json output.json\n";
        return 2;
    }
    try {
        std::ifstream input(argv[1]);
        if (!input)
            throw std::runtime_error(std::string("cannot open ") + argv[1]);
        Json request;
        input >> request;
        Json result = {{"source_pin", ORCA_SOURCE_PIN}, {"sequences", Json::array()}};
        for (const Json &sequence : request.at("sequences"))
            result["sequences"].push_back(run_sequence(sequence));
        result["key_sets"] = {
            {"print_options", k_print_options},
            {"object_class", k_object_class_keys},
            {"region_class", k_region_class_keys},
            {"layout_strings", k_layout_strings},
        };
        std::ofstream output(argv[2]);
        if (!output)
            throw std::runtime_error(std::string("cannot open ") + argv[2]);
        output << result.dump() << '\n';
        return 0;
    } catch (const std::exception &error) {
        std::cerr << "layer-ranges-probe: " << error.what() << '\n';
        return 1;
    }
}
