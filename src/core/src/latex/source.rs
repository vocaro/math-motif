//! What each element that the parser makes is written as.
//!
//! An element names its record in an attribute that no markup can have, so that the record goes with it into
//! whatever it becomes part of. [`map`] takes the attributes away again. Without a map to make there are
//! neither.

use std::ops::Range;

use super::Parser;
use crate::{
    Error,
    mathml::Node,
    source::{Recorder, SourceError, SourceMap},
};

/// The attribute that has the number of an element's record. No attribute in markup has a space.
pub(super) const SOURCE: &str = " source";

/// So many bytes of an element's text, and what they are read from.
#[derive(Clone)]
pub(super) struct Piece {
    length: usize,
    markup: Range<usize>,
}

impl Piece {
    pub fn new(length: usize, markup: Range<usize>) -> Piece {
        Piece { length, markup }
    }

    pub fn end(&self) -> usize {
        self.markup.end
    }
}

/// What an element is read from.
pub(super) struct Record {
    /// All of it, where that is known.
    markup: Option<Range<usize>>,
    /// Its text, in order. Without any, all of the text is read from all of the markup.
    pieces: Vec<Piece>,
}

impl Record {
    /// The pieces of a text that has `length` bytes.
    fn pieces(&self, length: usize) -> Vec<Piece> {
        match &self.markup {
            Some(markup) if self.pieces.is_empty() && length > 0 => vec![Piece::new(length, markup.clone())],
            _ => self.pieces.clone(),
        }
    }
}

fn number(node: &Node) -> Option<usize> {
    node.attributes.get(SOURCE)?.parse().ok()
}

impl Parser<'_> {
    /// How far the parser has read, in bytes.
    pub(super) fn place(&self) -> usize {
        self.text.len() - self.rest.len()
    }

    /// Where what was read from `start` on ends: without the white space after it, which may be read already.
    pub(super) fn end(&self, start: usize) -> usize {
        let read = &self.text[start..self.place()];
        let trimmed = read.trim_end();
        // The space of `\ ` is the command.
        let is_escaped = trimmed.bytes().rev().take_while(|&byte| byte == b'\\').count() % 2 == 1;
        let space = read[trimmed.len()..].chars().next().filter(|_| is_escaped);
        start + trimmed.len() + space.map_or(0, char::len_utf8)
    }

    pub(super) fn is_recorded(&self) -> bool {
        self.records.is_some()
    }

    fn record(&mut self, node: &mut Node) -> Option<&mut Record> {
        let records = self.records.as_mut()?;
        let index = number(node).unwrap_or_else(|| {
            records.push(Record { markup: None, pieces: Vec::new() });
            node.attributes.insert(SOURCE.into(), (records.len() - 1).to_string());
            records.len() - 1
        });
        records.get_mut(index)
    }

    /// Records that `node` is read from `markup`, unless it has a place already.
    pub(super) fn placed(&mut self, node: &mut Node, markup: Range<usize>) {
        if let Some(record) = self.record(node) {
            record.markup.get_or_insert(markup);
        }
    }

    /// `node`, which nothing is written for, at `place`.
    pub(super) fn placed_at(&mut self, mut node: Node, place: usize) -> Node {
        self.placed(&mut node, place..place);
        node
    }

    /// Records that `node` is read from `markup`, whatever it was before.
    pub(super) fn replaced(&mut self, node: &mut Node, markup: Range<usize>) {
        if let Some(record) = self.record(node) {
            record.markup = Some(markup);
        }
    }

    /// Records what the text of `node` is read from.
    pub(super) fn spelled(&mut self, node: &mut Node, pieces: Vec<Piece>) {
        if let Some(record) = self.record(node) {
            record.pieces = pieces;
        }
    }

    /// Records what the text at the end of that of `node`, which had none of it before, is read from.
    pub(super) fn lengthened(&mut self, node: &mut Node, pieces: Vec<Piece>) {
        let before = node.text.len() - pieces.iter().map(|piece| piece.length).sum::<usize>();
        if let Some(record) = self.record(node) {
            if record.pieces.is_empty() {
                record.pieces = record.pieces(before);
            }
            record.pieces.extend(pieces);
        }
    }

    /// Records that the text of `node` ends with that of `next`, which it has just been given.
    pub(super) fn joined(&mut self, node: &mut Node, next: &Node) {
        let Some(record) = self.records.as_ref().and_then(|records| records.get(number(next)?)) else { return };
        let (pieces, end) = (record.pieces(next.text.len()), record.markup.as_ref().map(|markup| markup.end));
        self.lengthened(node, pieces);
        if let (Some(markup), Some(end)) = (self.record(node).and_then(|record| record.markup.as_mut()), end) {
            markup.end = end;
        }
    }

    /// `error`, whose place is `place` unless one within it has one.
    pub(super) fn fault(&mut self, place: usize, error: Error) -> Error {
        self.fault.get_or_insert(place);
        error
    }

    /// `error`, which ends the reading.
    pub(super) fn failed(&self, error: Error) -> SourceError {
        SourceError::new(error, Some(self.fault.unwrap_or_else(|| self.place())))
    }
}

/// The map of the elements of `root`, which is read from `text`, with their attributes for it taken away.
/// Without a map to make, an empty one.
pub(super) fn map(root: &mut Node, records: Option<Vec<Record>>, text: &str) -> SourceMap {
    let mut recorder = Recorder::default();
    if let Some(records) = records {
        let mut records: Vec<_> = records.into_iter().map(Some).collect();
        add(root, &mut records, text, &(0..text.len()), true, &mut recorder);
    }
    recorder.finish()
}

/// Adds `node` and all in it to the map. The nodes are nested no deeper than a formula may be.
fn add(node: &mut Node, records: &mut [Option<Record>], text: &str, within: &Range<usize>, is_root: bool, recorder: &mut Recorder) {
    let record = number(node).and_then(|index| records.get_mut(index)?.take());
    node.attributes.remove(SOURCE);
    let record = record.unwrap_or(Record { markup: None, pieces: Vec::new() });
    let own = record.markup.clone().or_else(|| if is_root { None } else { spanned(node, records) }).unwrap_or_else(|| within.clone());
    let index = recorder.element(own.clone());
    let mut place = 0;
    for piece in (Record { markup: Some(own.clone()), pieces: record.pieces }).pieces(node.text.len()) {
        let end = place + piece.length;
        let is_verbatim = node.text[place..end] == text[piece.markup.clone()];
        recorder.text(index, place..end, piece.markup, is_verbatim);
        place = end;
    }
    for child in &mut node.children {
        add(child, records, text, &own, false, recorder);
    }
}

/// From the first to the last that anything in `node` is read from.
fn spanned(node: &Node, records: &[Option<Record>]) -> Option<Range<usize>> {
    let mut found: Option<Range<usize>> = None;
    let mut pending: Vec<&Node> = node.children.iter().collect();
    while let Some(node) = pending.pop() {
        match number(node).and_then(|index| records.get(index)?.as_ref()?.markup.clone()) {
            Some(markup) => found = Some(found.map_or(markup.clone(), |found| found.start.min(markup.start)..found.end.max(markup.end))),
            None => pending.extend(&node.children),
        }
    }
    found
}
