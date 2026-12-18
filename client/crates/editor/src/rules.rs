//! Markdown shortcuts, as the web editor has them (TipTap's input rules): what was typed at a
//! block's start or around a word turns into a format when the last character comes.
//!
//! - At a block's start, followed by a space: `#`…`######` a heading, ```` ``` ```` or `~~~`
//!   (with a language, `[a-z]+`) a code block, `>` a quote, `-`, `+` or `*` a bullet list,
//!   `1.` a numbered list starting at that number, `[ ]` or `[x]` a to-do item.
//! - A line of `---` or `—-`, or `___` or `***` and a space: a horizontal rule above the block.
//! - Around text: `**bold**`, `__bold__`, `*italic*`, `_italic_`, `~~strike~~`, `` `code` ``.
//!
//! None of them works in a code block or in code, and block shortcuts do not work in a list
//! item's first paragraph, which must stay a paragraph. Backspace right after one puts back
//! what was typed (the editor keeps it).

use crate::commands::{Placed, last, number, parent, set_kind, switch_mark};
use crate::document::{Kind, MarkKind, Node, Value};
use crate::tree::{
    code_inline, element, element_mut, empty, holding, is_item, is_textblock, kind, marks_at,
    plain, remove_inline, runs_in, update_marks,
};

/// A shortcut that fired: where the caret goes, and the mark it added, which text typed next
/// does not take.
#[derive(Debug, PartialEq)]
pub struct Fired {
    pub placed: Placed,
    pub mark: Option<String>,
}

/// A space for the shortcuts; a line break is not one.
fn space(character: char) -> bool {
    character.is_whitespace() && character != '\n'
}

/// Tries the shortcuts on the text block at `path` (the `index`th on the screen) with the caret
/// at `caret`, just after the typed character.
pub fn apply(tree: &mut Vec<Node>, path: &[usize], caret: usize, index: usize) -> Option<Fired> {
    let block = element(tree, path)?;
    if !is_textblock(&block.kind) || block.kind == Kind::CodeBlock {
        return None;
    }
    if marks_at(&block.children, caret).contains_key(MarkKind::Code.name()) {
        return None;
    }
    let text = plain(&block.children);
    let before = text.get(..caret)?.to_owned();
    let up = parent(path);
    let first_in_item = last(path) == 0 && !up.is_empty() && kind(tree, up).is_some_and(is_item);
    if !first_in_item && let Some(fired) = block_rule(tree, path, &before, index) {
        return Some(fired);
    }
    mark_rule(tree, path, &before, index)
}

enum Wrap {
    Quote,
    List(
        Kind,
        Option<(&'static str, Value)>,
        Option<(&'static str, Value)>,
    ),
}

fn block_rule(tree: &mut Vec<Node>, path: &[usize], before: &str, index: usize) -> Option<Fired> {
    let own = kind(tree, path)?.clone();
    let (body, last_char) = {
        let last_char = before.chars().next_back()?;
        (&before[..before.len() - last_char.len_utf8()], last_char)
    };
    let caret = before.len();
    let at_start = |offset| Placed::Index {
        block: index,
        offset,
    };
    // A horizontal rule above.
    if matches!(before, "---" | "—-") || (space(last_char) && matches!(body, "___" | "***")) {
        remove_inline(&mut element_mut(tree, path)?.children, 0, caret);
        crate::commands::insert_node(tree, parent(path), last(path), empty(Kind::HorizontalRule));
        return Some(Fired {
            placed: Placed::Index {
                block: index + 1,
                offset: 0,
            },
            mark: None,
        });
    }
    if !space(last_char) {
        return None;
    }
    // A heading.
    if (1..=6).contains(&body.len()) && body.chars().all(|c| c == '#') {
        remove_inline(&mut element_mut(tree, path)?.children, 0, caret);
        set_kind(tree, path, &Kind::Heading, body.len() as u8);
        return Some(Fired {
            placed: at_start(0),
            mark: None,
        });
    }
    // A code block.
    if let Some(language) = body
        .strip_prefix("```")
        .or_else(|| body.strip_prefix("~~~"))
        && language.chars().all(|c| c.is_ascii_lowercase())
    {
        let block = element_mut(tree, path)?;
        let mut rest = block.children.clone();
        remove_inline(&mut rest, 0, caret);
        code_inline(&rest)?;
        block.children = rest;
        set_kind(tree, path, &Kind::CodeBlock, 1);
        if !language.is_empty() {
            element_mut(tree, path)?
                .attributes
                .insert("language".to_owned(), Value::String(language.into()));
        }
        return Some(Fired {
            placed: at_start(0),
            mark: None,
        });
    }
    let lead = body.trim_start_matches(space);
    let wrap = if lead == ">" {
        Wrap::Quote
    } else if own != Kind::Paragraph {
        return None;
    } else if matches!(lead, "-" | "+" | "*") {
        Wrap::List(Kind::BulletList, None, None)
    } else if let Some(digits) = body.strip_suffix('.')
        && !digits.is_empty()
        && digits.chars().all(|c| c.is_ascii_digit())
    {
        let start: i64 = digits.parse().ok()?;
        Wrap::List(Kind::OrderedList, Some(("start", number(start))), None)
    } else if let Some(inside) = lead.strip_prefix('[').and_then(|l| l.strip_suffix(']'))
        && (inside.is_empty() || matches!(inside, "(" | " " | "|" | "x"))
    {
        let checked = Value::Bool(inside == "x");
        Wrap::List(Kind::TaskList, None, Some(("checked", checked)))
    } else {
        return None;
    };
    remove_inline(&mut element_mut(tree, path)?.children, 0, caret);
    let block = crate::commands::remove_node(tree, path)?;
    let (wrapped, list_kind) = match wrap {
        Wrap::Quote => (holding(Kind::Blockquote, vec![block]), Kind::Blockquote),
        Wrap::List(list_kind, list_attribute, item_attribute) => {
            let mut item = crate::commands::fresh(crate::tree::item_of(&list_kind));
            if let Some((name, value)) = item_attribute {
                item.attributes.insert(name.to_owned(), value);
            }
            item.children = vec![block];
            let mut list = crate::commands::fresh(list_kind.clone());
            if let Some((name, value)) = list_attribute {
                list.attributes.insert(name.to_owned(), value);
            }
            list.children = vec![Node::Element(item)];
            (Node::Element(list), list_kind)
        }
    };
    crate::commands::insert_node(tree, parent(path), last(path), wrapped);
    // Joins the list or quote before it, as the web editor does; a numbered list only when the
    // number goes on from it.
    let at = last(path);
    if at > 0 {
        let mut previous = path.to_vec();
        previous[path.len() - 1] = at - 1;
        let start = element(tree, path).map_or(1, crate::document::Element::start);
        let joins = element(tree, &previous).is_some_and(|previous| {
            previous.kind == list_kind
                && (list_kind != Kind::OrderedList
                    || previous.children.len() as i64 + previous.start() == start)
        });
        if joins
            && let Some(Node::Element(wrapper)) = crate::commands::remove_node(tree, path)
            && let Some(previous) = element_mut(tree, &previous)
        {
            previous.children.extend(wrapper.children);
        }
    }
    Some(Fired {
        placed: at_start(0),
        mark: None,
    })
}

/// Where a pair of delimiters closes at the end of `before`: the opening's start, and the
/// text's start and end. The text is not empty, holds no delimiter character and is not only
/// spaces; before the opening comes the block's start or a space.
fn delimited(before: &str, delimiter: &str) -> Option<(usize, usize, usize)> {
    let body = before.strip_suffix(delimiter)?;
    let character = delimiter.chars().next()?;
    let inner_start = body.rfind(character)? + character.len_utf8();
    let inner = &body[inner_start..];
    if inner.is_empty() || inner.chars().all(space) {
        return None;
    }
    let open = inner_start.checked_sub(delimiter.len())?;
    if &body[open..inner_start] != delimiter {
        return None;
    }
    let lead = &body[..open];
    if !lead.is_empty() && !lead.chars().next_back().is_some_and(space) {
        return None;
    }
    Some((open, inner_start, body.len()))
}

/// `` `code` ``: not right after another backtick.
fn code_span(before: &str) -> Option<(usize, usize, usize)> {
    let body = before.strip_suffix('`')?;
    let open = body.rfind('`')?;
    if body.len() == open + 1 || body[..open].ends_with('`') {
        return None;
    }
    Some((open, open + 1, body.len()))
}

/// Finds a pair of delimiters closing at the end of the text before the caret.
type Finder = fn(&str) -> Option<(usize, usize, usize)>;

fn mark_rule(tree: &mut [Node], path: &[usize], before: &str, index: usize) -> Option<Fired> {
    let rules: [(MarkKind, Finder); 6] = [
        (MarkKind::Bold, |b| delimited(b, "**")),
        (MarkKind::Bold, |b| delimited(b, "__")),
        (MarkKind::Code, code_span),
        (MarkKind::Italic, |b| delimited(b, "*")),
        (MarkKind::Italic, |b| delimited(b, "_")),
        (MarkKind::Strike, |b| delimited(b, "~~")),
    ];
    let caret = before.len();
    let (mark, (open, inner_start, inner_end)) = rules
        .iter()
        .find_map(|(mark, rule)| rule(before).map(|found| (mark.clone(), found)))?;
    let name = mark.name();
    let block = element_mut(tree, path)?;
    // Code text takes no other mark.
    if mark != MarkKind::Code
        && runs_in(&block.children, open, caret)
            .iter()
            .any(|marks| marks.contains_key(MarkKind::Code.name()))
    {
        return None;
    }
    remove_inline(&mut block.children, inner_end, caret);
    remove_inline(&mut block.children, open, inner_start);
    let end = open + (inner_end - inner_start);
    update_marks(&mut block.children, open, end, |marks| {
        switch_mark(marks, name, true);
    });
    Some(Fired {
        placed: Placed::Index {
            block: index,
            offset: end,
        },
        mark: Some(name.to_owned()),
    })
}

#[cfg(test)]
mod tests;
