#define NANOSVG_IMPLEMENTATION
#include <nanosvg/nanosvg.h>
#include "libslic3r/PresetBundle.hpp"
#include "libslic3r/Preset.hpp"
#include "libslic3r/PublishSettings.hpp"
#include "libslic3r/Format/bbs_3mf.hpp"
#include "libslic3r/Model.hpp"
#include "libslic3r/PrintConfig.hpp"
#include "libslic3r/Config.hpp"
#include "libslic3r/Utils.hpp"
#include "libslic3r/AppConfig.hpp"
#include "nlohmann/json.hpp"
#include <boost/algorithm/string/join.hpp>
#include <fstream>
#include <iostream>
#include <sstream>

using Json = nlohmann::json;
using namespace Slic3r;

static Json read_json(const char *path)
{
    std::ifstream in(path);
    Json value;
    in >> value;
    return value;
}

static std::string read_file(const char *path)
{
    std::ifstream in(path, std::ios::binary);
    std::ostringstream out;
    out << in.rdbuf();
    return out.str();
}

static Json settings(const DynamicPrintConfig &config)
{
    Json result = Json::object();
    for (const std::string &key : config.keys()) {
        const ConfigOption *option = config.option(key);
        if (option == nullptr)
            continue;
        if (option->is_vector())
            result[key] = dynamic_cast<const ConfigOptionVectorBase *>(option)->vserialize();
        else
            result[key] = option->serialize();
    }
    return result;
}

static std::string joined(const Json &value, bool strings)
{
    if (value.is_string())
        return value.get<std::string>();
    std::vector<std::string> parts;
    for (const Json &item : value)
        parts.push_back(item.is_string() ? item.get<std::string>() : item.dump());
    return boost::algorithm::join(parts, strings ? ";" : ",");
}

static DynamicPrintConfig config_from(const Json &values, const DynamicPrintConfig &base)
{
    DynamicPrintConfig config(base);
    ConfigSubstitutionContext substitutions{ForwardCompatibilitySubstitutionRule::Enable};
    for (auto it = values.begin(); it != values.end(); ++it) {
        const std::string key = it.key();
        const ConfigOptionDef *def = print_config_def.get(key);
        if (def == nullptr)
            continue;
        const bool strings = def->type == coStrings || def->type == coPoints || def->type == coPointsGroups;
        const std::string token = joined(it.value(), strings);
        if (!config.has(key))
            config.set_key_value(key, def->default_value ? def->default_value->clone() : nullptr);
        try {
            config.set_deserialize(key, token, substitutions, false);
        } catch (...) {
        }
    }
    return config;
}

static Json material_json(const PublishedMaterialEntry &entry)
{
    return Json{{"filament_type", entry.filament_type},
                {"filament_vendor", entry.filament_vendor},
                {"filament_id", entry.filament_id},
                {"setting_id", entry.setting_id},
                {"preset_name", entry.preset_name},
                {"slot", entry.slot},
                {"keys", entry.keys},
                {"full", entry.full},
                {"full_keys", entry.full_keys},
                {"publish_type", entry.publish_type},
                {"publish_type_value", entry.publish_type_value},
                {"publish_color", entry.publish_color},
                {"color", entry.color}};
}

static PublishedMaterialEntry material_from(const Json &value)
{
    PublishedMaterialEntry entry;
    entry.filament_type = value.value("filament_type", std::string());
    entry.filament_vendor = value.value("filament_vendor", std::string());
    entry.filament_id = value.value("filament_id", std::string());
    entry.setting_id = value.value("setting_id", std::string());
    entry.preset_name = value.value("preset_name", std::string());
    entry.slot = value.value("slot", -1);
    entry.keys = value.value("keys", std::vector<std::string>());
    entry.full = value.value("full", false);
    entry.full_keys = value.value("full_keys", std::vector<std::string>());
    entry.publish_type = value.value("publish_type", false);
    entry.publish_type_value = value.value("publish_type_value", std::string());
    entry.publish_color = value.value("publish_color", false);
    entry.color = value.value("color", std::string());
    return entry;
}

static Json layout_json(const PublishedExtruderLayout &layout)
{
    return Json{{"extruder_ids", layout.extruder_ids}, {"variants", layout.variants}};
}

static PublishedExtruderLayout layout_from(const Json &value)
{
    PublishedExtruderLayout layout;
    if (value.contains("extruder_ids"))
        layout.extruder_ids = value["extruder_ids"].get<std::vector<int>>();
    if (value.contains("variants"))
        layout.variants = value["variants"].get<std::vector<std::string>>();
    return layout;
}

static void parse_published_block(const Json &metadata, PublishedConfig &published_config,
                                  DynamicPrintConfig &config_loaded,
                                  ConfigSubstitutionContext &config_substitutions)
{
    Model model;
    model.model_info = std::make_shared<ModelInfo>();
    for (auto it = metadata.begin(); it != metadata.end(); ++it)
        model.model_info->metadata_items[it.key()] = it.value().get<std::string>();
#include "plater_published_parse.inc"
}

static Json parse_mode(const Json &request)
{
    PublishedConfig published_config;
    DynamicPrintConfig config_loaded;
    ConfigSubstitutionContext config_substitutions{ForwardCompatibilitySubstitutionRule::Enable};
    parse_published_block(request.value("metadata", Json::object()), published_config,
                          config_loaded, config_substitutions);
    Json materials = Json::array();
    for (const PublishedMaterialEntry &entry : published_config.material_keys)
        materials.push_back(material_json(entry));
    return Json{{"published", published_config.published},
                {"published_keys", published_config.published_keys},
                {"material_keys", materials},
                {"printer_layout", layout_json(published_config.printer_layout)},
                {"print_layout", layout_json(published_config.print_layout)},
                {"config", settings(config_loaded)}};
}

static Json keys_mode(const Json &request)
{
    Json types = Json::array();
    for (const Json &value : request.value("types", Json::array()))
        types.push_back(normalize_filament_type(value.get<std::string>()));
    Json bases = Json::array();
    Json indices = Json::array();
    for (const Json &value : request.value("keys", Json::array())) {
        const std::string key = value.get<std::string>();
        bases.push_back(publish_base_key(key));
        indices.push_back(publish_key_index(key));
    }
    auto option_list = [](const std::vector<PublishablePrinterOption> &options) {
        Json result = Json::array();
        for (const PublishablePrinterOption &option : options)
            result.push_back(Json{{"key", option.key}, {"icon", option.icon}});
        return result;
    };
    Json structural = Json::array();
    for (const std::string &key : publish_structural_keys())
        structural.push_back(key);
    Json mixed = Json::array();
    for (const std::string &key : publish_mixed_keys())
        mixed.push_back(key);
    Json printer_keys = Json::array();
    for (const std::string &key : publishable_printer_keys())
        printer_keys.push_back(key);
    const std::vector<std::string>& printer_options = Preset::printer_options();
    const std::set<std::string> printer_option_set(printer_options.begin(), printer_options.end());
    const std::set<std::string>& structural_set = publish_structural_keys();
    const std::set<std::string>& mixed_set = publish_mixed_keys();
    const std::set<std::string>& publishable_set = publishable_printer_keys();
    Json classes = Json::object();
    for (const std::string &key : print_config_def.keys()) {
        classes[key] = Json{{"structural", structural_set.count(key) != 0},
                            {"publishable", publishable_set.count(key) != 0},
                            {"mixed", mixed_set.count(key) != 0},
                            {"printer", printer_option_set.count(key) != 0}};
    }
    return Json{{"structural", structural}, {"mixed", mixed},
                {"printer_keys", printer_keys},
                {"printer_options", printer_options},
                {"classes", classes},
                {"retraction", option_list(publishable_printer_retraction_options())},
                {"z_hop", option_list(publishable_printer_z_hop_options())},
                {"types", types}, {"bases", bases}, {"indices", indices}};
}

static Json filter_mode(const Json &request)
{
    DynamicPrintConfig full = DynamicPrintConfig::full_print_config();
    full = config_from(request.value("full_config", Json::object()), full);
    DynamicPrintConfig uncompacted = DynamicPrintConfig::full_print_config();
    uncompacted = config_from(request.value("uncompacted", request.value("full_config", Json::object())), uncompacted);
    std::vector<PublishedMaterialEntry> materials;
    for (const Json &item : request.value("material_keys", Json::array()))
        materials.push_back(material_from(item));
    std::vector<std::string> notices;
    publish_normalize_material_entries(materials, uncompacted, &notices);
    std::vector<std::string> keys = request.value("published_keys", std::vector<std::string>());
    DynamicPrintConfig filtered = filter_published_config(full, keys, materials);
    Json material_result = Json::array();
    for (const PublishedMaterialEntry &entry : materials)
        material_result.push_back(material_json(entry));
    return Json{{"filtered", settings(filtered)}, {"material_keys", material_result},
                {"notices", notices}};
}

static Json variant_mode(const Json &request)
{
    DynamicPrintConfig base = DynamicPrintConfig::full_print_config();
    DynamicPrintConfig config = config_from(request.value("config", Json::object()), base);
    Json columns = Json::array();
    for (const Json &slot : request.value("slots", Json::array()))
        columns.push_back(publish_filament_columns(config, slot.get<size_t>()));
    Json resolved = Json::array();
    for (const Json &slot : request.value("slots", Json::array())) {
        PublishResolvedColumn value = publish_resolved_column(config, slot.get<size_t>());
        resolved.push_back(Json{{"file_column", value.file_column ? Json(*value.file_column) : Json(nullptr)},
                                {"exact", value.exact}, {"required_variant", value.required_variant},
                                {"used_variant", value.used_variant}});
    }
    Json matches = Json::array();
    for (const Json &query : request.value("matches", Json::array())) {
        const Json &slot = query.contains("slot") ? query["slot"] : Json(nullptr);
        std::optional<size_t> result = slot.is_null()
            ? publish_match_variant(config, std::nullopt, query["variant"].get<std::string>())
            : publish_match_variant(config, slot.get<size_t>(), query["variant"].get<std::string>());
        matches.push_back(result ? Json(*result) : Json(nullptr));
    }
    return Json{{"columns", columns}, {"resolved", resolved}, {"matches", matches}};
}

static Json layout_mode(const Json &request)
{
    PublishedExtruderLayout author = layout_from(request.value("author", Json::object()));
    DynamicPrintConfig printer = config_from(request.value("receiver_printer", Json::object()),
                                             DynamicPrintConfig::full_print_config());
    DynamicPrintConfig project = config_from(request.value("receiver_project", Json::object()),
                                             DynamicPrintConfig::full_print_config());
    DynamicPrintConfig target = config_from(request.value("receiver_target", Json::object()),
                                            DynamicPrintConfig::full_print_config());
    const size_t author_index = request.value("author_index", 0u);
    std::optional<int> result;
    if (request.contains("id_key") && request.contains("variant_key")) {
        int value = resolve_published_extruder_slot(
            author, author_index, printer, project, target,
            request["id_key"].get<std::string>(), request["variant_key"].get<std::string>());
        if (value >= 0) result = value;
    } else {
        int value = resolve_published_extruder_slot(author, author_index, printer, project);
        if (value >= 0) result = value;
    }
    return Json{{"slot", result ? Json(*result) : Json(nullptr)}};
}

static Json diff_settings(const DynamicPrintConfig &before, const DynamicPrintConfig &after)
{
    Json result = Json::object();
    const Json a = settings(before);
    const Json b = settings(after);
    for (auto it = b.begin(); it != b.end(); ++it) {
        if (!a.contains(it.key()) || a[it.key()] != it.value())
            result[it.key()] = it.value();
    }
    return result;
}

static Json overlay_mode(const Json &request)
{
    const Json receiver = request.value("receiver", Json::object());
    const Json metadata = request.value("metadata", Json::object());
    PresetBundle bundle;
    if (request.value("real", false)) {
        set_data_dir(request.value("data_dir", std::string()));
        AppConfig app_config;
        if (request.contains("printer_variant")) {
            const auto &variant = request["printer_variant"];
            app_config.set_variant(variant.at(0).get<std::string>(), variant.at(1).get<std::string>(),
                                   variant.at(2).get<std::string>(), true);
        }
        for (const std::string &name :
             request.value("installed_filaments", std::vector<std::string>()))
            app_config.set(AppConfig::SECTION_FILAMENTS, name, "true");
        bundle.load_presets(app_config, ForwardCompatibilitySubstitutionRule::EnableSilent, PresetBundle::PresetPreferences(), nullptr, true);
        bundle.printers.select_preset_by_name(request.value("printer_preset", std::string()), true);
        const std::string process_preset = request.value("process_preset", std::string());
        if (!process_preset.empty())
            bundle.prints.select_preset_by_name(process_preset, true);
        bundle.update_compatible(PresetSelectCompatibleType::Never);
    }
    DynamicPrintConfig process_before = config_from(receiver.value("process_config", Json::object()),
                                                    bundle.prints.get_edited_preset().config);
    DynamicPrintConfig printer_before = config_from(receiver.value("printer_config", Json::object()),
                                                    bundle.printers.get_edited_preset().config);
    bundle.prints.get_edited_preset().config = process_before;
    bundle.printers.get_edited_preset().config = printer_before;

    std::vector<std::string> slot_names = receiver.value("slots", std::vector<std::string>());
    std::map<std::string, DynamicPrintConfig> filament_before;
    for (const Json &record : receiver.value("filament_records", Json::array())) {
        const std::string name = record.value("name", std::string());
        DynamicPrintConfig cfg = config_from(record.value("config", Json::object()),
                                             bundle.filaments.default_preset().config);
        Preset &preset = bundle.filaments.load_preset(std::string(), name, cfg, false);
        preset.filament_id = record.value("filament_id", std::string());
        preset.setting_id = record.value("setting_id", std::string());
        preset.alias = record.value("alias", std::string());
        if (record.contains("renamed_from"))
            preset.renamed_from = record["renamed_from"].get<std::vector<std::string>>();
        preset.is_visible = record.value("visible", true);
        preset.is_system = record.value("system", false);
        filament_before[name] = cfg;
    }
    for (const Json &record : request.value("extra_filaments", Json::array())) {
        const std::string name = record.value("name", std::string());
        DynamicPrintConfig cfg = config_from(record.value("config", Json::object()),
                                             bundle.filaments.default_preset().config);
        Preset &preset = bundle.filaments.load_preset(std::string(), name, cfg, false);
        preset.filament_id = record.value("filament_id", std::string());
        preset.setting_id = record.value("setting_id", std::string());
        preset.alias = record.value("alias", std::string());
        if (record.contains("renamed_from"))
            preset.renamed_from = record["renamed_from"].get<std::vector<std::string>>();
        preset.is_visible = record.value("visible", true);
        preset.is_system = false;
    }
    bundle.filament_presets = slot_names;
    if (!slot_names.empty() && bundle.filaments.find_preset(slot_names[0], false, true) != nullptr)
        bundle.filaments.select_preset_by_name(slot_names[0], true);

    DynamicPrintConfig project_before = config_from(receiver.value("project", Json::object()),
                                                    bundle.project_config);
    bundle.project_config = project_before;

    PublishedConfig published_config;
    DynamicPrintConfig config_loaded;
    ConfigSubstitutionContext config_substitutions{ForwardCompatibilitySubstitutionRule::Enable};
    parse_published_block(metadata, published_config, config_loaded, config_substitutions);
    Preset::normalize(config_loaded);
    bundle.load_config_model("published.3mf", std::move(config_loaded), Semver(), &published_config);

    Json filaments = Json::array();
    for (const std::string &name : bundle.filament_presets) {
        Preset *preset = bundle.filaments.find_preset(name, false, false);
        if (preset == nullptr) {
            filaments.push_back(Json::object());
            continue;
        }
        filaments.push_back(settings(preset->config));
    }
    Json relocations = Json::object();
    for (const auto &[from, to] : published_config.mixed_slot_relocations)
        relocations[std::to_string(from)] = to;
    return Json{{"process", diff_settings(process_before, bundle.prints.get_edited_preset().config)},
                {"printer", diff_settings(printer_before, bundle.printers.get_edited_preset().config)},
                {"filaments", filaments},
                {"slots", bundle.filament_presets},
                {"project", diff_settings(project_before, bundle.project_config)},
                {"skipped_keys", published_config.skipped_keys},
                {"material_replacements", published_config.material_replacements},
                {"mixed_slot_relocations", relocations}};
}


static PublishedMaterialEntry material_from_writer(const Json &value)
{
    if (!value.contains("material"))
        return material_from(value);
    PublishedMaterialEntry entry;
    const Json &mat = value["material"];
    entry.filament_type = mat.value("filament_type", std::string());
    entry.filament_vendor = mat.value("filament_vendor", std::string());
    entry.filament_id = mat.value("filament_id", std::string());
    entry.setting_id = mat.value("setting_id", std::string());
    entry.preset_name = mat.value("name", std::string());
    entry.slot = value.value("slot", -1);
    entry.keys = value.value("keys", std::vector<std::string>());
    entry.full = value.value("full", false);
    entry.full_keys = value.value("full_keys", std::vector<std::string>());
    entry.publish_type = value.value("publish_type", false);
    entry.publish_type_value = value.value("type", std::string());
    entry.publish_color = value.value("publish_color", false);
    entry.color = value.value("color", std::string());
    return entry;
}

static Json writer_mode(const Json &request)
{
    set_data_dir(request.value("data_dir", std::string()));
    const std::string input_path = request.value("model_3mf", std::string());
    const std::string output_path = request.value("output", std::string());
    Model model;
    DynamicPrintConfig ignored;
    ConfigSubstitutionContext load_substitutions{ForwardCompatibilitySubstitutionRule::Enable};
    PlateDataPtrs plates;
    std::vector<Preset *> loaded_presets;
    bool is_bbl = false;
    bool is_orca = false;
    Semver version;
    if (!load_bbs_3mf(input_path.c_str(), &ignored, &load_substitutions, &model, &plates,
                      &loaded_presets, &is_bbl, &is_orca, &version, nullptr,
                      LoadStrategy::LoadModel))
        throw std::runtime_error("failed to load model_3mf");
    if (!model.model_info)
        model.model_info = std::make_shared<ModelInfo>();
    if (request.contains("metadata")) {
        for (auto it = request["metadata"].begin(); it != request["metadata"].end(); ++it)
            model.model_info->metadata_items[it.key()] = it.value().get<std::string>();
    }
    DynamicPrintConfig full = DynamicPrintConfig::full_print_config();
    full = config_from(request.value("full_config", Json::object()), full);
    const std::vector<std::string> keys = request.value("published_keys", std::vector<std::string>());
    std::vector<PublishedMaterialEntry> entries;
    for (const Json &item : request.value("material_keys", Json::array()))
        entries.push_back(material_from_writer(item));
    std::vector<std::string> notices;
    publish_normalize_material_entries(entries, full, &notices);
    DynamicPrintConfig filtered = filter_published_config(full, keys, entries);
    std::string payload;
    std::vector<std::string> warnings;
    for (const std::string &key : filtered.keys()) {
        std::string value = filtered.opt_serialize(key);
        if (value.find('\n') != std::string::npos) {
            warnings.push_back("publish: dropping key \"" + key + "\" from the published payload (value contains a newline)");
            continue;
        }
        payload += key + " = " + value + "\n";
    }
    Json j = Json::array();
    for (const std::string &key : keys)
        j.push_back(key);
    Json jm = Json::array();
    for (const PublishedMaterialEntry &e : entries)
        jm.push_back({{"material",
                       {{"filament_type", e.filament_type},
                        {"filament_vendor", e.filament_vendor},
                        {"filament_id", e.filament_id},
                        {"setting_id", e.setting_id},
                        {"name", e.preset_name}}},
                      {"slot", e.slot},
                      {"keys", e.keys},
                      {"full", e.full},
                      {"full_keys", e.full_keys},
                      {"publish_type", e.publish_type},
                      {"type", e.publish_type_value},
                      {"publish_color", e.publish_color},
                      {"color", e.color}});
    model.model_info->metadata_items[ORCA_PUBLISHED_TAG] = "1";
    model.model_info->metadata_items[ORCA_PUBLISHED_KEYS_TAG] = j.dump();
    model.model_info->metadata_items[ORCA_PUBLISHED_MATERIAL_TAG] = jm.dump();
    model.model_info->metadata_items[ORCA_PUBLISHED_CONFIG_TAG] = std::move(payload);
    const auto *layout_ids = full.option<ConfigOptionInts>("printer_extruder_id");
    const auto *layout_variants = full.option<ConfigOptionStrings>("printer_extruder_variant");
    const auto *print_ids = full.option<ConfigOptionInts>("print_extruder_id");
    const auto *print_variants = full.option<ConfigOptionStrings>("print_extruder_variant");
    if (layout_ids && layout_variants && print_ids && print_variants)
        model.model_info->metadata_items[ORCA_PUBLISHED_LAYOUT_TAG] =
            Json{{"extruder_ids", layout_ids->values},
                 {"variants", layout_variants->values},
                 {"print_extruder_ids", print_ids->values},
                 {"print_variants", print_variants->values}}.dump();
    Preset project_preset(Preset::TYPE_PRINT, "ProbePreset");
    if (request.value("with_presets", false))
        loaded_presets.push_back(&project_preset);
    if (request.value("with_plate", false)) {
        PlateData *one_plate = new PlateData();
        one_plate->plate_index = 0;
        for (unsigned int object_index = 0; object_index < model.objects.size(); ++object_index)
            for (unsigned int instance_index = 0;
                 instance_index < model.objects[object_index]->instances.size(); ++instance_index)
                one_plate->objects_and_instances.emplace_back(int(object_index), int(instance_index));
        one_plate->config.set_key_value(
            "filament_map_mode", new ConfigOptionEnum<FilamentMapMode>(fmmAutoForFlush));
        plates.push_back(one_plate);
    }
    StoreParams params;
    params.path = output_path;
    params.model = &model;
    params.plate_data_list = plates;
    params.project_presets = loaded_presets;
    params.config = &full;
    params.strategy = SaveStrategy::SplitModel | SaveStrategy::ShareMesh |
                      SaveStrategy::Silence | SaveStrategy::MinimalPublished;
    if (request.value("full_pathnames", false))
        params.strategy = params.strategy | SaveStrategy::FullPathSources;
    if (request.contains("loaded_identify_id")) {
        const int loaded_id = request.value("loaded_identify_id", 0);
        for (ModelObject *object : model.objects)
            for (ModelInstance *instance : object->instances)
                instance->loaded_id = loaded_id;
        params.strategy = params.strategy | SaveStrategy::UseLoadedId;
    }
    const bool ok = store_bbs_3mf(params);
    release_PlateData_list(plates);
    return Json{{"ok", ok},
                {"published", bbs_3mf_is_published(output_path)},
                {"notices", notices},
                {"warnings", warnings}};
}


static Json archive_mode(const Json &request)
{
    set_data_dir(request.value("data_dir", std::string()));
    const std::string path = request.value("path", std::string());
    DynamicPrintConfig config;
    ConfigSubstitutionContext substitutions{ForwardCompatibilitySubstitutionRule::Enable};
    Model model;
    PlateDataPtrs plates;
    std::vector<Preset *> presets;
    bool is_bbl = false;
    bool is_orca = false;
    Semver version;
    if (!load_bbs_3mf(path.c_str(), &config, &substitutions, &model, &plates, &presets,
                      &is_bbl, &is_orca, &version, nullptr, LoadStrategy::LoadModel))
        throw std::runtime_error("failed to load archive");
    Json metadata = Json::object();
    if (model.model_info)
        for (const auto &[key, value] : model.model_info->metadata_items)
            metadata[key] = value;
    PublishedConfig published_config;
    DynamicPrintConfig config_loaded;
    parse_published_block(metadata, published_config, config_loaded, substitutions);
    Json materials = Json::array();
    for (const PublishedMaterialEntry &entry : published_config.material_keys)
        materials.push_back(material_json(entry));
    release_PlateData_list(plates);
    return Json{{"bbs_is_published", bbs_3mf_is_published(path)},
                {"published", published_config.published},
                {"published_keys", published_config.published_keys},
                {"material_keys", materials},
                {"layout", layout_json(published_config.printer_layout)},
                {"config", settings(config_loaded)},
                {"metadata", metadata},
                {"objects", model.objects.size()}};
}

int main(int argc, char **argv)
{
    if (argc != 2) {
        std::cerr << "usage: published-load-actions <request.json>\n";
        return 2;
    }
    try {
        const Json request = read_json(argv[1]);
        const std::string mode = request.value("mode", std::string());
        Json result;
        if (mode == "parse")
            result = parse_mode(request);
        else if (mode == "keys")
            result = keys_mode(request);
        else if (mode == "filter")
            result = filter_mode(request);
        else if (mode == "variant")
            result = variant_mode(request);
        else if (mode == "layout")
            result = layout_mode(request);
        else if (mode == "overlay")
            result = overlay_mode(request);
        else if (mode == "writer")
            result = writer_mode(request);
        else if (mode == "archive")
            result = archive_mode(request);
        else
            throw std::runtime_error("unknown mode: " + mode);
        std::cout << result.dump() << "\n";
        return 0;
    } catch (const std::exception &error) {
        std::cerr << error.what() << "\n";
        return 1;
    }
}
