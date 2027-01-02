#pragma once
#include <string>
std::string data_dir();
std::string resources_dir();
inline std::string encode_path(const std::string &path) { return path; }
