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
int main(int argc, char **argv) {
    if (argc < 4) { std::fprintf(stderr,"usage: %s mode op A B [C]\n", argv[0]); return 2; }
    try {
        std::string mode=argv[1], op=argv[2];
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
