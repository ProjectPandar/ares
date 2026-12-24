#pragma once

static std::string read_bytes(const char *path)
{
    std::ifstream stream(path, std::ios::binary);
    if (!stream)
        throw std::runtime_error(std::string("cannot open ") + path);
    return {std::istreambuf_iterator<char>(stream), std::istreambuf_iterator<char>()};
}

static std::string sha1_bytes(const std::string &bytes)
{
    boost::uuids::detail::sha1 hash;
    hash.process_bytes(bytes.data(), bytes.size());
    boost::uuids::detail::sha1::digest_type digest;
    hash.get_digest(digest);
    std::ostringstream out;
    out << std::hex << std::setfill('0');
    for (auto part : digest)
        out << std::setw(2) << static_cast<unsigned int>(part);
    return out.str();
}

static std::string digest_hex(boost::uuids::detail::sha1::digest_type &digest)
{
    std::ostringstream out;
    out << std::hex << std::setfill('0');
    for (auto part : digest)
        out << std::setw(2) << static_cast<unsigned int>(part);
    return out.str();
}

static std::string mesh_sha1(const indexed_triangle_set &mesh)
{
    boost::uuids::detail::sha1 hash;
    auto word = [&](uint32_t value) {
        for (int shift = 0; shift < 32; shift += 8)
            hash.process_byte(static_cast<unsigned char>(value >> shift));
    };
    for (const auto &vertex : mesh.vertices)
        for (int axis = 0; axis < 3; ++axis) {
            uint32_t bits;
            const float value = vertex[axis];
            std::memcpy(&bits, &value, sizeof(bits));
            word(bits);
        }
    for (const auto &triangle : mesh.indices)
        for (int axis = 0; axis < 3; ++axis)
            word(static_cast<uint32_t>(triangle[axis]));
    boost::uuids::detail::sha1::digest_type digest;
    hash.get_digest(digest);
    return digest_hex(digest);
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

static Json object_json(const ModelObject &object)
{
    Json volumes = Json::array();
    for (const ModelVolume *volume : object.volumes) {
        const indexed_triangle_set &mesh = volume->mesh().its;
        const auto bounds = volume->mesh().transformed_bounding_box(object.instances.front()->get_matrix() * volume->get_matrix());
        volumes.push_back({
            {"name", volume->name},
            {"type", static_cast<int>(volume->type())},
            {"vertices", mesh.vertices.size()},
            {"triangles", mesh.indices.size()},
            {"mesh_sha1_f32le_indices_u32le", mesh_sha1(mesh)},
            {"transform", matrix_json(volume->get_matrix())},
            {"bed_bounds", {{bounds.min.x(), bounds.max.x()}, {bounds.min.y(), bounds.max.y()},
                            {bounds.min.z(), bounds.max.z()}}},
        });
    }
    Json instances = Json::array();
    for (const ModelInstance *instance : object.instances)
        instances.push_back(matrix_json(instance->get_matrix()));
    return {{"name", object.name}, {"volumes", volumes}, {"instances", instances},
            {"bed_z_min", object.min_z()}, {"bed_z_max", object.max_z()}};
}

static void store_project(const char *path, Model &model, DynamicPrintConfig &config)
{
    PlateData plate;
    plate.plate_index = 0;
    for (int object = 0; object < static_cast<int>(model.objects.size()); ++object)
        for (int instance = 0; instance < static_cast<int>(model.objects[object]->instances.size()); ++instance)
            plate.objects_and_instances.emplace_back(object, instance);
    StoreParams params;
    params.path = path;
    params.model = &model;
    params.config = &config;
    params.plate_data_list = {&plate};
    params.strategy = SaveStrategy::Silence | SaveStrategy::SplitModel;
    if (!store_bbs_3mf(params))
        throw std::runtime_error("store_bbs_3mf failed");
}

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

// Whole-selection world bounding box of one object, as Selection::get_bounding_box
// reports it for a fully selected object (model-part volumes through the
// instance x volume matrices).
static BoundingBoxf3 object_world_bbox(const ModelObject &object)
{
    BoundingBoxf3 bbox;
    for (const ModelInstance *instance : object.instances) {
        for (const ModelVolume *volume : object.volumes) {
            if (!volume->is_model_part())
                continue;
            bbox.merge(volume->mesh().transformed_bounding_box(instance->get_matrix() * volume->get_matrix()));
        }
    }
    return bbox;
}

static Json bbox_json(const BoundingBoxf3 &bbox)
{
    return {{"min", {bbox.min.x(), bbox.min.y(), bbox.min.z()}},
            {"max", {bbox.max.x(), bbox.max.y(), bbox.max.z()}},
            {"center", {(bbox.min.x() + bbox.max.x()) * 0.5, (bbox.min.y() + bbox.max.y()) * 0.5,
                        (bbox.min.z() + bbox.max.z()) * 0.5}}};
}

// Plate 0 centre origin: PartPlate::get_center_origin (PartPlate.cpp:4258-4268)
// is the centre of the plate bounding box. For the single standard plate in
// this fixture that box is the printable_area polygon box (get_bed_shape,
// PrintConfig.cpp:13810) from the project config.
static Vec3d plate0_center(const DynamicPrintConfig &config, Json *bed_shape_json)
{
    const Points bed = get_bed_shape(config);
    if (bed.empty())
        throw std::runtime_error("project config has no printable_area");
    double min_x = unscale<double>(bed.front().x()), max_x = min_x;
    double min_y = unscale<double>(bed.front().y()), max_y = min_y;
    Json points = Json::array();
    for (const auto &point : bed) {
        const double x = unscale<double>(point.x());
        const double y = unscale<double>(point.y());
        points.push_back({x, y});
        min_x = std::min(min_x, x);
        max_x = std::max(max_x, x);
        min_y = std::min(min_y, y);
        max_y = std::max(max_y, y);
    }
    if (bed_shape_json != nullptr)
        *bed_shape_json = points;
    return Vec3d((min_x + max_x) * 0.5, (min_y + max_y) * 0.5, 0.0);
}

// Reproduces the model-data half of the Drop menu action for a fully
// selected object (instance mode):
//   GUI_Factories.cpp:2478-2496 append_menu_item_drop -> Plater::drop_selection
//   Plater.cpp:10936-10939 priv::drop_selection -> View3D::drop_selected
//   (GUI_Preview.cpp:196-200) -> GLCanvas3D::do_drop (GLCanvas3D.cpp:6033-6039)
//   -> Selection::drop (Selection.cpp:575-595): min_z = get_drop_min_z(),
//   no-op when |min_z| < -SINKING_Z_THRESHOLD (0.001, Model.hpp:1967), else
//   translate (0,0,-min_z) then do_move. Instance-mode get_drop_min_z
//   (Selection.cpp:555-568) is the min over selected instances of
//   ModelObject::get_instance_min_z (Model.cpp:2491-2527: model-part hull
//   vertices through the offset-free instance x volume matrices, plus the
//   instance offset Z; empty hull falls back to the mesh). Selection::drop
//   itself applies no auto_drop gate (that gate guards do_move's post-move
//   drop, Selection.cpp:126-150 in Ares). Snapshot/selection/notification
//   work is GUI-only and skipped.
// Model.cpp:1923-1935 translate_instances/translate_instance adds the vector
// to each instance offset.
