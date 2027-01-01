use std::fs;
use std::io::{BufRead, BufReader, Write};

#[derive(Clone)]
struct Mesh {
    v: Vec<[f64; 3]>,
    f: Vec<[usize; 3]>,
}
fn read_mesh(path: &str) -> Mesh {
    let f = fs::File::open(path).unwrap();
    let mut r = BufReader::new(f);
    let mut line = String::new();
    r.read_line(&mut line).unwrap();
    let mut it = line.split_whitespace();
    let nv: usize = it.next().unwrap().parse().unwrap();
    let nf: usize = it.next().unwrap().parse().unwrap();
    let mut v = Vec::with_capacity(nv);
    for _ in 0..nv {
        line.clear();
        r.read_line(&mut line).unwrap();
        let a: Vec<f64> = line
            .split_whitespace()
            .map(|x| x.parse().unwrap())
            .collect();
        v.push([a[0], a[1], a[2]]);
    }
    let mut f = Vec::with_capacity(nf);
    for _ in 0..nf {
        line.clear();
        r.read_line(&mut line).unwrap();
        let a: Vec<usize> = line
            .split_whitespace()
            .map(|x| x.parse().unwrap())
            .collect();
        f.push([a[0], a[1], a[2]]);
    }
    Mesh { v, f }
}
fn write_mesh(path: &str, m: &Mesh) {
    let mut o = fs::File::create(path).unwrap();
    writeln!(o, "{} {}", m.v.len(), m.f.len()).unwrap();
    for p in &m.v {
        writeln!(o, "{:.17} {:.17} {:.17}", p[0], p[1], p[2]).unwrap();
    }
    for t in &m.f {
        writeln!(o, "{} {} {}", t[0], t[1], t[2]).unwrap();
    }
}
fn volume(m: &Mesh) -> f64 {
    let mut s = 0.0;
    for t in &m.f {
        let a = m.v[t[0]];
        let b = m.v[t[1]];
        let c = m.v[t[2]];
        s += a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0])
            + a[2] * (b[0] * c[1] - b[1] * c[0]);
    }
    s / 6.0
}
fn run_manifold(a: &Mesh, b: &Mesh, op: &str, robust: bool) -> Result<Mesh, String> {
    use manifold_rust::manifold::Manifold;
    use manifold_rust::types::MeshGL;
    let mk = |m: &Mesh| {
        let mut verts = Vec::with_capacity(m.v.len() * 3);
        for p in &m.v {
            verts.push(p[0] as f32);
            verts.push(p[1] as f32);
            verts.push(p[2] as f32);
        }
        let mut tris = Vec::with_capacity(m.f.len() * 3);
        for t in &m.f {
            tris.push(t[0] as u32);
            tris.push(t[1] as u32);
            tris.push(t[2] as u32);
        }
        MeshGL {
            num_prop: 3,
            vert_properties: verts,
            tri_verts: tris,
            ..Default::default()
        }
    };
    let ma = if robust {
        Manifold::from_mesh_gl_robust(&mk(a))
    } else {
        Manifold::from_mesh_gl(&mk(a))
    };
    let mb = if robust {
        Manifold::from_mesh_gl_robust(&mk(b))
    } else {
        Manifold::from_mesh_gl(&mk(b))
    };
    if format!("{:?}", ma.status()) != "NoError" {
        return Err(format!("A status {:?}", ma.status()));
    }
    if format!("{:?}", mb.status()) != "NoError" {
        return Err(format!("B status {:?}", mb.status()));
    }
    let r = if robust {
        use manifold_rust::types::BooleanEngine;
        match op {
            "union" => ma.union_with_engine(&mb, BooleanEngine::Auto),
            "diff" => ma.difference_with_engine(&mb, BooleanEngine::Auto),
            _ => ma.intersection_with_engine(&mb, BooleanEngine::Auto),
        }
    } else {
        match op {
            "union" => ma.union(&mb),
            "diff" => ma.difference(&mb),
            _ => ma.intersection(&mb),
        }
    };
    if format!("{:?}", r.status()) != "NoError" {
        return Err(format!("result status {:?}", r.status()));
    }
    let out = r.get_mesh_gl(0);
    let mut v = Vec::with_capacity(out.num_vert());
    for i in 0..out.num_vert() {
        let p = out.get_vert_pos(i);
        v.push([p[0] as f64, p[1] as f64, p[2] as f64]);
    }
    let mut f = Vec::with_capacity(out.num_tri());
    for i in 0..out.num_tri() {
        let t = out.get_tri_verts(i);
        f.push([t[0] as usize, t[1] as usize, t[2] as usize]);
    }
    Ok(Mesh { v, f })
}
fn run_boolmesh(a: &Mesh, b: &Mesh, op: &str) -> Result<Mesh, String> {
    use boolmesh::prelude::*;
    let pos = |m: &Mesh| {
        let mut p = Vec::with_capacity(m.v.len() * 3);
        for x in &m.v {
            p.push(x[0]);
            p.push(x[1]);
            p.push(x[2]);
        }
        p
    };
    let idx = |m: &Mesh| {
        let mut p = Vec::with_capacity(m.f.len() * 3);
        for t in &m.f {
            p.push(t[0]);
            p.push(t[1]);
            p.push(t[2]);
        }
        p
    };
    let ma = Manifold::new(&pos(a), &idx(a))?;
    let mb = Manifold::new(&pos(b), &idx(b))?;
    let o = match op {
        "union" => OpType::Add,
        "diff" => OpType::Subtract,
        _ => OpType::Intersect,
    };
    let r = compute_boolean(&ma, &mb, o)?;
    let mut v = Vec::with_capacity(r.ps.len());
    for p in &r.ps {
        v.push([p.x, p.y, p.z]);
    }
    let mut f = Vec::with_capacity(r.hs.len() / 3);
    for tri in r.hs.chunks(3) {
        if tri.len() == 3 {
            f.push([tri[0].tail, tri[1].tail, tri[2].tail]);
        }
    }
    Ok(Mesh { v, f })
}
fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 6 {
        eprintln!("usage: mbprobe crate op A B out");
        std::process::exit(2);
    }
    let (cand, op, pa, pb, out) = (&args[1], &args[2], &args[3], &args[4], &args[5]);
    let a = read_mesh(pa);
    let b = read_mesh(pb);
    let res = std::panic::catch_unwind(|| match cand.as_str() {
        "manifold" => run_manifold(&a, &b, op, false),
        "manifold_auto" => run_manifold(&a, &b, op, true),
        "boolmesh" => run_boolmesh(&a, &b, op),
        _ => Err(format!("unknown candidate {cand}")),
    });
    match res {
        Ok(Ok(m)) => {
            write_mesh(out, &m);
            println!(
                "RESULT {cand} ok {} {} volume={:.9}",
                m.v.len(),
                m.f.len(),
                volume(&m)
            );
        }
        Ok(Err(e)) => println!("RESULT {cand} error {e}"),
        Err(_) => println!("RESULT {cand} panic"),
    }
}
