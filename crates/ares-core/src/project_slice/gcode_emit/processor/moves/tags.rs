//! Tag comments (`GCodeProcessor.cpp:57-102` reserved tags,
//! `:3113-3330` `process_tags`).

use super::MoveRecorder;
use crate::ExtrusionRole;
use crate::gcode_processor::printable_area::{TagChange, parse_object_label_id, parse_print_z};
use crate::gcode_processor::{CustomGCodeItem, CustomGCodeType, EMoveType};

pub(super) struct Tags {
    role: &'static str,
    height: &'static str,
    width: &'static str,
    layer_change: &'static str,
    color_change: &'static str,
    pause_print: &'static str,
    custom_code: &'static str,
}

/// `Reserved_Tags` / `Reserved_Tags_compatible` (`GCodeProcessor.cpp:57-102`).
pub(super) const BBL_TAGS: Tags = Tags {
    role: " FEATURE: ",
    height: " LAYER_HEIGHT: ",
    width: " LINE_WIDTH: ",
    layer_change: " CHANGE_LAYER",
    color_change: " COLOR_CHANGE",
    pause_print: " PAUSE_PRINTING",
    custom_code: " CUSTOM_GCODE",
};

pub(super) const COMPATIBLE_TAGS: Tags = Tags {
    role: "TYPE:",
    height: "HEIGHT:",
    width: "WIDTH:",
    layer_change: "LAYER_CHANGE",
    color_change: "COLOR_CHANGE",
    pause_print: "PAUSE_PRINT",
    custom_code: "CUSTOM_GCODE",
};

/// One parse shared by move recording and timing, including unrecorded slices.
#[derive(Clone, Copy)]
pub(in crate::project_slice::gcode_emit::processor) enum CustomTag<'a> {
    ColorChange {
        filament: usize,
        color: Option<&'a str>,
    },
    PausePrint,
    Custom,
}

impl CustomTag<'_> {
    pub(in crate::project_slice::gcode_emit::processor) fn time_kind(
        self,
        active: usize,
    ) -> Option<CustomGCodeType> {
        match self {
            Self::ColorChange { filament, .. } if filament == active => {
                Some(CustomGCodeType::ColorChange)
            }
            Self::PausePrint => Some(CustomGCodeType::PausePrint),
            Self::ColorChange { .. } | Self::Custom => None,
        }
    }
}

#[derive(Clone, Copy)]
pub(in crate::project_slice::gcode_emit::processor) struct ParsedLine<'a> {
    pub(in crate::project_slice::gcode_emit::processor) raw: &'a str,
    pub(in crate::project_slice::gcode_emit::processor) comment: Option<&'a str>,
    pub(in crate::project_slice::gcode_emit::processor) custom: Option<CustomTag<'a>>,
    pub(in crate::project_slice::gcode_emit::processor) wiping: Option<bool>,
}

impl<'a> ParsedLine<'a> {
    pub(in crate::project_slice::gcode_emit::processor) fn new(raw: &'a str, bbl: bool) -> Self {
        let comment = raw.trim_start_matches([' ', '\t']).strip_prefix(';');
        Self {
            raw,
            comment,
            custom: parse_custom_tag(raw, bbl),
            wiping: parse_wipe_tag(raw, bbl),
        }
    }
}

fn parse_wipe_tag(line: &str, bbl: bool) -> Option<bool> {
    let line = line.trim_start_matches([' ', '\t']);
    if bbl {
        return match line.trim() {
            "; WIPE_START" | ";WIPE_START" => Some(true),
            "; WIPE_END" | ";WIPE_END" => Some(false),
            _ => None,
        };
    }
    // GCodeProcessor.hpp:375 selects compatible tokens (cpp:81-84);
    // cpp:3146-3155 prefix-matches without stripping comment-leading spaces.
    let comment = line.strip_prefix(';')?;
    if comment.starts_with("WIPE_START") {
        Some(true)
    } else if comment.starts_with("WIPE_END") {
        Some(false)
    } else {
        None
    }
}

pub(in crate::project_slice::gcode_emit::processor) fn has_custom_tag(
    line: &str,
    bbl: bool,
) -> bool {
    parse_custom_tag(line, bbl).is_some()
}

pub(in crate::project_slice::gcode_emit::processor) fn text_has_custom_tag(
    text: &str,
    bbl: bool,
) -> bool {
    let (off1, off2) = if bbl { (7, 8) } else { (6, 7) };
    let mut search = 0;
    while let Some(rel) = text[search..].find('_') {
        let u = search + rel;
        if line_at_underscore_has_custom_tag(text, u, off1, bbl)
            || line_at_underscore_has_custom_tag(text, u, off2, bbl)
        {
            return true;
        }
        search = u + 1;
    }
    false
}

fn line_at_underscore_has_custom_tag(text: &str, u: usize, off: usize, bbl: bool) -> bool {
    let bytes = text.as_bytes();
    if u < off || bytes[u - off] != b';' {
        return false;
    }
    let mut line_start = u - off;
    if line_start > 0 && bytes[line_start - 1] != b'\n' {
        let mut start = line_start;
        while start > 0 && matches!(bytes[start - 1], b' ' | b'\t') {
            start -= 1;
        }
        if start == 0 || bytes[start - 1] != b'\n' {
            return false;
        }
        line_start = start;
    }
    let mut line_end = text[u + 1..].find('\n').map_or(bytes.len(), |o| u + 1 + o);
    if line_end > line_start && bytes[line_end - 1] == b'\r' {
        line_end -= 1;
    }
    has_custom_tag(&text[line_start..line_end], bbl)
}

fn parse_custom_tag(line: &str, bbl: bool) -> Option<CustomTag<'_>> {
    let line = line.trim_start_matches([' ', '\t']);
    let comment = line.strip_prefix(';')?;
    let tags = if bbl { &BBL_TAGS } else { &COMPATIBLE_TAGS };
    if comment.starts_with(tags.color_change) {
        // boost::split(token_compress_on) retains the final empty token.
        let mut tokens = comment
            .split(',')
            .filter(|token| !token.is_empty())
            .chain(comment.ends_with(',').then_some(""));
        let mut filament = 0;
        if let Some(tool) = tokens.nth(1).and_then(|token| token.strip_prefix('T')) {
            match tool.parse::<i32>() {
                Ok(tool @ 0..=255) => filament = tool as usize,
                _ => return None,
            }
        }
        Some(CustomTag::ColorChange {
            filament,
            color: tokens.next(),
        })
    } else if comment == tags.pause_print {
        Some(CustomTag::PausePrint)
    } else if comment == tags.custom_code {
        Some(CustomTag::Custom)
    } else {
        None
    }
}

fn parse_tag_number(text: &str) -> Option<f32> {
    let (value, parsed) = crate::project::string_to_double_decimal_point(text);
    (parsed == text.len()).then_some(value as f32)
}

impl MoveRecorder<'_> {
    /// Reserved comment tags update timing and geometry state even when
    /// move vertices are not recorded (`GCodeProcessor.cpp:5030-5050`).
    pub(super) fn tag_state(&mut self, source: usize, comment: &str, g1_line_id: usize) -> bool {
        let tags = self.tags;
        let z_tag = comment.strip_prefix(" Z_HEIGHT:").or_else(|| {
            self.belt_printer
                .then_some(comment)
                .and_then(|c| c.strip_prefix("Z:"))
        });
        if let Some(z) = z_tag {
            if let Some(z) = z
                .split_whitespace()
                .next()
                .and_then(|v| v.parse::<f32>().ok())
            {
                self.print_z = z;
            }
            return true;
        }
        if let Some(role) = comment.strip_prefix(tags.role) {
            self.role = ExtrusionRole::from_name(role);
            self.processing_start_custom_gcode =
                self.role == ExtrusionRole::Custom && g1_line_id == 0;
        } else if comment.starts_with(" start printing object") {
            self.object_label_id = parse_object_label_id(comment);
            self.record_tag_change(source);
        } else if comment.starts_with(" stop printing object") {
            self.object_label_id = -1;
            self.record_tag_change(source);
        } else if let Some(z) = comment.strip_prefix(" Z_HEIGHT:") {
            self.print_z = parse_print_z(z);
            self.record_tag_change(source);
        } else if self.belt_printer
            && let Some(z) = comment.strip_prefix("Z:")
        {
            self.print_z = parse_print_z(z);
            self.record_tag_change(source);
        } else if let Some(height) = comment.strip_prefix(tags.height) {
            if let Some(height) = parse_tag_number(height) {
                self.forced_height = height;
            }
        } else if let Some(width) = comment.strip_prefix(tags.width) {
            if let Some(width) = parse_tag_number(width) {
                self.forced_width = width;
            }
        } else if comment.starts_with(" CONFIG_BLOCK_START") {
            self.in_config_block = true;
        } else if comment.starts_with(" CONFIG_BLOCK_END") {
            self.in_config_block = false;
        } else if !self.in_config_block
            && let Some(angle) = comment.strip_prefix(" belt_slice_rotation_angle = ")
        {
            if let Ok(angle) = angle.parse::<f32>() {
                self.belt_tilt_angle = angle.abs();
            }
        } else if comment == tags.layer_change {
            self.layer_id += 1;
        } else {
            return false;
        }
        true
    }

    pub(super) fn tag(
        &mut self,
        source: usize,
        line: ParsedLine<'_>,
        g1_line_id: usize,
        position: [f64; 4],
    ) {
        let comment = line.comment.unwrap_or("");
        let custom = line.custom;
        if self.tag_state(source, comment, g1_line_id) {
            return;
        }
        if let Some(CustomTag::ColorChange { filament, color }) = custom {
            self.color_change(source, filament, color, position);
        } else if matches!(custom, Some(CustomTag::PausePrint)) {
            self.store(source, EMoveType::PausePrint, [position; 2], 0.0);
            if self.mode == super::RecordMode::Full {
                self.custom_gcode_per_print_z.push(CustomGCodeItem {
                    print_z: position[2],
                    kind: CustomGCodeType::PausePrint,
                    raw_kind: CustomGCodeType::PausePrint.number(),
                    extruder: self.filament as i32 + 1,
                    color: String::new(),
                    extra: String::new(),
                });
            }
            self.set_option();
        } else if matches!(custom, Some(CustomTag::Custom)) {
            self.store(source, EMoveType::CustomGCode, [position; 2], 0.0);
            if self.mode == super::RecordMode::Full {
                self.custom_gcode_per_print_z.push(CustomGCodeItem {
                    print_z: position[2],
                    kind: CustomGCodeType::Custom,
                    raw_kind: CustomGCodeType::Custom.number(),
                    extruder: self.filament as i32 + 1,
                    color: String::new(),
                    extra: String::new(),
                });
            }
            self.set_option();
        }
    }

    fn record_tag_change(&mut self, source: usize) {
        if self.mode != super::RecordMode::Full {
            return;
        }
        if let Some(last) = self.tag_changes.last()
            && last.object_label_id == self.object_label_id
            && last.print_z == self.print_z
        {
            return;
        }
        self.tag_changes.push(TagChange {
            source: source as u32,
            object_label_id: self.object_label_id,
            print_z: self.print_z,
        });
    }

    /// `GCodeProcessor.cpp:3237-3301`: active-filament metadata and color ids.
    fn color_change(
        &mut self,
        source: usize,
        filament: usize,
        color: Option<&str>,
        position: [f64; 4],
    ) {
        const DEFAULT_COLORS: [&str; 6] = [
            "#0B2C7A", "#1C8891", "#AAF200", "#F5CE0A", "#D16830", "#942616",
        ];
        if self.mode != super::RecordMode::Full {
            if self.filament == filament {
                self.store(source, EMoveType::ColorChange, [position; 2], 0.0);
                self.set_option();
            }
            return;
        }
        let color = match color {
            Some(color)
                if color.len() == 7
                    && color.starts_with('#')
                    && color.as_bytes()[1..].iter().all(u8::is_ascii_hexdigit) =>
            {
                color
            }
            Some(_) => DEFAULT_COLORS[0],
            None => {
                let color = DEFAULT_COLORS[self.last_default_color];
                self.last_default_color = (self.last_default_color + 1) % DEFAULT_COLORS.len();
                color
            }
        };
        if let Some(color) = self.extruder_colors.get_mut(filament) {
            *color = (self.extruder_offsets.len() as u8).wrapping_add(self.cp_color_counter);
        }
        self.cp_color_counter = self.cp_color_counter.wrapping_add(1);
        if self.cp_color_counter == u8::MAX {
            self.cp_color_counter = 0;
        }
        if self.filament == filament {
            self.cp_color_current = self.extruder_colors[filament];
            self.store(source, EMoveType::ColorChange, [position; 2], 0.0);
            self.custom_gcode_per_print_z.push(CustomGCodeItem {
                print_z: position[2],
                kind: CustomGCodeType::ColorChange,
                raw_kind: CustomGCodeType::ColorChange.number(),
                extruder: filament as i32 + 1,
                color: color.to_owned(),
                extra: String::new(),
            });
            self.set_option();
            self.flush_color_change_volume();
        }
    }
}
