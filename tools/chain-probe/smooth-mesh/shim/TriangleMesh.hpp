#pragma once
#include <Eigen/Core>
#include <vector>
namespace Slic3r {
using Vec3f = Eigen::Vector3f;
using Vec3i32 = Eigen::Vector3i;
struct indexed_triangle_set {
    std::vector<Vec3f> vertices;
    std::vector<Vec3i32> indices;
};
class TriangleMesh {
public:
    TriangleMesh() = default;
    explicit TriangleMesh(const indexed_triangle_set &m) : its(m) {}
    indexed_triangle_set its;
};
}
