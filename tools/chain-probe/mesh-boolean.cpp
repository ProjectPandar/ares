#include <algorithm>
#include <array>
#include <cstdint>
#include <cstdio>
#include <fstream>
#include <iostream>
#include <map>
#include <memory>
#include <set>
#include <string>
#include <unordered_map>
#include <vector>
#include <sstream>
#include <iomanip>
#include <exception>
#include <stdexcept>

#include "mcut/mcut.h"

// CGAL
#include <CGAL/Exact_predicates_inexact_constructions_kernel.h>
#include <CGAL/Exact_predicates_exact_constructions_kernel.h>
#include <CGAL/Surface_mesh/Surface_mesh.h>
#include <CGAL/Polygon_mesh_processing/corefinement.h>
#include <CGAL/Polygon_mesh_processing/orient_polygon_soup.h>
#include <CGAL/Polygon_mesh_processing/polygon_soup_to_polygon_mesh.h>
#include <CGAL/Polygon_mesh_processing/orientation.h>
#include <CGAL/Polygon_mesh_processing/self_intersections.h>
#include <CGAL/Polygon_mesh_processing/measure.h>
#include <boost/graph/graph_traits.hpp>

struct Mesh {
    std::vector<std::array<double,3>> v;
    std::vector<std::array<uint32_t,3>> f;
};
static Mesh read_mesh(const std::string &path) {
    std::ifstream in(path);
    if (!in) throw std::runtime_error("cannot open " + path);
    size_t nv, nf; in >> nv >> nf;
    Mesh m; m.v.resize(nv); m.f.resize(nf);
    for (auto &p : m.v) in >> p[0] >> p[1] >> p[2];
    for (auto &t : m.f) { uint32_t a,b,c; in >> a >> b >> c; t={a,b,c}; }
    return m;
}
static void write_mesh(const std::string &path, const Mesh &m) {
    std::ofstream out(path);
    out.precision(17);
    out << m.v.size() << " " << m.f.size() << "\n";
    for (auto &p : m.v) out << p[0] << " " << p[1] << " " << p[2] << "\n";
    for (auto &t : m.f) out << t[0] << " " << t[1] << " " << t[2] << "\n";
}
static std::vector<Mesh> split_mesh(const Mesh &m) {
    size_t nf = m.f.size();
    std::vector<int> parent(nf); for (size_t i=0;i<nf;i++) parent[i]=i;
    auto find=[&](int x){ while(parent[x]!=x){parent[x]=parent[parent[x]];x=parent[x];} return x;};
    auto uni=[&](int a,int b){a=find(a);b=find(b); if(a!=b) parent[a]=b;};
    std::map<std::pair<uint32_t,uint32_t>, int> edges;
    for (size_t i=0;i<nf;i++) for (int e=0;e<3;e++) {
        uint32_t a=m.f[i][e], b=m.f[i][(e+1)%3];
        if (a>b) std::swap(a,b);
        auto key=std::make_pair(a,b);
        auto it=edges.find(key);
        if (it==edges.end()) edges[key]=(int)i; else uni(it->second,(int)i);
    }
    std::map<int,size_t> root_idx; std::vector<Mesh> out;
    for (size_t i=0;i<nf;i++) {
        int r=find(i); auto it=root_idx.find(r); size_t mi;
        if (it==root_idx.end()) { mi=out.size(); root_idx[r]=mi; out.push_back(Mesh{}); } else mi=it->second;
        Mesh &o=out[mi];
        std::array<uint32_t,3> tri; 
        for (int e=0;e<3;e++) {
            uint32_t old=m.f[i][e]; auto key=std::make_pair(old,(uint32_t)mi);
            // remap via per-output vertex map
            if (!o.v.empty() || !o.f.empty()) {}
            // use global map per mesh encoded in external? do simple linear search
            uint32_t found=UINT32_MAX;
            for (uint32_t j=0;j<o.v.size();j++) if (o.v[j]==m.v[old]) { found=j; break; }
            if (found==UINT32_MAX) { found=(uint32_t)o.v.size(); o.v.push_back(m.v[old]); }
            tri[e]=found;
        }
        o.f.push_back(tri);
    }
    return out;
}
static void merge_mesh(Mesh &a, const Mesh &b) {
    uint32_t off = (uint32_t)a.v.size();
    a.v.insert(a.v.end(), b.v.begin(), b.v.end());
    for (auto t : b.f) a.f.push_back({t[0]+off, t[1]+off, t[2]+off});
}

// ---- mcut adapter copied from OrcaSlicer src/libslic3r/MeshBoolean.cpp:670-1024 ----
struct McutMesh { std::vector<uint32_t> faceSizesArray; std::vector<uint32_t> faceIndicesArray; std::vector<double> vertexCoordsArray; };
static bool mcut_empty(const McutMesh &m){ return m.vertexCoordsArray.empty() || m.faceIndicesArray.empty(); }
static void triangle_mesh_to_mcut(const Mesh &src, McutMesh &out) {
    out.vertexCoordsArray.reserve(src.v.size()*3);
    for (auto &v : src.v) { out.vertexCoordsArray.push_back(v[0]); out.vertexCoordsArray.push_back(v[1]); out.vertexCoordsArray.push_back(v[2]); }
    out.faceIndicesArray.reserve(src.f.size()*3); out.faceSizesArray.reserve(src.f.size());
    for (auto &t : src.f) { out.faceIndicesArray.push_back(t[0]); out.faceIndicesArray.push_back(t[1]); out.faceIndicesArray.push_back(t[2]); out.faceSizesArray.push_back(3); }
}
static Mesh mcut_to_triangle_mesh(const McutMesh &m) {
    Mesh out; uint32_t nv=(uint32_t)m.vertexCoordsArray.size()/3;
    out.v.resize(nv);
    for (uint32_t i=0;i<nv;i++) { out.v[i][0]=(float)m.vertexCoordsArray[(uint64_t)i*3+0]; out.v[i][1]=(float)m.vertexCoordsArray[(uint64_t)i*3+1]; out.v[i][2]=(float)m.vertexCoordsArray[(uint64_t)i*3+2]; }
    uint32_t off=0;
    for (uint32_t f=0; f<m.faceSizesArray.size(); f++) {
        uint32_t sz=m.faceSizesArray.at(f);
        if (sz!=3) throw std::runtime_error("non-triangle mcut face");
        out.f.push_back({m.faceIndicesArray[(uint64_t)off], m.faceIndicesArray[(uint64_t)off+1], m.faceIndicesArray[(uint64_t)off+2]});
        off += sz;
    }
    return out;
}
static void merge_mcut_meshes(McutMesh &src, const McutMesh &cut) {
    Mesh a=mcut_to_triangle_mesh(src), b=mcut_to_triangle_mesh(cut); merge_mesh(a,b); src = McutMesh{}; triangle_mesh_to_mcut(a,src);
}
static void MCAPI_CALL mcDebugOutput(McDebugSource, McDebugType, unsigned int id, McDebugSeverity, size_t, const char* message, const void*) {
    if (std::string(message).find("error")!=std::string::npos) std::fprintf(stderr,"mcut-debug %u: %s\n", id, message);
}
static bool do_boolean_single(McutMesh &srcMesh, const McutMesh &cutMesh, const std::string &boolean_opts) {
    McContext context=MC_NULL_HANDLE;
    McResult err=mcCreateContext(&context, 0);
    mcDebugMessageCallback(context, mcDebugOutput, nullptr);
    mcDebugMessageControl(context, MC_DEBUG_SOURCE_ALL, MC_DEBUG_TYPE_ERROR, MC_DEBUG_SEVERITY_MEDIUM, true);
    const std::map<std::string, McFlags> booleanOpts = {
        {"A_NOT_B", MC_DISPATCH_FILTER_FRAGMENT_SEALING_INSIDE | MC_DISPATCH_FILTER_FRAGMENT_LOCATION_ABOVE},
        {"B_NOT_A", MC_DISPATCH_FILTER_FRAGMENT_SEALING_OUTSIDE | MC_DISPATCH_FILTER_FRAGMENT_LOCATION_BELOW},
        {"UNION", MC_DISPATCH_FILTER_FRAGMENT_SEALING_OUTSIDE | MC_DISPATCH_FILTER_FRAGMENT_LOCATION_ABOVE},
        {"INTERSECTION", MC_DISPATCH_FILTER_FRAGMENT_SEALING_INSIDE | MC_DISPATCH_FILTER_FRAGMENT_LOCATION_BELOW},
    };
    McFlags boolOpFlags=booleanOpts.at(boolean_opts);
    if (srcMesh.vertexCoordsArray.empty() && (boolean_opts=="UNION" || boolean_opts=="B_NOT_A")) {
        srcMesh=cutMesh; mcReleaseContext(context); return true;
    }
    err=mcDispatch(context, MC_DISPATCH_VERTEX_ARRAY_DOUBLE | MC_DISPATCH_ENFORCE_GENERAL_POSITION | boolOpFlags,
        (const void*)srcMesh.vertexCoordsArray.data(), srcMesh.faceIndicesArray.data(), srcMesh.faceSizesArray.data(), (uint32_t)(srcMesh.vertexCoordsArray.size()/3), (uint32_t)srcMesh.faceSizesArray.size(),
        (const void*)cutMesh.vertexCoordsArray.data(), cutMesh.faceIndicesArray.data(), cutMesh.faceSizesArray.data(), (uint32_t)(cutMesh.vertexCoordsArray.size()/3), (uint32_t)cutMesh.faceSizesArray.size());
    if (err!=MC_NO_ERROR) {
        mcReleaseContext(context);
        if (boolean_opts=="UNION") { merge_mcut_meshes(srcMesh, cutMesh); return true; }
        return false;
    }
    uint32_t numConnComps=0;
    err=mcGetConnectedComponents(context, MC_CONNECTED_COMPONENT_TYPE_FRAGMENT, 0, NULL, &numConnComps);
    if (err!=MC_NO_ERROR || numConnComps==0) {
        mcReleaseContext(context);
        if (numConnComps==0 && boolean_opts=="UNION") { merge_mcut_meshes(srcMesh, cutMesh); return true; }
        return false;
    }
    std::vector<McConnectedComponent> comps(numConnComps, MC_NULL_HANDLE);
    mcGetConnectedComponents(context, MC_CONNECTED_COMPONENT_TYPE_FRAGMENT, (uint32_t)comps.size(), comps.data(), NULL);
    McutMesh outMesh; int N_vertices=0;
    for (int n=0;n<(int)numConnComps;n++) {
        McConnectedComponent comp=comps[n];
        McSize numBytes=0;
        mcGetConnectedComponentData(context, comp, MC_CONNECTED_COMPONENT_DATA_VERTEX_DOUBLE, 0, NULL, &numBytes);
        uint32_t nv=(uint32_t)(numBytes/(sizeof(double)*3));
        std::vector<double> cv((uint64_t)nv*3u,0);
        mcGetConnectedComponentData(context, comp, MC_CONNECTED_COMPONENT_DATA_VERTEX_DOUBLE, numBytes, (void*)cv.data(), NULL);
        numBytes=0; mcGetConnectedComponentData(context, comp, MC_CONNECTED_COMPONENT_DATA_FACE_TRIANGULATION, 0, NULL, &numBytes);
        std::vector<uint32_t> cf(numBytes/sizeof(uint32_t),0);
        mcGetConnectedComponentData(context, comp, MC_CONNECTED_COMPONENT_DATA_FACE_TRIANGULATION, numBytes, cf.data(), NULL);
        std::vector<uint32_t> fs(cf.size()/3,3);
        McPatchLocation pl=(McPatchLocation)0; McFragmentLocation fl=(McFragmentLocation)0;
        mcGetConnectedComponentData(context, comp, MC_CONNECTED_COMPONENT_DATA_PATCH_LOCATION, sizeof(pl), &pl, NULL);
        mcGetConnectedComponentData(context, comp, MC_CONNECTED_COMPONENT_DATA_FRAGMENT_LOCATION, sizeof(fl), &fl, NULL);
        outMesh.vertexCoordsArray.insert(outMesh.vertexCoordsArray.end(), cv.begin(), cv.end());
        for (auto &x: cf) x += N_vertices;
        for (uint32_t f=0; f<fs.size(); f++) {
            bool rev = (fl==MC_FRAGMENT_LOCATION_BELOW) && (pl==MC_PATCH_LOCATION_OUTSIDE);
            if (rev) { uint32_t a=cf[f*3], b=cf[f*3+1], c=cf[f*3+2]; cf[f*3]=c; cf[f*3+1]=b; cf[f*3+2]=a; }
        }
        outMesh.faceIndicesArray.insert(outMesh.faceIndicesArray.end(), cf.begin(), cf.end());
        outMesh.faceSizesArray.insert(outMesh.faceSizesArray.end(), fs.begin(), fs.end());
        N_vertices += nv;
    }
    mcReleaseConnectedComponents(context, 0, NULL);
    mcReleaseContext(context);
    srcMesh=outMesh; return true;
}
static void do_boolean(McutMesh &srcMesh, const McutMesh &cutMesh, const std::string &opts) {
    Mesh tri_src=mcut_to_triangle_mesh(srcMesh); auto src_parts=split_mesh(tri_src);
    Mesh tri_cut=mcut_to_triangle_mesh(cutMesh); auto cut_parts=split_mesh(tri_cut);
    if (src_parts.empty() && opts=="UNION") { srcMesh=cutMesh; return; }
    if (cut_parts.empty()) return;
    Mesh all_its;
    if (opts=="A_NOT_B") {
        auto parts=std::move(src_parts);
        for (size_t j=0;j<cut_parts.size();j++) {
            McutMesh cut_part; triangle_mesh_to_mcut(cut_parts[j], cut_part);
            std::vector<Mesh> next_parts;
            for (auto &part: parts) {
                McutMesh src_part; triangle_mesh_to_mcut(part, src_part);
                if (do_boolean_single(src_part, cut_part, opts)) {
                    Mesh tp=mcut_to_triangle_mesh(src_part); auto pieces=split_mesh(tp);
                    for (auto &p: pieces) next_parts.push_back(std::move(p));
                } else next_parts.push_back(std::move(part));
            }
            parts=std::move(next_parts);
        }
        for (auto &part: parts) merge_mesh(all_its, part);
    } else if (opts=="UNION") {
        for (size_t i=0;i<src_parts.size();i++) {
            McutMesh src_part; triangle_mesh_to_mcut(src_parts[i], src_part);
            for (size_t j=0;j<cut_parts.size();j++) {
                McutMesh cut_part; triangle_mesh_to_mcut(cut_parts[j], cut_part);
                do_boolean_single(src_part, cut_part, opts);
            }
            Mesh tp=mcut_to_triangle_mesh(src_part); merge_mesh(all_its, tp);
        }
    } else if (opts=="INTERSECTION") {
        for (size_t i=0;i<src_parts.size();i++) for (size_t j=0;j<cut_parts.size();j++) {
            McutMesh src_part, cut_part; triangle_mesh_to_mcut(src_parts[i], src_part); triangle_mesh_to_mcut(cut_parts[j], cut_part);
            if (do_boolean_single(src_part, cut_part, opts)) { Mesh tp=mcut_to_triangle_mesh(src_part); merge_mesh(all_its, tp); }
        }
    }
    srcMesh = McutMesh{}; triangle_mesh_to_mcut(all_its, srcMesh);
}
static Mesh mcut_make_boolean(const Mesh &a, const Mesh &b, const std::string &opts) {
    McutMesh src, cut; triangle_mesh_to_mcut(a, src); triangle_mesh_to_mcut(b, cut);
    do_boolean(src, cut, opts);
    return mcut_to_triangle_mesh(src);
}
// ---- CGAL CSG export path copied from MeshBoolean.cpp / PerformCSGMeshBooleans.hpp ----
using EpicKernel = CGAL::Exact_predicates_inexact_constructions_kernel;
using EpicMesh = CGAL::Surface_mesh<EpicKernel::Point_3>;
namespace CGALProc = CGAL::Polygon_mesh_processing;
namespace CGALParams = CGAL::parameters;
static void mesh_to_cgal(const Mesh &m, EpicMesh &out) {
    if (m.f.empty()) return;
    std::vector<EpicMesh::Point> points; std::vector<std::array<size_t,3>> indices;
    points.reserve(m.v.size()); indices.reserve(m.f.size());
    for (auto &p : m.v) points.emplace_back(p[0],p[1],p[2]);
    for (auto &t : m.f) indices.push_back({t[0],t[1],t[2]});
    CGALProc::orient_polygon_soup(points, indices);
    CGALProc::polygon_soup_to_polygon_mesh(points, indices, out);
    unsigned index=0; for (auto face : out.faces()) face = CGAL::SM_Face_index(index++);
    if (CGAL::is_closed(out)) CGALProc::orient_to_bound_a_volume(out);
    else throw std::runtime_error("Mesh not watertight");
}
static Mesh cgal_to_mesh(const EpicMesh &m) {
    Mesh out;
    for (auto vi : m.vertices()) { auto &p=m.point(vi); out.v.push_back({(float)p.x(),(float)p.y(),(float)p.z()}); }
    int vsize=(int)m.vertices().size();
    for (auto face : m.faces()) {
        auto vtc=m.vertices_around_face(m.halfedge(face)); int i=0; std::array<uint32_t,3> t{};
        for (auto v : vtc) { int iv=(int)v; if (i>2 || iv<0 || iv>=vsize) { i=0; break; } t[i++]=(uint32_t)iv; }
        if (i==3) out.f.push_back(t);
    }
    return out;
}
struct CGALMesh { EpicMesh m; };
static bool cgal_empty(const CGALMesh &m){ return m.m.is_empty() || m.m.number_of_faces()==0; }
static bool cgal_bounds(const CGALMesh &m){ return CGAL::is_closed(m.m) && CGALProc::does_bound_a_volume(m.m); }
static bool cgal_self(const CGALMesh &m){ return CGALProc::does_self_intersect(m.m); }
static void cgal_op(int op, CGALMesh &A, CGALMesh &B) { // 0 union,1 diff,2 intersection
    const auto &p=CGALParams::throw_on_self_intersection(true);
    CGALMesh R; bool ok=false;
    if (op==0) ok=CGALProc::corefine_and_compute_union(A.m,B.m,R.m,p,p);
    else if (op==1) ok=CGALProc::corefine_and_compute_difference(A.m,B.m,R.m,p,p);
    else ok=CGALProc::corefine_and_compute_intersection(A.m,B.m,R.m,p,p);
    if (!ok) throw std::runtime_error("CGAL mesh boolean operation failed.");
    A=std::move(R);
}
struct Part { Mesh mesh; int op; std::string name; }; // op 0 union 1 diff 2 intersection
struct CGALResult { std::string status; Mesh mesh; };
static CGALResult cgal_csg(const std::vector<Part> &parts) {
    // check_csgmesh_booleans
    std::vector<CGALMesh> meshes(parts.size()); std::string reason;
    for (size_t i=0;i<parts.size();i++) {
        try {
            mesh_to_cgal(parts[i].mesh, meshes[i].m);
            if (cgal_empty(meshes[i])) { reason="part \""+parts[i].name+"\" is empty."; return {"check:"+reason,{}}; }
            if (!cgal_bounds(meshes[i])) { reason="part \""+parts[i].name+"\" does not bound a volume."; return {"check:"+reason,{}}; }
            if (cgal_self(meshes[i])) { reason="part \""+parts[i].name+"\" has self intersection."; return {"check:"+reason,{}}; }
        } catch (const std::exception &e) { return {std::string("check:empty(")+e.what()+")",{}}; }
    }
    try {
        CGALMesh acc; // empty start; first union adopts
        bool have=false;
        for (size_t i=0;i<parts.size();i++) {
            if (!have && parts[i].op==0) { acc=std::move(meshes[i]); have=true; continue; }
            if (!have) continue;
            cgal_op(parts[i].op, acc, meshes[i]);
        }
        return {"ok", have ? cgal_to_mesh(acc.m) : Mesh{}};
    } catch (const std::exception &e) { return {std::string("boolean:")+e.what(),{}}; }
}
static CGALResult mcut_csg(const std::vector<Part> &parts) {
    // mcut check only emptiness + perform stack (two/three sequence)
    for (auto &p : parts) { McutMesh m; triangle_mesh_to_mcut(p.mesh,m); if (mcut_empty(m)) return {"check:part \""+p.name+"\" is empty.",{}}; }
    try {
        McutMesh acc; bool have=false; std::string last="UNION";
        for (auto &p : parts) {
            McutMesh cur; triangle_mesh_to_mcut(p.mesh, cur);
            if (!have && p.op==0) { acc=cur; have=true; continue; }
            if (!have) continue;
            const char* opt = p.op==0?"UNION":p.op==1?"A_NOT_B":"INTERSECTION";
            do_boolean(acc, cur, opt);
        }
        return {"ok", have ? mcut_to_triangle_mesh(acc) : Mesh{}};
    } catch (const std::exception &e) { return {std::string("boolean:")+e.what(),{}}; }
}

// ---- Model mode: the statements of GLGizmoMeshBoolean::generate_new_volume on a model ----
struct Mat4 {
    double m[4][4];
    static Mat4 identity() { Mat4 r{}; for (int i=0;i<4;i++) r.m[i][i]=1.0; return r; }
};
static Mat4 mat_mul(const Mat4 &a, const Mat4 &b) {
    Mat4 r{};
    for (int i=0;i<4;i++) for (int j=0;j<4;j++) {
        double sum=0; for (int k=0;k<4;k++) sum += a.m[i][k]*b.m[k][j]; r.m[i][j]=sum;
    }
    return r;
}
static std::array<double,3> mat_point(const Mat4 &a, const std::array<double,3> &p) {
    return {a.m[0][0]*p[0]+a.m[0][1]*p[1]+a.m[0][2]*p[2]+a.m[0][3],
            a.m[1][0]*p[0]+a.m[1][1]*p[1]+a.m[1][2]*p[2]+a.m[1][3],
            a.m[2][0]*p[0]+a.m[2][1]*p[1]+a.m[2][2]*p[2]+a.m[2][3]};
}
static Mat4 parse_matrix(const std::string &text) {
    Mat4 r = Mat4::identity();
    std::stringstream in(text); std::string tok; std::vector<double> v;
    while (std::getline(in, tok, ',')) if (!tok.empty()) v.push_back(std::stod(tok));
    if (v.size() != 16) throw std::runtime_error("matrix needs 16 row-major values");
    for (int i=0;i<4;i++) for (int j=0;j<4;j++) r.m[i][j]=v[i*4+j];
    return r;
}
struct ProbeVolume {
    std::string name, material;
    int type = 0;
    int id = 0;
    std::map<std::string,std::string> config;
    Mat4 matrix = Mat4::identity();
    Mesh mesh;
};
struct ProbeObject {
    std::vector<ProbeVolume> volumes;
    Mat4 instance = Mat4::identity();
    bool auto_drop = true;
    int next_id = 1;
};
static const char *probe_type_name(int type) {
    switch (type) {
        case 0: return "model_part"; case 1: return "negative_volume";
        case 2: return "parameter_modifier"; case 3: return "support_blocker";
        case 4: return "support_enforcer"; case 5: return "precise_seam_center";
        case 6: return "precise_seam_left"; case 7: return "precise_seam_right";
        case 8: return "precise_seam_enforced"; case 9: return "precise_seam_blocked";
        case 10: return "precise_seam_neutral"; default: return "invalid";
    }
}
static bool probe_is_model_part(const ProbeVolume &v) { return v.type == 0; }
static double probe_object_min_z(const ProbeObject &object) {
    if (object.volumes.empty()) return 0.0;
    double best = std::numeric_limits<double>::max();
    for (const auto &v : object.volumes) if (probe_is_model_part(v)) {
        Mat4 m = mat_mul(object.instance, v.matrix);
        for (const auto &p : v.mesh.v) {
            double z = m.m[2][0]*p[0]+m.m[2][1]*p[1]+m.m[2][2]*p[2]+m.m[2][3];
            best = std::min(best, z);
        }
    }
    return best;
}
static void probe_sort_volumes(std::vector<ProbeVolume> &volumes) {
    std::stable_sort(volumes.begin(), volumes.end(), [](const ProbeVolume &a, const ProbeVolume &b) {
        bool ap = a.type >= 5, bp = b.type >= 5;
        if (ap && bp) {
            bool as = a.type <= 7, bs = b.type <= 7;
            if (as != bs) return as;
            return false;
        }
        return a.type < b.type;
    });
}
static void probe_delete_volume(ProbeObject &object, size_t idx) {
    object.volumes.erase(object.volumes.begin() + idx);
    if (object.volumes.size() == 1) {
        ProbeVolume &v = object.volumes[0];
        object.instance = mat_mul(object.instance, v.matrix);
        v.matrix = Mat4::identity();
        v.id = object.next_id++;
    }
}
static void probe_ensure_on_bed(ProbeObject &object) {
    if (!object.auto_drop) return;
    if (object.volumes.empty()) return;
    double min_z = probe_object_min_z(object);
    if (min_z == 0.0) return;
    object.instance.m[2][3] -= min_z;
}
static std::pair<double,double> mesh_z_range(const Mesh &m) {
    double lo = std::numeric_limits<double>::max(), hi = -std::numeric_limits<double>::max();
    for (const auto &p : m.v) { lo = std::min(lo, p[2]); hi = std::max(hi, p[2]); }
    return {lo, hi};
}
static double mesh_volume(const Mesh &m) {
    double s = 0.0;
    for (const auto &t : m.f) {
        const auto &p = m.v[t[0]], &q = m.v[t[1]], &r = m.v[t[2]];
        s += p[0]*(q[1]*r[2]-q[2]*r[1]) - p[1]*(q[0]*r[2]-q[2]*r[0]) + p[2]*(q[0]*r[1]-q[1]*r[0]);
    }
    return s/6.0;
}
static double section_area(const Mesh &m, double z) {
    double area = 0.0;
    for (const auto &t : m.f) {
        std::array<std::array<double,3>,3> p = {m.v[t[0]], m.v[t[1]], m.v[t[2]]};
        double n[3] = {
            (p[1][1]-p[0][1])*(p[2][2]-p[0][2])-(p[1][2]-p[0][2])*(p[2][1]-p[0][1]),
            (p[1][2]-p[0][2])*(p[2][0]-p[0][0])-(p[1][0]-p[0][0])*(p[2][2]-p[0][2]),
            (p[1][0]-p[0][0])*(p[2][1]-p[0][1])-(p[1][1]-p[0][1])*(p[2][0]-p[0][0])};
        double d[3] = {p[0][2]-z, p[1][2]-z, p[2][2]-z};
        bool pos=false, neg=false; for (double x : d) { pos |= x>0; neg |= x<0; }
        if (!(pos && neg)) continue;
        std::vector<std::array<double,2>> pts;
        for (int i=0;i<3;i++) {
            int j=(i+1)%3;
            if (d[i]==0) pts.push_back({p[i][0],p[i][1]});
            else if ((d[i]<0 && d[j]>0) || (d[i]>0 && d[j]<0)) {
                double u=d[i]/(d[i]-d[j]);
                pts.push_back({p[i][0]+(p[j][0]-p[i][0])*u, p[i][1]+(p[j][1]-p[i][1])*u});
            }
        }
        if (pts.size() < 2) continue;
        auto a=pts[0], b=pts[1];
        double dx=b[0]-a[0], dy=b[1]-a[1];
        if (dx*(-n[1])+dy*n[0] < 0) std::swap(a,b);
        area += 0.5*(a[0]*b[1]-a[1]*b[0]);
    }
    return std::abs(area);
}
static Mesh mesh_transform(const Mesh &src, const Mat4 &m) {
    Mesh out; out.v.resize(src.v.size());
    for (size_t i=0;i<src.v.size();i++) {
        auto p = mat_point(m, src.v[i]);
        out.v[i] = {(double)(float)p[0], (double)(float)p[1], (double)(float)p[2]};
    }
    out.f = src.f;
    return out;
}
static std::string json_escape(const std::string &s) {
    std::string o;
    for (char c : s) {
        if (c=='"' || c=='\\') { o.push_back('\\'); o.push_back(c); }
        else if (c=='\n') o += "\\n";
        else o.push_back(c);
    }
    return o;
}
static void write_json_parts(std::ostream &out, const ProbeObject &object) {
    out << "{\"min_z\":" << std::setprecision(17) << probe_object_min_z(object)
        << ",\"instance\":[";
    for (int i=0;i<4;i++) for (int j=0;j<4;j++) out << (i||j ? "," : "") << object.instance.m[i][j];
    out << "],\"parts\":[";
    for (size_t i=0;i<object.volumes.size();i++) {
        const auto &v = object.volumes[i];
        if (i) out << ",";
        out << "{\"id\":" << v.id << ",\"name\":\"" << json_escape(v.name)
            << "\",\"type\":\"" << probe_type_name(v.type) << "\",\"material\":\"" << json_escape(v.material)
            << "\",\"offset\":[" << v.matrix.m[0][3] << "," << v.matrix.m[1][3] << "," << v.matrix.m[2][3]
            << "],\"config\":{";
        size_t k=0; for (const auto &[key,val] : v.config) { if (k++) out << ","; out << "\"" << json_escape(key) << "\":\"" << json_escape(val) << "\""; }
        out << "}}";
    }
    out << "]}";
}
int run_model_mode(int argc, char **argv) {
    std::string op=argv[2];
    std::string mcut_op = op=="union"?"UNION":op=="diff"?"A_NOT_B":op=="inter"?"INTERSECTION":op;
    bool delete_input=false, keep_painting=false;
    int source_type=0, tool_type=0;
    Mat4 source_matrix=Mat4::identity(), tool_matrix=Mat4::identity(), instance=Mat4::identity();
    bool auto_drop=true;
    std::string source_name="base", tool_name="tool", source_material, tool_material;
    std::map<std::string,std::string> source_config, tool_config;
    for (int i=5;i<argc;i++) {
        std::string a=argv[i]; auto eq=a.find('='); if (eq==std::string::npos) continue;
        std::string key=a.substr(0,eq), val=a.substr(eq+1);
        if (key=="delete_input") delete_input = val=="1";
        else if (key=="keep_painting") keep_painting = val=="1";
        else if (key=="source_type") source_type = std::stoi(val);
        else if (key=="tool_type") tool_type = std::stoi(val);
        else if (key=="source_matrix") source_matrix = parse_matrix(val);
        else if (key=="tool_matrix") tool_matrix = parse_matrix(val);
        else if (key=="instance") instance = parse_matrix(val);
        else if (key=="auto_drop") auto_drop = val!="0";
        else if (key=="source_name") source_name = val;
        else if (key=="tool_name") tool_name = val;
        else if (key=="source_material") source_material = val;
        else if (key=="tool_material") tool_material = val;
        else if (key=="source_config") {
            std::stringstream in(val); std::string item;
            while (std::getline(in, item, ';')) { auto c=item.find(':'); if (c!=std::string::npos) source_config[item.substr(0,c)]=item.substr(c+1); }
        } else if (key=="tool_config") {
            std::stringstream in(val); std::string item;
            while (std::getline(in, item, ';')) { auto c=item.find(':'); if (c!=std::string::npos) tool_config[item.substr(0,c)]=item.substr(c+1); }
        }
    }
    Mesh A=read_mesh(argv[3]), B=read_mesh(argv[4]);
    ProbeObject object; object.auto_drop = auto_drop; object.instance = instance;
    ProbeVolume src; src.name=source_name; src.material=source_material; src.type=source_type; src.config=source_config; src.matrix=source_matrix; src.mesh=A; src.id=object.next_id++;
    ProbeVolume tool; tool.name=tool_name; tool.material=tool_material; tool.type=tool_type; tool.config=tool_config; tool.matrix=tool_matrix; tool.mesh=B; tool.id=object.next_id++;
    object.volumes = {src, tool};
    const double SINKING_Z_THRESHOLD = (double)(float)-0.001f;
    bool was_sinking = probe_object_min_z(object) < SINKING_Z_THRESHOLD;
    // GLGizmoMeshBoolean.cpp:380-430: transform both meshes to object coordinates, mcut, save painting.
    Mesh object_src = mesh_transform(src.mesh, src.matrix);
    Mesh object_tool = mesh_transform(tool.mesh, tool.matrix);
    Mesh result = mcut_make_boolean(object_src, object_tool, mcut_op);
    if (result.f.empty()) {
        std::cout << "{\"applied\":false,\"warning\":\"Unable to perform boolean operation on selected parts\",\"model\":";
        write_json_parts(std::cout, object); std::cout << "}\n"; return 0;
    }
    // ModelObject::add_volume_from_object_mesh + center_geometry_after_creation.
    double mn[3]={1e300,1e300,1e300}, mx[3]={-1e300,-1e300,-1e300};
    for (const auto &p : result.v) for (int k=0;k<3;k++) { mn[k]=std::min(mn[k],p[k]); mx[k]=std::max(mx[k],p[k]); }
    double center[3]={(mn[0]+mx[0])*0.5,(mn[1]+mx[1])*0.5,(mn[2]+mx[2])*0.5};
    ProbeVolume fresh;
    fresh.type = src.type; fresh.material = src.material; fresh.config = src.config;
    fresh.id = object.next_id++;
    fresh.matrix = Mat4::identity(); fresh.matrix.m[0][3]=center[0]; fresh.matrix.m[1][3]=center[1]; fresh.matrix.m[2][3]=center[2];
    fresh.mesh.v.resize(result.v.size());
    for (size_t i=0;i<result.v.size();i++) {
        float x=(float)(result.v[i][0]-(float)center[0]), y=(float)(result.v[i][1]-(float)center[1]), z=(float)(result.v[i][2]-(float)center[2]);
        fresh.mesh.v[i] = {(double)x,(double)y,(double)z};
    }
    fresh.mesh.f = result.f;
    fresh.name = src.name + " - " + (op=="union"?"union":op=="diff"?"difference":"intersection");
    object.volumes.push_back(fresh);
    size_t new_idx = object.volumes.size()-1;
    size_t src_idx = 0, tool_idx = 1;
    std::swap(object.volumes[src_idx], object.volumes[new_idx]);
    object.volumes.pop_back(); // ModelObject::delete_volume(last)
    // find tool again by not-confused order: original tool pointer remains; new part sits at src_idx
    bool delete_tool = op=="union" ? true : delete_input;
    if (delete_tool) {
        // Swapping src with the appended new part and popping the back leaves tool_idx unchanged.
        probe_delete_volume(object, tool_idx);
    }
    probe_sort_volumes(object.volumes);
    if (!was_sinking || probe_object_min_z(object) >= SINKING_Z_THRESHOLD) probe_ensure_on_bed(object);
    // Mesh statistics in object coordinates (volume matrix applied, instance placement excluded).
    // The result itself is the boolean output in object coordinates; the new part offset keeps it there.
    double zlo, zhi; {
        auto range = mesh_z_range(result); zlo=range.first; zhi=range.second;
    }
    double v0 = mesh_volume(result);
    double s[3] = {section_area(result, zlo+(zhi-zlo)*0.31), section_area(result, zlo+(zhi-zlo)*0.53), section_area(result, zlo+(zhi-zlo)*0.77)};
    size_t new_volume_index=0; std::string new_volume_name = object.volumes[0].name;
    for (size_t i=0;i<object.volumes.size();i++) if (object.volumes[i].name == src.name + " - " + (op=="union"?"union":op=="diff"?"difference":"intersection")) { new_volume_index=i; new_volume_name=object.volumes[i].name; }
    std::cout << "{\"applied\":true,\"new_volume_index\":" << new_volume_index << ",\"new_volume_name\":\"" << json_escape(new_volume_name)
              << "\",\"volume\":" << std::setprecision(17) << v0 << ",\"sections\":[" << s[0] << "," << s[1] << "," << s[2] << "],\"model\":";
    write_json_parts(std::cout, object); std::cout << "}\n";
    (void)keep_painting;
    return 0;
}

int main(int argc, char **argv) {
    if (argc < 4) { std::fprintf(stderr,"usage: %s mode op A B [C]\n", argv[0]); return 2; }
    try {
        std::string mode=argv[1], op=argv[2];
        if (mode=="model") return run_model_mode(argc, argv);
        auto mcut_op = [&](const std::string &o){ return o=="union"?"UNION":o=="diff"?"A_NOT_B":o=="inter"?"INTERSECTION":o; };
        Mesh A=read_mesh(argv[3]), B=read_mesh(argv[4]);
        if (mode=="tool") {
            std::vector<Mesh> dst;
            Mesh r=mcut_make_boolean(A,B,mcut_op(op));
            if (!r.f.empty()) { write_mesh("/tmp/mbprobe/out.mesh", r); std::printf("RESULT tool ok %zu %zu\n", r.v.size(), r.f.size()); }
            else { std::printf("RESULT tool fail empty (warning: Unable to perform boolean operation on selected parts)\n"); }
        } else if (mode=="export_cgal") {
            std::vector<Part> parts;
            parts.push_back({A,0,"A"});
            if (op=="diff") parts.push_back({B,1,"B"});
            else if (op=="inter") parts.push_back({B,2,"B"});
            else parts.push_back({B,0,"B"});
            auto r=cgal_csg(parts);
            if (r.mesh.f.empty()) std::printf("RESULT export_cgal %s\n", r.status.c_str());
            else { write_mesh("/tmp/mbprobe/out.mesh", r.mesh); std::printf("RESULT export_cgal ok %zu %zu\n", r.mesh.v.size(), r.mesh.f.size()); }
        } else if (mode=="export_mcut") {
            std::vector<Part> parts;
            parts.push_back({A,0,"A"});
            if (op=="diff") parts.push_back({B,1,"B"});
            else if (op=="inter") parts.push_back({B,2,"B"});
            else parts.push_back({B,0,"B"});
            auto r=mcut_csg(parts);
            if (r.mesh.f.empty()) std::printf("RESULT export_mcut %s\n", r.status.c_str());
            else { write_mesh("/tmp/mbprobe/out.mesh", r.mesh); std::printf("RESULT export_mcut ok %zu %zu\n", r.mesh.v.size(), r.mesh.f.size()); }
        } else if (mode=="three") {
            Mesh C=read_mesh(argv[5]);
            std::vector<Part> parts={{A,0,"A"},{B,0,"B"},{C,1,"C"}};
            auto r=mode=="three"?cgal_csg(parts):CGALResult{};
            if (r.mesh.f.empty()) std::printf("RESULT three_cgal %s\n", r.status.c_str());
            else { write_mesh("/tmp/mbprobe/out.mesh", r.mesh); std::printf("RESULT three_cgal ok %zu %zu\n", r.mesh.v.size(), r.mesh.f.size()); }
        } else if (mode=="three_mcut") {
            Mesh C=read_mesh(argv[5]);
            std::vector<Part> parts={{A,0,"A"},{B,0,"B"},{C,1,"C"}};
            auto r=mcut_csg(parts);
            if (r.mesh.f.empty()) std::printf("RESULT three_mcut %s\n", r.status.c_str());
            else { write_mesh("/tmp/mbprobe/out.mesh", r.mesh); std::printf("RESULT three_mcut ok %zu %zu\n", r.mesh.v.size(), r.mesh.f.size()); }
        }
    } catch (const std::exception &e) { std::printf("EXCEPTION %s\n", e.what()); return 1; }
    return 0;
}
