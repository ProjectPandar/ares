#pragma once
#include "libslic3r.h"
#include <vector>
#include <Eigen/Core>
#include <Eigen/Geometry>
namespace Slic3r {
using Vec3i32 = Eigen::Matrix<int32_t, 3, 1, Eigen::DontAlign>;
using Vec3f = Eigen::Matrix<float, 3, 1, Eigen::DontAlign>;
using Vec3d = Eigen::Matrix<double, 3, 1, Eigen::DontAlign>;
using stl_vertex = Eigen::Matrix<float, 3, 1, Eigen::DontAlign>;
using stl_triangle_vertex_indices = Eigen::Matrix<int, 3, 1, Eigen::DontAlign>;
struct indexed_triangle_set {
    std::vector<stl_triangle_vertex_indices> indices;
    std::vector<stl_vertex> vertices;
};
}
