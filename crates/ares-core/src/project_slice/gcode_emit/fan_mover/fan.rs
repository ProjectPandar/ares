//! Fan command processing (`FanMover::process_fan_command`) — the
//! M106/M107 handling, kickstart insertion, and gradient back-fill.

use crate::ExtrusionRole;

use super::helpers::set_fan_line;
use super::helpers::{LineMotion, e_digits, replace_word, split_line, xyz_digits};
use super::{BufferData, FanMover, Kickstart};

impl FanMover {
    pub(super) fn process_fan_command(&mut self, raw: &str, fan_speed: i16, time: &mut f64) {
        if self.back_buffer_fan_speed >= fan_speed {
            return;
        }
        if self.nb_seconds_delay > 0.0
            && (!self.only_overhangs || self.current_role == ExtrusionRole::OverhangPerimeter)
        {
            *time = -1.0;
            self.process_delayed_fan(raw, fan_speed);
        } else if self.kickstart <= 0.0 {
            // Nothing to do — printed in the buffer as other lines are.
        } else if let Some(kick) = &mut self.current_kickstart
            && kick.time > 0.0
        {
            if self.back_buffer_fan_speed >= fan_speed {
                self.current_kickstart = None;
            } else {
                let kickstart_duration =
                    self.kickstart * f32::from(fan_speed - self.back_buffer_fan_speed) / 100.0;
                kick.fan_speed = fan_speed;
                kick.time += kickstart_duration;
                self.current_kickstart = Some(*kick);
                self.current_kickstart_raw = raw.to_owned();
                *time = -1.0;
            }
        } else if self.back_buffer_fan_speed < fan_speed - 10 {
            *time = -1.0;
            let kickstart_duration =
                self.kickstart * f32::from(fan_speed - self.back_buffer_fan_speed) / 100.0;
            self.push_buffer(
                BufferData::new(
                    set_fan_line(
                        self.flavor,
                        100,
                        self.gcode_comments,
                        self.part_cooling_fan_min_pwm,
                    ),
                    0.0,
                    fan_speed,
                    true,
                ),
                &LineMotion::default(),
                self.position,
                self.e_position,
            );
            self.current_kickstart = Some(Kickstart {
                fan_speed,
                time: kickstart_duration,
            });
            self.current_kickstart_raw = raw.to_owned();
        }
    }

    fn process_delayed_fan(&mut self, raw: &str, fan_speed: i16) {
        if self.kickstart > 0.0 && fan_speed > self.front_buffer_fan_speed {
            self.current_kickstart = None;
            self.remove_slow_fan(fan_speed, (self.buffer_time_size + 1.0) as f32);
            self.remove_slow_fan(255, self.kickstart);
            if !self.buffer.is_empty()
                && (self.buffer_time_size - f64::from(self.buffer[0].time) * 0.1)
                    > f64::from(self.nb_seconds_delay)
            {
                self.print_in_middle(
                    0,
                    (self.buffer_time_size - f64::from(self.nb_seconds_delay)) as f32,
                    &set_fan_line(
                        self.flavor,
                        100,
                        self.gcode_comments,
                        self.part_cooling_fan_min_pwm,
                    ),
                );
            } else {
                self.output.push_str(&set_fan_line(
                    self.flavor,
                    100,
                    self.gcode_comments,
                    self.part_cooling_fan_min_pwm,
                ));
            }
            let kickstart_duration =
                self.kickstart * f32::from(fan_speed - self.front_buffer_fan_speed) / 100.0;
            self.schedule_delayed_target(raw, fan_speed, kickstart_duration);
            self.front_buffer_fan_speed = fan_speed;
        } else {
            self.remove_slow_fan(fan_speed, (self.buffer_time_size + 1.0) as f32);
            if !self.buffer.is_empty()
                && (self.buffer_time_size - f64::from(self.buffer[0].time) * 0.1)
                    > f64::from(self.nb_seconds_delay)
            {
                self.print_in_middle(
                    0,
                    (self.buffer_time_size - f64::from(self.nb_seconds_delay)) as f32,
                    raw,
                );
            } else {
                self.output.push_str(raw);
                self.output.push('\n');
            }
            self.front_buffer_fan_speed = fan_speed;
        }
    }

    fn schedule_delayed_target(&mut self, raw: &str, fan_speed: i16, kickstart_duration: f32) {
        let mut time_count = kickstart_duration;
        let mut index = 0;
        while index < self.buffer.len() && time_count > 0.0 {
            time_count -= self.buffer[index].time;
            if time_count < 0.0 {
                let data = BufferData::new(raw.to_owned(), 0.0, fan_speed, true);
                self.put_in_middle(index, self.buffer[index].time + time_count, data);
                break;
            }
            index += 1;
        }
        if time_count > 0.0 {
            self.current_kickstart = Some(Kickstart {
                fan_speed,
                time: time_count,
            });
            self.current_kickstart_raw = raw.to_owned();
        }
    }

    pub(super) fn push_buffer(
        &mut self,
        data: BufferData,
        motion: &LineMotion,
        start: [f32; 3],
        e_start: f32,
    ) {
        self.buffer_time_size += f64::from(data.time);
        let mut data = data;
        // FanMover.cpp:444-449 stores the START coordinate (reader position
        // before the move) plus the delta; the split math `x + dx*percent`
        // interpolates within the segment.
        if motion.x.is_some() {
            data.x = start[0];
            data.dx = motion.dx;
        }
        if motion.y.is_some() {
            data.y = start[1];
            data.dy = motion.dy;
        }
        if motion.z.is_some() {
            data.z = start[2];
            data.dz = motion.dz;
        }
        if motion.e.is_some() {
            data.e = e_start;
            data.de = motion.de;
        }
        self.buffer.push_back(data);
    }

    /// `_put_in_middle_G1` (FanMover.cpp:135-191): split the buffered line
    /// at `nb_sec` from its start, inserting the fan line between.
    pub(super) fn put_in_middle(&mut self, index: usize, nb_sec: f32, line: BufferData) {
        let item_time = self.buffer[index].time;
        if nb_sec > item_time * 0.9 {
            self.buffer.insert(index + 1, line);
        } else if nb_sec < item_time * 0.1 || item_time == 0.0 {
            self.buffer.insert(index, line);
        } else if self.buffer[index].raw.starts_with("G1 ") {
            let percent = nb_sec / item_time;
            let before = self.split_middle_item(index, percent);
            self.buffer.insert(index, before);
            self.buffer.insert(index + 1, line);
        } else {
            self.buffer.insert(index, line);
        }
    }

    fn split_middle_item(&mut self, index: usize, percent: f32) -> BufferData {
        let high_precision = self.line_high_precision(&self.buffer[index]);
        let xyz_dp = xyz_digits(high_precision);
        let e_dp = e_digits(high_precision);
        let relative_e = self.relative_e;
        let mut before = self.buffer[index].clone();
        before.time *= percent;
        self.buffer[index].time *= 1.0 - percent;
        let item = &mut self.buffer[index];
        if item.dx != 0.0 {
            before.dx = item.dx * percent;
            item.x += before.dx;
            item.dx *= 1.0 - percent;
            before.raw = replace_word(&before.raw, 'X', before.x + before.dx, xyz_dp);
        }
        if item.dy != 0.0 {
            before.dy = item.dy * percent;
            item.y += before.dy;
            item.dy *= 1.0 - percent;
            before.raw = replace_word(&before.raw, 'Y', before.y + before.dy, xyz_dp);
        }
        if item.dz != 0.0 {
            before.dz = item.dz * percent;
            item.z += before.dz;
            item.dz *= 1.0 - percent;
            before.raw = replace_word(&before.raw, 'Z', before.z + before.dz, xyz_dp);
        }
        if item.de == 0.0 {
            return before;
        }
        before.de = item.de * percent;
        if relative_e {
            before.raw = replace_word(&before.raw, 'E', before.de, e_dp);
            item.de *= 1.0 - percent;
            item.raw = replace_word(&item.raw, 'E', item.de, e_dp);
        } else {
            item.e += before.de;
            item.de *= 1.0 - percent;
            before.raw = replace_word(&before.raw, 'E', before.e + before.de, e_dp);
        }
        before
    }

    /// `_print_in_middle_G1` (FanMover.cpp:193–235) emits the fan command
    /// before, after, or within the front move.
    fn print_in_middle(&mut self, index: usize, nb_sec: f32, fan_line: &str) {
        let mut item = self.buffer.remove(index).expect("valid buffer index");
        let duration = f64::from(item.time);
        self.buffer_time_size -= duration;
        let insertion = f64::from(nb_sec);
        if insertion < duration * 0.1 {
            self.append_fan_line(fan_line);
            self.output.push_str(&item.raw);
            self.output.push('\n');
        } else if insertion > duration * 0.9 {
            self.output.push_str(&item.raw);
            self.output.push('\n');
            self.append_fan_line(fan_line);
        } else if item.raw.starts_with("G1 ") {
            let percent = nb_sec / item.time;
            let high_precision = self.line_high_precision(&item);
            let (before, after) = split_line(
                &mut item,
                percent,
                self.relative_e,
                xyz_digits(high_precision),
                e_digits(high_precision),
            );
            self.output.push_str(&before);
            self.output.push('\n');
            self.append_fan_line(fan_line);
            self.output.push_str(&after);
            self.output.push('\n');
        } else {
            self.append_fan_line(fan_line);
            self.output.push_str(&item.raw);
            self.output.push('\n');
        }
    }

    fn append_fan_line(&mut self, fan_line: &str) {
        self.output.push_str(fan_line);
        if !fan_line.ends_with('\n') {
            self.output.push('\n');
        }
    }

    /// `_remove_slow_fan` (FanMover.cpp:214-227).
    fn remove_slow_fan(&mut self, min_speed: i16, mut past_sec: f32) {
        let mut index = 0;
        while index < self.buffer.len() && past_sec > 0.0 {
            past_sec -= self.buffer[index].time;
            if self.buffer[index].fan_speed >= 0 && self.buffer[index].fan_speed < min_speed {
                let removed = self.buffer.remove(index).expect("valid buffer index");
                self.buffer_time_size -= f64::from(removed.time);
            } else {
                index += 1;
            }
        }
    }
}
