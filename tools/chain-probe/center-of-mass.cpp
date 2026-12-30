#include "libslic3r/ConnectedBodies.hpp"
#include "libslic3r/TriangleMesh.hpp"
#include "libslic3r/Point.hpp"
#include <nlohmann/json.hpp>
#include <admesh/stl.h>
#include <array>
#include <cmath>
#include <fstream>
#include <iostream>
#include <memory>
#include <string>
#include <vector>

using namespace Slic3r;
using Json = nlohmann::json;

using Mesh = indexed_triangle_set;

static std::shared_ptr<Mesh> box_mesh(const Vec3d &lo, const Vec3d &hi)
{
    auto mesh = std::make_shared<Mesh>();
    for (int i = 0; i < 8; ++i)
        mesh->vertices.emplace_back(float((i & 1) ? hi.x() : lo.x()), float((i & 2) ? hi.y() : lo.y()),
                                    float((i & 4) ? hi.z() : lo.z()));
    const int faces[12][3] = {{0, 2, 1}, {1, 2, 3}, {4, 5, 6}, {5, 7, 6}, {0, 1, 4}, {1, 5, 4},
                              {2, 6, 3}, {3, 6, 7}, {0, 4, 2}, {2, 4, 6}, {1, 3, 5}, {3, 7, 5}};
    for (const auto &face : faces)
        mesh->indices.emplace_back(face[0], face[1], face[2]);
    return mesh;
}

static Json matrix_json(const Transform3d &transform)
{
    Json rows = Json::array();
    for (int row = 0; row < 4; ++row) {
        Json values = Json::array();
        for (int column = 0; column < 4; ++column)
            values.push_back(transform.matrix()(row, column));
        rows.push_back(values);
    }
    return rows;
}

static Json vec3_json(const Vec3d &value)
{
    return Json::array({value.x(), value.y(), value.z()});
}

static Json spread_json(const Matrix3d &value)
{
    Json rows = Json::array();
    for (int row = 0; row < 3; ++row)
        rows.push_back(Json::array({value(row, 0), value(row, 1), value(row, 2)}));
    return rows;
}

static Json mass_json(const MassProperties &mass)
{
    return {{"mass", mass.mass},
            {"volume", mass.volume},
            {"center", vec3_json(mass.center)},
            {"spread", spread_json(mass.spread)}};
}

static Json bounds_json(const BoundingBoxf3 &box)
{
    return {{"defined", box.defined}, {"min", vec3_json(box.min)}, {"max", vec3_json(box.max)}};
}

static Transform3d parse_transform(const Json &value)
{
    if (value.is_null())
        return Transform3d::Identity();
    if (value.is_array() && value.size() == 16) {
        const auto rows = value.get<std::array<double, 16>>();
        Transform3d transform = Transform3d::Identity();
        for (int row = 0; row < 4; ++row)
            for (int column = 0; column < 4; ++column)
                transform.matrix()(row, column) = rows[row * 4 + column];
        return transform;
    }
    throw std::runtime_error("transform must be a 16 element row-major array");
}

static std::shared_ptr<Mesh> parse_mesh(const Json &value)
{
    if (value.contains("min") && value.contains("max")) {
        const auto lo = value["min"].get<std::array<double, 3>>();
        const auto hi = value["max"].get<std::array<double, 3>>();
        return box_mesh(Vec3d(lo[0], lo[1], lo[2]), Vec3d(hi[0], hi[1], hi[2]));
    }
    auto mesh = std::make_shared<Mesh>();
    for (const auto &vertex : value["vertices"]) {
        const auto point = vertex.get<std::array<float, 3>>();
        mesh->vertices.emplace_back(point[0], point[1], point[2]);
    }
    for (const auto &triangle : value["triangles"]) {
        const auto ids = triangle.get<std::array<int, 3>>();
        mesh->indices.emplace_back(stl_triangle_vertex_indices(ids[0], ids[1], ids[2]));
    }
    return mesh;
}

static Json solid_body_json(const SolidBody &body, const Transform3d &instance)
{
    const MassProperties moved = body.transformed(instance);
    Json hull = Json::array();
    for (const Point &point : body.hull.points)
        hull.push_back(Json::array({point.x(), point.y()}));
    return {{"mass", mass_json(moved)},
            {"local", mass_json(body)},
            {"z_min", body.z_min},
            {"z_max", body.z_max},
            {"hull", hull},
            {"box", bounds_json(body.bounding_box(instance))}};
}

static Json evaluate(const Json &request)
{
    const size_t slabs = request.value("slabs", size_t(500));
    std::vector<std::shared_ptr<Mesh>> kept_meshes;
    std::vector<MeshInPlace> solids;
    std::vector<double> densities;
    for (const auto &solid : request["solids"]) {
        kept_meshes.push_back(parse_mesh(solid["mesh"]));
        solids.emplace_back(kept_meshes.back().get(), parse_transform(solid.value("transform", Json())));
        densities.push_back(solid.value("density", 1.0));
    }
    std::vector<MeshInPlace> negatives;
    for (const auto &negative : request.value("negatives", Json::array())) {
        kept_meshes.push_back(parse_mesh(negative["mesh"]));
        negatives.emplace_back(kept_meshes.back().get(), parse_transform(negative.value("transform", Json())));
    }
    Json result = {{"slabs", slabs}, {"densities", densities}, {"solids", Json::array()}};
    for (const MeshInPlace &solid : solids)
        result["solids"].push_back(mass_json(its_mass_properties(*solid.first)));
    result["transformed"] = Json::array();
    for (const MeshInPlace &solid : solids)
        result["transformed"].push_back(mass_json(its_mass_properties(*solid.first).transformed(solid.second)));
    const std::vector<SolidBody> bodies = solid_bodies(solids, densities, negatives, slabs);
    result["bodies"] = Json::array();
    const Transform3d identity = Transform3d::Identity();
    for (const SolidBody &body : bodies)
        result["bodies"].push_back(solid_body_json(body, identity));
    result["instances"] = Json::array();
    for (const auto &instance : request.value("instances", Json::array())) {
        const Transform3d transform = parse_transform(instance.value("transform", Json()));
        const int plate = instance.value("plate", -1);
        const int solid = instance.value("solid", 0);
        Json entry = {{"plate", plate}, {"transform", matrix_json(transform)}};
        if (solid >= 0 && size_t(solid) < solids.size())
            entry["mesh_mass"] = mass_json(its_mass_properties(*solids[solid].first).transformed(transform));
        result["instances"].push_back(std::move(entry));
    }
    return result;
}

static Json box(const std::array<double, 3> &lo, const std::array<double, 3> &hi)
{
    return {{"min", lo}, {"max", hi}};
}

static Json solid(const std::array<double, 3> &lo, const std::array<double, 3> &hi, double density)
{
    return {{"mesh", box(lo, hi)}, {"density", density}};
}

static Json suite()
{
    Json cases = Json::array();
    Json one_part = {
        {"name", "one_part"},
        {"solids", Json::array({solid({-5, 0, 0}, {5, 10, 20}, 1.25)})},
        {"slabs", 500},
    };
    cases.push_back(std::move(one_part));
    Json touching = {
        {"name", "two_touching_parts"},
        {"solids", Json::array({solid({0, 0, 0}, {10, 10, 10}, 1.0),
                                solid({10, 0, 0}, {20, 10, 10}, 2.0)})},
        {"slabs", 500},
    };
    cases.push_back(std::move(touching));
    Json separate = {
        {"name", "two_separate_parts"},
        {"solids", Json::array({solid({0, 0, 0}, {10, 10, 10}, 1.0),
                                solid({12, 0, 0}, {22, 10, 10}, 2.0)})},
        {"slabs", 500},
    };
    cases.push_back(std::move(separate));
    Json overlap = {
        {"name", "overlap_different_densities"},
        {"solids", Json::array({solid({0, 0, 0}, {10, 10, 10}, 1.0),
                                solid({5, 0, 0}, {15, 10, 10}, 2.0)})},
        {"slabs", 500},
    };
    cases.push_back(std::move(overlap));
    Json negative = {
        {"name", "negative_cuts_part"},
        {"solids", Json::array({solid({0, 0, 0}, {20, 10, 10}, 1.3)})},
        {"negatives", Json::array({{{"mesh", box({8, -1, -1}, {12, 11, 11})}}})},
        {"slabs", 500},
    };
    cases.push_back(std::move(negative));
    const Json mirrored = Json::array(
        {-2.0, 0.0, 0.0, 3.0, 0.0, 1.5, 0.0, 4.0, 0.0, 0.0, 0.5, 5.0, 0.0, 0.0, 0.0, 1.0});
    Json mirrored_case = {
        {"name", "mirrored_scaled_instance"},
        {"solids", Json::array({solid({0, 0, 0}, {4, 6, 8}, 1.4)})},
        {"instances", Json::array({{{"transform", mirrored}, {"plate", 0}, {"solid", 0}}})},
        {"slabs", 500},
    };
    cases.push_back(std::move(mirrored_case));
    const Json identity = Json::array({1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
                                      0.0, 0.0, 0.0, 0.0, 1.0});
    const Json shifted = Json::array({1.0, 0.0, 0.0, 50.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
                                      0.0, 0.0, 0.0, 0.0, 1.0});
    Json plates = {
        {"name", "two_plates"},
        {"solids", Json::array({solid({0, 0, 0}, {10, 10, 10}, 1.0),
                                solid({-5, -5, 0}, {5, 5, 20}, 1.5)})},
        {"instances", Json::array({{{"transform", identity}, {"plate", 0}, {"solid", 0}},
                                   {{"transform", shifted}, {"plate", 1}, {"solid", 0}}})},
        {"slabs", 500},
    };
    cases.push_back(std::move(plates));
    return {{"cases", cases}};
}

int main(int argc, char **argv)
{
    try {
        Json request;
        if (argc > 1 && std::string(argv[1]) != "-") {
            std::ifstream stream(argv[1]);
            if (!stream)
                throw std::runtime_error(std::string("cannot open ") + argv[1]);
            stream >> request;
        } else if (argc > 1) {
            std::cin >> request;
        } else {
            request = suite();
        }
        Json result = {{"version", 1}, {"cases", Json::array()}};
        if (request.contains("cases")) {
            for (const Json &entry : request["cases"])
                result["cases"].push_back({{"name", entry.value("name", "")}, {"result", evaluate(entry)}});
        } else {
            result["cases"].push_back({{"name", request.value("name", "")}, {"result", evaluate(request)}});
        }
        std::cout << result.dump(2) << '\n';
        return 0;
    } catch (const std::exception &error) {
        std::cerr << "center-of-mass: " << error.what() << '\n';
        return 1;
    }
}
