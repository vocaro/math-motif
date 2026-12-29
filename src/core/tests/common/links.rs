//! What holds of the links of any formula, for the tests that lay out many: that they change nothing that is
//! drawn, that each command and glyph has one, and that they agree with the boxes of the elements.

use std::collections::{BTreeMap, HashMap};

use math_motif::display::{DisplayList, Item, Link, Row, flatten};
use math_motif::font::FontStack;
use math_motif::geometry::{Point, Rect};
use math_motif::layout::{Links, Style, lines};
use math_motif::mathml::{GLYPH_MARKER, Node};

/// The elements of a tree in document order.
pub fn elements(root: &Node) -> Vec<&Node> {
    let mut found = Vec::new();
    let mut pending = vec![root];
    while let Some(node) = pending.pop() {
        found.push(node);
        pending.extend(node.children.iter().rev());
    }
    found
}

/// Each command of a row, as text: everything that is drawn and nothing else.
pub fn drawing(row: &Row) -> Vec<String> {
    let mut commands = Vec::new();
    flatten(&row.items, Point::default(), &mut commands);
    let drawn = commands.iter().map(|command| {
        let at = command.origin;
        match command.item {
            Item::Glyphs(run) => format!(
                "{at:?} {} {} {:?} {:?} {:?} {:?} {:?} {:?}",
                run.font, run.size, run.glyphs, run.positions, run.color, run.ink, run.reflection_width, run.glyph_transform
            ),
            other => format!("{at:?} {other:?}"),
        }
    });
    drawn.collect()
}

/// Whether two layouts draw and measure the same.
pub fn is_same_drawing(a: &DisplayList, b: &DisplayList) -> bool {
    let measures = |list: &DisplayList| [list.width, list.ascent, list.descent, list.axis_height, list.widest_unbreakable_width].map(f64::to_bits);
    let of_row = |row: &Row| [row.origin.x, row.origin.y, row.width, row.ascent, row.descent].map(f64::to_bits);
    measures(a) == measures(b)
        && a.rows.len() == b.rows.len()
        && a.rows.iter().zip(&b.rows).all(|(a, b)| of_row(a) == of_row(b) && drawing(a) == drawing(b))
}

fn contains(outer: &Rect, inner: &Rect) -> bool {
    let slack = 1e-6;
    outer.x <= inner.x + slack && outer.y <= inner.y + slack && outer.max_x() + slack >= inner.max_x() && outer.max_y() + slack >= inner.max_y()
}

/// The formula with an `id` on every element, which is its index, and no `href`.
fn identified(root: &Node) -> Node {
    let mut result = root.clone();
    let mut pending = vec![&mut result];
    let mut index = 0;
    while let Some(node) = pending.pop() {
        node.attributes.insert("id".into(), index.to_string());
        node.attributes.remove("href");
        index += 1;
        pending.extend(node.children.iter_mut().rev());
    }
    result
}

/// What does not hold of the links of `root`, laid out as given. A formula that is refused has none, with
/// links as without.
pub fn problems(root: &Node, fonts: &FontStack, style: &Style, width: f64, first: Option<f64>) -> Vec<String> {
    let mut found = Vec::new();
    let of = |links: Links| lines(root, fonts, &style.clone().with_links(links), width, first);
    let (plain, by_element, by_character) = match (of(Links::Off), of(Links::Elements), of(Links::Characters)) {
        (Ok(plain), Ok(by_element), Ok(by_character)) => (plain, by_element, by_character),
        (Err(plain), Err(by_element), Err(by_character)) if plain == by_element && plain == by_character => return found,
        (plain, by_element, by_character) => {
            return vec![format!("refused by some: {:?} {:?} {:?}", plain.err(), by_element.err(), by_character.err())];
        }
    };
    if plain.rows.iter().any(|row| !row.links.is_empty()) {
        found.push("links without asking".into());
    }
    if !is_same_drawing(&plain, &by_element) || !is_same_drawing(&plain, &by_character) {
        found.push("the drawing is another".into());
        return found;
    }
    let nodes = elements(root);
    let is_aligned = nodes.iter().any(|node| matches!(node.name.as_str(), "maligngroup" | "malignmark") || node.attributes.contains_key("groupalign"));
    // The boxes of what is drawn are those of elements that have an `id`.
    let named = lines(&identified(root), fonts, style, width, first).unwrap();
    // An `indenttarget` names an element by its `id`, and other ids place the rows elsewhere.
    let is_indented = nodes.iter().any(|node| node.attributes.contains_key("indenttarget"));
    let is_comparable = is_same_drawing(&plain, &named);
    if !is_comparable && !is_indented {
        found.push("an id changes the drawing".into());
    }
    for (index, (row, characters)) in by_element.rows.iter().zip(&by_character.rows).enumerate() {
        if row.elements != characters.elements {
            found.push(format!("row {index}: the elements differ by setting"));
        }
        let mut boxes: HashMap<usize, Vec<Rect>> = HashMap::new();
        for element in &row.elements {
            match element.index.filter(|&index| index < nodes.len()) {
                Some(index) => boxes.entry(index).or_default().push(element.frame),
                None => found.push(format!("row {index}: an element that is none of the formula: {element:?}")),
            }
        }
        if !row.elements.is_sorted_by_key(|element| element.index) {
            found.push(format!("row {index}: the elements are not in order"));
        }
        for element in named.rows.get(index).filter(|_| is_comparable).iter().flat_map(|row| &row.elements) {
            let of: usize = element.id.as_ref().unwrap().parse().unwrap();
            let known = boxes.get(&of).map(Vec::as_slice).unwrap_or_default();
            if !known.iter().any(|frame| contains(frame, &element.frame)) {
                found.push(format!("row {index}: {} {of} is at {:?} by its id, and {known:?} with links", nodes[of].name, element.frame));
            }
        }
        let mut commands = Vec::new();
        flatten(&row.items, Point::default(), &mut commands);
        if row.links.iter().map(|link| link.command).ne(0..commands.len()) || row.links.iter().any(|link| !link.glyphs.is_empty() || link.text.is_some()) {
            found.push(format!("row {index}: {} links for {} commands", row.links.len(), commands.len()));
        }
        let mut by_command: BTreeMap<usize, Vec<&Link>> = BTreeMap::new();
        for link in &characters.links {
            by_command.entry(link.command).or_default().push(link);
        }
        for (command, drawn) in commands.iter().enumerate() {
            let links = by_command.remove(&command).unwrap_or_default();
            let count = if let Item::Glyphs(run) = drawn.item { run.glyphs.len() } else { 0 };
            let mut next = 0;
            let covers = links.iter().all(|link| std::mem::replace(&mut next, link.glyphs.end) == link.glyphs.start && (count == 0 || !link.glyphs.is_empty()));
            if links.is_empty() || !covers || next != count || count == 0 && links.len() != 1 {
                found.push(format!("row {index}: the links of command {command} are not of its {count} glyphs: {links:?}"));
            }
        }
        if !by_command.is_empty() {
            found.push(format!("row {index}: links for no command: {by_command:?}"));
        }
        for link in row.links.iter().chain(&characters.links) {
            let Some(node) = nodes.get(link.element) else {
                found.push(format!("row {index}: {link:?} is of no element"));
                continue;
            };
            if let Some(text) = &link.text {
                if text.is_empty() || node.text.get(text.clone()).is_none() {
                    found.push(format!("row {index}: {link:?} is no text of {:?}", node.text));
                }
            }
            // The strike through a digit is of the carry above it. A background grows with the space that
            // alignment puts in it, and the box around what it is behind does not.
            let is_apart = matches!(node.name.as_str(), "mscarries" | "mscarry") || is_aligned && matches!(commands[link.command].item, Item::Rect(..));
            if !is_apart && link.frame.width > 0.0 && link.frame.height > 0.0 && !boxes.get(&link.element).is_some_and(|boxes| boxes.iter().any(|frame| contains(frame, &link.frame))) {
                found.push(format!("row {index}: {link:?} of {} is not in {:?}", node.name, boxes.get(&link.element)));
            }
        }
    }
    // Every character of a token that is drawn is of some glyph, but for what draws nothing.
    let mut texts: BTreeMap<usize, Vec<(usize, usize)>> = BTreeMap::new();
    for link in by_character.rows.iter().flat_map(|row| &row.links) {
        if let Some(text) = &link.text {
            texts.entry(link.element).or_default().push((text.start, text.end));
        }
    }
    for (index, ranges) in texts {
        let node = nodes[index];
        for (at, character) in node.text.char_indices() {
            let is_drawn = !character.is_whitespace() && !character.is_control() && character != GLYPH_MARKER && !('\u{200B}'..='\u{206F}').contains(&character);
            if is_drawn && !ranges.iter().any(|&(start, end)| start <= at && at < end) {
                found.push(format!("{character:?} of {} {index} {:?} is in no link: {ranges:?}", node.name, node.text));
            }
        }
    }
    found
}
