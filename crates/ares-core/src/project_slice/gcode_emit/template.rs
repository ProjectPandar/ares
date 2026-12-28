use std::rc::Rc;

use crate::project_slice::perimeters::classic::traversal::PreparedPostClassicTraversal;

use super::{
    expression::ParseFailure,
    value::{Config, variables::Variables},
};
use parser::{Arm, Condition, Node, parse};

mod brace;
mod error;
mod imex;
pub(super) use imex::Mode as ImexMode;
mod legacy;
mod macro_block;
mod parser;

enum CompiledNode {
    Text { segments: Vec<TextSegment> },
    Branch { arms: Vec<CompiledArm> },
}

struct CompiledArm {
    condition: Option<Condition>,
    nodes: Vec<CompiledNode>,
}

enum TextSegment {
    Literal(String),
    Placeholder {
        expression: String,
        start: usize,
        is_block: bool,
    },
    Legacy {
        variable: legacy::Variable,
        text_offset: usize,
    },
    Failure {
        failure: ParseFailure,
        text_offset: usize,
    },
    Unclosed(String),
}

type CachedTemplate = (String, Result<Rc<[CompiledNode]>, String>);

#[derive(Default)]
pub(super) struct ExportContext {
    globals: Variables,
    mode: imex::Mode,
    insert_imex_mode: bool,
    parsed_cache: Vec<CachedTemplate>,
}

impl ExportContext {
    pub(super) fn new(traversal: &PreparedPostClassicTraversal) -> Self {
        Self {
            mode: imex::Mode::resolve(traversal),
            insert_imex_mode: true,
            ..Self::default()
        }
    }

    pub(super) fn filename() -> Self {
        Self {
            insert_imex_mode: false,
            ..Self::default()
        }
    }

    pub(super) fn imex_mode(&self) -> &ImexMode {
        &self.mode
    }

    pub(super) fn mode_script(&self) -> &str {
        &self.mode.script
    }

    fn compiled(&mut self, template: &str) -> Result<Rc<[CompiledNode]>, String> {
        if let Some((_, cached)) = self.parsed_cache.iter().find(|(key, _)| key == template) {
            return cached.clone();
        }
        let compiled = parse(template).map(|nodes| {
            nodes
                .into_iter()
                .map(compile_node)
                .collect::<Vec<_>>()
                .into()
        });
        if self.parsed_cache.len() >= 32 {
            self.parsed_cache.clear();
        }
        self.parsed_cache
            .push((template.to_owned(), compiled.clone()));
        compiled
    }
}

fn compile_node(node: Node) -> CompiledNode {
    match node {
        Node::Text { text, offset } => CompiledNode::Text {
            segments: compile_text(&text, offset),
        },
        Node::Branch { arms } => CompiledNode::Branch {
            arms: arms
                .into_iter()
                .map(|Arm { condition, nodes }| CompiledArm {
                    condition,
                    nodes: nodes.into_iter().map(compile_node).collect(),
                })
                .collect(),
        },
    }
}

fn compile_text(text: &str, text_offset: usize) -> Vec<TextSegment> {
    let mut segments = Vec::new();
    let mut index = 0;
    while index < text.len() {
        let remaining = &text[index..];
        let Some(offset) = remaining.find(['[', '{']) else {
            segments.push(TextSegment::Literal(remaining.to_owned()));
            break;
        };
        if offset > 0 {
            segments.push(TextSegment::Literal(remaining[..offset].to_owned()));
        }
        index += offset;
        let expression_start = index + 1;
        if remaining.as_bytes()[offset] == b'[' {
            let end = legacy::parse(text, expression_start).and_then(|(variable, end)| {
                segments.push(TextSegment::Legacy {
                    variable,
                    text_offset,
                });
                end
            });
            match end {
                Ok(end) => index = end,
                Err(failure) => {
                    segments.push(TextSegment::Failure {
                        failure,
                        text_offset,
                    });
                    break;
                }
            }
            continue;
        }
        let Some(end) = brace::find_closing_brace(text, expression_start) else {
            segments.push(TextSegment::Unclosed(text.to_owned()));
            break;
        };
        let expression = &text[expression_start..end];
        segments.push(TextSegment::Placeholder {
            expression: expression.to_owned(),
            start: text_offset + expression_start,
            is_block: macro_block::is_macro_body(expression)
                || assignment_parts(expression).is_some(),
        });
        index = end + 1;
    }
    segments
}

/// `GCodeOutputStream::writeln` (`GCode.cpp:9123-9126`) decides the trailing
/// newline from the full string, then `write(const std::string&)` passes
/// `c_str()` to `strlen` (`:9112-9120`), truncating at the first NUL byte.
pub(super) fn append_writeln(output: &mut Vec<u8>, gcode: &str) {
    if gcode.is_empty() {
        return;
    }
    if let Some(nul) = gcode.as_bytes().iter().position(|&byte| byte == 0) {
        output.extend_from_slice(&gcode.as_bytes()[..nul]);
        return;
    }
    output.extend_from_slice(gcode.as_bytes());
    if !gcode.ends_with('\n') {
        output.push(b'\n');
    }
}

pub(super) fn render(
    template: &str,
    config: &mut Config,
    context: &mut ExportContext,
) -> Result<String, String> {
    render_for_filament(template, config, 0, context)
}

pub(super) fn render_for_filament(
    template: &str,
    config: &mut Config,
    filament: usize,
    context: &mut ExportContext,
) -> Result<String, String> {
    // `process_macro` parses the template value byte-for-byte with no trim
    // and no prefix (`PlaceholderParser.cpp:2516-2526`); the ASCII
    // whitespace skipper drops the leading ' '/'\t'/'\r'/'\n' from the
    // output only (the MMU start gcode's `" _SP_PRINT_START"` loses its
    // leading space), while parse positions — and the error line/caret
    // report (`process_error_message` `:1731-1770`) — stay relative to the
    // untrimmed template, so a skipped blank line still counts.
    let nodes = context.compiled(template)?;
    if context.insert_imex_mode {
        context.mode.insert(config);
    }
    // One ContextData dictionary per export, but fresh config_local per call.
    // GCode.cpp:3581-3588,5385-5389; PlaceholderParser.cpp:2688-2699.
    std::mem::swap(&mut config.globals, &mut context.globals);
    let output = Renderer {
        template,
        config,
        filament,
    }
    .render_nodes(&nodes);
    config.locals.clear();
    std::mem::swap(&mut config.globals, &mut context.globals);
    output
}

struct Renderer<'a> {
    template: &'a str,
    config: &'a mut Config,
    filament: usize,
}

mod render;

/// Byte offset of `part` within `whole`, of which it is a slice.
fn offset_in(whole: &str, part: &str) -> usize {
    part.as_ptr().addr() - whole.as_ptr().addr()
}

/// Splits `variable_reference = rhs` assignment statements (`PlaceholderParser.cpp:2425-2440`).
/// Upstream's `(variable_reference >> '=') > (...)` also consumes the first `=` of `==` and `=~`,
/// committing to assignment before `conditional_expression` runs.
fn assignment_parts(expression: &str) -> Option<(&str, Option<&str>, &str)> {
    let bytes = expression.as_bytes();
    let mut depth = 0_i32;
    for (position, &byte) in bytes.iter().enumerate() {
        match byte {
            b'[' => depth += 1,
            b']' => depth -= 1,
            b'=' if depth == 0 => {
                let previous = if position > 0 {
                    bytes[position - 1]
                } else {
                    b' '
                };
                if matches!(previous, b'=' | b'<' | b'>' | b'!' | b'~') {
                    return None;
                }
                let lhs = expression[..position].trim();
                let rhs = expression[position + 1..].trim();
                let (name, index) = match lhs.split_once('[') {
                    Some((name, tail)) if macro_block::has_matching_outer_bracket(tail) => {
                        (name.trim(), Some(tail[..tail.len() - 1].trim()))
                    }
                    _ => (lhs, None),
                };
                let valid_name = name
                    .as_bytes()
                    .first()
                    .is_some_and(|first| first.is_ascii_alphabetic() || *first == b'_')
                    && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
                    && !macro_block::is_keyword(name);
                let valid_index = index.is_none_or(|index| !index.is_empty());
                return (valid_name && valid_index).then_some((name, index, rhs));
            }
            _ => {}
        }
    }
    None
}
