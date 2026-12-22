use std::borrow::Cow;

use quick_xml::{
    Writer,
    events::{BytesStart, Event},
    name::ResolveResult,
};

use super::{XmlRole, attribute, element};

#[derive(Default)]
pub(super) struct Ignored {
    depth: usize,
}

impl Ignored {
    pub(super) fn active(&self) -> bool {
        self.depth > 0
    }

    pub(super) fn start(
        &mut self,
        role: XmlRole,
        outer_depth: usize,
        element: &BytesStart<'_>,
        namespace: &ResolveResult<'_>,
    ) -> bool {
        let ignored = self.is_ignored(role, outer_depth, element, namespace);
        if ignored {
            self.depth += 1;
        }
        ignored
    }

    pub(super) fn empty(
        &self,
        role: XmlRole,
        outer_depth: usize,
        element: &BytesStart<'_>,
        namespace: &ResolveResult<'_>,
    ) -> bool {
        self.is_ignored(role, outer_depth, element, namespace)
    }

    fn is_ignored(
        &self,
        role: XmlRole,
        outer_depth: usize,
        element: &BytesStart<'_>,
        namespace: &ResolveResult<'_>,
    ) -> bool {
        self.active()
            || (outer_depth > 0
                && role == XmlRole::Model
                && !element::model_element_known(element.local_name().as_ref(), namespace))
    }

    pub(super) fn end(&mut self) {
        self.depth -= 1;
    }
}

#[derive(Clone, Copy)]
pub(super) enum Action {
    Rewrite,
    DropTag,
    DropWithinIgnored,
}

pub(super) struct Rewrite<'a> {
    input: &'a [u8],
    role: XmlRole,
    rewritten: Option<Vec<u8>>,
    copied_up_to: usize,
}

impl<'a> Rewrite<'a> {
    pub(super) fn new(input: &'a [u8], role: XmlRole) -> Self {
        Self {
            input,
            role,
            rewritten: None,
            copied_up_to: 0,
        }
    }

    pub(super) fn event(
        &mut self,
        range: std::ops::Range<usize>,
        action: Action,
        event: &Event<'_>,
    ) {
        if matches!(action, Action::DropWithinIgnored) {
            self.copied_up_to = range.end;
            return;
        }
        let tag_offset = self.input[range.start..range.end]
            .iter()
            .position(|&b| b == b'<')
            .expect("start/empty XML event begins with '<'");
        let tag_start = range.start + tag_offset;
        let input_len = self.input.len();
        let buf = self
            .rewritten
            .get_or_insert_with(|| Vec::with_capacity(input_len));
        buf.extend_from_slice(&self.input[self.copied_up_to..tag_start]);
        if matches!(action, Action::Rewrite) {
            let view = match event {
                Event::Start(element) => Event::Start(attribute::literal_view(self.role, element)),
                Event::Empty(element) => Event::Empty(attribute::literal_view(self.role, element)),
                _ => unreachable!("only start/empty tags rewrite attributes"),
            };
            Writer::new(&mut *buf)
                .write_event(view)
                .expect("writing XML into a Vec cannot fail");
        }
        self.copied_up_to = range.end;
    }

    pub(super) fn finish(self) -> Cow<'a, [u8]> {
        match self.rewritten {
            Some(mut buf) => {
                buf.extend_from_slice(&self.input[self.copied_up_to..]);
                Cow::Owned(buf)
            }
            None => Cow::Borrowed(self.input),
        }
    }
}
