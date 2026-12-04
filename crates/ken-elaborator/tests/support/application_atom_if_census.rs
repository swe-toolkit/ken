//! Shared Ken fragment scanner for the parser pins and full-tree census.

use ken_elaborator::lexer::{Lexer, Token};

/// An application head followed by an UNGROUPED `if` — the shape `32 §3`
/// forbids as an application argument.
///
/// **Driven by the real lexer, not a char-class approximation.** Three rounds
/// of this control failed the same way: `" if "` minus `"(if "` admitted
/// leading `if`, `else if` chains and Rust match guards; the repair then
/// dropped every dotted head; the repair after that would have dropped the six
/// reserved glyph names. A text heuristic has as many failure shapes as the
/// grammar has atom productions, and each fix was "add the spelling I just
/// found" rather than closing the class.
///
/// The structural characterisation closes it: **the token immediately before
/// `KwIf` must be one that ENDS AN ATOM.** Then
///
///   `keep if …`      Ident   before KwIf  -> forbidden
///   `M.f if …`       Ident   (dotted names lex as segments) -> forbidden
///   `f::g Bool if …` ConId   -> forbidden
///   `x ≤ y if …`     Ident   -> forbidden
///   `keep (if …)`    LParen  before KwIf  -> legal, grouped
///   `= if …`         Eq      -> legal, leading
///   `… else if …`    KwElse  -> legal, chain
///
/// and the spelling of the head never enters the test at all.
pub(super) fn has_argument_position_if(fragment: &str) -> bool {
    let Ok(tokens) = Lexer::lex(fragment) else {
        // Not lexable as Ken (a Rust line, a `{placeholder}` template). Not a
        // Ken fixture of this shape.
        return false;
    };
    tokens
        .windows(2)
        .any(|pair| matches!(pair[1].0, Token::KwIf) && ends_an_atom(&pair[0].0))
}

/// Whether a token can END an application atom — i.e. whether an argument list
/// could legitimately continue after it.
///
/// Enumerated over the token alphabet rather than over source spellings, which
/// is what makes this closed against SPELLING: a name lexes to `Ident` /
/// `ConId` however it is written — plain, dotted, `::`-qualified.
///
/// **Every arm is backed by a parser-verified case, and two candidate arms were
/// REMOVED because the parser refuted them:**
///
///   `f ≤ if …`     the six glyph names, and `Operator` — parser ACCEPTS,
///                  so a glyph before `if` is NOT this shape. Including them
///                  made the predicate over-broad.
///   `f [1] if …`   `RBracket` — rejects from a DIFFERENT producer, so it is
///                  not evidence for this one.
///
/// Honest residual: `Nat`, `Str`, `CharLit` are verified representatives of the
/// literal class; `IntLit`, `FloatLit`, `DecimalLit`, `Float32Lit`, `ByteStr`
/// are the same atom production and are carried on that class argument, not on
/// their own cases.
fn ends_an_atom(token: &Token) -> bool {
    matches!(
        token,
        Token::Ident(_)
            | Token::ConId(_)
            // literals
            | Token::Nat(_)
            | Token::IntLit(_)
            | Token::FloatLit(_)
            | Token::DecimalLit(_, _)
            | Token::Float32Lit(_)
            | Token::Str(_)
            | Token::CharLit(_)
            | Token::ByteStr(_)
            // closers of a grouped / record atom
            | Token::RParen
            | Token::RBrace
    )
}

/// Every Rust string literal in `source`, decoded, tracked ACROSS lines.
///
/// **Per-line quote parity is unsound here and that is the whole reason this
/// exists.** A `\`-continued literal puts Ken on physical lines carrying no
/// `"` at all; splitting each line on `"` yields nothing for them and — worse —
/// yields garbage for the line that closes the literal, because its quote count
/// is odd. Measured on `lang_surface_if.rs` before this fix: lines 118-120
/// produced ZERO fragments and line 121 produced `","`.
///
/// Errs toward OVER-extraction deliberately. Under the one-directional
/// standard a spurious fragment costs nothing — it simply fails to parse — while
/// a missed one is the fatal direction.
///
/// Residual, stated: `r"..."` raw strings and quotes inside `//` comments are
/// not modelled. Neither appears in this corpus, and both would over-extract
/// rather than under-extract if they did.
pub(super) fn ken_fragments(source: &str) -> Vec<String> {
    #[derive(PartialEq)]
    enum State {
        Code,
        LineComment,
        BlockComment,
        InString,
    }

    let mut out = Vec::new();
    let mut state = State::Code;
    let mut buffer = String::new();
    let mut chars = source.chars().peekable();

    while let Some(c) = chars.next() {
        match state {
            // Comments must be skipped, not scanned. This file's own doc
            // comments discuss `"` characters, and treating those as literal
            // delimiters desynchronises the tracker — which under-extracts,
            // the fatal direction. Two earlier attempts failed here: a naive
            // scan, then a scan plus a char-literal skip that ate three
            // characters after every apostrophe in prose.
            State::Code => match c {
                '/' if chars.peek() == Some(&'/') => {
                    chars.next();
                    state = State::LineComment;
                }
                '/' if chars.peek() == Some(&'*') => {
                    chars.next();
                    state = State::BlockComment;
                }
                '"' => {
                    buffer.clear();
                    state = State::InString;
                }
                _ => {}
            },
            State::LineComment => {
                if c == '\n' {
                    state = State::Code;
                }
            }
            State::BlockComment => {
                if c == '*' && chars.peek() == Some(&'/') {
                    chars.next();
                    state = State::Code;
                }
            }
            State::InString => match c {
                '"' => {
                    out.push(std::mem::take(&mut buffer));
                    state = State::Code;
                }
                '\\' => match chars.next() {
                    Some('n') => buffer.push('\n'),
                    Some('t') => buffer.push('\t'),
                    Some('r') => buffer.push('\r'),
                    Some('0') => buffer.push('\0'),
                    Some('\\') => buffer.push('\\'),
                    Some('"') => buffer.push('"'),
                    // `\` + newline is Rust line continuation: the newline AND
                    // the following indentation are consumed. This is the case
                    // a per-line extractor cannot see at all.
                    Some('\n') => {
                        while chars
                            .peek()
                            .is_some_and(|n| n.is_whitespace() && *n != '\n')
                        {
                            chars.next();
                        }
                    }
                    Some(other) => buffer.push(other),
                    None => break,
                },
                _ => buffer.push(c),
            },
        }
    }
    out
}
