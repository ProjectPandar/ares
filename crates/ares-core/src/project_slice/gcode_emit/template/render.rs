use super::super::expression::{ParseFailure, evaluate_condition, evaluate_value};
use super::{
    CompiledArm, CompiledNode, Renderer, TextSegment, error, macro_block, parser::Condition,
};

impl Renderer<'_> {
    pub(super) fn render_nodes(&mut self, nodes: &[CompiledNode]) -> Result<String, String> {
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
        output.push_str(&super::super::expression::to_string(value));
        Ok(())
    }
}
