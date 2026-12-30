//! `GCodeProcessorResult::ObjectMass` sums and transforms
//! (`GCode/GCodeProcessor.hpp:281-342`, `GCodeProcessor.cpp:7836-7858`).

use crate::Transform3d;

/// `GCodeProcessorResult::ObjectMass::Sum`: mass, volume, first moment and the
/// uncentred second-moment sums of the extruded material.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ObjectMassSum {
    pub mass: f64,
    pub volume: f64,
    /// `m x`, `m y`, `m z` summed about the origin.
    pub moment: [f64; 3],
    /// `sum m x^2`, `sum m y^2`, `sum m z^2`.
    pub second: [f64; 3],
    /// `sum m x y`, `sum m x z`, `sum m y z`.
    pub cross: [f64; 3],
}

impl ObjectMassSum {
    pub fn add(&mut self, other: &Self) {
        self.mass += other.mass;
        self.volume += other.volume;
        for axis in 0..3 {
            self.moment[axis] += other.moment[axis];
            self.second[axis] += other.second[axis];
            self.cross[axis] += other.cross[axis];
        }
    }

    /// The sum of `m x x^T`.
    pub fn second_moments(&self) -> [[f64; 3]; 3] {
        [
            [self.second[0], self.cross[0], self.cross[1]],
            [self.cross[0], self.second[1], self.cross[2]],
            [self.cross[1], self.cross[2], self.second[2]],
        ]
    }

    pub fn set_second_moments(&mut self, sums: [[f64; 3]; 3]) {
        self.second = [sums[0][0], sums[1][1], sums[2][2]];
        self.cross = [sums[0][1], sums[0][2], sums[1][2]];
    }
}

/// `BoundingBoxf3` used by `ObjectMass::box`/`belt_box` (`BoundingBox.hpp:16-174`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MassBox {
    pub min: [f64; 3],
    pub max: [f64; 3],
    pub defined: bool,
}

impl Default for MassBox {
    fn default() -> Self {
        Self {
            min: [0.0; 3],
            max: [0.0; 3],
            defined: false,
        }
    }
}

impl MassBox {
    pub fn merge_point(&mut self, point: [f64; 3]) {
        if !self.defined {
            self.min = point;
            self.max = point;
            self.defined = true;
            return;
        }
        for ((min, max), value) in self.min.iter_mut().zip(&mut self.max).zip(point) {
            *min = min.min(value);
            *max = max.max(value);
        }
    }

    pub fn merge_box(&mut self, other: &Self) {
        if !other.defined {
            return;
        }
        if !self.defined {
            *self = *other;
            return;
        }
        for (((min, max), other_min), other_max) in self
            .min
            .iter_mut()
            .zip(&mut self.max)
            .zip(other.min)
            .zip(other.max)
        {
            *min = min.min(other_min);
            *max = max.max(other_max);
        }
    }

    pub fn translate(&mut self, translation: [f64; 3]) {
        for ((min, max), value) in self.min.iter_mut().zip(&mut self.max).zip(translation) {
            *min += value;
            *max += value;
        }
    }
}

/// The object instance and optional body an extrusion lies in (`GCodeProcessor.hpp:1252-1258`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MassLocation {
    pub object: i32,
    pub body: i32,
}

impl Default for MassLocation {
    fn default() -> Self {
        Self {
            object: -1,
            body: -1,
        }
    }
}

/// One plate, object instance, body or support mass record (`GCodeProcessor.hpp:313-328`).
#[derive(Clone, Debug, PartialEq)]
pub struct ObjectMass {
    /// Cumulative sums after `finalize_object_masses`.
    pub printed_up_to_layer: Vec<ObjectMassSum>,
    pub bounds: MassBox,
    /// Of a belt print, the box under the linear part of its G-code back-transform.
    pub belt_bounds: MassBox,
    /// Of an object, whether it is an assembly.
    pub assembly: bool,
    /// Of an object instance, its model object's name.
    pub name: String,
    /// Its index among that object's instances.
    pub instance: i32,
}

impl Default for ObjectMass {
    fn default() -> Self {
        Self {
            printed_up_to_layer: Vec::new(),
            bounds: MassBox::default(),
            belt_bounds: MassBox::default(),
            assembly: false,
            name: String::new(),
            instance: -1,
        }
    }
}

impl ObjectMass {
    pub fn total(&self) -> ObjectMassSum {
        self.printed_up_to_layer.last().copied().unwrap_or_default()
    }

    pub fn add(
        &mut self,
        sum: &ObjectMassSum,
        extent: &MassBox,
        belt_extent: &MassBox,
        layer: usize,
    ) {
        self.bounds.merge_box(extent);
        self.belt_bounds.merge_box(belt_extent);
        if self.printed_up_to_layer.len() <= layer {
            self.printed_up_to_layer
                .resize(layer + 1, ObjectMassSum::default());
        }
        self.printed_up_to_layer[layer].add(sum);
    }

    pub fn finalize_layers(&mut self) {
        for index in 1..self.printed_up_to_layer.len() {
            let previous = self.printed_up_to_layer[index - 1];
            self.printed_up_to_layer[index].add(&previous);
        }
    }

    /// Into the model's frame by a belt print's G-code back-transform
    /// (`GCodeProcessor.cpp:7845-7858`); mass and volume stay as printed.
    pub fn transform(&mut self, trafo: Transform3d) {
        let matrix = trafo.as_matrix();
        let linear = [
            [matrix[0][0], matrix[0][1], matrix[0][2]],
            [matrix[1][0], matrix[1][1], matrix[1][2]],
            [matrix[2][0], matrix[2][1], matrix[2][2]],
        ];
        let translation = [matrix[0][3], matrix[1][3], matrix[2][3]];
        let transpose = transpose3(linear);
        for sum in &mut self.printed_up_to_layer {
            let moment = mul_vec3(linear, sum.moment);
            let rotated = mul_mat3(mul_mat3(linear, sum.second_moments()), transpose);
            sum.set_second_moments(transformed_second_moments(
                rotated,
                moment,
                translation,
                sum.mass,
            ));
            sum.moment = [
                moment[0] + sum.mass * translation[0],
                moment[1] + sum.mass * translation[1],
                moment[2] + sum.mass * translation[2],
            ];
        }
        self.bounds = self.belt_bounds;
        if self.bounds.defined {
            self.bounds.translate(translation);
        }
    }
}

fn transformed_second_moments(
    rotated: [[f64; 3]; 3],
    moment: [f64; 3],
    translation: [f64; 3],
    mass: f64,
) -> [[f64; 3]; 3] {
    let first_outer: [[f64; 3]; 3] =
        std::array::from_fn(|row| std::array::from_fn(|column| moment[row] * translation[column]));
    let second_outer: [[f64; 3]; 3] =
        std::array::from_fn(|row| std::array::from_fn(|column| translation[row] * moment[column]));
    let scaled_outer: [[f64; 3]; 3] = std::array::from_fn(|row| {
        std::array::from_fn(|column| (mass * translation[row]) * translation[column])
    });
    std::array::from_fn(|row| {
        std::array::from_fn(|column| {
            ((rotated[row][column] + first_outer[row][column]) + second_outer[row][column])
                + scaled_outer[row][column]
        })
    })
}

fn transpose3(matrix: [[f64; 3]; 3]) -> [[f64; 3]; 3] {
    std::array::from_fn(|row| std::array::from_fn(|column| matrix[column][row]))
}

fn mul_mat3(left: [[f64; 3]; 3], right: [[f64; 3]; 3]) -> [[f64; 3]; 3] {
    std::array::from_fn(|row| {
        std::array::from_fn(|column| {
            (left[row][0] * right[0][column] + left[row][1] * right[1][column])
                + left[row][2] * right[2][column]
        })
    })
}

pub(crate) fn mul_vec3(matrix: [[f64; 3]; 3], vector: [f64; 3]) -> [f64; 3] {
    std::array::from_fn(|row| {
        (matrix[row][0] * vector[0] + matrix[row][1] * vector[1]) + matrix[row][2] * vector[2]
    })
}
