use std::rc::Rc;

use crate::project_slice::perimeters::classic::traversal::PreparedPostClassicTraversal;

use super::{
    expression::{ParsePath, evaluate_condition, evaluate_path},
    value::{Config, variables::Variables},
};
use parser::{Arm, Condition, Node, parse};

mod error;
mod imex;
pub(super) use imex::Mode as ImexMode;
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
        path: ParsePath,
        is_block: bool,
    },
    Unclosed(String),
}

type CachedTemplate = (String, Result<Rc<[CompiledNode]>, String>);

#[derive(Default)]
pub(super) struct ExportContext {
    globals: Variables,
    mode: imex::Mode,
    parsed_cache: Vec<CachedTemplate>,
}

impl ExportContext {
    pub(super) fn new(traversal: &PreparedPostClassicTraversal) -> Self {
        Self {
            mode: imex::Mode::resolve(traversal),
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
        let next_square = remaining.find('[');
        let next_brace = remaining.find('{');
        let Some((offset, delimiter)) = [
            next_square.map(|offset| (offset, '[')),
            next_brace.map(|offset| (offset, '{')),
        ]
        .into_iter()
        .flatten()
        .min_by_key(|(offset, _)| *offset) else {
            segments.push(TextSegment::Literal(remaining.to_owned()));
            break;
        };
        if offset > 0 {
            segments.push(TextSegment::Literal(remaining[..offset].to_owned()));
        }
        index += offset;
        let expression_start = index + 1;
        let Some(relative_end) = placeholder_end(text, expression_start, delimiter) else {
            segments.push(TextSegment::Unclosed(text.to_owned()));
            break;
        };
        let expression = &text[expression_start..expression_start + relative_end];
        let path = match delimiter {
            '{' => ParsePath::Brace,
            _ => ParsePath::Legacy,
        };
        let is_block = (delimiter == '{' && macro_block::is_macro_body(expression))
            || assignment_parts(expression).is_some();
        segments.push(TextSegment::Placeholder {
            expression: expression.to_owned(),
            start: text_offset + expression_start,
            path,
            is_block,
        });
        index = expression_start + relative_end + 1;
    }
    segments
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
    context.mode.insert(config);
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

impl Renderer<'_> {
    fn render_nodes(&mut self, nodes: &[CompiledNode]) -> Result<String, String> {
        let mut output = String::new();
        self.render_nodes_into(nodes, &mut output)?;
        Ok(output)
    }

    fn render_nodes_into(
        &mut self,
        nodes: &[CompiledNode],
        output: &mut String,
    ) -> Result<(), String> {
        for node in nodes {
            match node {
                CompiledNode::Text { segments } => self.render_segments(segments, output)?,
                CompiledNode::Branch { arms } => self.render_branch(arms, output)?,
            }
        }
        Ok(())
    }

    /// `if_else_output` (`PlaceholderParser.cpp:2341-2349`): every condition is evaluated in
    /// order, also after an arm was taken (`:2345`), and the first true arm renders when its
    /// condition is reached.
    fn render_branch(&mut self, arms: &[CompiledArm], out: &mut String) -> Result<(), String> {
        let mut chosen = None;
        for arm in arms {
            let holds = match &arm.condition {
                None => true,
                Some(condition) => evaluate_condition(&condition.text, self.config, self.filament)
                    .map_err(|error| {
                        let error = error.in_expression(&condition.text);
                        error::describe(self.template, error, condition.offset)
                    })?,
            };
            if holds && chosen.is_none() {
                chosen = Some(self.render_nodes(&arm.nodes)?);
            }
        }
        if let Some(branch_out) = chosen {
            out.push_str(&branch_out);
        }
        Ok(())
    }

    fn render_segments(
        &mut self,
        segments: &[TextSegment],
        output: &mut String,
    ) -> Result<(), String> {
        for segment in segments {
            match segment {
                TextSegment::Literal(lit) => output.push_str(lit),
                TextSegment::Unclosed(text) => {
                    return Err(format!("unclosed placeholder in {text:?}"));
                }
                TextSegment::Placeholder {
                    expression,
                    start,
                    path,
                    is_block,
                } => self.render_placeholder(expression, (*start, *path, *is_block), output)?,
            }
        }
        Ok(())
    }

    fn render_placeholder(
        &mut self,
        expression: &str,
        (start, path, is_block): (usize, ParsePath, bool),
        output: &mut String,
    ) -> Result<(), String> {
        let template = self.template;
        if is_block {
            let rendered = macro_block::evaluate_block(expression, self.config, self.filament)
                .map_err(|error| error::describe(template, error, start))?;
            output.push_str(&rendered);
            return Ok(());
        }
        let value = evaluate_path(expression, self.config, path, self.filament)
            .map_err(|error| error::describe(template, error.in_expression(expression), start))?;
        let vector_index = match path {
            ParsePath::Legacy => self.filament,
            ParsePath::Brace => 0,
        };
        let value = value.index(vector_index).unwrap_or(&value);
        value.ensure_defined()?;
        let rendered = match path {
            ParsePath::Legacy => value.as_legacy_string(),
            ParsePath::Brace => super::expression::to_string(value),
        };
        output.push_str(&rendered);
        Ok(())
    }
}

/// Byte offset of `part` within `whole`, of which it is a slice.
fn offset_in(whole: &str, part: &str) -> usize {
    part.as_ptr().addr() - whole.as_ptr().addr()
}

/// Splits `name[index] = rhs` assignment statements; returns the variable
/// name, the optional index expression and the right-hand side.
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
                let next = bytes.get(position + 1).copied().unwrap_or(b' ');
                if matches!(previous, b'=' | b'<' | b'>' | b'!' | b'~') || next == b'=' {
                    return None;
                }
                let lhs = expression[..position].trim();
                let rhs = expression[position + 1..].trim();
                let (name, index) = match lhs.split_once('[') {
                    Some((name, index)) if index.ends_with(']') => {
                        (name.trim(), Some(index[..index.len() - 1].trim()))
                    }
                    _ => (lhs, None),
                };
                let valid_name = !name.is_empty()
                    && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_');
                let valid_index = index.is_none_or(|index| {
                    !index.is_empty()
                        && index
                            .bytes()
                            .all(|b| b.is_ascii_alphanumeric() || b == b'_')
                });
                if valid_name && valid_index {
                    return Some((name, index, rhs));
                }
            }
            _ => {}
        }
    }
    None
}

fn placeholder_end(text: &str, start: usize, delimiter: char) -> Option<usize> {
    if delimiter != '[' {
        return text[start..].find('}');
    }
    let mut depth = 0;
    for (offset, character) in text[start..].char_indices() {
        match character {
            '[' => depth += 1,
            ']' if depth == 0 => return Some(offset),
            ']' => depth -= 1,
            _ => {}
        }
    }
    None
}
