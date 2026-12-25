//! What a message's markup comes to as a tree, measured before anything draws it.
//!
//! What it costs to draw a message is what the tree its markup makes costs — how deep it is, how
//! many elements it holds, how much they carry — and none of that can be told by looking the markup
//! over. A parser closes what nobody closed, opens again what a block closed over, and makes
//! elements out of closing tags. So the parser is asked: the one the message is drawn with, under
//! the settings it is drawn with, reads the markup here first and hands every element it makes to
//! something that keeps what the element is called and what it lies in, and nothing else. It reads
//! a piece at a time and is stopped at the first bound it passes, which the parser that draws the
//! message cannot be.
//!
//! Counting tags in the text instead would be a second reader of what the parser reads, and two
//! readers disagree wherever a stranger makes them: on where a comment ends, on what stands inside
//! an attribute, on which names hold text inside a drawing. Each such place is a message that comes
//! to more than its count.
//!
//! What the cleaning leaves is measured the same way, before the window has it: the engine there
//! reads it anew, and without an element the cleaning dropped, the rest can come to a larger tree
//! than the one it was written from. Only then is it told what its look comes to, since only then
//! is everything it says of that something the engine is going to read.

use std::borrow::Cow;
use std::cell::{Cell, Ref, RefCell};
use std::time::{Duration, Instant};

use html5ever::driver::parse_fragment_for_element;
use html5ever::tendril::{StrTendril, TendrilSink};
use html5ever::tree_builder::{ElementFlags, NodeOrText, QuirksMode, TreeBuilderOpts, TreeSink};
use html5ever::{local_name, ns, parse_document, Attribute, ParseOpts, Parser, QualName};

use super::guards::A_SECOND;
use super::letters::Letters;
use super::look::{self, Look, Placed};
use crate::infrastructure::html::LARGEST_BODY;

/// How deeply elements may nest before the body is shown as text instead of drawn.
///
/// 512, because that is as deep as the engines this application draws in build a document:
/// WebKit, which is WKWebView and WebKitGTK, stops at `maximumHTMLParserDOMTreeDepth`, and
/// Chromium, which is WebView2, at `kMaximumHTMLParserDOMTreeDepth`, both 512, and each attaches
/// whatever is deeper beside the element at that depth. A deeper document shows nothing more on
/// screen, so drawing one buys nothing. Mail comes nowhere near it: the corpus's reply quoting
/// thirty-six earlier messages, Apple's and Gmail's quoting in turn, nests 123 deep, and one quoting
/// a hundred nests about 350.
///
/// What it guards against is measured by `how_deep_the_whole_path_goes`, which renders documents
/// through the guard exactly as a message is rendered — its own thread with `STACK`, the time
/// limit, the catch for a panic — through parsing, the cleaning with this build's callbacks,
/// serialising and the drop of every tree, each depth in a process of its own. The stack never runs
/// out: in a release build the deepest document that fits in `LARGEST_BODY`, 419,429 `<div>` never
/// closed, is refused by the time limit and then, run to its end as a production thread is,
/// finishes minutes later with the stack intact, and no depth the time limit lets through
/// overflows it in a debug build. What gives way is time, because building the tree costs the
/// square of its depth. In a release build 50,000 levels of `<div>` take four seconds and 100,000
/// are refused; in a debug build the first refusal is 12,000 levels of quoted replies. So 512 sits
/// twenty-three times below the smallest failure measured anywhere, and nearly two hundred times
/// below it in the build a person runs.
pub(in crate::infrastructure::html) const DEEPEST_NESTING: usize = 512;

/// How many elements a message may come to before it is shown as text instead.
///
/// Not about bytes and not about depth, both of which are bounded apart: it is about what the
/// document costs to lay out, which is what the number of elements decides. It bounds the
/// stylesheet and the `style=` attribute alike, because the cost is in the elements rather than in
/// where their declarations were written. Counted as the parser makes them and not as the message
/// writes them: one that leaves scores of `<b>` open has every one of them made again in each
/// paragraph after it, so a few kilobytes of tags can come to millions of elements.
///
/// 8,000 is far above every real message: the ordinary messages in the corpus run from 3 to 549
/// elements, the largest a reply quoting thirty-six others, and the one written to be hostile about
/// depth has 5,000. A message is laid out in a frame of its own and on the thread the window answers
/// on, so what it costs is time everything stands still for: a tenth of a second for this many plain
/// elements on WKWebView. What an element says of its look can cost it far more, and that is bounded
/// apart.
pub(crate) const MOST_ELEMENTS: usize = 8_000;

/// How long the parser may take over a message before it is shown as text instead.
///
/// What bounds the costs that no size tells: the parser compares each attribute of a tag with every
/// one before it, so a tag with a hundred thousand of them takes it two seconds, and it looks for
/// what a closing tag closes through every element open above it. Drawing the message has the same
/// parser read it once more, writes it out again and measures what was written, on a thread nobody
/// can stop, so each measuring is given a fifth of what the whole of it may take. An ordinary
/// message takes a few milliseconds.
const LONGEST_READING: Duration = A_SECOND;

/// The most that is read between two looks at what the tree has come to.
const PIECE: usize = 4 * 1024;

/// Which reader the markup is about to be handed to. They make different trees of the same text, so
/// it is measured the way it is going to be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::infrastructure::html) enum ReadAs {
    /// What lies inside a page, with `<noscript>` holding text: how the sanitizer reads a body.
    Body,
    /// The same, and with what its elements say of their look counted in: how the window reads what
    /// the sanitizer leaves of a body, which holds no `<noscript>`.
    Cleaned,
    /// A page whole, with `<noscript>` holding markup: how a message passed on in its own form is
    /// read.
    Page,
}

/// A bound that markup is past.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::infrastructure::html) enum Bound {
    /// `DEEPEST_NESTING`.
    Depth,
    /// `MOST_ELEMENTS`.
    Elements,
    /// `LARGEST_BODY`, by what the elements carry in their attributes. Only a message whose elements
    /// the parser makes again and again comes to more than was written.
    Weight,
    /// `LONGEST_READING`.
    Time,
    /// `look::MOST_STEPS`.
    Look,
}

/// The first bound the tree this markup makes is past, if it is past any.
pub(in crate::infrastructure::html) fn bound_passed(html: &str, read_as: ReadAs) -> Option<Bound> {
    bound_passed_by_all([html], read_as)
}

/// The same of several pages read one after another: how many elements they make, how much those
/// carry and how long they take to read are bounded together, as if they were one.
pub(in crate::infrastructure::html) fn bound_passed_by_all<'h>(
    pages: impl IntoIterator<Item = &'h str>,
    read_as: ReadAs,
) -> Option<Bound> {
    bound_passed_since(Instant::now(), pages, read_as)
}

/// The same for a reading that began then.
fn bound_passed_since<'h>(
    began: Instant,
    pages: impl IntoIterator<Item = &'h str>,
    read_as: ReadAs,
) -> Option<Bound> {
    let (mut made, mut carried) = (0, 0);

    for page in pages {
        let mut parser = reading(read_as);
        parser.tokenizer.sink.sink.goes_on_from(made, carried);
        let mut rest = page;

        while !rest.is_empty() {
            let (piece, after) = rest.split_at(next_piece(rest));
            rest = after;

            parser.process(StrTendril::from_slice(piece));
            let passed = parser.tokenizer.sink.sink.bound_passed(began);
            if passed.is_some() {
                return passed;
            }
        }

        let tree = parser.finish();
        let passed = tree
            .bound_passed(began)
            .or_else(|| (tree.depth() > DEEPEST_NESTING).then_some(Bound::Depth))
            .or_else(|| (tree.steps() > look::MOST_STEPS).then_some(Bound::Look));
        if passed.is_some() {
            return passed;
        }
        (made, carried) = (tree.made.get(), tree.carried.get());
    }

    None
}

/// What a cleaned message of this costs to lay out and draw, in the steps `look` counts.
#[cfg(test)]
pub(in crate::infrastructure::html) fn steps_of(html: &str) -> u64 {
    let mut parser = reading(ReadAs::Cleaned);
    parser.process(StrTendril::from_slice(html));

    parser.finish().steps()
}

/// How much of what is left is read before the next look: up to the end of the next tag, so that no
/// two tags are read without one, because a single tag can have everything left open made again.
fn next_piece(rest: &str) -> usize {
    let within = cut_at_character(rest, PIECE);

    within.find('>').map_or(within.len(), |end| end + 1)
}

/// The parser, set as the reader that comes after it sets its own.
fn reading(read_as: ReadAs) -> Parser<Tree> {
    match read_as {
        // Inside a `div` with scripting on, which is how ammonia reads. The `div` is the reader's
        // and not the message's, so it is there before the counting starts.
        ReadAs::Body | ReadAs::Cleaned => {
            let within = Element {
                name: QualName::new(None, ns!(html), local_name!("div")),
                lies_in: Node::Nothing,
                carries: 0,
                holds_html: false,
                look: Look::default(),
                letters: Letters::default(),
            };
            let tree = Tree {
                elements: RefCell::new(vec![within]),
                looked_at: read_as == ReadAs::Cleaned,
                ..Tree::default()
            };

            parse_fragment_for_element(tree, ParseOpts::default(), Node::Element(0), false, None)
        }
        // From the top with scripting off, which is how dom_query reads.
        ReadAs::Page => parse_document(
            Tree::default(),
            ParseOpts {
                tree_builder: TreeBuilderOpts {
                    scripting_enabled: false,
                    ..TreeBuilderOpts::default()
                },
                ..ParseOpts::default()
            },
        ),
    }
}

/// What the parser holds of a node.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Node {
    /// The document, which the outermost element lies in.
    Document,
    /// An element, by its place among those made.
    Element(usize),
    /// A comment or a processing instruction, of which nothing is kept; and what an element lies in
    /// while it lies in nothing.
    Nothing,
}

/// An element, as far as measuring goes.
#[derive(Debug)]
struct Element {
    /// What it is called, which the parser asks.
    name: QualName,
    /// What it lies directly in.
    lies_in: Node,
    /// How much is written in its attributes, in bytes.
    carries: usize,
    /// Whether what is inside this MathML element is read as HTML, which the parser asks as well.
    holds_html: bool,
    /// What it says of its look, where that is asked.
    look: Look,
    /// The letters directly in it, where its look is asked.
    letters: Letters,
}

impl Element {
    /// Whether this is the page a message lies on rather than something in it: a reader makes these
    /// whether or not the message wrote them, so they are neither counted nor a level.
    fn is_the_page(&self) -> bool {
        self.name.ns == ns!(html)
            && matches!(
                self.name.local,
                local_name!("html") | local_name!("head") | local_name!("body")
            )
    }
}

/// The tree a parser builds, kept as far as its bounds need: every element with what it lies in,
/// and of the text no more than what its letters come to.
#[derive(Debug)]
struct Tree {
    elements: RefCell<Vec<Element>>,
    /// How many elements the message came to, those no longer in the tree among them.
    made: Cell<usize>,
    /// How much is written in the attributes of all of them, in bytes.
    carried: Cell<usize>,
    /// How many elements there are to be before the depth is looked at again.
    look_at: Cell<usize>,
    /// Whether what they say of their look is asked.
    looked_at: bool,
    /// What the stylesheets among them hold, where it is.
    sheet: RefCell<String>,
}

impl Default for Tree {
    fn default() -> Self {
        Self {
            elements: RefCell::default(),
            made: Cell::new(0),
            carried: Cell::new(0),
            // Fewer elements than this cannot nest deeper than this.
            look_at: Cell::new(DEEPEST_NESTING),
            looked_at: false,
            sheet: RefCell::default(),
        }
    }
}

impl Tree {
    /// Has what the pages before this one came to counted in.
    fn goes_on_from(&self, made: usize, carried: usize) {
        self.made.set(made);
        self.carried.set(carried);
        self.look_at.set(made + DEEPEST_NESTING);
    }

    /// The bound this tree is past, `began` being when the parser started on it.
    ///
    /// Asked after every tag, so it costs the depth, which takes a walk over every element, only
    /// once the tree has grown by as many elements as the bound allows levels.
    fn bound_passed(&self, began: Instant) -> Option<Bound> {
        let made = self.made.get();

        if made > MOST_ELEMENTS {
            return Some(Bound::Elements);
        }
        if self.carried.get() > LARGEST_BODY {
            return Some(Bound::Weight);
        }
        if made > self.look_at.get() {
            self.look_at.set(made + DEEPEST_NESTING);
            if self.depth() > DEEPEST_NESTING {
                return Some(Bound::Depth);
            }
        }

        (began.elapsed() > LONGEST_READING).then_some(Bound::Time)
    }

    /// How deep the deepest element lies.
    fn depth(&self) -> usize {
        self.how_many_each_lies_in(|element| !element.is_the_page())
            .max()
            .unwrap_or(0)
    }

    /// What laying this out and drawing it comes to, in the steps `look` counts.
    fn steps(&self) -> u64 {
        let elements = self.elements.borrow();
        let placed: Vec<Placed> = elements
            .iter()
            .zip(self.how_many_each_lies_in(|_| true))
            .zip(self.how_many_each_lies_in(|element| element.look.twice))
            .map(|((element, deep), twice)| Placed {
                name: &element.name.local,
                look: &element.look,
                letters: &element.letters,
                lies_in: match element.lies_in {
                    Node::Element(at) => Some(at),
                    Node::Document | Node::Nothing => None,
                },
                deep,
                twice,
            })
            .collect();

        look::steps(&placed, &self.sheet.borrow())
    }

    /// How many elements of a kind each one lies in, itself among them, in the order they were made.
    ///
    /// An element can lie in one made after it, so each is climbed from, up to the first whose answer
    /// is known, and all it climbed past are known then.
    fn how_many_each_lies_in(
        &self,
        of_the_kind: impl Fn(&Element) -> bool,
    ) -> impl Iterator<Item = usize> {
        let elements = self.elements.borrow();
        let mut known = vec![None; elements.len()];
        let mut climbed = Vec::new();

        for start in 0..elements.len() {
            let mut at = Node::Element(start);
            let mut many = loop {
                let Node::Element(place) = at else { break 0 };
                if let Some(many) = known[place] {
                    break many;
                }
                climbed.push(place);
                at = elements[place].lies_in;
            };

            while let Some(place) = climbed.pop() {
                many += usize::from(of_the_kind(&elements[place]));
                known[place] = Some(many);
            }
        }

        known.into_iter().flatten()
    }

    /// What a node lies directly in.
    fn place_of(&self, node: Node) -> Node {
        match node {
            Node::Element(at) => self.elements.borrow()[at].lies_in,
            Node::Document | Node::Nothing => Node::Nothing,
        }
    }

    /// Puts a node into another, or into nothing.
    fn put(&self, node: Node, into: Node) {
        if let Node::Element(at) = node {
            self.elements.borrow_mut()[at].lies_in = into;
        }
    }

    /// The same of what the parser hands over, which is a node or text.
    fn put_what_came(&self, came: NodeOrText<Node>, into: Node) {
        match (came, into) {
            (NodeOrText::AppendNode(node), _) => self.put(node, into),
            (NodeOrText::AppendText(text), Node::Element(at)) if self.looked_at => {
                let element = &mut self.elements.borrow_mut()[at];
                match element.name.local {
                    local_name!("style") => self.sheet.borrow_mut().push_str(&text),
                    _ => element.letters.write(&text),
                }
            }
            (NodeOrText::AppendText(_), _) => {}
        }
    }
}

/// How much is written in these attributes: each name, each value, and what sets one apart from the
/// next. Never more than the markup that says them.
fn written_in(attributes: &[Attribute]) -> usize {
    attributes
        .iter()
        .map(|attribute| attribute.name.local.len() + attribute.value.len() + 1)
        .sum()
}

impl TreeSink for Tree {
    type Handle = Node;
    type Output = Self;
    type ElemName<'a> = Ref<'a, QualName>;

    fn finish(self) -> Self {
        self
    }

    fn get_document(&self) -> Node {
        Node::Document
    }

    fn elem_name<'a>(&'a self, target: &'a Node) -> Ref<'a, QualName> {
        let Node::Element(at) = *target else {
            unreachable!("the parser asks the name of an element and of nothing else");
        };

        Ref::map(self.elements.borrow(), |elements| &elements[at].name)
    }

    fn create_element(
        &self,
        name: QualName,
        attributes: Vec<Attribute>,
        flags: ElementFlags,
    ) -> Node {
        let look = match self.looked_at {
            true => Look::of(&name, &attributes),
            false => Look::default(),
        };
        let element = Element {
            name,
            lies_in: Node::Nothing,
            carries: written_in(&attributes),
            holds_html: flags.mathml_annotation_xml_integration_point,
            look,
            letters: Letters::default(),
        };

        if !element.is_the_page() {
            self.made.set(self.made.get() + 1);
        }
        self.carried.set(self.carried.get() + element.carries);

        let mut elements = self.elements.borrow_mut();
        elements.push(element);
        Node::Element(elements.len() - 1)
    }

    /// A second `<html>` or `<body>`, which makes nothing and adds what it carries to the first.
    /// Weighed with all that the first one carries already, because a reader goes through that
    /// again each time to find what is new.
    fn add_attrs_if_missing(&self, target: &Node, attributes: Vec<Attribute>) {
        if let Node::Element(at) = *target {
            let element = &mut self.elements.borrow_mut()[at];
            element.carries += written_in(&attributes);
            self.carried.set(self.carried.get() + element.carries);
        }
    }

    fn append(&self, parent: &Node, child: NodeOrText<Node>) {
        self.put_what_came(child, *parent);
    }

    fn append_before_sibling(&self, sibling: &Node, child: NodeOrText<Node>) {
        self.put_what_came(child, self.place_of(*sibling));
    }

    fn append_based_on_parent_node(
        &self,
        element: &Node,
        previous: &Node,
        child: NodeOrText<Node>,
    ) {
        let into = match self.place_of(*element) {
            Node::Nothing => *previous,
            place => place,
        };
        self.put_what_came(child, into);
    }

    fn remove_from_parent(&self, target: &Node) {
        self.put(*target, Node::Nothing);
    }

    fn reparent_children(&self, node: &Node, new_parent: &Node) {
        let mut elements = self.elements.borrow_mut();
        for element in elements.iter_mut() {
            if element.lies_in == *node {
                element.lies_in = *new_parent;
            }
        }
        if let (Node::Element(from), Node::Element(into)) = (*node, *new_parent) {
            let letters = std::mem::take(&mut elements[from].letters);
            elements[into].letters.join(letters);
        }
    }

    /// What is in a template lies in the template, which is a level like any other.
    fn get_template_contents(&self, target: &Node) -> Node {
        *target
    }

    fn same_node(&self, one: &Node, other: &Node) -> bool {
        one == other
    }

    fn is_mathml_annotation_xml_integration_point(&self, target: &Node) -> bool {
        matches!(*target, Node::Element(at) if self.elements.borrow()[at].holds_html)
    }

    fn create_comment(&self, _text: StrTendril) -> Node {
        Node::Nothing
    }

    fn create_pi(&self, _target: StrTendril, _data: StrTendril) -> Node {
        Node::Nothing
    }

    fn append_doctype_to_document(&self, _: StrTendril, _: StrTendril, _: StrTendril) {}

    fn set_quirks_mode(&self, _mode: QuirksMode) {}

    fn parse_error(&self, _message: Cow<'static, str>) {}
}

/// The longest prefix of `text` that is at most `bytes` long and ends where a character does.
pub(in crate::infrastructure::html) fn cut_at_character(text: &str, bytes: usize) -> &str {
    let mut at = bytes.min(text.len());
    while at > 0 && !text.is_char_boundary(at) {
        at -= 1;
    }

    &text[..at]
}

#[cfg(test)]
#[path = "nesting_tests.rs"]
mod tests;
