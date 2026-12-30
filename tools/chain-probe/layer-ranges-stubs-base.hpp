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

