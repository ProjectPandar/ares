// Where a dragged prime tower stops: the wipe tower branch of `Selection::translate`
// (Selection.cpp:1298-1324) with `PartPlate::get_shared_printable_polygon` (PartPlate.cpp:5315).
// Reads a JSON list of cases from stdin and writes one [x, y] per case in plate coordinates.
#define NANOSVG_IMPLEMENTATION
#include "nanosvg/nanosvg.h"
#include "libslic3r/BoundingBox.hpp"
#include "libslic3r/GCode/WipeTower.hpp"
#include "libslic3r/Polygon.hpp"
#include "libslic3r/PrintConfig.hpp"
#include <nlohmann/json.hpp>
#include <iomanip>
#include <iostream>
#include <vector>

using namespace Slic3r;
using Json = nlohmann::json;

static Vec2d vec2(const Json &value) { return {value.at(0).get<double>(), value.at(1).get<double>()}; }

int main()
{
    const Json cases = Json::parse(std::cin);
    std::cout << std::setprecision(17) << "[";
    bool first = true;
    for (const Json &input : cases) {
        const Vec2d origin = vec2(input.at("origin"));
        // PartPlate::set_shape moves the bed and the nozzle areas by the plate's origin.
        auto moved = [&origin](const Json &area) {
            Pointfs out;
            for (const Json &point : area)
                out.emplace_back(vec2(point) + origin);
            return out;
        };
        const Pointfs        shape = moved(input.at("printable_area"));
        std::vector<Pointfs> areas;
        for (const Json &area : input.at("extruder_printable_area"))
            areas.emplace_back(moved(area));

        Polygons bed_polys{areas.empty() ? Polygon::new_scale(shape) : get_shared_poly(areas, shape)};
        if (bed_polys.front().points.empty())
            bed_polys.front() = Polygon::new_scale(shape);

        const Json &bounds = input.at("bounds");
        const Vec2d wanted = vec2(input.at("wanted"));
        const Vec3d tower_origin(origin.x(), origin.y(), 0.);
        Vec3d       actual_displacement(wanted.x(), wanted.y(), 0.);
        BoundingBoxf3 tower_bbox(Vec3d(vec2(bounds.at(0)).x(), vec2(bounds.at(0)).y(), 0.),
                                 Vec3d(vec2(bounds.at(1)).x(), vec2(bounds.at(1)).y(), 1.));
        tower_bbox.translate(actual_displacement + tower_origin);
        BoundingBox tower_bbox2d = BoundingBox(scaled(Vec2f(tower_bbox.min[0], tower_bbox.min[1])),
                                               scaled(Vec2f(tower_bbox.max[0], tower_bbox.max[1])));
        const Vec2f offset = WipeTower::move_box_inside_polygon(tower_bbox2d, bed_polys, scaled(double(WIPE_TOWER_MARGIN)));
        actual_displacement += Vec3d(offset[0], offset[1], 0);
        std::cout << (first ? "" : ",") << "\n  [" << actual_displacement.x() << ", " << actual_displacement.y() << "]";
        first = false;
    }
    std::cout << "\n]\n";
}
