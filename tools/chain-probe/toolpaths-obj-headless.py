from pathlib import Path

p = Path('src/libvgcode/src/ViewerImpl.cpp')
s = p.read_text()
old = "void ViewerImpl::init(const std::string& opengl_context_version)\n{\n    if (m_initialized)\n        return;\n"
new = old + """#ifdef VGCODE_HEADLESS_PROBE
    (void) opengl_context_version;
    m_initialized = true;
    return;
#endif
"""
assert old in s
s = s.replace(old, new, 1)

old = "    if (!positions.empty()) {\n#ifdef ENABLE_OPENGL_ES"
new = "    if (!positions.empty()) {\n#ifndef VGCODE_HEADLESS_PROBE\n#ifdef ENABLE_OPENGL_ES"
assert old in s
s = s.replace(old, new, 1)
old = "#endif // ENABLE_OPENGL_ES\n    }\n\n    update_view_full_range();\n    m_view_range.set_visible(m_view_range.get_enabled());\n    update_colors();\n    update_enabled_entities();\n}"
assert old in s
s = s.replace(old, "#endif // ENABLE_OPENGL_ES\n#endif // VGCODE_HEADLESS_PROBE\n    }\n\n    update_view_full_range();\n    m_view_range.set_visible(m_view_range.get_enabled());\n    update_colors();\n    update_enabled_entities();\n}", 1)

old = "void ViewerImpl::update_colors_texture()\n{\n"
assert old in s
s = s.replace(old, old + "#ifdef VGCODE_HEADLESS_PROBE\n    return;\n#endif\n", 1)

old = "    // update gpu buffer for enabled segments\n    assert(m_enabled_segments_buf_id > 0);"
assert old in s
s = s.replace(old, "    // update gpu buffer for enabled segments\n#ifndef VGCODE_HEADLESS_PROBE\n    assert(m_enabled_segments_buf_id > 0);", 1)
old = "    glsafe(glBindBuffer(GL_TEXTURE_BUFFER, 0));\n#endif // ENABLE_OPENGL_ES\n\n    m_settings.update_enabled_entities = false;"
assert old in s
s = s.replace(old, "    glsafe(glBindBuffer(GL_TEXTURE_BUFFER, 0));\n#endif // VGCODE_HEADLESS_PROBE\n#endif // ENABLE_OPENGL_ES\n\n    m_settings.update_enabled_entities = false;", 1)

old = "void ViewerImpl::render(const Mat4x4& view_matrix, const Mat4x4& projection_matrix)\n{\n    apply_pending_updates();\n"
assert old in s
s = s.replace(old, old + "#ifdef VGCODE_HEADLESS_PROBE\n    (void) view_matrix; (void) projection_matrix;\n    return;\n#endif\n", 1)
p.write_text(s)

# CMake: add headless libvgcode and probe executable.
p = Path('CMakeLists.txt')
s = p.read_text()
needle = "add_subdirectory(src)\n"
assert needle in s
s = s.replace(needle, needle + """
find_package(OpenCV REQUIRED COMPONENTS core imgproc imgcodecs)
if(NOT TARGET opencv_world)
    add_library(opencv_world INTERFACE)
    target_link_libraries(opencv_world INTERFACE opencv_core opencv_imgproc opencv_imgcodecs)
endif()
find_package(EXPAT REQUIRED MODULE)
add_library(glad STATIC src/glad/src/gl.c)
target_include_directories(glad PUBLIC src/glad/include)
target_link_libraries(glad PRIVATE ${CMAKE_DL_LIBS})
add_subdirectory(src/libvgcode)
target_compile_definitions(libvgcode PUBLIC VGCODE_HEADLESS_PROBE)
add_executable(toolpaths-obj-actions toolpaths-obj.cpp src/slic3r/GUI/LibVGCode/LibVGCodeWrapper.cpp)
target_compile_features(toolpaths-obj-actions PRIVATE cxx_std_17)
target_compile_definitions(toolpaths-obj-actions PRIVATE VGCODE_HEADLESS_PROBE)
target_include_directories(toolpaths-obj-actions PRIVATE ${CMAKE_CURRENT_SOURCE_DIR}/probe_include ${CMAKE_CURRENT_SOURCE_DIR}/src ${CMAKE_CURRENT_SOURCE_DIR}/src/slic3r ${CMAKE_CURRENT_SOURCE_DIR}/deps_src)
target_link_libraries(toolpaths-obj-actions PRIVATE libslic3r libvgcode glad EXPAT::EXPAT ${CMAKE_DL_LIBS})
""", 1)
p.write_text(s)
