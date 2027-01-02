//! Exact comparison of squared distances between double coordinates, matching
//! CGAL's `Filtered_predicate` sign on ties.

use std::cmp::Ordering;

fn two_sum(a: f64, b: f64) -> (f64, f64) {
    let sum = a + b;
    let b_virtual = sum - a;
    let a_virtual = sum - b_virtual;
    let b_roundoff = b - b_virtual;
    let a_roundoff = a - a_virtual;
    (sum, a_roundoff + b_roundoff)
}

fn two_diff(a: f64, b: f64) -> (f64, f64) {
    let diff = a - b;
    let b_virtual = a - diff;
    let a_virtual = diff + b_virtual;
    let b_roundoff = b_virtual - b;
    let a_roundoff = a - a_virtual;
    (diff, a_roundoff + b_roundoff)
}

fn two_prod(a: f64, b: f64) -> (f64, f64) {
    let product = a * b;
    (product, a.mul_add(b, -product))
}

fn grow_expansion(expansion: &mut Vec<f64>, value: f64) {
    let mut carry = value;
    let mut output = Vec::with_capacity(expansion.len() + 1);
    for &term in expansion.iter() {
        let (sum, error) = two_sum(carry, term);
        if error != 0.0 {
            output.push(error);
        }
        carry = sum;
    }
    if carry != 0.0 {
        output.push(carry);
    }
    *expansion = output;
}

fn add_square(expansion: &mut Vec<f64>, a: f64, b: f64) {
    let (diff, diff_error) = two_diff(a, b);
    let (square, square_error) = two_prod(diff, diff);
    grow_expansion(expansion, square_error);
    grow_expansion(expansion, square);
    let (cross1, cross2) = two_prod(diff, diff_error);
    grow_expansion(expansion, cross1);
    grow_expansion(expansion, cross2);
    let (error_square, _) = two_prod(diff_error, diff_error);
    grow_expansion(expansion, error_square);
}

fn point_distance_expansion(query: [f64; 3], point: [f64; 3]) -> Vec<f64> {
    let mut expansion = Vec::new();
    for axis in 0..3 {
        add_square(&mut expansion, query[axis], point[axis]);
    }
    expansion
}

fn compare_expansions(left: &[f64], right: &[f64]) -> Ordering {
    let mut difference = left.to_vec();
    for &term in right {
        grow_expansion(&mut difference, -term);
    }
    let sign = difference
        .iter()
        .rev()
        .find(|term| **term != 0.0)
        .copied()
        .unwrap_or(0.0);
    if sign < 0.0 {
        Ordering::Less
    } else if sign > 0.0 {
        Ordering::Greater
    } else {
        Ordering::Equal
    }
}

fn squared_double(query: [f64; 3], point: [f64; 3]) -> f64 {
    let dx = query[0] - point[0];
    let dy = query[1] - point[1];
    let dz = query[2] - point[2];
    (dx * dx + dy * dy) + dz * dz
}

pub(super) fn compare_point_distances(
    query: [f64; 3],
    first: [f64; 3],
    second: [f64; 3],
) -> Ordering {
    let first_squared = squared_double(query, first);
    let second_squared = squared_double(query, second);
    let difference = first_squared - second_squared;
    let max_coordinate = (0..3)
        .flat_map(|axis| {
            [
                (query[axis] - first[axis]).abs(),
                (query[axis] - second[axis]).abs(),
            ]
        })
        .fold(0.0_f64, f64::max);
    if (2.4270110240188426e-147..=8.37987995621412e152).contains(&max_coordinate) {
        let epsilon = 3.777_469_212_673_224e-15 * max_coordinate * max_coordinate;
        if difference > epsilon {
            return Ordering::Greater;
        }
        if difference < -epsilon {
            return Ordering::Less;
        }
    }
    compare_expansions(
        &point_distance_expansion(query, first),
        &point_distance_expansion(query, second),
    )
}
