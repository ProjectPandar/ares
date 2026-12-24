//! `CGAL::Surface_mesh` connectivity and `Euler_operations` used by the
//! local self-intersection remesher (`Surface_mesh.h`, `Euler_operations.h`).
mod border;
mod collapse;
mod euler;
mod garbage;
mod storage;
mod traverse;
mod validate;

pub(crate) use storage::{Mesh, NULL};
