// Reference oracle for `its_quadric_edge_collapse` (original libslic3r source).
#include "QuadricEdgeCollapse.hpp"
#include <tbb/global_control.h>
#include <chrono>
#include <cstdint>
#include <cstdlib>
#include <cstring>
#include <ctime>
#include <fstream>
#include <iostream>
#include <vector>
using namespace Slic3r;
struct Cancel {};
int main(int argc, char **argv) {
    if (argc != 6) {
        std::cerr << "usage: simplify-mesh IN.raw OUT.raw TRIANGLE_COUNT MAX_ERROR|- CANCEL_AFTER\n";
        return 2;
    }
    std::ifstream in(argv[1], std::ios::binary);
    if (!in) return 3;
    uint32_t nv = 0, nt = 0;
    in.read(reinterpret_cast<char *>(&nv), 4);
    std::vector<stl_vertex> vertices(nv);
    in.read(reinterpret_cast<char *>(vertices.data()), nv * 12);
    in.read(reinterpret_cast<char *>(&nt), 4);
    std::vector<stl_triangle_vertex_indices> indices(nt);
    in.read(reinterpret_cast<char *>(indices.data()), nt * 12);
    if (!in) return 4;
    indexed_triangle_set its;
    its.vertices = std::move(vertices);
    its.indices = std::move(indices);
    const uint32_t triangle_count = static_cast<uint32_t>(std::strtoul(argv[3], nullptr, 10));
    const bool has_error = std::strcmp(argv[4], "-") != 0;
    float max_error = has_error ? std::strtof(argv[4], nullptr) : 0.0f;
    const uint64_t cancel_after = std::strtoull(argv[5], nullptr, 10);
    tbb::global_control lanes(tbb::global_control::max_allowed_parallelism, 1);
    uint64_t callback_count = 0;
    std::vector<int> progress;
    bool canceled = false;
    std::clock_t cpu_start = std::clock();
    auto wall_start = std::chrono::steady_clock::now();
    try {
        its_quadric_edge_collapse(its, triangle_count, has_error ? &max_error : nullptr,
            [&]() {
                ++callback_count;
                if (cancel_after != 0 && callback_count >= cancel_after) throw Cancel{};
            },
            [&](int p) { progress.push_back(p); });
    } catch (Cancel &) {
        canceled = true;
    }
    double cpu = double(std::clock() - cpu_start) / CLOCKS_PER_SEC;
    double wall = std::chrono::duration<double>(std::chrono::steady_clock::now() - wall_start).count();
    std::ofstream out(argv[2], std::ios::binary);
    uint32_t ov = static_cast<uint32_t>(its.vertices.size());
    uint32_t ot = static_cast<uint32_t>(its.indices.size());
    out.write(reinterpret_cast<char *>(&ov), 4);
    out.write(reinterpret_cast<char *>(its.vertices.data()), ov * 12);
    out.write(reinterpret_cast<char *>(&ot), 4);
    out.write(reinterpret_cast<char *>(its.indices.data()), ot * 12);
    std::cout << "{\"vertices\":" << ov << ",\"triangles\":" << ot << ",\"max_error_bits\":";
    if (has_error) {
        uint32_t bits;
        std::memcpy(&bits, &max_error, 4);
        std::cout << bits;
    } else {
        std::cout << "null";
    }
    std::cout << ",\"canceled\":" << (canceled ? "true" : "false")
              << ",\"callbacks\":" << callback_count << ",\"cpu\":" << cpu
              << ",\"wall\":" << wall << ",\"progress\":[";
    for (size_t i = 0; i < progress.size(); ++i)
        std::cout << (i ? "," : "") << progress[i];
    std::cout << "]}\n";
    return 0;
}
