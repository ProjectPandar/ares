#define NANOSVG_IMPLEMENTATION
#include <nanosvg/nanosvg.h>
#define NANOSVGRAST_IMPLEMENTATION
#include <nanosvg/nanosvgrast.h>
#include "libslic3r/BuildVolume.hpp"
#include "libslic3r/Config.hpp"
#include "libslic3r/Model.hpp"
#include "libslic3r/Point.hpp"
#include "libslic3r/Polygon.hpp"
#include "libslic3r/libslic3r.h"
#include <boost/any.hpp>
#include <boost/algorithm/string/predicate.hpp>
#include <nlohmann/json.hpp>
#include <fstream>
#include <iostream>
#include <map>
#include <memory>
#include <string>
#include <vector>

using Json = nlohmann::json;

namespace Slic3r { namespace GUI {

struct wxString {
    std::string s;
    wxString() = default;
    wxString(const char *v) : s(v ? v : "") {}
    wxString(const std::string &v) : s(v) {}
    wxString ToUTF8() const { return *this; }
    const char *data() const { return s.c_str(); }
    const char *c_str() const { return s.c_str(); }
};
#define _L(x) wxString(x)
struct wxWindow {};
static const int wxID_OK = 1;
static const int wxID_CANCEL = 0;
static const int wxFD_OPEN = 1;
static const int wxFD_FILE_MUST_EXIST = 2;
static const int FT_STL = 0;
static const int FT_TEX = 1;
struct wxFileDialog {
    static std::string next_path;
    explicit wxFileDialog(wxWindow *, wxString, wxString, wxString, wxString, int) {}
    int ShowModal() { return next_path.empty() ? wxID_CANCEL : wxID_OK; }
    wxString GetPath() const { return wxString(next_path); }
};
struct wxBusyCursor {};
struct wxSimplebook { int selection = 0; int GetSelection() const { return selection; } void SetSelection(int s) { selection = s; } };
using ComboBox = struct {};
static std::string g_errors;
static wxString file_wildcards(int) { return wxString(""); }
static void show_error(wxWindow *, wxString message) { g_errors += message.s + "\n"; }
std::string wxFileDialog::next_path;

struct ConfigOptionsGroup {
    std::map<std::string, boost::any> values;
    boost::any get_value(const std::string &key) {
        auto it = values.find(key);
        if (it == values.end()) throw std::runtime_error("missing option");
        return it->second;
    }
};
using ConfigOptionsGroupShp = std::shared_ptr<ConfigOptionsGroup>;

class BedShape {
public:
    enum class PageType { Rectangle, Circle, Custom };
    explicit BedShape(const Pointfs &points);
    static wxString get_name(PageType type);
    PageType get_page_type();
    bool is_custom() { return m_build_volume.type() == BuildVolume_Type::Convex || m_build_volume.type() == BuildVolume_Type::Custom; }
private:
    BuildVolume m_build_volume;
};

class BedShapePanel : public wxWindow {
public:
    static const std::string NONE;
    wxSimplebook *m_shape_options_book = nullptr;
    std::vector<ConfigOptionsGroupShp> m_optgroups;
    Pointfs m_shape;
    Pointfs m_loaded_shape;
    std::string m_custom_texture;
    std::string m_custom_model;
    void update_preview() {}
    void update_shape();
    void load_stl();
    void load_texture();
    void load_model();
    std::string texture() const { return m_custom_texture == "None" ? "" : m_custom_texture; }
    std::string model() const { return m_custom_model == "None" ? "" : m_custom_model; }
};
const std::string BedShapePanel::NONE = "None";

}} // namespace Slic3r::GUI

using namespace Slic3r;
using namespace Slic3r::GUI;

#include "bed-shape-cut.inc"

static Json points_json(const Pointfs &points) {
    Json out = Json::array();
    for (const Vec2d &p : points) out.push_back({p.x(), p.y()});
    return out;
}

static Pointfs points_from(const Json &input) {
    Pointfs out;
    for (const Json &p : input) out.emplace_back(p.at(0).get<double>(), p.at(1).get<double>());
    return out;
}

static BedShapePanel make_panel() {
    BedShapePanel panel;
    panel.m_shape_options_book = new wxSimplebook{};
    for (int i = 0; i < 3; ++i) panel.m_optgroups.push_back(std::make_shared<ConfigOptionsGroup>());
    panel.m_custom_texture = BedShapePanel::NONE;
    panel.m_custom_model = BedShapePanel::NONE;
    return panel;
}

static void set_rectangle(BedShapePanel &panel, const Json &request) {
    auto group = panel.m_optgroups[0];
    if (request.contains("rect_size"))
        group->values["rect_size"] = Vec2d(request["rect_size"][0].get<double>(), request["rect_size"][1].get<double>());
    if (request.contains("rect_origin"))
        group->values["rect_origin"] = Vec2d(request["rect_origin"][0].get<double>(), request["rect_origin"][1].get<double>());
}
static void set_circle(BedShapePanel &panel, const Json &request) {
    auto group = panel.m_optgroups[1];
    if (request.contains("diameter"))
        group->values["diameter"] = request["diameter"].get<double>();
}

int main(int argc, char **argv) {
    if (argc != 3) {
        std::cerr << "usage: bed-shape-probe input.json output.json\n";
        return 2;
    }
    try {
        std::ifstream input(argv[1]);
        if (!input) throw std::runtime_error(std::string("cannot open ") + argv[1]);
        Json request;
        input >> request;
        Json result = Json::object();

        Json classifications = Json::array();
        for (const Json &item : request.value("classify", Json::array())) {
            Pointfs points = points_from(item.at("points"));
            {
                double area = 0.0;
                if (points.size() >= 3) {
                    Vec2d prev = points.back();
                    for (const Vec2d &cur : points) {
                        area += prev.x() * cur.y() - prev.y() * cur.x();
                        prev = cur;
                    }
                }
                if (area < 0.0) std::reverse(points.begin(), points.end());
            }
            BedShape shape(points);
            BuildVolume volume(points, 0.0, {}, {});
            const char *type = volume.type() == BuildVolume_Type::Rectangle ? "rectangle" :
                volume.type() == BuildVolume_Type::Circle ? "circle" :
                volume.type() == BuildVolume_Type::Convex ? "convex" :
                volume.type() == BuildVolume_Type::Custom ? "custom" : "invalid";
            classifications.push_back({
                {"name", item.value("name", "")},
                {"page", int(shape.get_page_type())},
                {"page_name", shape.get_name(shape.get_page_type()).s},
                {"volume_type", type},
                {"bbox_size", {volume.bounding_volume().size().x(), volume.bounding_volume().size().y()}},
                {"bbox_min", {volume.bounding_volume().min.x(), volume.bounding_volume().min.y()}},
                {"circle_diameter", 2.0 * unscaled<double>(volume.circle().radius)},
            });
        }
        result["classify"] = classifications;

        Json shapes = Json::array();
        for (const Json &item : request.value("shapes", Json::array())) {
            BedShapePanel panel = make_panel();
            int page = item.value("page", 0);
            panel.m_shape_options_book->selection = page;
            set_rectangle(panel, item);
            set_circle(panel, item);
            if (item.contains("rect_size")) panel.m_optgroups[0]->values["rect_size"] = Vec2d(item["rect_size"][0].get<double>(), item["rect_size"][1].get<double>());
            if (item.contains("rect_origin")) panel.m_optgroups[0]->values["rect_origin"] = Vec2d(item["rect_origin"][0].get<double>(), item["rect_origin"][1].get<double>());
            if (item.contains("previous_shape")) panel.m_shape = points_from(item["previous_shape"]);
            if (item.contains("loaded_shape")) panel.m_loaded_shape = points_from(item["loaded_shape"]);
            g_errors.clear();
            panel.update_shape();
            Json actions = Json::array();
            for (const Json &action : item.value("actions", Json::array())) {
                std::string kind = action.value("op", "");
                if (kind == "update") panel.update_shape();
                else if (kind == "load_stl") {
                    wxFileDialog::next_path = action.value("path", "");
                    g_errors.clear();
                    panel.load_stl();
                    actions.push_back({{"op", kind}, {"errors", g_errors}, {"shape", points_json(panel.m_shape)}, {"loaded", points_json(panel.m_loaded_shape)}});
                    g_errors.clear();
                } else if (kind == "load_texture") {
                    wxFileDialog::next_path = action.value("path", "");
                    g_errors.clear();
                    panel.load_texture();
                    actions.push_back({{"op", kind}, {"errors", g_errors}, {"texture", panel.texture()}});
                    g_errors.clear();
                } else if (kind == "load_model") {
                    wxFileDialog::next_path = action.value("path", "");
                    g_errors.clear();
                    panel.load_model();
                    actions.push_back({{"op", kind}, {"errors", g_errors}, {"model", panel.model()}});
                    g_errors.clear();
                } else if (kind == "remove_texture") {
                    panel.m_custom_texture = BedShapePanel::NONE;
                    actions.push_back({{"op", kind}, {"texture", panel.texture()}});
                } else if (kind == "remove_model") {
                    panel.m_custom_model = BedShapePanel::NONE;
                    actions.push_back({{"op", kind}, {"model", panel.model()}});
                } else if (kind == "update_shape") {
                    panel.update_shape();
                    actions.push_back({{"op", kind}, {"shape", points_json(panel.m_shape)}});
                }
            }
            shapes.push_back({
                {"name", item.value("name", "")},
                {"shape", points_json(panel.m_shape)},
                {"errors", g_errors},
                {"actions", actions},
            });
        }
        result["shapes"] = shapes;

        std::ofstream output(argv[2]);
        if (!output) throw std::runtime_error(std::string("cannot open ") + argv[2]);
        output << result.dump() << '\n';
        return 0;
    } catch (const std::exception &error) {
        std::cerr << "bed-shape-probe: " << error.what() << '\n';
        return 1;
    }
}
