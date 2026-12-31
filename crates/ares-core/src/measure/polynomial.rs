//! MeasureUtils.hpp `Polynomial1` and `RootsPolynomial` (GTE adaptation).

#[derive(Clone, Debug)]
pub struct Polynomial1 {
    pub c: Vec<f64>,
}

impl Polynomial1 {
    pub fn from_values(values: &[f64]) -> Self {
        let mut p = Self { c: values.to_vec() };
        p.eliminate_leading_zeros();
        p
    }
    pub fn with_degree(degree: usize) -> Self {
        Self {
            c: vec![0.0; degree + 1],
        }
    }
    pub fn eliminate_leading_zeros(&mut self) {
        if self.c.len() <= 1 {
            return;
        }
        let mut leading = self.c.len() - 1;
        while leading > 0 && self.c[leading] == 0.0 {
            leading -= 1;
        }
        self.c.truncate(leading + 1);
    }
    pub fn degree(&self) -> usize {
        self.c.len() - 1
    }
    pub fn eval(&self, t: f64) -> f64 {
        let mut i = self.c.len() as i32 - 1;
        let mut result = self.c[i as usize];
        i -= 1;
        while i >= 0 {
            result *= t;
            result += self.c[i as usize];
            i -= 1;
        }
        result
    }
    pub fn mul(&self, other: &Self) -> Self {
        let d0 = self.degree();
        let d1 = other.degree();
        let mut result = Self::with_degree(d0 + d1);
        for i0 in 0..=d0 {
            for i1 in 0..=d1 {
                result.c[i0 + i1] += self.c[i0] * other.c[i1];
            }
        }
        result
    }
    pub fn add(&self, other: &Self) -> Self {
        let (d0, d1) = (self.degree(), other.degree());
        let mut result = Self::with_degree(d0.max(d1));
        if d0 >= d1 {
            for i in 0..=d1 {
                result.c[i] = self.c[i] + other.c[i];
            }
            for i in (d1 + 1)..=d0 {
                result.c[i] = self.c[i];
            }
        } else {
            for i in 0..=d0 {
                result.c[i] = self.c[i] + other.c[i];
            }
            for i in (d0 + 1)..=d1 {
                result.c[i] = other.c[i];
            }
        }
        result.eliminate_leading_zeros();
        result
    }
    pub fn sub(&self, other: &Self) -> Self {
        let (d0, d1) = (self.degree(), other.degree());
        let mut result = Self::with_degree(d0.max(d1));
        if d0 >= d1 {
            for i in 0..=d1 {
                result.c[i] = self.c[i] - other.c[i];
            }
            for i in (d1 + 1)..=d0 {
                result.c[i] = self.c[i];
            }
        } else {
            for i in 0..=d0 {
                result.c[i] = self.c[i] - other.c[i];
            }
            for i in (d0 + 1)..=d1 {
                result.c[i] = -other.c[i];
            }
        }
        result.eliminate_leading_zeros();
        result
    }
    pub fn scale(&self, scalar: f64) -> Self {
        let mut result = Self::with_degree(self.degree());
        for i in 0..=self.degree() {
            result.c[i] = scalar * self.c[i];
        }
        result
    }
}

pub fn eval_poly(degree: i32, coeffs: &[f64], t: f64) -> f64 {
    let mut i = degree;
    let mut result = coeffs[i as usize];
    while {
        i -= 1;
        i >= 0
    } {
        result = t * result + coeffs[i as usize];
    }
    result
}

fn find_bisect(
    (degree, coeffs, max_iterations): (i32, &[f64], u32),
    mut tmin: f64,
    mut tmax: f64,
    root: &mut f64,
) -> bool {
    let mut pmin = eval_poly(degree, coeffs, tmin);
    if pmin == 0.0 {
        *root = tmin;
        return true;
    }
    let mut pmax = eval_poly(degree, coeffs, tmax);
    if pmax == 0.0 {
        *root = tmax;
        return true;
    }
    if pmin * pmax > 0.0 {
        return false;
    }
    if tmin >= tmax {
        return false;
    }
    for _ in 1..=max_iterations {
        *root = 0.5 * (tmin + tmax);
        if *root == tmin || *root == tmax {
            break;
        }
        let p = eval_poly(degree, coeffs, *root);
        let product = p * pmin;
        if product < 0.0 {
            tmax = *root;
            pmax = p;
        } else if product > 0.0 {
            tmin = *root;
            pmin = p;
        } else {
            break;
        }
    }
    let _ = pmax;
    true
}

fn find_recursive(
    (degree, coeffs, max_iterations): (i32, &[f64], u32),
    tmin: f64,
    tmax: f64,
    roots: &mut Vec<f64>,
) -> i32 {
    if degree == 1 {
        let mut root = 0.0;
        let mut num_roots = 0;
        if coeffs[1] != 0.0 {
            root = -coeffs[0] / coeffs[1];
            num_roots = 1;
        } else if coeffs[0] == 0.0 {
            root = 0.0;
            num_roots = 1;
        }
        if num_roots > 0 && tmin <= root && root <= tmax {
            roots.push(root);
            return 1;
        }
        return 0;
    }
    let deriv_degree = degree - 1;
    let mut deriv_coeff = vec![0.0; (deriv_degree + 1) as usize];
    for i in 0..=deriv_degree {
        deriv_coeff[i as usize] = coeffs[(i + 1) as usize] * ((i + 1) as f64) / (degree as f64);
    }
    let mut deriv_roots = Vec::new();
    let num_deriv_roots = find_recursive(
        (deriv_degree, &deriv_coeff, max_iterations),
        tmin,
        tmax,
        &mut deriv_roots,
    );
    let mut num_roots = 0;
    let mut root = 0.0;
    if num_deriv_roots > 0 {
        if find_bisect(
            (degree, coeffs, max_iterations),
            tmin,
            deriv_roots[0],
            &mut root,
        ) {
            roots.push(root);
            num_roots += 1;
        }
        for i in 0..(num_deriv_roots as usize - 1) {
            if find_bisect(
                (degree, coeffs, max_iterations),
                deriv_roots[i],
                deriv_roots[i + 1],
                &mut root,
            ) {
                roots.push(root);
                num_roots += 1;
            }
        }
        if find_bisect(
            (degree, coeffs, max_iterations),
            deriv_roots[num_deriv_roots as usize - 1],
            tmax,
            &mut root,
        ) {
            roots.push(root);
            num_roots += 1;
        }
    } else if find_bisect((degree, coeffs, max_iterations), tmin, tmax, &mut root) {
        roots.push(root);
        num_roots += 1;
    }
    num_roots
}

/// `RootsPolynomial::Find(degree, c, maxIterations, roots)` on (-inf, +inf).
pub fn roots_find(mut degree: i32, coeffs: &[f64], max_iterations: u32) -> Vec<f64> {
    while degree >= 0 && coeffs[degree as usize] == 0.0 {
        degree -= 1;
    }
    if degree > 0 {
        let one = 1.0;
        let inv_leading = one / coeffs[degree as usize];
        let mut max_value = 0.0;
        for i in 0..degree {
            let value = (coeffs[i as usize] * inv_leading).abs();
            if value > max_value {
                max_value = value;
            }
        }
        let bound = one + max_value;
        let mut roots = Vec::new();
        find_recursive((degree, coeffs, max_iterations), -bound, bound, &mut roots);
        roots
    } else if degree == 0 {
        Vec::new()
    } else {
        vec![0.0]
    }
}
