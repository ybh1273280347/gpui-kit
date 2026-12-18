//! Folio compatibility for emphasis adjacent to CJK punctuation. Operate on
//! parsed prose, not raw Markdown, so verbatim syntax stays untouched.
use markdown::{
    mdast::{self, Node},
    unist::Position,
};

pub(super) fn restore(node: &mut Node, source: &str) {
    let inline = matches!(
        node,
        Node::Paragraph(_)
            | Node::Heading(_)
            | Node::Emphasis(_)
            | Node::Strong(_)
            | Node::Delete(_)
            | Node::Link(_)
            | Node::TableCell(_)
    );
    if let Some(children) = node.children_mut() {
        for child in children.iter_mut() {
            restore(child, source);
        }
        if inline {
            for delimiter in [b'*', b'~'] {
                pair(children, source, delimiter);
            }
        }
    }
}

#[derive(Clone, Copy)]
struct Hit {
    child: usize,
    text: usize,
    source: usize,
    before: Option<char>,
    after: Option<char>,
}

fn hits(children: &[Node], source: &str, delimiter: u8) -> Vec<Hit> {
    let mut hits = Vec::new();
    for (child, node) in children.iter().enumerate() {
        let Node::Text(text) = node else { continue };
        let Some(position) = &text.position else {
            continue;
        };
        let start = position.start.offset;
        let Some(raw) = source.get(start..position.end.offset) else {
            continue;
        };
        let (mut r, mut t) = (0, 0);
        while let (Some(raw_char), Some(text_char)) =
            (raw[r..].chars().next(), text.value[t..].chars().next())
        {
            if raw_char == '\\'
                && text_char.is_ascii_punctuation()
                && raw.as_bytes().get(r + 1) == Some(&(text_char as u8))
            {
                r += 2;
                t += 1;
            } else if raw_char == delimiter as char && text_char == raw_char {
                let run = raw.as_bytes()[r..]
                    .iter()
                    .take_while(|&&b| b == delimiter)
                    .count();
                if !text.value.as_bytes()[t..].starts_with(&raw.as_bytes()[r..r + run]) {
                    break;
                }
                if run == 2 {
                    let before = text.value[..t].chars().next_back().or_else(|| {
                        child
                            .checked_sub(1)
                            .and_then(|index| edge(&children[index], true))
                    });
                    let after = text.value[t + 2..]
                        .chars()
                        .next()
                        .or_else(|| children.get(child + 1).and_then(|node| edge(node, false)));
                    hits.push(Hit {
                        child,
                        text: t,
                        source: start + r,
                        before,
                        after,
                    });
                }
                r += run;
                t += run;
            } else if raw_char == text_char {
                r += raw_char.len_utf8();
                t += text_char.len_utf8();
            } else {
                // Do not guess byte correspondence across entities or normalized breaks.
                break;
            }
        }
    }
    hits
}

fn edge(node: &Node, end: bool) -> Option<char> {
    match node {
        Node::Text(text) if end => text.value.chars().next_back(),
        Node::Text(text) => text.value.chars().next(),
        _ => Some('\u{fffc}'),
    }
}

fn pair(children: &mut Vec<Node>, source: &str, delimiter: u8) {
    while let Some((open, close)) = find_pair(&hits(children, source, delimiter)) {
        let mut nodes = children
            .drain(open.child..=close.child)
            .collect::<Vec<_>>()
            .into_iter();
        let Some(Node::Text(first)) = nodes.next() else {
            unreachable!()
        };
        let mut replacement = Vec::new();
        let mut inner = Vec::new();
        let first_position = first
            .position
            .as_ref()
            .expect("delimiter has a source position");
        slice(
            &mut replacement,
            &first,
            0,
            open.text,
            first_position.start.offset,
            open.source,
        );
        let (last, last_position) = if open.child == close.child {
            slice(
                &mut inner,
                &first,
                open.text + 2,
                close.text,
                open.source + 2,
                close.source,
            );
            (first, close.source + 2)
        } else {
            slice(
                &mut inner,
                &first,
                open.text + 2,
                first.value.len(),
                open.source + 2,
                first_position.end.offset,
            );
            let Some(Node::Text(last)) = nodes.next_back() else {
                unreachable!()
            };
            inner.extend(nodes);
            let start = last
                .position
                .as_ref()
                .expect("delimiter has a source position")
                .start
                .offset;
            slice(&mut inner, &last, 0, close.text, start, close.source);
            (last, close.source + 2)
        };
        let position = Some(Position::new(1, 1, open.source, 1, 1, close.source + 2));
        replacement.push(if delimiter == b'*' {
            Node::Strong(mdast::Strong {
                children: inner,
                position,
            })
        } else {
            Node::Delete(mdast::Delete {
                children: inner,
                position,
            })
        });
        slice(
            &mut replacement,
            &last,
            close.text + 2,
            last.value.len(),
            last_position,
            last.position
                .as_ref()
                .expect("delimiter has a source position")
                .end
                .offset,
        );
        children.splice(open.child..open.child, replacement);
    }
}

fn find_pair(hits: &[Hit]) -> Option<(Hit, Hit)> {
    for (index, &open) in hits.iter().enumerate() {
        if !open.after.is_some_and(|ch| !ch.is_whitespace()) {
            continue;
        }
        for &close in &hits[index + 1..] {
            if (open.child == close.child && close.text <= open.text + 2)
                || !close.before.is_some_and(|ch| !ch.is_whitespace())
            {
                continue;
            }
            let rejected_open = tight_word(open.before) && non_ascii_punctuation(open.after);
            let rejected_close = tight_word(close.after) && non_ascii_punctuation(close.before);
            if rejected_open || rejected_close {
                return Some((open, close));
            }
        }
    }
    None
}

fn tight_word(ch: Option<char>) -> bool {
    ch.is_some_and(char::is_alphanumeric)
}

fn non_ascii_punctuation(ch: Option<char>) -> bool {
    ch.is_some_and(|ch| {
        !ch.is_ascii() && !ch.is_alphanumeric() && !ch.is_whitespace() && !ch.is_control()
    })
}

fn slice(
    out: &mut Vec<Node>,
    text: &mdast::Text,
    start: usize,
    end: usize,
    source_start: usize,
    source_end: usize,
) {
    if start < end {
        out.push(Node::Text(mdast::Text {
            value: text.value[start..end].to_owned(),
            position: Some(Position::new(1, 1, source_start, 1, 1, source_end)),
        }));
    }
}
