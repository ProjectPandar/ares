#define NANOSVG_IMPLEMENTATION
#include "nanosvg/nanosvg.h"
// Upstream oracle for Simplify Model apply with keep_painting on: ModelVolume::save_painting,
// set_mesh and restore_painting, then the exact per-triangle codes of all four annotations.
#include "libslic3r/Format/bbs_3mf.hpp"
#include "libslic3r/Model.hpp"
#include "libslic3r/Preset.hpp"
#include "libslic3r/PrintConfig.hpp"
#include "libslic3r/Utils.hpp"
#include <nlohmann/json.hpp>
#include <tbb/global_control.h>
#include <cstdint>
#include <fstream>
#include <iostream>
#include <string>
#include <vector>

using namespace Slic3r;
using Json = nlohmann::json;

static Model load_model(const char *path, DynamicPrintConfig &config, En3mfType &origin, Semver &version)
{
    ConfigSubstitutionContext substitutions{ForwardCompatibilitySubstitutionRule::Enable};
    PlateDataPtrs plates;
    std::vector<Preset *> presets;
    Model model = Model::read_from_archive(
        path, &config, &substitutions, origin,
        LoadStrategy::LoadModel | LoadStrategy::LoadConfig | LoadStrategy::CheckVersion,
        &plates, &presets, &version);
    for (Preset *preset : presets)
        delete preset;
    for (PlateData *plate : plates)
        delete plate;
    return model;
}

static indexed_triangle_set read_raw(const char *path)
{
    std::ifstream in(path, std::ios::binary);
    if (!in)
        throw std::runtime_error("cannot open new mesh");
    uint32_t nv = 0, nt = 0;
    in.read(reinterpret_cast<char *>(&nv), 4);
    indexed_triangle_set its;
    its.vertices.resize(nv);
    in.read(reinterpret_cast<char *>(its.vertices.data()), nv * 12);
    in.read(reinterpret_cast<char *>(&nt), 4);
    its.indices.resize(nt);
    in.read(reinterpret_cast<char *>(its.indices.data()), nt * 12);
    if (!in)
        throw std::runtime_error("truncated new mesh");
    return its;
}

static Json map_of(const FacetsAnnotation &annotation, int triangles)
{
    Json map = Json::object();
    for (int i = 0; i < triangles; ++i) {
        std::string codes = annotation.get_triangle_as_string(i);
        if (!codes.empty())
            map[std::to_string(i)] = std::move(codes);
    }
    return map;
}

int main(int argc, char **argv)
{
    if (argc != 7 || std::string(argv[1]) != "simplify-with-keep-painting") {
        std::cerr << "usage: simplify-paint simplify-with-keep-painting IN.3mf NEW.raw OUT.json RESOURCES DATA\n";
        return 2;
    }
    tbb::global_control lanes(tbb::global_control::max_allowed_parallelism, 1);
    Json result = {{"schema", 1}, {"ok", false}};
    try {
        set_resources_dir(argv[5]);
        set_data_dir(argv[6]);
        set_temporary_dir(argv[6]);
        DynamicPrintConfig config;
        En3mfType origin = En3mfType::From_Other;
        Semver version;
        Model model = load_model(argv[2], config, origin, version);
        if (model.objects.empty() || model.objects.front()->volumes.empty())
            throw std::runtime_error("fixture has no object volume");
        ModelVolume *volume = model.objects.front()->volumes.front();
        auto saved = volume->save_painting();
        indexed_triangle_set its = read_raw(argv[3]);
        const int triangles = static_cast<int>(its.indices.size());
        volume->set_mesh(std::move(its));
        volume->restore_painting(saved);
        result["supported"] = map_of(volume->supported_facets, triangles);
        result["seam"] = map_of(volume->seam_facets, triangles);
        result["mmu"] = map_of(volume->mmu_segmentation_facets, triangles);
        result["fuzzy"] = map_of(volume->fuzzy_skin_facets, triangles);
        result["triangles"] = triangles;
        result["ok"] = true;
    } catch (const std::exception &error) {
        result["error"] = error.what();
    }
    std::ofstream out(argv[4]);
    out << result.dump() << '\n';
    return result["ok"].get<bool>() ? 0 : 1;
}
