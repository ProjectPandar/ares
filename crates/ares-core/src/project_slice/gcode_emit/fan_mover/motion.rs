//! GCodeReader motion tracking for the FanMover pass.

use super::{FanMover, helpers::LineMotion};

impl FanMover {
    pub(super) fn process_g_command(&mut self, command: &str, motion: &mut LineMotion) -> f64 {
        let number = atoi_prefix(&command[1..]);
        if number == 0 || number == 1 {
            self.linear_motion_time(motion)
        } else {
            0.0
        }
    }

    fn linear_motion_time(&self, motion: &mut LineMotion) -> f64 {
        let (dx, dy, dz) = (
            f64::from(motion.dx),
            f64::from(motion.dy),
            f64::from(motion.dz),
        );
        let dist_sq = dx * dx + dy * dy + dz * dz;
        if dist_sq > 0.0 {
            let dist = dist_sq.sqrt();
            motion.dist = dist as f32;
            if self.current_speed > 0.0 {
                return dist / self.current_speed;
            }
        }
        0.0
    }

    pub(super) fn prepare_motion(&self, motion: &mut LineMotion) {
        if let Some(x) = motion.x {
            motion.dx = x - self.position[0];
        }
        if let Some(y) = motion.y {
            motion.dy = y - self.position[1];
        }
        if let Some(z) = motion.z {
            motion.dz = z - self.position[2];
        }
        if let Some(e) = motion.e {
            motion.de = if self.relative_e {
                e
            } else {
                e - self.e_position
            };
        }
    }

    pub(super) fn commit_reader(&mut self, motion: &LineMotion) {
        if let Some(x) = motion.x {
            self.position[0] = x;
        }
        if let Some(y) = motion.y {
            self.position[1] = y;
        }
        if let Some(z) = motion.z {
            self.position[2] = z;
        }
        if let Some(e) = motion.e {
            self.e_position = e;
        }
    }
}

fn atoi_prefix(text: &str) -> i32 {
    let bytes = text.as_bytes();
    let mut index = 0;
    while index < bytes.len() && bytes[index].is_ascii_whitespace() {
        index += 1;
    }
    let mut sign = 1_i64;
    if index < bytes.len() && (bytes[index] == b'+' || bytes[index] == b'-') {
        if bytes[index] == b'-' {
            sign = -1;
        }
        index += 1;
    }
    let start = index;
    let mut value = 0_i64;
    while index < bytes.len() && bytes[index].is_ascii_digit() {
        value = value
            .saturating_mul(10)
            .saturating_add(i64::from(bytes[index] - b'0'));
        index += 1;
    }
    if index == start {
        0
    } else {
        (value * sign).clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
    }
}
