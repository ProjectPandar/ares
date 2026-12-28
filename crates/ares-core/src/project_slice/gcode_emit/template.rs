use std::rc::Rc;

use crate::project_slice::perimeters::classic::traversal::PreparedPostClassicTraversal;

use super::{
    expression::{ParseFailure, evaluate_condition, evaluate_value},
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
                Some(condition) => self.eval_branch_condition(condition)?,
            };
            if holds && chosen.is_none() {
                chosen = Some(self.render_nodes(&arm.nodes)?);
            } else {
                self.check_inactive(&arm.nodes)?;
            }
        }
        if let Some(branch_out) = chosen {
            out.push_str(&branch_out);
        }
        Ok(())
    }

    fn eval_branch_condition(&mut self, condition: &Condition) -> Result<bool, String> {
        evaluate_condition(&condition.text, self.config, &mut self.filament).map_err(|error| {
            error::describe(
                self.template,
                error.in_expression(&condition.text),
                condition.offset,
            )
        })
    }

    /// The brackets of an arm that is not taken are still parsed, but not expanded
    /// (`PlaceholderParser.cpp:1039,2345`).
    fn check_inactive(&self, nodes: &[CompiledNode]) -> Result<(), String> {
        nodes.iter().try_for_each(|node| match node {
            CompiledNode::Text { segments } => match segments.last() {
                Some(TextSegment::Failure {
                    failure,
                    text_offset,
                }) => Err(self.bracket_failure(failure, *text_offset)),
                _ => Ok(()),
            },
            CompiledNode::Branch { arms } => arms
                .iter()
                .try_for_each(|arm| self.check_inactive(&arm.nodes)),
        })
    }

    fn bracket_failure(&self, failure: &ParseFailure, text_offset: usize) -> String {
        error::report(self.template, failure, text_offset + failure.offset)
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
                    is_block,
                } => self.render_placeholder(expression, *start, *is_block, output)?,
                TextSegment::Legacy {
                    variable,
                    text_offset,
                } => output.push_str(
                    &variable
                        .expand(self.config, self.filament)
                        .map_err(|failure| self.bracket_failure(&failure, *text_offset))?,
                ),
                TextSegment::Failure {
                    failure,
                    text_offset,
                } => return Err(self.bracket_failure(failure, *text_offset)),
            }
        }
        Ok(())
    }

    fn render_placeholder(
        &mut self,
        expression: &str,
        start: usize,
        is_block: bool,
        output: &mut String,
    ) -> Result<(), String> {
        let template = self.template;
        if is_block {
            let rendered = macro_block::evaluate_block(expression, self.config, &mut self.filament)
                .map_err(|error| error::describe(template, error, start))?;
            output.push_str(&rendered);
            return Ok(());
        }
        let value = evaluate_value(expression, self.config, &mut self.filament)
            .map_err(|error| error::describe(template, error.in_expression(expression), start))?;
        let value = value.index(0).unwrap_or(&value);
        value.ensure_defined()?;
        output.push_str(&super::expression::to_string(value));
        Ok(())
    }
}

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
