#define NANOSVG_IMPLEMENTATION
#include "nanosvg/nanosvg.h"
#include "primitives-source-pin.hpp"
#include "libslic3r/Orient.hpp"
#include "libslic3r/PrintConfig.hpp"
#include "libslic3r/TriangleMesh.hpp"
#include <nlohmann/json.hpp>
#include <tbb/global_control.h>
#include <cstdint>
#include <cstring>
#include <fstream>
#include <iostream>
#include <string>
#include <vector>

using namespace Slic3r;
using Json = nlohmann::json;

#include "primitives-extracted.inc"

static FanDirection parse_fan_direction(const std::string &name)
{
    if (name == "undefine")
        return FanDirection::fdUndefine;
    if (name == "left")
        return FanDirection::fdLeft;
    if (name == "right")
        return FanDirection::fdRight;
    if (name == "both")
        return FanDirection::fdBoth;
    throw std::runtime_error("unknown fan direction " + name);
}

static uint32_t float_bits(float value)
{
    uint32_t bits = 0;
    std::memcpy(&bits, &value, sizeof(bits));
    return bits;
}

int main(int argc, char **argv)
{
    if (argc != 3) {
        std::cerr << "usage: primitives-probe <cases-in.json> <result-out.json>\n";
        return 2;
    }
    tbb::global_control tbb_control(tbb::global_control::max_allowed_parallelism, 1);
    std::ifstream input(argv[1]);
    if (!input)
        throw std::runtime_error(std::string("cannot open ") + argv[1]);
    Json cases = Json::parse(input);
    Json results = Json::array();
    for (const Json &item : cases) {
        const std::string shape = item.at("shape").get<std::string>();
        const std::vector<double> size = item.at("size").get<std::vector<double>>();
        const std::string fan_name = item.at("fan_dir").get<std::string>();
        const FanDirection fan_dir = parse_fan_direction(fan_name);
        TriangleMesh mesh = create_mesh(shape, size, BoundingBoxf3());
        if (shape != "Cube")
            orientation::orient_for_cooling(mesh, fan_dir);
        Json vertex_bits = Json::array();
        for (const auto &vertex : mesh.its.vertices)
            for (int axis = 0; axis < 3; ++axis)
                vertex_bits.push_back(float_bits(vertex[axis]));
        Json indices = Json::array();
        for (const auto &triangle : mesh.its.indices)
            for (int axis = 0; axis < 3; ++axis)
                indices.push_back(static_cast<uint32_t>(triangle[axis]));
        results.push_back({
            {"shape", shape},
            {"size", size},
            {"fan_dir", fan_name},
            {"vertex_bits", vertex_bits},
            {"indices", indices},
        });
    }
    std::ofstream output(argv[2]);
    if (!output)
        throw std::runtime_error(std::string("cannot write ") + argv[2]);
    output << Json{
        {"source_pin", ORCA_SOURCE_PIN},
        {"cases", results},
    }.dump();
    return 0;
}
