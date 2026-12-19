//! Canonical structural layout (`31 §1d`, WP B3).
//!
//! The formatter consumes B1's typed, lossless source view.  The AST supplies
//! production boundaries and the token stream supplies protected lexemes; the
//! source is never re-lexed and notation spelling remains B2's responsibility.

use crate::ast::{
    BinOp, ConstructorSignatureArg, Decl, ExplicitDataCtor, Expr, LetBinding, MatchArm, PatKind,
    Pattern, Type,
};
use crate::error::{ElabError, Span};
use crate::format::rewrite_format_characters_for_formatter;
use crate::lexer::Token;
use crate::lossless::{
    parse_lossless, CommentAttachment, CommentPlacement, FormattableSource, SourceToken, TriviaKind,
};

pub const CANONICAL_WIDTH: usize = 96;
pub const INDENT_WIDTH: usize = 2;

/// The deliberately small Wadler/Leijen document algebra used by kenfmt.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Doc {
    Nil,
    Text(String),
    /// A space in flat mode and a newline in broken mode.
    Line,
    /// A newline in every mode.  Its presence makes a group non-flattenable.
    HardLine,
    Concat(Vec<Doc>),
    Nest(usize, Box<Doc>),
    Group(Box<Doc>),
    /// A group whose fit decision is limited to its own flattened contents.
    ///
    /// Ordinary groups include the pending line suffix in their decision.
    /// Locally fitted productions such as declaration signatures,
    /// applications, and parenthesized expressions instead own independent
    /// width decisions, so a fitting child stays horizontal when its parent
    /// must break.
    FitGroup(Box<Doc>),
}

impl Doc {
    pub fn text(text: impl Into<String>) -> Self {
        Self::Text(text.into())
    }

    pub fn line() -> Self {
        Self::Line
    }

    pub fn hard_line() -> Self {
        Self::HardLine
    }

    pub fn concat(parts: impl IntoIterator<Item = Doc>) -> Self {
        let mut flat = Vec::new();
        for part in parts {
            match part {
                Doc::Nil => {}
                Doc::Concat(children) => flat.extend(children),
                other => flat.push(other),
            }
        }
        match flat.len() {
            0 => Doc::Nil,
            1 => flat.pop().unwrap(),
            _ => Doc::Concat(flat),
        }
    }

    pub fn nest(self, columns: usize) -> Self {
        Self::Nest(columns, Box::new(self))
    }

    pub fn group(self) -> Self {
        Self::Group(Box::new(self))
    }

    pub fn fit_group(self) -> Self {
        Self::FitGroup(Box::new(self))
    }

    pub fn append(self, other: Doc) -> Self {
        Self::concat([self, other])
    }

    /// Flatten soft lines. A hard line has no flat form.
    pub fn flatten(&self) -> Option<Doc> {
        match self {
            Doc::Nil => Some(Doc::Nil),
            Doc::Text(text) => Some(Doc::Text(text.clone())),
            Doc::Line => Some(Doc::text(" ")),
            Doc::HardLine => None,
            Doc::Concat(parts) => parts
                .iter()
                .map(Doc::flatten)
                .collect::<Option<Vec<_>>>()
                .map(Doc::concat),
            Doc::Nest(_, child) | Doc::Group(child) | Doc::FitGroup(child) => child.flatten(),
        }
    }
}

/// One application of a same-head right spine, as `spine_doc` lays it out:
/// the opening parentheses that precede it (none for the outermost frame),
/// its head, and its arguments other than the last, which is the next frame
/// or, for the innermost frame, the leaf.
struct SpineFrame {
    open: Doc,
    head: Doc,
    leading: Vec<Doc>,
}

/// The shared layout of a same-head right spine. Both membership tests, the
/// AST one in `print_application` and the token one in
/// `token_same_head_spine`, build their frames and hand them here.
///
/// Every frame sits at the enclosing indent, which is the column of the
/// outermost frame's `(` wherever that frame starts a line, rather than one
/// `INDENT_WIDTH` deeper than its parent. A frame that does not fit flat on
/// its line breaks its own arguments at that indent plus `INDENT_WIDTH`.
/// Frames without arguments of their own (`Suc`) are packed fill-style:
/// the line before each one is a group holding that frame, so it starts a
/// new line only when it does not fit on the current one. Frames with
/// arguments of their own (`Cons Word32 x`) each start a line, so no frame
/// is left at a line end with its arguments below it, and none joins the
/// last line of a frame whose arguments broke. The leaf is placed like a
/// frame, measured with the closing run that follows it. A spine that fits
/// flat renders exactly as the per-level layout does.
fn spine_doc(frames: &[SpineFrame], leaf: Doc, closing: Doc) -> Doc {
    let frame_doc = |frame: &SpineFrame| {
        if frame.leading.is_empty() {
            return Doc::concat([frame.open.clone(), frame.head.clone()]);
        }
        let mut leading = Vec::with_capacity(frame.leading.len() * 2);
        for argument in &frame.leading {
            leading.push(Doc::line());
            leading.push(argument.clone());
        }
        Doc::concat([
            frame.open.clone(),
            frame.head.clone(),
            Doc::concat(leading).nest(INDENT_WIDTH),
        ])
        .fit_group()
    };
    let Some((first, rest)) = frames.split_first() else {
        return Doc::concat([leaf, closing]);
    };
    let packed = first.leading.is_empty();
    let place = |doc: Doc| {
        let separated = Doc::concat([Doc::line(), doc]);
        if packed {
            separated.group()
        } else {
            separated
        }
    };
    let mut tail = Doc::concat([place(leaf), closing]);
    for frame in rest.iter().rev() {
        tail = Doc::concat([place(frame_doc(frame)), tail]);
    }
    Doc::concat([frame_doc(first), tail])
}

/// The tokens that can stand alone as one argument of a token-level spine
/// frame. Anything else (an operator, a keyword, punctuation) makes the
/// slice something other than a plain application.
fn is_atomic_argument_token(token: &Token) -> bool {
    matches!(
        token,
        Token::Ident(_)
            | Token::ConId(_)
            | Token::Nat(_)
            | Token::IntLit(_)
            | Token::FloatLit(_)
            | Token::DecimalLit(_, _)
            | Token::Float32Lit(_)
            | Token::Str(_)
            | Token::CharLit(_)
            | Token::ByteStr(_)
    )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Flat,
    Broken,
}

/// Render with the binary group rule: flatten iff the complete flattened
/// group fits the remaining display columns. There is no fill/packing pass.
pub fn render(doc: &Doc, width: usize) -> String {
    let mut output = String::new();
    let mut column = 0usize;
    let mut commands = vec![Command {
        indent: 0,
        mode: Mode::Broken,
        doc,
    }];
    while let Some(command) = commands.pop() {
        match command.doc {
            Doc::Nil => {}
            Doc::Text(text) => {
                output.push_str(text);
                column += display_width(text);
            }
            Doc::Line if command.mode == Mode::Flat => {
                output.push(' ');
                column += 1;
            }
            Doc::Line | Doc::HardLine => {
                while output.ends_with(' ') || output.ends_with('\t') {
                    output.pop();
                }
                output.push('\n');
                output.extend(std::iter::repeat(' ').take(command.indent));
                column = command.indent;
            }
            Doc::Concat(parts) => {
                for part in parts.iter().rev() {
                    commands.push(Command {
                        indent: command.indent,
                        mode: command.mode,
                        doc: part,
                    });
                }
            }
            Doc::Nest(extra, child) => commands.push(Command {
                indent: command.indent + extra,
                mode: command.mode,
                doc: child,
            }),
            Doc::Group(child) => {
                let can_flatten = child.flatten().is_some();
                let mut probe = commands.clone();
                probe.push(Command {
                    indent: command.indent,
                    mode: Mode::Flat,
                    doc: child,
                });
                commands.push(Command {
                    indent: command.indent,
                    mode: if can_flatten && fits(width.saturating_sub(column), probe) {
                        Mode::Flat
                    } else {
                        Mode::Broken
                    },
                    doc: child,
                });
            }
            Doc::FitGroup(child) if command.mode == Mode::Flat => commands.push(Command {
                indent: command.indent,
                mode: Mode::Flat,
                doc: child,
            }),
            Doc::FitGroup(child) => {
                let punctuation_suffix = pending_punctuation_width(&commands);
                let fits_locally =
                    child
                        .flatten()
                        .as_ref()
                        .and_then(flat_width)
                        .is_some_and(|flat| {
                            flat <= width.saturating_sub(column.saturating_add(punctuation_suffix))
                        });
                commands.push(Command {
                    indent: command.indent,
                    mode: if fits_locally {
                        Mode::Flat
                    } else {
                        Mode::Broken
                    },
                    doc: child,
                });
            }
        }
    }
    output
}

fn pending_punctuation_width(commands: &[Command<'_>]) -> usize {
    commands
        .iter()
        .rev()
        .map_while(|command| flat_punctuation_width(command.doc))
        .sum()
}

fn flat_punctuation_width(doc: &Doc) -> Option<usize> {
    match doc {
        Doc::Nil => Some(0),
        Doc::Text(text)
            if text
                .chars()
                .all(|ch| matches!(ch, ')' | ']' | '}' | ',' | ';' | '=' | ' ' | '\t')) =>
        {
            Some(display_width(text))
        }
        Doc::Concat(parts) => parts.iter().try_fold(0usize, |sum, part| {
            Some(sum + flat_punctuation_width(part)?)
        }),
        Doc::Nest(_, child) | Doc::Group(child) | Doc::FitGroup(child) => {
            flat_punctuation_width(child)
        }
        _ => None,
    }
}

#[derive(Clone)]
struct Command<'a> {
    indent: usize,
    mode: Mode,
    doc: &'a Doc,
}

fn fits(mut remaining: usize, mut commands: Vec<Command<'_>>) -> bool {
    while let Some(command) = commands.pop() {
        match command.doc {
            Doc::Nil => {}
            Doc::Text(text) => {
                let needed = display_width(text);
                if needed > remaining {
                    return false;
                }
                remaining -= needed;
            }
            Doc::Line if command.mode == Mode::Flat => {
                if remaining == 0 {
                    return false;
                }
                remaining -= 1;
            }
            Doc::Line | Doc::HardLine => return true,
            Doc::Concat(parts) => {
                for part in parts.iter().rev() {
                    commands.push(Command {
                        indent: command.indent,
                        mode: command.mode,
                        doc: part,
                    });
                }
            }
            Doc::Nest(extra, child) => commands.push(Command {
                indent: command.indent + extra,
                mode: command.mode,
                doc: child,
            }),
            Doc::Group(child) | Doc::FitGroup(child) => commands.push(Command {
                indent: command.indent,
                mode: command.mode,
                doc: child,
            }),
        }
    }
    true
}

fn flat_width(doc: &Doc) -> Option<usize> {
    match doc {
        Doc::Nil => Some(0),
        Doc::Text(text) => Some(display_width(text)),
        Doc::Line => Some(1),
        Doc::HardLine => None,
        Doc::Concat(parts) => parts
            .iter()
            .try_fold(0usize, |sum, part| Some(sum + flat_width(part)?)),
        Doc::Nest(_, child) | Doc::Group(child) | Doc::FitGroup(child) => flat_width(child),
    }
}

/// Unicode terminal-column measurement. Ken's blessed notation is narrow;
/// combining marks are zero-width and the standard East-Asian ranges are two.
pub fn display_width(text: &str) -> usize {
    text.chars().map(char_display_width).sum()
}

fn char_display_width(ch: char) -> usize {
    let cp = ch as u32;
    if ch == '\n' || ch == '\r' || ch == '\t' || ch.is_control() {
        return 0;
    }
    if matches!(cp,
        0x0300..=0x036f | 0x0483..=0x0489 | 0x0591..=0x05bd |
        0x05bf | 0x05c1..=0x05c2 | 0x05c4..=0x05c5 | 0x0610..=0x061a |
        0x064b..=0x065f | 0x0670 | 0x06d6..=0x06ed | 0x1ab0..=0x1aff |
        0x1dc0..=0x1dff | 0x20d0..=0x20ff | 0xfe20..=0xfe2f)
    {
        return 0;
    }
    if matches!(cp,
        0x1100..=0x115f | 0x2329..=0x232a | 0x2e80..=0xa4cf |
        0xac00..=0xd7a3 | 0xf900..=0xfaff | 0xfe10..=0xfe19 |
        0xfe30..=0xfe6f | 0xff00..=0xff60 | 0xffe0..=0xffe6 |
        0x1f300..=0x1faff | 0x20000..=0x3fffd)
    {
        2
    } else {
        1
    }
}

/// Format a parsed B1 source into the unique `31 §1d` layout.
pub fn format_source(source: &dyn FormattableSource) -> String {
    LayoutPrinter::new(source).format()
}

/// Parse and format one Ken compilation unit.
///
/// The output is refused, never returned, when it would not keep every
/// comment of the input: see [`check_comments_retained`].
pub fn format_ken(source: &str) -> Result<String, ElabError> {
    let rewrite = rewrite_format_characters_for_formatter(source);
    let parsed = parse_lossless(rewrite.source()).map_err(|error| rewrite.original_error(error))?;
    #[allow(unused_mut)]
    let mut formatted = format_source(parsed.as_ref());
    #[cfg(test)]
    if let Some(text) = DROP_FOR_GUARD_TEST.with(|cell| cell.get()) {
        formatted = formatted.replacen(text, "", 1);
    }
    check_comments_retained(parsed.as_ref(), &formatted)
        .map_err(|error| rewrite.original_error(error))?;
    Ok(formatted)
}

#[cfg(test)]
thread_local! {
    /// Test-only: the first occurrence of this text is removed from the
    /// formatted output before the comment guard runs, so the guard's
    /// refusal path stays reachable once every shape keeps its comments.
    pub(crate) static DROP_FOR_GUARD_TEST: std::cell::Cell<Option<&'static str>> =
        const { std::cell::Cell::new(None) };
}

/// The text and start offset of every comment in `parsed`, in source order.
/// The text is the comment's source with trailing spaces and tabs removed.
/// This is the one comment extraction routine: the formatter's guard and
/// the formatter corpus oracle both read comments through it.
pub(crate) fn comment_trivia(source: &str, parsed: &dyn FormattableSource) -> Vec<(String, usize)> {
    parsed
        .trivia()
        .iter()
        .filter(|trivia| {
            matches!(
                trivia.kind,
                TriviaKind::LineComment
                    | TriviaKind::DocLineComment
                    | TriviaKind::BlockComment
                    | TriviaKind::DocBlockComment
            )
        })
        .map(|trivia| {
            (
                source[trivia.span.start..trivia.span.end]
                    .trim_end_matches([' ', '\t'])
                    .to_owned(),
                trivia.span.start,
            )
        })
        .collect()
}

/// The fail-closed comment guard (`31-lexical`: every comment is retained).
/// Re-parse `formatted` and require that its comment texts cover the input's
/// as a multiset. On a shortfall, name the first input comment, in source
/// order, that the output has no copy left for. The error's span is in the
/// coordinates of `input`, the text the formatter parsed.
fn check_comments_retained(
    input: &dyn FormattableSource,
    formatted: &str,
) -> Result<(), ElabError> {
    let output = parse_lossless(formatted).map_err(|error| {
        ElabError::Internal(format!("formatter output does not parse: {error}"))
    })?;
    let mut available = std::collections::HashMap::<String, usize>::new();
    for (text, _) in comment_trivia(formatted, output.as_ref()) {
        *available.entry(text).or_default() += 1;
    }
    for (text, start) in comment_trivia(input.source(), input) {
        match available.get_mut(&text) {
            Some(count) if *count > 0 => *count -= 1,
            _ => {
                return Err(ElabError::FormatterCommentLoss {
                    span: Span::new(start, start + text.len()),
                    comment: text,
                })
            }
        }
    }
    Ok(())
}

struct ParenLevel {
    owner: Span,
    open_gap: Span,
    close_gap: Span,
}

struct LayoutPrinter<'a> {
    source: &'a dyn FormattableSource,
    /// The span of every parsed `Pattern` in the unit. Pattern layout is not
    /// expression layout, so the tuple-item application ladder skips items
    /// inside these spans.
    pattern_spans: Vec<Span>,
}

impl<'a> LayoutPrinter<'a> {
    fn new(source: &'a dyn FormattableSource) -> Self {
        let mut pattern_spans = Vec::new();
        for decl in source.typed_decls() {
            collect_decl_patterns(decl, &mut pattern_spans);
        }
        Self {
            source,
            pattern_spans,
        }
    }

    fn format(&self) -> String {
        let mut items = self
            .source
            .typed_decls()
            .iter()
            .map(|decl| (decl.span().start, false, self.print_decl(decl)))
            .collect::<Vec<_>>();
        // A comment whose home is the root (one after the last token of the
        // unit, or in a unit with no declarations) belongs to no declaration,
        // so no declaration prints it. It is a root-level item at its source
        // position; consecutive root comments stay one per line.
        let root = Span::new(0, self.source.source().len());
        for attachment in self.source.comments_for_span(&root) {
            let text = self.source.source()
                [attachment.comment_span.start..attachment.comment_span.end]
                .trim_end_matches([' ', '\t'])
                .to_owned();
            items.push((attachment.comment_span.start, true, Doc::text(text)));
        }
        items.sort_by_key(|(start, _, _)| *start);
        let mut parts = Vec::new();
        let mut previous_is_comment = None;
        for (_, is_comment, doc) in items {
            match previous_is_comment {
                Some(true) if is_comment => parts.push(Doc::hard_line()),
                Some(_) => parts.extend([Doc::hard_line(), Doc::hard_line()]),
                None => {}
            }
            parts.push(doc);
            previous_is_comment = Some(is_comment);
        }
        let mut out = render(&Doc::concat(parts), CANONICAL_WIDTH);
        while out.ends_with([' ', '\t', '\n']) {
            out.pop();
        }
        out.push('\n');
        out
    }

    /// Declaration production. Structure-sensitive blocks are emitted here;
    /// expression/type sub-productions retain their own span boundaries.
    fn print_decl(&self, decl: &Decl) -> Doc {
        if let Decl::Pub(inner) = decl {
            let core = Doc::concat([Doc::text("pub "), self.print_decl(inner)]);
            return self.with_comments(decl.span(), core);
        }
        if let Some(span) = self.nonempty_outer_decl_block_span(decl) {
            let recursive_children = match decl {
                Decl::ModuleDecl { decls, .. } => {
                    Some(decls.iter().map(|child| self.print_decl(child)).collect())
                }
                _ => None,
            };
            let core = self.print_hard_line_decl_block(decl, span, recursive_children);
            return self.with_comments(decl.span(), core);
        }
        let core = match decl {
            Decl::DataDecl { ctors, span, .. }
                if ctors.len() > 1 || ctors.iter().any(|ctor| !ctor.args.is_empty()) =>
            {
                self.print_sum(
                    decl,
                    span,
                    ctors.iter().map(|ctor| ctor.span.clone()).collect(),
                )
            }
            Decl::ViewDecl { body, span, .. }
            | Decl::LetDecl {
                val: body, span, ..
            }
            | Decl::TheoremDecl { body, span, .. }
            | Decl::AttachedProofDecl { body, span, .. } => {
                self.print_decl_with_body(decl, span, body)
            }
            Decl::DataDecl { span, .. } | Decl::AxiomDecl { span, .. } => {
                self.print_decl_signature(decl, span)
            }
            Decl::ImportDecl { span, .. } | Decl::ExportDecl { span, .. } => {
                self.print_module_surface_decl(span)
            }
            _ => self.print_span(decl.span()),
        };
        self.with_comments(decl.span(), core)
    }

    /// Module-surface declaration production (`import` / `export`).
    ///
    /// A parenthesized selective-import or facade-export name list already
    /// carries comma-boundary break points through the shared parenthesized
    /// list algebra (`grouped_token_slice`), so it is routed there unchanged. A
    /// bare in-scope `export a, b, c` list has no delimiter to carry the break;
    /// its top-level comma boundaries are routed through the same comma-list
    /// builder here so an over-width in-scope export wraps under
    /// `CANONICAL_WIDTH` instead of rendering as a flat, unbreakable run.
    fn print_module_surface_decl(&self, span: &Span) -> Doc {
        let indices = self.token_indices(span);
        if indices.is_empty() {
            return Doc::Nil;
        }
        let has_paren = indices
            .iter()
            .any(|index| matches!(self.source.tokens()[*index].kind, Token::LParen));
        if has_paren {
            return self.grouped_token_slice(&indices);
        }
        if indices.len() > 1 {
            if let Some(list) = self.comma_separated_token_slice(&indices[1..]) {
                let separator = self.token_boundary(indices[0], indices[1], Doc::text(" "));
                return Doc::concat([
                    Doc::text(self.token_text(indices[0])),
                    separator,
                    list,
                ]);
            }
        }
        self.grouped_token_slice(&indices)
    }

    /// Expression production. It is intentionally separate from token block
    /// layout so precedence and mandatory match breaks have one owner.
    fn print_expr(&self, expr: &Expr) -> Doc {
        let reconstructed = matches!(
            expr,
            Expr::EMatch { .. }
                | Expr::ELam(_, _, _)
                | Expr::ELet(_, _, _)
                | Expr::EApp(_, _, _)
                | Expr::EArrow(_, _, _)
        );
        let doc = match expr {
            Expr::EMatch { span, arms, .. } => self.print_match(span, arms),
            Expr::ELam(_, body, span) => self.print_lambda(span, body),
            Expr::ELet(bindings, body, span) => {
                // A let whose source span carries its own parentheses is
                // wrapped by `with_source_parens` below, so its `in` is a
                // continuation line of that group.
                self.print_let(span, bindings, body, self.span_has_outer_parens(span))
            }
            Expr::EApp(_, _, _) => self.print_application(expr, false),
            Expr::EArrow(left, right, _) => self.print_arrow(left, right),
            Expr::EAsc(_, _, span)
            | Expr::EOld(_, span)
            | Expr::EBecomes(_, _, span)
            | Expr::EBinOp(_, _, _, span)
            | Expr::EProj(_, _, span)
            | Expr::EPosProj(_, _, span)
            | Expr::EPair(_, span)
            | Expr::EPi(_, _, _, span)
            | Expr::ESigma(_, _, _, span) => self.print_span(span),
            _ => self.print_span(expr.span()),
        };
        if reconstructed {
            self.with_source_parens(expr.span(), doc)
        } else if self.span_has_outer_parens(expr.span()) {
            doc.fit_group()
        } else {
            doc
        }
    }

    /// Type production. Arrow/application break opportunities are derived
    /// from parsed tokens, while the AST retains precedence ownership.
    #[allow(dead_code)]
    fn print_type(&self, ty: &Type) -> Doc {
        match ty {
            Type::TPi(_, _, _, span)
            | Type::TSigma(_, _, _, span)
            | Type::TArr(_, _, span)
            | Type::TEffectArr(_, _, _, span)
            | Type::TApp(_, _, span)
            | Type::TRefine(_, _, _, span) => self.print_span(span),
            _ => self.print_span(ty.span()),
        }
    }

    /// The single entry path for §1d nonempty declaration blocks. Most block
    /// siblings are token-delimited; modules supply recursively printed child
    /// declarations so compound bodies retain their production-specific docs.
    fn print_hard_line_decl_block(
        &self,
        decl: &Decl,
        span: &Span,
        children: Option<Vec<Doc>>,
    ) -> Doc {
        let Some(children) = children else {
            return self.print_token_decl_block(decl, span);
        };
        let indices = self.token_indices(span);
        let Some(open_pos) = indices
            .iter()
            .position(|index| matches!(self.source.tokens()[*index].kind, Token::LBrace))
        else {
            return self.doc_from_tokens(span, TokenLayout::Block);
        };
        let Some(close_pos) = matching_rbrace(self.source, &indices, open_pos) else {
            return self.doc_from_tokens(span, TokenLayout::Block);
        };
        let head_span = Span::new(span.start, self.source.tokens()[indices[open_pos]].span.end);
        let close = &self.source.tokens()[indices[close_pos]].span;
        let Decl::ModuleDecl { decls, .. } = decl else {
            return Doc::concat([
                self.print_decl_signature(decl, &head_span),
                Doc::concat([Doc::hard_line(), join(children, Doc::hard_line())])
                    .nest(INDENT_WIDTH),
                Doc::hard_line(),
                Doc::text(&self.source.source()[close.start..close.end]),
            ]);
        };
        // Each child, its optional `;`, and the gap before it. `previous_end`
        // is the end of the last printed token: `{`, a child, or its `;`.
        let child_spans: Vec<&Span> = decls.iter().map(Decl::span).collect();
        let mut docs = Vec::with_capacity(children.len() * 3);
        let mut previous_end = head_span.end;
        for (position, (child, child_decl)) in children.into_iter().zip(decls).enumerate() {
            let child_span = child_decl.span();
            docs.push(self.module_gap(
                previous_end,
                child_span.start,
                &child_spans,
                Doc::hard_line(),
            ));
            let limit = decls
                .get(position + 1)
                .map_or(close.start, |next| next.span().start);
            match self.first_token_between(Token::Semicolon, child_span.end, limit) {
                Some(semi) => {
                    // A child whose own trailing line comment is printed
                    // inline ends its line; the `;` must start the next.
                    let default = if ends_with_line_comment(&child) {
                        Doc::hard_line()
                    } else {
                        Doc::Nil
                    };
                    let gap = self.module_gap(child_span.end, semi.start, &child_spans, default);
                    docs.push(Doc::concat([child, gap, Doc::text(";")]));
                    previous_end = semi.end;
                }
                None => {
                    docs.push(child);
                    previous_end = child_span.end;
                }
            }
        }
        Doc::concat([
            self.print_decl_signature(decl, &head_span),
            Doc::concat(docs).nest(INDENT_WIDTH),
            self.module_gap(previous_end, close.start, &child_spans, Doc::hard_line()),
            Doc::text(&self.source.source()[close.start..close.end]),
        ])
    }

    /// The separator between two adjacent pieces of a module body, like
    /// `gap`, but emitting only the comments homed on the module itself. A
    /// comment homed on a child declaration is emitted by that child's
    /// `with_comments`, so emitting it here would print it twice.
    fn module_gap(&self, start: usize, end: usize, children: &[&Span], default: Doc) -> Doc {
        let mut comments = Vec::new();
        self.push_comments_where(
            &mut comments,
            start,
            end,
            &Span::new(start, end),
            |attachment| {
                !children.iter().any(|child| {
                    child.start <= attachment.home_span.start
                        && attachment.home_span.end <= child.end
                })
            },
        );
        if comments.is_empty() {
            default
        } else {
            Doc::concat(comments)
        }
    }

    /// Recognize a declaration block from its typed production boundary and
    /// outer brace pair, rather than from a list of block keywords. The
    /// negative cases own expression/type/verbatim braces, so a future parsed
    /// declaration-block variant automatically takes this path.
    fn nonempty_outer_decl_block_span<'d>(&self, decl: &'d Decl) -> Option<&'d Span> {
        if decl_owns_non_block_braces(decl) {
            return None;
        }
        let span = decl.span();
        let indices = self.token_indices(span);
        indices.iter().enumerate().find_map(|(position, index)| {
            if !matches!(self.source.tokens()[*index].kind, Token::LBrace) {
                return None;
            }
            let close = matching_rbrace(self.source, &indices, position)?;
            (close + 1 == indices.len() && close > position + 1).then_some(span)
        })
    }

    fn print_sum(&self, decl: &Decl, span: &Span, ctors: Vec<Span>) -> Doc {
        let mut complete = span.clone();
        loop {
            let next = self.source.tokens().iter().find(|token| {
                token.span.start == complete.end && token.span.start != token.span.end
            });
            match next {
                Some(token) if matches!(token.kind, Token::RParen) => {
                    complete.end = token.span.end;
                }
                _ => break,
            }
        }
        let indices = self.token_indices(&complete);
        let Some(eq_pos) = indices
            .iter()
            .rposition(|index| matches!(self.source.tokens()[*index].kind, Token::Eq))
        else {
            return self.doc_from_tokens(&complete, TokenLayout::Sum);
        };
        let head = Span::new(
            complete.start,
            self.source.tokens()[indices[eq_pos]].span.end,
        );
        let mut ctor_docs = Vec::with_capacity(ctors.len() * 4);
        let mut previous_end = head.end;
        for (position, ctor) in ctors.iter().enumerate() {
            let effective = if position + 1 == ctors.len() {
                Span::new(ctor.start, complete.end)
            } else {
                ctor.clone()
            };
            let pipe = (position > 0)
                .then(|| self.first_token_between(Token::Pipe, previous_end, ctor.start))
                .flatten();
            match pipe {
                Some(pipe) => {
                    ctor_docs.push(self.gap(previous_end, pipe.start, Doc::line()));
                    ctor_docs.push(Doc::text("|"));
                    ctor_docs.push(self.gap(pipe.end, ctor.start, Doc::text(" ")));
                }
                None => ctor_docs.push(self.gap(previous_end, ctor.start, Doc::line())),
            }
            ctor_docs.push(self.doc_from_tokens(&effective, TokenLayout::Soft));
            previous_end = ctor.end;
        }
        Doc::concat([
            self.print_decl_signature(decl, &head),
            Doc::concat(ctor_docs).nest(INDENT_WIDTH),
        ])
        .group()
    }

    fn print_decl_with_body(&self, decl: &Decl, span: &Span, body: &Expr) -> Doc {
        let Some(eq) = self.last_token_index_before(Token::Eq, body.span().start, span) else {
            return self.print_span(span);
        };
        let head_span = Span::new(span.start, self.source.tokens()[eq].span.end);
        let separator = if is_compound_expr(body) || self.has_comment_within(body.span()) {
            Doc::hard_line()
        } else {
            Doc::line()
        };
        let separator = self.gap(
            self.source.tokens()[eq].span.end,
            body.span().start,
            separator,
        );
        Doc::concat([
            self.print_decl_signature(decl, &head_span),
            Doc::concat([separator, self.print_expr(body)]).nest(INDENT_WIDTH),
        ])
        .group()
    }

    /// Render a declaration signature as an independent horizontal unit when
    /// it fits. Its broken form follows the operator's readability ladder:
    /// parameters at +6, clause markers at +4, and clause continuations at +6.
    /// The declaration body is owned by `print_decl_with_body` and remains at
    /// +2, so no signature continuation can be mistaken for body content.
    fn print_decl_signature(&self, decl: &Decl, span: &Span) -> Doc {
        let indices = self.token_indices(span);
        if indices.is_empty() {
            return Doc::Nil;
        }
        let ranges = self.decl_binder_ranges(decl, &indices);
        let clauses = signature_clause_ranges(self.source, &indices);
        let prefix_end = ranges
            .first()
            .map(|(start, _)| *start)
            .into_iter()
            .chain(clauses.first().map(|(start, _)| *start))
            .min();
        let Some(prefix_end) = prefix_end else {
            return self.doc_from_tokens(span, TokenLayout::Soft);
        };
        if prefix_end == 0 {
            return self.doc_from_tokens(span, TokenLayout::Soft);
        }

        let prefix = self.grouped_token_slice(&indices[..prefix_end]);
        let mut signature = vec![prefix];

        if !ranges.is_empty() {
            let mut parameter_docs = Vec::new();
            let mut previous_end = None;
            for (start, end) in &ranges {
                if let Some(previous_end) = previous_end {
                    parameter_docs.push(self.token_boundary(
                        indices[previous_end - 1],
                        indices[*start],
                        Doc::line(),
                    ));
                }
                parameter_docs.push(self.grouped_token_slice(&indices[*start..*end]));
                previous_end = Some(*end);
            }
            let parameter_end = ranges.last().unwrap().1;
            let next_clause = clauses.first().map_or(indices.len(), |(start, _)| *start);
            if parameter_end < next_clause {
                let tail = self.grouped_token_slice(&indices[parameter_end..next_clause]);
                parameter_docs.push(self.token_boundary(
                    indices[parameter_end - 1],
                    indices[parameter_end],
                    Doc::text(" "),
                ));
                parameter_docs.push(tail);
            }
            let first_line =
                self.token_boundary(indices[prefix_end - 1], indices[ranges[0].0], Doc::line());
            signature.push(
                Doc::concat([first_line, Doc::concat(parameter_docs).fit_group()])
                    .nest(INDENT_WIDTH * 3),
            );
        }

        for (start, end) in clauses {
            signature.push(
                Doc::concat([
                    self.token_boundary(indices[start - 1], indices[start], Doc::line()),
                    self.print_signature_clause(&indices[start..end]),
                ])
                .nest(INDENT_WIDTH * 2),
            );
        }

        Doc::concat(signature).fit_group()
    }

    fn print_signature_clause(&self, indices: &[usize]) -> Doc {
        if indices.len() < 2 {
            return self.grouped_token_slice(indices);
        }
        let boundary = self.token_boundary(indices[0], indices[1], Doc::text(" "));
        let continuation = if matches!(self.source.tokens()[indices[0]].kind, Token::Colon) {
            self.print_return_type(&indices[1..])
        } else {
            self.grouped_token_slice(&indices[1..]).fit_group()
        };
        Doc::concat([
            Doc::text(self.token_text(indices[0])),
            boundary,
            continuation.nest(INDENT_WIDTH),
        ])
        .fit_group()
    }

    /// Preserve arrow and dependent-pair chains as the return type's outer
    /// break structure. When the chain breaks, each `→` or `×` and its operand
    /// remain a locally fitted unit on its own line; only an operand that is
    /// itself too wide may break internally, nested from its own line.
    fn print_return_type(&self, indices: &[usize]) -> Doc {
        let mut starts = vec![0usize];
        let mut paren_depth = 0usize;
        let mut bracket_depth = 0usize;
        let mut brace_depth = 0usize;
        for (position, index) in indices.iter().copied().enumerate() {
            let token = &self.source.tokens()[index].kind;
            if matches!(token, Token::Arrow | Token::Times)
                && position > 0
                && paren_depth == 0
                && bracket_depth == 0
                && brace_depth == 0
            {
                starts.push(position);
            }
            match token {
                Token::LParen => paren_depth += 1,
                Token::RParen => paren_depth = paren_depth.saturating_sub(1),
                Token::LBracket => bracket_depth += 1,
                Token::RBracket => bracket_depth = bracket_depth.saturating_sub(1),
                Token::LBrace => brace_depth += 1,
                Token::RBrace => brace_depth = brace_depth.saturating_sub(1),
                _ => {}
            }
        }
        if starts.len() == 1 {
            return self.grouped_token_slice(indices).fit_group();
        }

        let mut operands = Vec::new();
        for (position, start) in starts.iter().copied().enumerate() {
            let end = starts.get(position + 1).copied().unwrap_or(indices.len());
            if position > 0 {
                operands.push(self.token_boundary(indices[start - 1], indices[start], Doc::line()));
            }
            operands.push(self.grouped_token_slice(&indices[start..end]).fit_group());
        }
        Doc::concat(operands).fit_group()
    }

    /// A dependent-pair chain outside the declaration return ladder. It fits
    /// flat or breaks before every top-level `×`, so each later component
    /// starts its own continuation line at +2 and never shares a line with
    /// the previous component's arguments. A component that still does not
    /// fit breaks internally, nested from the line it starts.
    fn sigma_chain_token_slice(&self, indices: &[usize]) -> Option<Doc> {
        let mut starts = vec![0usize];
        let mut paren_depth = 0usize;
        let mut bracket_depth = 0usize;
        let mut brace_depth = 0usize;
        for (position, index) in indices.iter().copied().enumerate() {
            let token = &self.source.tokens()[index].kind;
            if matches!(token, Token::Times)
                && paren_depth == 0
                && bracket_depth == 0
                && brace_depth == 0
            {
                if position == 0 || position + 1 == indices.len() {
                    return None;
                }
                starts.push(position);
            }
            match token {
                Token::LParen => paren_depth += 1,
                Token::RParen => paren_depth = paren_depth.saturating_sub(1),
                Token::LBracket => bracket_depth += 1,
                Token::RBracket => bracket_depth = bracket_depth.saturating_sub(1),
                Token::LBrace => brace_depth += 1,
                Token::RBrace => brace_depth = brace_depth.saturating_sub(1),
                _ => {}
            }
        }
        if starts.len() == 1 {
            return None;
        }

        let head = self.grouped_token_slice(&indices[..starts[1]]);
        let mut continuation = Vec::new();
        for (position, start) in starts.iter().copied().enumerate().skip(1) {
            let end = starts.get(position + 1).copied().unwrap_or(indices.len());
            continuation.push(self.token_boundary(indices[start - 1], indices[start], Doc::line()));
            continuation.push(self.grouped_token_slice(&indices[start..end]).fit_group());
        }
        Some(Doc::concat([head, Doc::concat(continuation).nest(INDENT_WIDTH)]).fit_group())
    }

    fn print_token_decl_block(&self, decl: &Decl, span: &Span) -> Doc {
        let indices = self.token_indices(span);
        let Some(open_pos) = indices
            .iter()
            .position(|index| matches!(self.source.tokens()[*index].kind, Token::LBrace))
        else {
            return self.doc_from_tokens(span, TokenLayout::Block);
        };
        let Some(close_pos) = matching_rbrace(self.source, &indices, open_pos) else {
            return self.doc_from_tokens(span, TokenLayout::Block);
        };
        if close_pos == open_pos + 1 {
            return self.doc_from_tokens(span, TokenLayout::Block);
        }

        let head_span = Span::new(span.start, self.source.tokens()[indices[open_pos]].span.end);
        let inner = &indices[open_pos + 1..close_pos];
        let inner_span = Span::new(
            self.source.tokens()[inner[0]].span.start,
            self.source.tokens()[*inner.last().unwrap()].span.end,
        );
        let tokens = self.source.tokens();
        Doc::concat([
            self.print_decl_signature(decl, &head_span),
            Doc::concat([
                self.token_boundary(indices[open_pos], inner[0], Doc::hard_line()),
                self.print_block_inner(inner, &inner_span, TokenLayout::Block),
            ])
            .nest(INDENT_WIDTH),
            self.gap(
                tokens[*inner.last().unwrap()].span.end,
                tokens[indices[close_pos]].span.start,
                Doc::hard_line(),
            ),
            Doc::text("}"),
        ])
    }

    fn grouped_token_slice(&self, indices: &[usize]) -> Doc {
        if matches!(self.source.tokens()[indices[0]].kind, Token::LParen)
            && matching_rparen(self.source, indices, 0) == Some(indices.len() - 1)
        {
            if indices.len() == 2 {
                return Doc::text("()");
            }
            let before = self.token_boundary(indices[0], indices[1], Doc::Nil);
            let after = self.token_boundary(
                indices[indices.len() - 2],
                indices[indices.len() - 1],
                Doc::Nil,
            );
            let inner = &indices[1..indices.len() - 1];
            let contents = self
                .comma_separated_token_slice(inner)
                .unwrap_or_else(|| self.consistent_token_slice(inner));
            return Doc::concat([
                Doc::text(self.token_text(indices[0])),
                before,
                contents,
                after,
                Doc::text(self.token_text(indices[indices.len() - 1])),
            ])
            .fit_group();
        }
        if let Some(chain) = self.sigma_chain_token_slice(indices) {
            return chain;
        }
        if let Some(spine) = self.token_same_head_spine(indices) {
            return spine.fit_group();
        }
        if let Some(doc) = self.sub_run_spine_slice(indices, Self::grouped_token_slice) {
            return doc;
        }

        let mut segments = Vec::new();
        let mut start = 0usize;
        let mut position = 0usize;
        while position < indices.len() {
            if matches!(self.source.tokens()[indices[position]].kind, Token::LParen) {
                let Some(close) = matching_rparen(self.source, indices, position) else {
                    break;
                };
                if start < position {
                    segments.push((start, position));
                }
                segments.push((position, close + 1));
                start = close + 1;
                position = close + 1;
            } else {
                position += 1;
            }
        }
        if start < indices.len() {
            segments.push((start, indices.len()));
        }
        if segments.len() <= 1 {
            return self.raw_grouped_token_slice(indices);
        }

        let (head_start, head_end) = segments[0];
        let head = self.raw_grouped_token_slice(&indices[head_start..head_end]);
        let mut continuation = Vec::new();
        let mut previous_end = head_end;
        for (start, end) in segments.into_iter().skip(1) {
            let left = &self.source.tokens()[indices[previous_end - 1]].kind;
            let right = &self.source.tokens()[indices[start]].kind;
            let separator = if soft_break_between(left, right, TokenLayout::Soft) {
                Doc::line()
            } else if needs_space(left, right) {
                Doc::text(" ")
            } else {
                Doc::Nil
            };
            continuation.push(self.token_boundary(
                indices[previous_end - 1],
                indices[start],
                separator,
            ));
            continuation.push(self.raw_grouped_token_slice(&indices[start..end]));
            previous_end = end;
        }
        Doc::concat([head, Doc::concat(continuation).nest(INDENT_WIDTH)]).fit_group()
    }

    /// Build a locally fitted comma list whose broken form places each item on
    /// its own continuation line. Commas nested inside child delimiters remain
    /// owned by the child and do not split this list.
    fn comma_separated_token_slice(&self, indices: &[usize]) -> Option<Doc> {
        let mut ends = Vec::new();
        let mut paren_depth = 0usize;
        let mut bracket_depth = 0usize;
        let mut brace_depth = 0usize;
        for (position, index) in indices.iter().copied().enumerate() {
            let token = &self.source.tokens()[index].kind;
            if matches!(token, Token::Comma)
                && paren_depth == 0
                && bracket_depth == 0
                && brace_depth == 0
            {
                ends.push(position + 1);
            }
            match token {
                Token::LParen => paren_depth += 1,
                Token::RParen => paren_depth = paren_depth.saturating_sub(1),
                Token::LBracket => bracket_depth += 1,
                Token::RBracket => bracket_depth = bracket_depth.saturating_sub(1),
                Token::LBrace => brace_depth += 1,
                Token::RBrace => brace_depth = brace_depth.saturating_sub(1),
                _ => {}
            }
        }
        if ends.is_empty() {
            return None;
        }
        if ends.last().copied() != Some(indices.len()) {
            ends.push(indices.len());
        }

        let mut items = Vec::new();
        let mut start = 0usize;
        for end in ends {
            if start == end {
                continue;
            }
            if start > 0 {
                items.push(self.token_boundary(indices[start - 1], indices[start], Doc::line()));
            }
            let item = &indices[start..end];
            items.push(
                self.application_item_slice(item)
                    .unwrap_or_else(|| self.raw_grouped_token_slice(item)),
            );
            start = end;
        }
        let head = items.remove(0);
        Some(Doc::concat([head, Doc::concat(items).nest(INDENT_WIDTH)]).fit_group())
    }

    /// Lay out a comma-list item that is an application with the ordinary
    /// application break structure: the head, then one argument per line at
    /// the head's indent + `INDENT_WIDTH`. Returns `None` for any other item,
    /// which keeps raw token grouping.
    ///
    /// A tuple item reaches layout as tokens. Re-parsing exactly those tokens
    /// (their source spans unchanged) gives the parser's argument boundaries,
    /// so what counts as one argument (`old x`, `‖A‖`, `recursive result for
    /// x`, a projection, a literal) is the parser's decision, not a token
    /// table's. Only the boundaries come from the parse: the head and each
    /// argument keep raw token grouping, so nothing inside an argument
    /// changes shape. The item must parse whole, as an application spanning
    /// every token, with each argument starting on a token; anything else
    /// falls back.
    ///
    /// Constructor patterns parse as expression applications too, but a
    /// pattern's ordinary break structure is not the expression ladder. An
    /// item inside a parsed pattern therefore falls back, keeping its
    /// existing pattern layout.
    fn application_item_slice(&self, indices: &[usize]) -> Option<Doc> {
        let tokens = self.source.tokens();
        let item = match indices.split_last() {
            Some((last, rest)) if matches!(tokens[*last].kind, Token::Comma) => rest,
            _ => indices,
        };
        let (first, last) = (*item.first()?, *item.last()?);
        let span = Span::new(tokens[first].span.start, tokens[last].span.end);
        if self
            .pattern_spans
            .iter()
            .any(|pattern| pattern.start <= span.start && span.end <= pattern.end)
        {
            return None;
        }
        let mut stream: Vec<(Token, Span)> = item
            .iter()
            .map(|index| (tokens[*index].kind.clone(), tokens[*index].span.clone()))
            .collect();
        stream.push((Token::Eof, Span::new(span.end, span.end)));
        // The parser reads its source text only for `temporal` declarations,
        // which an expression parse never reaches.
        let expr = crate::parser::Parser::new(stream, String::new())
            .parse_expr_only()
            .ok()?;
        if !matches!(expr, Expr::EApp(_, _, _)) || *expr.span() != span {
            return None;
        }
        let mut arguments = Vec::new();
        flatten_application(&expr, &mut arguments);
        let mut starts = Vec::with_capacity(arguments.len());
        for argument in arguments {
            let start = argument.span().start;
            starts.push(
                item.iter()
                    .position(|index| tokens[*index].span.start == start)?,
            );
        }
        if starts.first() == Some(&0) || starts.windows(2).any(|pair| pair[0] >= pair[1]) {
            return None;
        }

        let head = self.raw_grouped_token_slice(&indices[..starts[0]]);
        let mut continuation = Vec::new();
        for (position, start) in starts.iter().copied().enumerate() {
            let end = starts.get(position + 1).copied().unwrap_or(indices.len());
            continuation.push(self.token_boundary(indices[start - 1], indices[start], Doc::line()));
            continuation.push(self.raw_grouped_token_slice(&indices[start..end]));
        }
        Some(Doc::concat([head, Doc::concat(continuation).nest(INDENT_WIDTH)]).fit_group())
    }

    /// Build a recursive application/arrow group inside a delimited child.
    /// Unlike the declaration-level R1 return ladder, every top-level atom in
    /// this local group is an application child and therefore owns a +2 break.
    fn consistent_token_slice(&self, indices: &[usize]) -> Doc {
        if let Some(chain) = self.sigma_chain_token_slice(indices) {
            return chain;
        }
        if let Some(spine) = self.token_same_head_spine(indices) {
            return spine.fit_group();
        }
        if let Some(doc) = self.sub_run_spine_slice(indices, Self::consistent_token_slice) {
            return doc;
        }
        let mut starts = vec![0usize];
        let mut paren_depth = 0usize;
        let mut bracket_depth = 0usize;
        let mut brace_depth = 0usize;
        for position in 0..indices.len() {
            if position > 0 && paren_depth == 0 && bracket_depth == 0 && brace_depth == 0 {
                let left = &self.source.tokens()[indices[position - 1]].kind;
                let right = &self.source.tokens()[indices[position]].kind;
                if needs_space(left, right) && soft_break_between(left, right, TokenLayout::Soft) {
                    starts.push(position);
                }
            }
            match &self.source.tokens()[indices[position]].kind {
                Token::LParen => paren_depth += 1,
                Token::RParen => paren_depth = paren_depth.saturating_sub(1),
                Token::LBracket => bracket_depth += 1,
                Token::RBracket => bracket_depth = bracket_depth.saturating_sub(1),
                Token::LBrace => brace_depth += 1,
                Token::RBrace => brace_depth = brace_depth.saturating_sub(1),
                _ => {}
            }
        }
        if starts.len() == 1 {
            return self.raw_grouped_token_slice(indices);
        }

        let head_end = starts[1];
        let head = self.raw_grouped_token_slice(&indices[..head_end]);
        let mut continuation = Vec::new();
        let mut previous_end = head_end;
        for (position, start) in starts.iter().copied().enumerate().skip(1) {
            let end = starts.get(position + 1).copied().unwrap_or(indices.len());
            continuation.push(self.token_boundary(
                indices[previous_end - 1],
                indices[start],
                Doc::line(),
            ));
            continuation.push(self.raw_grouped_token_slice(&indices[start..end]));
            previous_end = end;
        }
        Doc::concat([head, Doc::concat(continuation).nest(INDENT_WIDTH)]).fit_group()
    }

    /// A same-head spine that is not the whole slice: the spine rule applies
    /// at the application's extent, not at the printer's slice boundary
    /// (Architect ruling `evt_501y993srfwbr`). A slice that is not itself a
    /// spine is searched, at depth 0, for application runs: a `conid` that
    /// does not continue a preceding application (it follows neither an
    /// atomic argument nor a closing delimiter), then every atomic or
    /// balanced parenthesized argument after it. Each run that is a spine is
    /// laid out by `token_same_head_spine`; the tokens between runs are
    /// printed by `rest`, the caller's own slice printer.
    ///
    /// The run's first frame stays on the line of the tokens before it
    /// (`x :`, `→`, `+`), as its head did in the head segment of the ordinary
    /// break. The tokens after it (`=`, `{`, `→`) take the separator the
    /// ordinary break gives a segment boundary there. Every piece after the
    /// first is a continuation, nested `INDENT_WIDTH` as in that break, so a
    /// spine that leads the slice keeps the enclosing indent and one that
    /// follows leading tokens is nested from their line. An arrow-chain
    /// slice, one with a depth-0 `→` after its first token, is split at
    /// its depth-0 arrows first, one domain per line, each domain printed
    /// by `rest`. Returns `None` when no run is a spine, leaving the
    /// ordinary break unchanged.
    fn sub_run_spine_slice(
        &self,
        indices: &[usize],
        rest: fn(&Self, &[usize]) -> Doc,
    ) -> Option<Doc> {
        let tokens = self.source.tokens();
        let kind = |position: usize| &tokens[indices[position]].kind;
        let mut spines: Vec<(usize, usize, Doc)> = Vec::new();
        let mut bracket_depth = 0usize;
        let mut brace_depth = 0usize;
        let mut position = 0usize;
        while position < indices.len() {
            let starts_run = bracket_depth == 0
                && brace_depth == 0
                && matches!(kind(position), Token::ConId(_))
                && (position == 0
                    || !(is_atomic_argument_token(kind(position - 1))
                        || matches!(
                            kind(position - 1),
                            Token::RParen | Token::RBracket | Token::RBrace
                        )));
            if starts_run {
                let mut end = position + 1;
                while end < indices.len() {
                    if matches!(kind(end), Token::LParen) {
                        let Some(close) = matching_rparen(self.source, indices, end) else {
                            break;
                        };
                        end = close + 1;
                    } else if is_atomic_argument_token(kind(end)) {
                        end += 1;
                    } else {
                        break;
                    }
                }
                if (position, end) != (0, indices.len()) {
                    if let Some(spine) = self.token_same_head_spine(&indices[position..end]) {
                        spines.push((position, end, spine.fit_group()));
                    }
                }
                position = end;
                continue;
            }
            match kind(position) {
                Token::LParen => {
                    if let Some(close) = matching_rparen(self.source, indices, position) {
                        position = close + 1;
                        continue;
                    }
                }
                Token::LBracket => bracket_depth += 1,
                Token::RBracket => bracket_depth = bracket_depth.saturating_sub(1),
                Token::LBrace => brace_depth += 1,
                Token::RBrace => brace_depth = brace_depth.saturating_sub(1),
                _ => {}
            }
            position += 1;
        }
        if spines.is_empty() {
            return None;
        }

        // A depth-0 `→` after the first token makes the slice an arrow
        // chain. The chain is the outer break structure: it fits flat or
        // breaks before every top-level `→`, one domain per line
        // (`31-lexical.md` 257-258), as the return-type ladder does. Each
        // domain is printed by `rest` on its own, so a domain that holds
        // the spine packs it from the domain's line.
        let mut arrows = vec![0usize];
        let mut paren_depth = 0usize;
        let mut bracket_depth = 0usize;
        let mut brace_depth = 0usize;
        for position in 0..indices.len() {
            match kind(position) {
                Token::Arrow
                    if position > 0
                        && paren_depth == 0
                        && bracket_depth == 0
                        && brace_depth == 0 =>
                {
                    arrows.push(position)
                }
                Token::LParen => paren_depth += 1,
                Token::RParen => paren_depth = paren_depth.saturating_sub(1),
                Token::LBracket => bracket_depth += 1,
                Token::RBracket => bracket_depth = bracket_depth.saturating_sub(1),
                Token::LBrace => brace_depth += 1,
                Token::RBrace => brace_depth = brace_depth.saturating_sub(1),
                _ => {}
            }
        }
        if arrows.len() > 1 {
            let head = rest(self, &indices[..arrows[1]]);
            let mut continuation = Vec::new();
            for (position, start) in arrows.iter().copied().enumerate().skip(1) {
                let end = arrows.get(position + 1).copied().unwrap_or(indices.len());
                continuation.push(self.token_boundary(
                    indices[start - 1],
                    indices[start],
                    Doc::line(),
                ));
                continuation.push(rest(self, &indices[start..end]).fit_group());
            }
            return Some(
                Doc::concat([head, Doc::concat(continuation).nest(INDENT_WIDTH)]).fit_group(),
            );
        }

        // (start, end, is_spine, doc) in slice order.
        let mut pieces: Vec<(usize, usize, bool, Doc)> = Vec::new();
        let mut previous_end = 0usize;
        for (start, end, spine) in spines {
            if previous_end < start {
                pieces.push((
                    previous_end,
                    start,
                    false,
                    rest(self, &indices[previous_end..start]),
                ));
            }
            pieces.push((start, end, true, spine));
            previous_end = end;
        }
        if previous_end < indices.len() {
            pieces.push((
                previous_end,
                indices.len(),
                false,
                rest(self, &indices[previous_end..]),
            ));
        }

        let mut pieces = pieces.into_iter();
        let (_, first_end, _, first) = pieces.next().expect("a spine is a piece");
        let mut continuation = Vec::new();
        let mut previous_end = first_end;
        for (start, end, is_spine, doc) in pieces {
            let left = kind(previous_end - 1);
            let right = kind(start);
            let separator = if !is_spine && soft_break_between(left, right, TokenLayout::Soft) {
                Doc::line()
            } else {
                token_spacing(left, right)
            };
            continuation.push(self.token_boundary(
                indices[previous_end - 1],
                indices[start],
                separator,
            ));
            continuation.push(doc);
            previous_end = end;
        }
        Some(Doc::concat([first, Doc::concat(continuation).nest(INDENT_WIDTH)]).fit_group())
    }

    fn raw_grouped_token_slice(&self, indices: &[usize]) -> Doc {
        let mut ranges = Vec::new();
        let mut position = 0usize;
        while position < indices.len() {
            if matches!(self.source.tokens()[indices[position]].kind, Token::LParen) {
                let Some(close) = matching_rparen(self.source, indices, position) else {
                    break;
                };
                ranges.push((position, close + 1));
                position = close + 1;
            } else {
                position += 1;
            }
        }
        if !ranges.is_empty() {
            let mut parts = Vec::new();
            let mut start = 0usize;
            let mut previous_end: Option<usize> = None;
            for (open, close) in ranges {
                if start < open {
                    if let Some(previous) = previous_end {
                        parts.push(self.token_boundary(
                            indices[previous - 1],
                            indices[start],
                            token_spacing(
                                &self.source.tokens()[indices[previous - 1]].kind,
                                &self.source.tokens()[indices[start]].kind,
                            ),
                        ));
                    }
                    parts.push(self.raw_grouped_token_slice(&indices[start..open]));
                    previous_end = Some(open);
                }
                if let Some(previous) = previous_end {
                    parts.push(self.token_boundary(
                        indices[previous - 1],
                        indices[open],
                        token_spacing(
                            &self.source.tokens()[indices[previous - 1]].kind,
                            &self.source.tokens()[indices[open]].kind,
                        ),
                    ));
                }
                parts.push(self.grouped_token_slice(&indices[open..close]));
                previous_end = Some(close);
                start = close;
            }
            if start < indices.len() {
                if let Some(previous) = previous_end {
                    parts.push(self.token_boundary(
                        indices[previous - 1],
                        indices[start],
                        token_spacing(
                            &self.source.tokens()[indices[previous - 1]].kind,
                            &self.source.tokens()[indices[start]].kind,
                        ),
                    ));
                }
                parts.push(self.raw_grouped_token_slice(&indices[start..]));
            }
            return Doc::concat(parts).fit_group();
        }
        let span = Span::new(
            self.source.tokens()[indices[0]].span.start,
            self.source.tokens()[*indices.last().unwrap()].span.end,
        );
        self.doc_token_slice(indices, &span, TokenLayout::Soft)
            .group()
    }

    fn token_boundary(&self, left: usize, right: usize, default: Doc) -> Doc {
        self.gap(
            self.source.tokens()[left].span.end,
            self.source.tokens()[right].span.start,
            default,
        )
    }

    /// The separator between two adjacent printed pieces whose source extents
    /// end at `start` and begin at `end`. Every comment in that byte range is
    /// emitted here and nowhere else; with none, `default` is the separator.
    fn gap(&self, start: usize, end: usize, default: Doc) -> Doc {
        let mut comments = Vec::new();
        self.push_comments_between(&mut comments, start, end, &Span::new(start, end));
        if comments.is_empty() {
            default
        } else {
            Doc::concat(comments)
        }
    }

    fn first_token_between(&self, wanted: Token, start: usize, end: usize) -> Option<Span> {
        self.source.tokens().iter().find_map(|token| {
            (start <= token.span.start
                && token.span.end <= end
                && same_variant(&token.kind, &wanted))
            .then(|| token.span.clone())
        })
    }

    fn decl_binder_ranges(&self, decl: &Decl, indices: &[usize]) -> Vec<(usize, usize)> {
        let spans: Vec<&Span> = match decl {
            Decl::ViewDecl { params, .. }
            | Decl::PropDecl { params, .. }
            | Decl::TheoremDecl { params, .. }
            | Decl::AttachedProofDecl { params, .. }
            | Decl::ExplicitDataDecl { params, .. } => {
                params.iter().map(|binder| &binder.span).collect()
            }
            _ => Vec::new(),
        };
        let mut ranges = spans
            .into_iter()
            .filter_map(|span| token_range_for_span(self.source, indices, span))
            .collect::<Vec<_>>();

        if ranges.is_empty() {
            match decl {
                Decl::DataDecl { type_params, .. } if !type_params.is_empty() => {
                    let eq = indices
                        .iter()
                        .position(|index| matches!(self.source.tokens()[*index].kind, Token::Eq));
                    let limit = eq.unwrap_or(indices.len());
                    ranges.extend(
                        (2..limit)
                            .filter(|position| {
                                matches!(
                                    self.source.tokens()[indices[*position]].kind,
                                    Token::Ident(_)
                                )
                            })
                            .take(type_params.len())
                            .map(|position| (position, position + 1)),
                    );
                }
                Decl::ClassDecl { param: Some(_), .. } => {
                    if let Some(range) = first_top_level_paren_range(self.source, indices, 2) {
                        ranges.push(range);
                    } else if indices.len() > 2 {
                        ranges.push((2, 3));
                    }
                }
                _ => {}
            }
        }
        ranges.sort_unstable();
        ranges
    }

    fn print_match(&self, span: &Span, arms: &[MatchArm]) -> Doc {
        if arms.is_empty() {
            return self.doc_from_tokens(span, TokenLayout::Soft);
        }
        // Reaching this production means either the match is compound itself
        // or it is nested in a compound parent. Both are mandatory-break cases.
        let indices = self.token_indices(span);
        let Some(open_pos) = indices
            .iter()
            .position(|index| matches!(self.source.tokens()[*index].kind, Token::LBrace))
        else {
            return self.doc_from_tokens(span, TokenLayout::Block);
        };
        let match_start = indices
            .iter()
            .find(|index| matches!(self.source.tokens()[**index].kind, Token::KwMatch))
            .map_or(span.start, |index| self.source.tokens()[*index].span.start);
        let head = Span::new(
            match_start,
            self.source.tokens()[indices[open_pos]].span.end,
        );
        let close_start = indices
            .iter()
            .rev()
            .find(|index| matches!(self.source.tokens()[**index].kind, Token::RBrace))
            .map_or(span.end, |index| self.source.tokens()[*index].span.start);
        // Each arm, its optional `;`, and the gap after it. `previous_end` is
        // the end of the last printed token: the arm's body or its `;`.
        let mut arm_docs = Vec::with_capacity(arms.len() * 2);
        let mut previous_end = head.end;
        for (index, arm) in arms.iter().enumerate() {
            arm_docs.push(self.gap(previous_end, arm.span.start, Doc::hard_line()));
            let limit = arms
                .get(index + 1)
                .map_or(close_start, |next| next.span.start);
            let doc = self.print_match_arm(arm);
            match self.first_token_between(Token::Semicolon, arm.span.end, limit) {
                Some(semi) => {
                    arm_docs.push(
                        Doc::concat([
                            doc,
                            self.gap(arm.span.end, semi.start, Doc::Nil),
                            Doc::text(";"),
                        ])
                        .group(),
                    );
                    previous_end = semi.end;
                }
                None => {
                    arm_docs.push(doc);
                    previous_end = arm.span.end;
                }
            }
        }
        Doc::concat([
            self.doc_from_tokens(&head, TokenLayout::Soft),
            Doc::concat(arm_docs).nest(INDENT_WIDTH),
            self.gap(previous_end, close_start, Doc::hard_line()),
            Doc::text("}"),
        ])
    }

    fn print_match_arm(&self, arm: &MatchArm) -> Doc {
        let indices = self.token_indices(&arm.span);
        let Some(arrow_pos) = indices.iter().rposition(|index| {
            matches!(self.source.tokens()[*index].kind, Token::MapsTo)
                && self.source.tokens()[*index].span.end <= arm.body.span().start
        }) else {
            return self.doc_from_tokens(&arm.span, TokenLayout::Soft);
        };
        let head = Span::new(
            arm.span.start,
            self.source.tokens()[indices[arrow_pos]].span.end,
        );
        let compound = matches!(arm.body, Expr::EMatch { .. })
            || is_let_chain(&arm.body)
            || is_compound_expr(&arm.body);
        let body_start = arm.body.span().start;
        if compound {
            Doc::concat([
                self.doc_from_tokens(&head, TokenLayout::Soft),
                Doc::concat([
                    self.gap(head.end, body_start, Doc::hard_line()),
                    self.print_expr(&arm.body),
                ])
                .nest(INDENT_WIDTH),
            ])
        } else {
            Doc::concat([
                self.doc_from_tokens(&head, TokenLayout::Soft),
                // Match the shared "break after the connective, nest the
                // tail" family used by declaration `:` and let `=` layout.
                Doc::concat([
                    self.gap(head.end, body_start, Doc::line()),
                    self.print_expr(&arm.body),
                ])
                .nest(INDENT_WIDTH),
            ])
            .group()
        }
    }

    fn print_let(
        &self,
        _span: &Span,
        bindings: &[LetBinding],
        body: &Expr,
        parenthesized: bool,
    ) -> Doc {
        self.print_let_bindings_from(bindings, body, None, parenthesized)
    }

    /// Prints `expr` for a position where the caller wraps the result in
    /// synthesized parentheses. A let printed there is a parenthesized let,
    /// so its `in` takes the group's continuation indent.
    fn print_expr_for_synthesized_parens(&self, expr: &Expr) -> Doc {
        match expr {
            Expr::ELet(bindings, body, span) => self.print_let(span, bindings, body, true),
            _ => self.print_expr_locally(expr),
        }
    }

    /// `parenthesized` is true when the caller wraps this let's doc in a
    /// parenthesized group. The group adds no nest of its own, so the `in`
    /// break is nested by `INDENT_WIDTH` to sit at the opener's indent + 2,
    /// like every other continuation line of the group. Unparenthesized lets
    /// keep `in` at the let's own indent.
    fn print_let_bindings_from(
        &self,
        bindings: &[LetBinding],
        body: &Expr,
        synthetic_start: Option<usize>,
        parenthesized: bool,
    ) -> Doc {
        let in_keyword = || {
            let in_break = Doc::concat([Doc::line(), Doc::text("in")]);
            if parenthesized {
                in_break.nest(INDENT_WIDTH)
            } else {
                in_break
            }
        };
        let (segment, tail) = collect_let_segment(bindings, body, |start, end| {
            !self.comments_between(start, end).is_empty()
        });
        let source_let_span = if synthetic_start.is_none() {
            segment.first().and_then(|first| {
                self.source.tokens().iter().rev().find_map(|token| {
                    (token.span.end <= first.name_span.start && matches!(token.kind, Token::KwLet))
                        .then_some(token.span.clone())
                })
            })
        } else {
            None
        };
        let let_start = synthetic_start.or_else(|| source_let_span.as_ref().map(|span| span.start));
        let has_comments = let_start.is_some_and(|start| {
            self.source.comment_attachments().iter().any(|attachment| {
                start <= attachment.comment_span.start
                    && attachment.comment_span.end <= body.span().end
            })
        });
        if segment.len() == 1 && matches!(tail, LetTail::Expr(_)) && !has_comments {
            let binding = segment[0];
            let body_doc = match tail {
                LetTail::Expr(expr) => self.print_expr(expr),
                LetTail::Group(..) => unreachable!(),
            };
            let head = Span::new(binding.span.start, binding.value.span().start);
            return Doc::concat([
                Doc::text("let "),
                self.doc_from_tokens(&head, TokenLayout::Soft),
                Doc::concat([Doc::line(), self.print_expr(&binding.value)]).nest(INDENT_WIDTH),
                in_keyword(),
                Doc::concat([Doc::line(), body_doc]).nest(INDENT_WIDTH),
            ])
            .group();
        }
        let first = segment[0];
        let let_end = synthetic_start
            .or_else(|| source_let_span.as_ref().map(|span| span.end))
            .unwrap_or(first.span.start);
        let mut binding_docs = Vec::with_capacity(segment.len() * 4);
        binding_docs.push(self.gap(let_end, first.span.start, Doc::line()));
        for (index, binding) in segment.iter().enumerate() {
            binding_docs.push(self.print_let_binding(binding));
            let Some(next) = segment.get(index + 1) else {
                continue;
            };
            let value_end = binding.value.span().end;
            match self.first_token_between(Token::Semicolon, value_end, next.span.start) {
                Some(semi) => {
                    binding_docs.push(self.gap(value_end, semi.start, Doc::Nil));
                    binding_docs.push(Doc::text(";"));
                    binding_docs.push(self.gap(semi.end, next.span.start, Doc::line()));
                }
                // A merged `in let` joint. `collect_let_segment` merges only a
                // joint that holds no comment, so there is nothing to emit.
                None => {
                    binding_docs.push(Doc::text(";"));
                    binding_docs.push(Doc::line());
                }
            }
        }
        let last_value_end = segment.last().unwrap().value.span().end;
        // `in` and the gaps on both sides of it. A `Group` tail's joint is
        // comment-free by `collect_let_segment`, so it takes the defaults.
        let (before_in, after_in_end) = match tail {
            LetTail::Expr(expr) => {
                match self.first_token_between(Token::KwIn, last_value_end, expr.span().start) {
                    Some(in_span) => (
                        self.gap(last_value_end, in_span.start, Doc::line()),
                        Some((in_span.end, expr.span().start)),
                    ),
                    None => (Doc::line(), None),
                }
            }
            LetTail::Group(..) => (Doc::line(), None),
        };
        let in_break = Doc::concat([before_in, Doc::text("in")]);
        let in_break = if parenthesized {
            in_break.nest(INDENT_WIDTH)
        } else {
            in_break
        };
        let body_doc = match tail {
            LetTail::Expr(expr) => self.print_expr(expr),
            LetTail::Group(rest, tail_body) => {
                // The inner `in` already sits at body indent, inside this
                // let's group, so the recursion is never parenthesized.
                self.print_let_bindings_from(rest, tail_body, Some(rest[0].span.start), false)
            }
        };
        let body_boundary = match tail {
            LetTail::Expr(expr) if !is_compound_expr(expr) => Doc::line(),
            LetTail::Expr(_) | LetTail::Group(..) => Doc::hard_line(),
        };
        let body_boundary = match after_in_end {
            Some((start, end)) => self.gap(start, end, body_boundary),
            None => body_boundary,
        };
        Doc::concat([
            Doc::text("let"),
            Doc::concat(binding_docs).nest(INDENT_WIDTH),
            in_break,
            Doc::concat([body_boundary, body_doc]).nest(INDENT_WIDTH),
        ])
        .group()
    }

    fn print_let_binding(&self, binding: &LetBinding) -> Doc {
        let head = Span::new(binding.span.start, binding.value.span().start);
        let head_doc = self.doc_from_tokens(&head, TokenLayout::Soft);
        if is_compound_expr(&binding.value) || self.has_comment_within(&binding.span) {
            let head_end = self
                .token_indices(&head)
                .last()
                .map_or(head.start, |index| self.source.tokens()[*index].span.end);
            Doc::concat([
                head_doc,
                Doc::concat([
                    self.gap(head_end, binding.value.span().start, Doc::hard_line()),
                    self.print_expr(&binding.value),
                ])
                .nest(INDENT_WIDTH),
            ])
        } else {
            Doc::concat([
                head_doc,
                Doc::concat([Doc::line(), self.print_expr(&binding.value)]).nest(INDENT_WIDTH),
            ])
            .fit_group()
        }
    }

    fn print_lambda(&self, span: &Span, body: &Expr) -> Doc {
        let start = self
            .source
            .tokens()
            .iter()
            .find(|token| {
                span.start <= token.span.start
                    && token.span.end <= span.end
                    && matches!(token.kind, Token::Lambda)
            })
            .map_or(span.start, |token| token.span.start);
        let prefix = Span::new(start, body.span().start);
        let prefix_end = self
            .token_indices(&prefix)
            .last()
            .map_or(start, |index| self.source.tokens()[*index].span.end);
        Doc::concat([
            self.doc_from_tokens(&prefix, TokenLayout::Soft),
            Doc::concat([
                self.gap(prefix_end, body.span().start, Doc::line()),
                self.print_expr_locally(body),
            ])
            .nest(INDENT_WIDTH),
        ])
        .group()
    }

    fn print_expr_locally(&self, expr: &Expr) -> Doc {
        if matches!(expr, Expr::EApp(_, _, _)) {
            let doc = self.print_application(expr, true);
            self.with_source_parens(expr.span(), doc)
        } else {
            self.print_expr(expr)
        }
    }

    fn print_application(&self, expr: &Expr, local_fit: bool) -> Doc {
        if let Some(spine) = self.print_same_head_spine(expr) {
            return if local_fit {
                spine.fit_group()
            } else {
                spine.group()
            };
        }
        let mut arguments = Vec::new();
        let head = self.flatten_application_keeping_gap_comments(expr, &mut arguments);
        let mut continuation = Vec::new();
        let mut previous_end = head.span().end;
        for argument in arguments {
            let comments = self.comments_between(previous_end, argument.span().start);
            if comments.is_empty() {
                continuation.push(Doc::line());
            } else {
                continuation.push(Doc::hard_line());
                for comment in comments {
                    continuation.push(Doc::text(comment));
                    continuation.push(Doc::hard_line());
                }
            }
            continuation.push(self.application_argument_doc(argument));
            previous_end = argument.span().end;
        }
        let head_doc = self.application_head_doc(head);
        let application = Doc::concat([head_doc, Doc::concat(continuation).nest(INDENT_WIDTH)]);
        if local_fit {
            application.fit_group()
        } else {
            application.group()
        }
    }

    fn application_argument_doc(&self, argument: &Expr) -> Doc {
        if self.argument_needs_synthesized_parens(argument) {
            let argument_doc = self.print_expr_for_synthesized_parens(argument);
            Doc::concat([Doc::text("("), argument_doc, Doc::text(")")]).fit_group()
        } else {
            self.print_expr_locally(argument)
        }
    }

    fn argument_needs_synthesized_parens(&self, argument: &Expr) -> bool {
        expr_needs_parens(argument, ExprContext::ApplicationArgument)
            && !self.rendered_expr_has_outer_parens(argument)
    }

    fn application_head_doc(&self, head: &Expr) -> Doc {
        let head_synthesized_parens = expr_needs_parens(head, ExprContext::ApplicationHead)
            && !self.rendered_expr_has_outer_parens(head);
        let head_doc = if head_synthesized_parens {
            match head {
                Expr::ELet(bindings, body, span) => self.print_let(span, bindings, body, true),
                _ => self.print_expr(head),
            }
        } else {
            self.print_expr(head)
        };
        if head_synthesized_parens {
            Doc::concat([Doc::text("("), head_doc, Doc::text(")")]).fit_group()
        } else {
            head_doc
        }
    }

    /// A same-head right spine in term position: two or more applications,
    /// each the last argument of the one before, all with the same head
    /// token, a `conid`, and the same argument count; the other arguments
    /// may vary (`Suc (Suc (Suc Zero))`, `Cons Word32 a (Cons Word32 b ...)`).
    /// A right-nested chain under one constructor is a data literal, whose
    /// nesting carries nothing the reader needs indented; a chain under a
    /// term name is nested evaluation and keeps the per-level layout.
    ///
    /// A frame with a comment in an argument gap, or whose parentheses hold
    /// one or are doubled, ends the spine before it. With fewer than two
    /// frames this returns `None` and the application keeps the per-level
    /// layout. `token_same_head_spine` applies the same rule to tokens.
    fn print_same_head_spine(&self, expr: &Expr) -> Option<Doc> {
        let mut frames = Vec::new();
        let mut key: Option<(String, usize)> = None;
        let mut open = Doc::Nil;
        let mut current = expr;
        let mut leaf: Option<&Expr> = None;
        loop {
            let mut arguments = Vec::new();
            let head = self.flatten_application_keeping_gap_comments(current, &mut arguments);
            let Some(head_name) = self.conid_head(head) else {
                break;
            };
            let frame_key = (head_name, arguments.len());
            if key.as_ref().is_some_and(|key| *key != frame_key) {
                break;
            }
            let mut previous_end = head.span().end;
            let mut commented = false;
            for argument in &arguments {
                commented |= !self
                    .comments_between(previous_end, argument.span().start)
                    .is_empty();
                previous_end = argument.span().end;
            }
            if commented {
                break;
            }
            let Some((last, leading)) = arguments.split_last() else {
                break;
            };
            frames.push(SpineFrame {
                open: std::mem::replace(&mut open, Doc::text("(")),
                head: self.application_head_doc(head),
                leading: leading
                    .iter()
                    .map(|argument| self.application_argument_doc(argument))
                    .collect(),
            });
            key = Some(frame_key);
            leaf = Some(*last);
            let next = *last;
            let single_parens = if self.rendered_expr_has_outer_parens(next) {
                self.source_paren_levels(next.span()).len() == 1
                    && !self.paren_gaps_hold_comment(next.span())
            } else {
                self.argument_needs_synthesized_parens(next)
            };
            if !matches!(next, Expr::EApp(_, _, _)) || !single_parens {
                break;
            }
            current = next;
        }
        if frames.len() < 2 {
            return None;
        }
        let leaf = self.application_argument_doc(leaf.expect("a spine has a leaf"));
        let closing = Doc::text(")".repeat(frames.len() - 1));
        Some(spine_doc(&frames, leaf, closing))
    }

    /// The spelling of `head` when it is exactly one `conid` token.
    fn conid_head(&self, head: &Expr) -> Option<String> {
        match self.token_indices(head.span()).as_slice() {
            [index] => match &self.source.tokens()[*index].kind {
                Token::ConId(name) => Some(name.clone()),
                _ => None,
            },
            _ => None,
        }
    }

    /// The token-level twin of `print_same_head_spine`, for slices printed
    /// from tokens (types, among them signature types). `indices` is an
    /// unparenthesized application: a `conid` head followed by arguments,
    /// each one atomic token or one balanced parenthesized range. The spine
    /// continues into the last argument while that argument is a
    /// parenthesized application with the same head and argument count and
    /// no comment in any gap the spine lays out.
    fn token_same_head_spine(&self, indices: &[usize]) -> Option<Doc> {
        let tokens = self.source.tokens();
        let gap_holds_comment = |left: usize, right: usize| {
            self.has_comment_within(&Span::new(tokens[left].span.end, tokens[right].span.start))
        };
        let mut frames = Vec::new();
        let mut key: Option<(String, usize)> = None;
        let mut open = Doc::Nil;
        let mut slice = indices;
        let mut leaf: Option<&[usize]> = None;
        loop {
            let Some(Token::ConId(head_name)) = slice.first().map(|index| &tokens[*index].kind)
            else {
                break;
            };
            let mut arguments = Vec::new();
            let mut position = 1;
            let mut plain = true;
            while position < slice.len() {
                let token = &tokens[slice[position]].kind;
                if matches!(token, Token::LParen) {
                    let Some(close) = matching_rparen(self.source, slice, position) else {
                        plain = false;
                        break;
                    };
                    arguments.push(&slice[position..=close]);
                    position = close + 1;
                } else if is_atomic_argument_token(token) {
                    arguments.push(&slice[position..=position]);
                    position += 1;
                } else {
                    plain = false;
                    break;
                }
            }
            let frame_key = (head_name.clone(), arguments.len());
            if !plain || key.as_ref().is_some_and(|key| *key != frame_key) {
                break;
            }
            let mut previous = slice[0];
            let mut commented = false;
            for argument in &arguments {
                commented |= gap_holds_comment(previous, argument[0]);
                previous = argument[argument.len() - 1];
            }
            if commented {
                break;
            }
            let Some((last, leading)) = arguments.split_last() else {
                break;
            };
            frames.push(SpineFrame {
                open: std::mem::replace(&mut open, Doc::text("(")),
                head: self.raw_grouped_token_slice(&slice[..1]),
                leading: leading
                    .iter()
                    .map(|argument| self.raw_grouped_token_slice(argument))
                    .collect(),
            });
            key = Some(frame_key);
            leaf = Some(*last);
            let parenthesized = last.len() > 2 && matches!(tokens[last[0]].kind, Token::LParen);
            if !parenthesized
                || gap_holds_comment(last[0], last[1])
                || gap_holds_comment(last[last.len() - 2], last[last.len() - 1])
            {
                break;
            }
            slice = &last[1..last.len() - 1];
        }
        if frames.len() < 2 {
            return None;
        }
        let leaf = self.raw_grouped_token_slice(leaf.expect("a spine has a leaf"));
        let closing = Doc::text(")".repeat(frames.len() - 1));
        Some(spine_doc(&frames, leaf, closing))
    }

    fn print_arrow(&self, left: &Expr, right: &Expr) -> Doc {
        let boundary = Span::new(left.span().end, right.span().start);
        let connective = self.token_indices(&boundary);
        let (Some(first), Some(last)) = (connective.first(), connective.last()) else {
            return Doc::concat([
                self.print_expr_locally(left),
                Doc::line(),
                self.print_expr_locally(right),
            ])
            .fit_group();
        };
        let tokens = self.source.tokens();
        Doc::concat([
            self.print_expr_locally(left),
            self.gap(left.span().end, tokens[*first].span.start, Doc::line()),
            self.grouped_token_slice(&connective),
            self.gap(tokens[*last].span.end, right.span().start, Doc::text(" ")),
            self.print_expr_locally(right),
        ])
        .fit_group()
    }

    fn comments_between(&self, start: usize, end: usize) -> Vec<String> {
        self.source
            .comment_attachments()
            .iter()
            .filter(|attachment| {
                start <= attachment.comment_span.start && attachment.comment_span.end <= end
            })
            .map(|attachment| {
                self.source.source()[attachment.comment_span.start..attachment.comment_span.end]
                    .trim_end_matches([' ', '\t'])
                    .to_owned()
            })
            .collect()
    }

    fn has_comment_within(&self, span: &Span) -> bool {
        self.source.comment_attachments().iter().any(|attachment| {
            span.start <= attachment.comment_span.start && attachment.comment_span.end <= span.end
        })
    }

    fn span_has_outer_parens(&self, span: &Span) -> bool {
        let indices = self.token_indices(span);
        let Some(first) = indices.first() else {
            return false;
        };
        matches!(self.source.tokens()[*first].kind, Token::LParen)
            && matching_rparen(self.source, &indices, 0) == Some(indices.len() - 1)
    }

    fn rendered_expr_has_outer_parens(&self, expr: &Expr) -> bool {
        self.span_has_outer_parens(expr.span())
    }

    /// The source parentheses wrapping `span`, outermost first. Each level
    /// carries its two gaps: from its `(` to the
    /// first token inside it, and from the last token inside it to its `)`.
    fn source_paren_levels(&self, span: &Span) -> Vec<ParenLevel> {
        let tokens = self.source.tokens();
        let mut indices = self.token_indices(span);
        let mut levels = Vec::new();
        while indices.len() >= 2
            && matches!(tokens[indices[0]].kind, Token::LParen)
            && matching_rparen(self.source, &indices, 0) == Some(indices.len() - 1)
        {
            let open = &tokens[indices[0]].span;
            let close = &tokens[indices[indices.len() - 1]].span;
            let inner = indices[1..indices.len() - 1].to_vec();
            let (open_gap, close_gap) = match (inner.first(), inner.last()) {
                (Some(first), Some(last)) => (
                    Span::new(open.end, tokens[*first].span.start),
                    Span::new(tokens[*last].span.end, close.start),
                ),
                _ => (
                    Span::new(open.end, close.start),
                    Span::new(close.start, close.start),
                ),
            };
            levels.push(ParenLevel {
                owner: Span::new(open.start, close.end),
                open_gap,
                close_gap,
            });
            indices = inner;
        }
        levels
    }

    /// `flatten_application`, except that a parenthesized function position
    /// with a comment in a gap of its parentheses, or in the gap just outside
    /// them, is kept as the head: dissolving those parentheses would move the
    /// comment across them, or delete a token the comment sits next to.
    fn flatten_application_keeping_gap_comments<'e>(
        &self,
        expr: &'e Expr,
        arguments: &mut Vec<&'e Expr>,
    ) -> &'e Expr {
        if let Expr::EApp(function, argument, _) = expr {
            let head = if self.paren_gaps_hold_comment(function.span()) {
                function.as_ref()
            } else {
                self.flatten_application_keeping_gap_comments(function, arguments)
            };
            arguments.push(argument);
            head
        } else {
            expr
        }
    }

    fn paren_gaps_hold_comment(&self, span: &Span) -> bool {
        let levels = self.source_paren_levels(span);
        let Some(outer) = levels.first() else {
            return false;
        };
        let real = |token: &&SourceToken| token.span.start != token.span.end;
        let tokens = self.source.tokens();
        let before = tokens
            .iter()
            .rev()
            .filter(real)
            .find(|token| token.span.end <= outer.owner.start)
            .map_or(0, |token| token.span.end);
        let after = tokens
            .iter()
            .filter(real)
            .find(|token| token.span.start >= outer.owner.end)
            .map_or(self.source.source().len(), |token| token.span.start);
        self.has_comment_within(&Span::new(before, outer.owner.start))
            || self.has_comment_within(&Span::new(outer.owner.end, after))
            || levels.iter().any(|level| {
                self.has_comment_within(&level.open_gap)
                    || self.has_comment_within(&level.close_gap)
            })
    }

    fn with_source_parens(&self, span: &Span, mut doc: Doc) -> Doc {
        for level in self.source_paren_levels(span).into_iter().rev() {
            let mut parts = vec![Doc::text("(")];
            self.push_comments_between(
                &mut parts,
                level.open_gap.start,
                level.open_gap.end,
                &level.owner,
            );
            parts.push(doc);
            self.push_comments_between(
                &mut parts,
                level.close_gap.start,
                level.close_gap.end,
                &level.owner,
            );
            parts.push(Doc::text(")"));
            doc = Doc::concat(parts).fit_group();
        }
        doc
    }

    fn print_span(&self, span: &Span) -> Doc {
        self.doc_from_tokens(span, TokenLayout::Soft)
    }

    fn doc_from_tokens(&self, span: &Span, layout: TokenLayout) -> Doc {
        let indices = self.token_indices(span);
        if layout == TokenLayout::Soft {
            self.grouped_token_slice(&indices)
        } else {
            self.doc_token_slice(&indices, span, layout)
        }
    }

    fn doc_token_slice(&self, indices: &[usize], span: &Span, layout: TokenLayout) -> Doc {
        let mut docs = Vec::new();
        let mut previous: Option<&Token> = None;
        let mut previous_end = span.start;
        let mut position = 0;
        while position < indices.len() {
            let index = indices[position];
            let token = &self.source.tokens()[index].kind;
            if matches!(token, Token::Eof) {
                position += 1;
                continue;
            }
            let token_span = &self.source.tokens()[index].span;
            self.push_comments_between(&mut docs, previous_end, token_span.start, span);
            if layout == TokenLayout::Sum && matches!(token, Token::Pipe) {
                docs.push(Doc::hard_line());
                previous = None;
            }

            if let Some(prev) = previous {
                if needs_space(prev, token) {
                    docs.push(if soft_break_between(prev, token, layout) {
                        Doc::line()
                    } else {
                        Doc::text(" ")
                    });
                }
            }

            docs.push(Doc::text(self.token_text(index)));

            match token {
                Token::LBrace
                    if layout.breaks_braces() || is_match_brace(self.source, indices, position) =>
                {
                    if let Some(close) = matching_rbrace(self.source, indices, position) {
                        if close == position + 1 {
                            docs.push(Doc::text("}"));
                        } else {
                            let inner = &indices[position + 1..close];
                            let inner_span = Span::new(
                                self.source.tokens()[inner[0]].span.start,
                                self.source.tokens()[*inner.last().unwrap()].span.end,
                            );
                            docs.push(
                                Doc::concat([
                                    self.token_boundary(index, inner[0], Doc::hard_line()),
                                    self.print_block_inner(inner, &inner_span, TokenLayout::Block),
                                ])
                                .nest(INDENT_WIDTH),
                            );
                            docs.push(self.token_boundary(
                                *inner.last().unwrap(),
                                indices[close],
                                Doc::hard_line(),
                            ));
                            docs.push(Doc::text("}"));
                        }
                        previous = Some(&self.source.tokens()[indices[close]].kind);
                        previous_end = self.source.tokens()[indices[close]].span.end;
                        position = close + 1;
                        continue;
                    }
                }
                Token::Semicolon if layout.breaks_siblings() => {
                    docs.push(Doc::hard_line());
                    previous = None;
                    previous_end = token_span.end;
                    position += 1;
                    continue;
                }
                Token::KwIn if layout == TokenLayout::Let => docs.push(Doc::hard_line()),
                _ => {}
            }
            previous = Some(token);
            previous_end = token_span.end;
            position += 1;
        }
        self.push_comments_between(&mut docs, previous_end, span.end, span);
        Doc::concat(docs)
    }

    fn print_block_inner(&self, indices: &[usize], span: &Span, layout: TokenLayout) -> Doc {
        if !layout.breaks_siblings() {
            return self.doc_token_slice(indices, span, layout);
        }
        let mut segments = Vec::new();
        let mut start = 0usize;
        let mut brace_depth = 0usize;
        for (position, index) in indices.iter().copied().enumerate() {
            match &self.source.tokens()[index].kind {
                Token::LBrace => brace_depth += 1,
                Token::RBrace => brace_depth = brace_depth.saturating_sub(1),
                Token::Semicolon if brace_depth == 0 => {
                    if start < position {
                        let slice = &indices[start..position];
                        segments.push((slice, Some(index)));
                    }
                    start = position + 1;
                }
                _ => {}
            }
        }
        if start < indices.len() {
            segments.push((&indices[start..], None));
        }
        if segments.is_empty() {
            return self.doc_token_slice(indices, span, layout);
        }
        // Each segment, the gap before its `;`, the `;`, and the gap to the
        // next segment. `last` is the last printed token: the segment's own
        // last token or its `;`.
        let mut docs = Vec::with_capacity(segments.len() * 4);
        let mut last: Option<usize> = None;
        for (slice, semi) in segments {
            if let Some(last) = last {
                docs.push(self.token_boundary(last, slice[0], Doc::hard_line()));
            }
            let segment = self.print_block_segment(slice);
            let slice_last = *slice.last().unwrap();
            match semi {
                Some(semi) => {
                    docs.push(
                        Doc::concat([
                            segment,
                            self.token_boundary(slice_last, semi, Doc::Nil),
                            Doc::text(";"),
                        ])
                        .group(),
                    );
                    last = Some(semi);
                }
                None => {
                    docs.push(segment);
                    last = Some(slice_last);
                }
            }
        }
        Doc::concat(docs)
    }

    /// Give a declaration-block field the same locally fitted return-type
    /// hierarchy as a top-level declaration signature.  This keeps the field
    /// head with `:`, then lets an over-width arrow chain break only at its
    /// top-level arrows; parenthesized inner arrows retain their own groups.
    fn print_block_segment(&self, indices: &[usize]) -> Doc {
        let mut paren_depth = 0usize;
        let mut bracket_depth = 0usize;
        let mut brace_depth = 0usize;
        let colon = indices
            .iter()
            .copied()
            .enumerate()
            .find_map(|(position, index)| {
                let token = &self.source.tokens()[index].kind;
                let top_level = paren_depth == 0 && bracket_depth == 0 && brace_depth == 0;
                let found = top_level && matches!(token, Token::Colon);
                match token {
                    Token::LParen => paren_depth += 1,
                    Token::RParen => paren_depth = paren_depth.saturating_sub(1),
                    Token::LBracket => bracket_depth += 1,
                    Token::RBracket => bracket_depth = bracket_depth.saturating_sub(1),
                    Token::LBrace => brace_depth += 1,
                    Token::RBrace => brace_depth = brace_depth.saturating_sub(1),
                    _ => {}
                }
                found.then_some(position)
            });

        let Some(colon) = colon.filter(|colon| colon + 1 < indices.len()) else {
            return self.grouped_token_slice(indices);
        };
        let boundary = self.token_boundary(indices[colon], indices[colon + 1], Doc::line());
        Doc::concat([
            self.grouped_token_slice(&indices[..=colon]),
            Doc::concat([boundary, self.print_return_type(&indices[colon + 1..])])
                .nest(INDENT_WIDTH),
        ])
        .fit_group()
    }

    fn push_comments_between(&self, docs: &mut Vec<Doc>, start: usize, end: usize, owner: &Span) {
        self.push_comments_where(docs, start, end, owner, |_| true);
    }

    /// `push_comments_between`, restricted to the attachments `keep` accepts.
    fn push_comments_where(
        &self,
        docs: &mut Vec<Doc>,
        start: usize,
        end: usize,
        owner: &Span,
        keep: impl Fn(&CommentAttachment) -> bool,
    ) {
        // Consecutive trailing comments in one gap share their code line:
        // a later one can only be `Trailing` if no newline separates it from
        // the previous token, so the earlier one ended on that same line.
        let mut after_trailing = false;
        for attachment in self
            .source
            .comment_attachments()
            .iter()
            .filter(|attachment| {
                owner.start <= attachment.comment_span.start
                    && attachment.comment_span.end <= owner.end
                    && start <= attachment.comment_span.start
                    && attachment.comment_span.end <= end
                    && keep(attachment)
            })
        {
            let text = self.source.source()
                [attachment.comment_span.start..attachment.comment_span.end]
                .trim_end_matches([' ', '\t'])
                .to_owned();
            match attachment.placement {
                CommentPlacement::Trailing => {
                    // Keep a second same-line comment on that line. Its two
                    // separating spaces must follow the first comment, not
                    // open the fresh line the first comment's hard line began.
                    if after_trailing && matches!(docs.last(), Some(Doc::HardLine)) {
                        docs.pop();
                    }
                    docs.push(Doc::text("  "));
                    docs.push(Doc::text(text));
                    docs.push(Doc::hard_line());
                    after_trailing = true;
                }
                CommentPlacement::Leading | CommentPlacement::Interstitial => {
                    after_trailing = false;
                    if !docs.last().is_some_and(|doc| matches!(doc, Doc::HardLine)) {
                        docs.push(Doc::hard_line());
                    }
                    docs.push(Doc::text(text));
                    docs.push(Doc::hard_line());
                }
            }
        }
    }

    fn token_indices(&self, span: &Span) -> Vec<usize> {
        self.source
            .tokens()
            .iter()
            .enumerate()
            .filter(|(_, token)| {
                token.span.start != token.span.end
                    && span.start <= token.span.start
                    && token.span.end <= span.end
            })
            .map(|(index, _)| index)
            .collect()
    }

    fn token_text(&self, index: usize) -> &str {
        let span = &self.source.tokens()[index].span;
        // `canonical` has different byte offsets, so obtain B2's spelling by
        // kind and otherwise replay the B1 token lexeme.
        crate::format::canonical_token_spelling(&self.source.tokens()[index].kind)
            .unwrap_or(&self.source.source()[span.start..span.end])
    }

    fn last_token_index_before(&self, wanted: Token, before: usize, span: &Span) -> Option<usize> {
        self.source
            .tokens()
            .iter()
            .enumerate()
            .rev()
            .find_map(|(index, token)| {
                (token.span.start >= span.start
                    && token.span.end <= before
                    && same_variant(&token.kind, &wanted))
                .then_some(index)
            })
    }

    fn with_comments(&self, span: &Span, doc: Doc) -> Doc {
        let comments: Vec<_> = self
            .source
            .comment_attachments()
            .iter()
            .filter(|attachment| {
                span.start <= attachment.home_span.start
                    && attachment.home_span.end <= span.end
                    && !(span.start <= attachment.comment_span.start
                        && attachment.comment_span.end <= span.end)
            })
            .collect();
        if comments.is_empty() {
            return doc;
        }
        let mut leading = Vec::new();
        let mut trailing = Vec::new();
        let mut interstitial = Vec::new();
        for attachment in comments {
            if span.start <= attachment.comment_span.start
                && attachment.comment_span.end <= span.end
            {
                continue;
            }
            let text = self.source.source()
                [attachment.comment_span.start..attachment.comment_span.end]
                .trim_end_matches([' ', '\t'])
                .to_owned();
            match attachment.placement {
                CommentPlacement::Leading => leading.push(Doc::text(text)),
                CommentPlacement::Trailing => trailing.push(Doc::text(text)),
                CommentPlacement::Interstitial => interstitial.push(Doc::text(text)),
            }
        }
        let mut parts = Vec::new();
        for comment in leading.into_iter().chain(interstitial) {
            parts.push(comment);
            parts.push(Doc::hard_line());
        }
        let mut inline = Vec::new();
        for comment in trailing {
            let rendered = render(&doc, CANONICAL_WIDTH);
            let code = rendered
                .rsplit_once('\n')
                .map_or(rendered.as_str(), |(_, line)| line);
            let fits = flat_width(&comment)
                .is_some_and(|text| display_width(code) + 2 + text <= CANONICAL_WIDTH);
            if fits {
                inline.push(comment);
            } else {
                parts.push(comment);
                parts.push(Doc::hard_line());
            }
        }
        parts.push(doc);
        for comment in inline {
            parts.push(Doc::text("  "));
            parts.push(comment);
        }
        Doc::concat(parts)
    }
}

/// Productions whose final braces belong to an expression, type, constructor,
/// or verbatim payload rather than a declaration-block sibling list.
fn decl_owns_non_block_braces(decl: &Decl) -> bool {
    match decl {
        Decl::ViewDecl { .. }
        | Decl::LetDecl { .. }
        | Decl::ProveDecl { .. }
        | Decl::TheoremDecl { .. }
        | Decl::AxiomDecl { .. }
        | Decl::AttachedProofDecl { .. }
        | Decl::DataDecl { .. }
        | Decl::TypeAlias { .. }
        | Decl::TemporalDecl { .. } => true,
        Decl::Pub(inner) => decl_owns_non_block_braces(inner),
        _ => false,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TokenLayout {
    Soft,
    Block,
    Sum,
    Let,
}

#[derive(Clone, Copy)]
enum ExprContext {
    ApplicationHead,
    ApplicationArgument,
}

fn expr_precedence(expr: &Expr) -> u8 {
    match expr {
        Expr::ELam(_, _, _) | Expr::ELet(_, _, _) | Expr::EMatch { .. } | Expr::EIf { .. } => 0,
        Expr::EPi(_, _, _, _) | Expr::ESigma(_, _, _, _) | Expr::EArrow(_, _, _) => 1,
        Expr::EAsc(_, _, _) => 2,
        Expr::EBinOp(op, _, _, _) => binop_precedence(*op),
        Expr::EApp(_, _, _) => 7,
        Expr::EBecomes(_, _, _) => 1,
        Expr::EOld(_, _) | Expr::EProj(_, _, _) | Expr::EPosProj(_, _, _) => 8,
        _ => 9,
    }
}

fn binop_precedence(op: BinOp) -> u8 {
    match op {
        BinOp::EqEq => 3,
        BinOp::Add | BinOp::WrappingAdd | BinOp::Sub => 4,
        BinOp::Mul | BinOp::Div | BinOp::Mod => 5,
    }
}

fn expr_needs_parens(expr: &Expr, context: ExprContext) -> bool {
    let precedence = expr_precedence(expr);
    match context {
        ExprContext::ApplicationHead => precedence < 7,
        // An arrow argument is a mandatory-clarity case; a nested application
        // argument also needs grouping to preserve the left-associated tree.
        ExprContext::ApplicationArgument => precedence <= 7,
    }
}

impl TokenLayout {
    fn breaks_braces(self) -> bool {
        matches!(self, TokenLayout::Block | TokenLayout::Let)
    }

    fn breaks_siblings(self) -> bool {
        matches!(self, TokenLayout::Block | TokenLayout::Let)
    }
}

fn same_variant(left: &Token, right: &Token) -> bool {
    std::mem::discriminant(left) == std::mem::discriminant(right)
}

/// Whether the last text `doc` prints is a line comment, so that whatever
/// follows must start a new line rather than become part of the comment.
fn ends_with_line_comment(doc: &Doc) -> bool {
    match doc {
        Doc::Text(text) => text.starts_with("--"),
        Doc::Concat(parts) => parts
            .iter()
            .rev()
            .find(|part| !matches!(part, Doc::Nil))
            .is_some_and(ends_with_line_comment),
        Doc::Nest(_, child) | Doc::Group(child) | Doc::FitGroup(child) => {
            ends_with_line_comment(child)
        }
        Doc::Nil | Doc::Line | Doc::HardLine => false,
    }
}

fn matching_rbrace(
    source: &dyn FormattableSource,
    indices: &[usize],
    open_position: usize,
) -> Option<usize> {
    let mut depth = 0usize;
    for (position, index) in indices.iter().copied().enumerate().skip(open_position) {
        match &source.tokens()[index].kind {
            Token::LBrace => depth += 1,
            Token::RBrace if depth == 1 => return Some(position),
            Token::RBrace => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    None
}

fn is_match_brace(
    source: &dyn FormattableSource,
    indices: &[usize],
    brace_position: usize,
) -> bool {
    let mut depth = 0usize;
    for index in indices[..brace_position].iter().copied().rev() {
        match &source.tokens()[index].kind {
            Token::RBrace => depth += 1,
            Token::LBrace if depth > 0 => depth -= 1,
            Token::KwMatch if depth == 0 => return true,
            Token::Semicolon if depth == 0 => return false,
            _ => {}
        }
    }
    false
}

fn matching_rparen(
    source: &dyn FormattableSource,
    indices: &[usize],
    open_position: usize,
) -> Option<usize> {
    let mut depth = 0usize;
    for (position, index) in indices.iter().copied().enumerate().skip(open_position) {
        match &source.tokens()[index].kind {
            Token::LParen => depth += 1,
            Token::RParen if depth == 1 => return Some(position),
            Token::RParen => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    None
}

fn token_range_for_span(
    source: &dyn FormattableSource,
    indices: &[usize],
    span: &Span,
) -> Option<(usize, usize)> {
    let start = indices.iter().position(|index| {
        let token = &source.tokens()[*index];
        span.start <= token.span.start && token.span.end <= span.end
    })?;
    let end = indices.iter().rposition(|index| {
        let token = &source.tokens()[*index];
        span.start <= token.span.start && token.span.end <= span.end
    })? + 1;
    Some((start, end))
}

fn first_top_level_paren_range(
    source: &dyn FormattableSource,
    indices: &[usize],
    from: usize,
) -> Option<(usize, usize)> {
    let mut depth = 0usize;
    for position in from..indices.len() {
        match &source.tokens()[indices[position]].kind {
            Token::LParen if depth == 0 => {
                let close = matching_rparen(source, indices, position)?;
                return Some((position, close + 1));
            }
            Token::LParen => depth += 1,
            Token::RParen => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    None
}

fn signature_clause_ranges(
    source: &dyn FormattableSource,
    indices: &[usize],
) -> Vec<(usize, usize)> {
    let mut starts = Vec::new();
    let mut paren_depth = 0usize;
    let mut bracket_depth = 0usize;
    let mut brace_depth = 0usize;
    for (position, index) in indices.iter().copied().enumerate() {
        let token = &source.tokens()[index].kind;
        if paren_depth == 0
            && bracket_depth == 0
            && brace_depth == 0
            && (matches!(
                token,
                Token::Colon | Token::KwRequires | Token::KwEnsures | Token::KwWhere
            ) || (matches!(token, Token::Ident(name) if name == "visits")
                && indices
                    .get(position + 1)
                    .is_some_and(|next| matches!(source.tokens()[*next].kind, Token::LBracket))))
        {
            starts.push(position);
        }
        match token {
            Token::LParen => paren_depth += 1,
            Token::RParen => paren_depth = paren_depth.saturating_sub(1),
            Token::LBracket => bracket_depth += 1,
            Token::RBracket => bracket_depth = bracket_depth.saturating_sub(1),
            Token::LBrace => brace_depth += 1,
            Token::RBrace => brace_depth = brace_depth.saturating_sub(1),
            _ => {}
        }
    }
    starts
        .iter()
        .enumerate()
        .map(|(position, start)| {
            let end = starts.get(position + 1).copied().unwrap_or(indices.len());
            (*start, end)
        })
        .collect()
}

fn needs_space(left: &Token, right: &Token) -> bool {
    if matches!(
        left,
        Token::LParen | Token::LBracket | Token::LBrace | Token::Dot | Token::DoubleColon
    ) || matches!(
        right,
        Token::RParen
            | Token::RBracket
            | Token::RBrace
            | Token::Comma
            | Token::Semicolon
            | Token::Dot
            | Token::DoubleColon
    ) {
        return false;
    }
    if matches!(left, Token::Lambda) || matches!(right, Token::Dot) {
        return false;
    }
    true
}

fn token_spacing(left: &Token, right: &Token) -> Doc {
    if needs_space(left, right) {
        Doc::text(" ")
    } else {
        Doc::Nil
    }
}

fn soft_break_between(left: &Token, right: &Token, layout: TokenLayout) -> bool {
    if layout != TokenLayout::Soft {
        return false;
    }
    matches!(
        right,
        Token::Arrow | Token::KwRequires | Token::KwEnsures | Token::KwWhere
    ) || (atom_can_end(left) && atom_can_start(right))
}

fn atom_can_start(token: &Token) -> bool {
    matches!(
        token,
        Token::Ident(_)
            | Token::ConId(_)
            | Token::Operator(_)
            | Token::Nat(_)
            | Token::IntLit(_)
            | Token::FloatLit(_)
            | Token::DecimalLit(_, _)
            | Token::Float32Lit(_)
            | Token::Str(_)
            | Token::LParen
            | Token::KwType
            | Token::KwMatch
            | Token::KwLet
            | Token::KwIf
            | Token::Lambda
            | Token::KwOld
    )
}

fn atom_can_end(token: &Token) -> bool {
    matches!(
        token,
        Token::Ident(_)
            | Token::ConId(_)
            | Token::Operator(_)
            | Token::Nat(_)
            | Token::IntLit(_)
            | Token::FloatLit(_)
            | Token::DecimalLit(_, _)
            | Token::Float32Lit(_)
            | Token::Str(_)
            | Token::RParen
            | Token::RBracket
            | Token::RBrace
    )
}

fn is_compound_expr(expr: &Expr) -> bool {
    match expr {
        Expr::EMatch { arms, .. } => {
            arms.len() >= 2 || arms.iter().any(|arm| is_compound_expr(&arm.body))
        }
        Expr::ELam(_, body, _) => is_compound_expr(body),
        Expr::ELet(bindings, body, _) => {
            bindings
                .iter()
                .any(|binding| is_compound_expr(&binding.value))
                || is_compound_expr(body)
        }
        Expr::EIf {
            condition,
            then_branch,
            else_branch,
            ..
        } => {
            is_compound_expr(condition)
                || is_compound_expr(then_branch)
                || is_compound_expr(else_branch)
        }
        _ => false,
    }
}

fn is_let_chain(expr: &Expr) -> bool {
    matches!(expr, Expr::ELet(bindings, body, _)
        if bindings.len() >= 2 || matches!(body.as_ref(), Expr::ELet(..)))
}

#[derive(Clone, Copy)]
enum LetTail<'a> {
    Expr(&'a Expr),
    Group(&'a [LetBinding], &'a Expr),
}

/// `commented(start, end)` reports whether a comment lies in that byte range.
/// An inner `let` is merged only when every joint the merged print re-spells
/// holds no comment: the `in let` joint before it, the `;` joint where a
/// shadowed name splits it, and the gap after its body (a closing paren).
/// Otherwise the inner `let` stays a `LetTail::Expr` and prints its own
/// `let` and `in` tokens, so no comment changes its neighbouring tokens.
fn collect_let_segment<'a>(
    bindings: &'a [LetBinding],
    body: &'a Expr,
    commented: impl Fn(usize, usize) -> bool,
) -> (Vec<&'a LetBinding>, LetTail<'a>) {
    let mut segment = Vec::new();
    let mut names = std::collections::HashSet::new();
    for binding in bindings {
        let fresh = names.insert(binding.name.as_str());
        debug_assert!(fresh);
        segment.push(binding);
    }
    let mut tail = body;
    loop {
        let Expr::ELet(next, next_body, next_span) = tail else {
            return (segment, LetTail::Expr(tail));
        };
        let previous_end = segment.last().unwrap().value.span().end;
        let split = next
            .iter()
            .position(|binding| names.contains(binding.name.as_str()));
        let split_joint_commented = split.is_some_and(|index| {
            index > 0 && commented(next[index - 1].value.span().end, next[index].span.start)
        });
        if next.is_empty()
            || commented(previous_end, next[0].span.start)
            || split_joint_commented
            || commented(next_body.span().end, next_span.end)
        {
            return (segment, LetTail::Expr(tail));
        }
        for (index, binding) in next.iter().enumerate() {
            if !names.insert(binding.name.as_str()) {
                return (segment, LetTail::Group(&next[index..], next_body));
            }
            segment.push(binding);
        }
        tail = next_body;
    }
}

/// Push the span of every `Pattern` reachable from `decl`. Each match is
/// exhaustive, so a new AST node that can hold a pattern must be walked here
/// before the crate compiles.
fn collect_decl_patterns(decl: &Decl, spans: &mut Vec<Span>) {
    match decl {
        Decl::ViewDecl {
            params,
            ret_ty,
            requires,
            ensures,
            constraints,
            body,
            ..
        } => {
            collect_binder_patterns(params, spans);
            if let Some(ty) = ret_ty {
                collect_type_patterns(ty, spans);
            }
            for expr in requires.iter().chain(ensures).chain([body]) {
                collect_expr_patterns(expr, spans);
            }
            for constraint in constraints {
                collect_type_patterns(&constraint.head_type, spans);
            }
        }
        Decl::SpaceDecl {
            cells, operations, ..
        } => {
            for cell in cells {
                collect_type_patterns(&cell.ty, spans);
                collect_expr_patterns(&cell.init, spans);
            }
            for operation in operations {
                collect_binder_patterns(&operation.params, spans);
                collect_type_patterns(&operation.ret_ty, spans);
                for expr in operation
                    .requires
                    .iter()
                    .chain(&operation.ensures)
                    .chain([&operation.body])
                {
                    collect_expr_patterns(expr, spans);
                }
            }
        }
        Decl::LetDecl { ty, val, .. } => {
            if let Some(ty) = ty {
                collect_type_patterns(ty, spans);
            }
            collect_expr_patterns(val, spans);
        }
        Decl::ProveDecl { prop, .. } => collect_expr_patterns(prop, spans),
        Decl::PropDecl {
            params,
            ret_ty,
            intros,
            ..
        } => {
            collect_binder_patterns(params, spans);
            collect_type_patterns(ret_ty, spans);
            for intro in intros {
                collect_type_patterns(&intro.ty, spans);
            }
        }
        Decl::TheoremDecl {
            params,
            theorem,
            body,
            ..
        }
        | Decl::AttachedProofDecl {
            params,
            theorem,
            body,
            ..
        } => {
            collect_binder_patterns(params, spans);
            collect_type_patterns(theorem, spans);
            collect_expr_patterns(body, spans);
        }
        Decl::AxiomDecl { theorem, .. } => collect_type_patterns(theorem, spans),
        Decl::LawDecl { fields, .. } => {
            for (_, expr) in fields {
                collect_expr_patterns(expr, spans);
            }
        }
        Decl::InstanceDecl {
            head_type,
            constraints,
            fields,
            ..
        } => {
            collect_type_patterns(head_type, spans);
            for constraint in constraints {
                collect_type_patterns(&constraint.head_type, spans);
            }
            for (_, expr) in fields {
                collect_expr_patterns(expr, spans);
            }
        }
        Decl::DataDecl { ctors, .. } => {
            for ctor in ctors {
                for ty in &ctor.args {
                    collect_type_patterns(ty, spans);
                }
            }
        }
        Decl::ExplicitDataDecl {
            params,
            family,
            ctors,
            ..
        } => {
            collect_binder_patterns(params, spans);
            collect_type_patterns(family, spans);
            for ctor in ctors {
                match ctor {
                    ExplicitDataCtor::Simple(ctor) => {
                        for ty in &ctor.args {
                            collect_type_patterns(ty, spans);
                        }
                    }
                    ExplicitDataCtor::Signature { signature, .. } => {
                        for argument in &signature.args {
                            match argument {
                                ConstructorSignatureArg::Explicit(binder)
                                | ConstructorSignatureArg::Implicit(binder) => {
                                    collect_type_patterns(&binder.ty, spans);
                                }
                                ConstructorSignatureArg::Anonymous(expr) => {
                                    collect_expr_patterns(expr, spans);
                                }
                            }
                        }
                        collect_expr_patterns(&signature.result, spans);
                    }
                }
            }
        }
        Decl::TypeAlias { ty, .. } | Decl::ForeignDecl { ty, .. } => {
            collect_type_patterns(ty, spans);
        }
        Decl::RecordDecl { fields, .. } => {
            for (_, ty) in fields {
                collect_type_patterns(ty, spans);
            }
        }
        Decl::ClassDecl {
            param_kind, fields, ..
        } => {
            if let Some(ty) = param_kind {
                collect_type_patterns(ty, spans);
            }
            for field in fields {
                collect_type_patterns(&field.ty, spans);
            }
        }
        Decl::ModuleDecl { decls, .. } => {
            for decl in decls {
                collect_decl_patterns(decl, spans);
            }
        }
        Decl::Pub(inner) => collect_decl_patterns(inner, spans),
        Decl::BoundaryDecl { .. }
        | Decl::FixityDecl { .. }
        | Decl::TemporalDecl { .. }
        | Decl::DeriveDecl { .. }
        | Decl::ImportDecl { .. }
        | Decl::ExportDecl { .. } => {}
    }
}

fn collect_binder_patterns(binders: &[crate::ast::Binder], spans: &mut Vec<Span>) {
    for binder in binders {
        collect_type_patterns(&binder.ty, spans);
    }
}

fn collect_type_patterns(ty: &Type, spans: &mut Vec<Span>) {
    match ty {
        Type::TPi(_, domain, codomain, _)
        | Type::TSigma(_, domain, codomain, _)
        | Type::TArr(domain, codomain, _)
        | Type::TEffectArr(domain, _, codomain, _)
        | Type::TApp(domain, codomain, _) => {
            collect_type_patterns(domain, spans);
            collect_type_patterns(codomain, spans);
        }
        Type::TRefine(_, base, predicate, _) => {
            collect_type_patterns(base, spans);
            collect_expr_patterns(predicate, spans);
        }
        Type::TTrunc(inner, _) => collect_type_patterns(inner, spans),
        Type::TProj(base, _, _) => collect_expr_patterns(base, spans),
        Type::TUniv(_, _) | Type::TCon(_, _) | Type::TVar(_, _) => {}
    }
}

fn collect_expr_patterns(expr: &Expr, spans: &mut Vec<Span>) {
    match expr {
        Expr::EMatch { scrut, arms, .. } => {
            collect_expr_patterns(scrut, spans);
            for arm in arms {
                collect_pattern_spans(&arm.pat, spans);
                if let Some(guard) = &arm.guard {
                    collect_expr_patterns(guard, spans);
                }
                collect_expr_patterns(&arm.body, spans);
            }
        }
        Expr::EApp(left, right, _)
        | Expr::EBecomes(left, right, _)
        | Expr::EBinOp(_, left, right, _)
        | Expr::EArrow(left, right, _) => {
            collect_expr_patterns(left, spans);
            collect_expr_patterns(right, spans);
        }
        Expr::ELam(_, inner, _)
        | Expr::EOld(inner, _)
        | Expr::EProj(inner, _, _)
        | Expr::EPosProj(inner, _, _)
        | Expr::ETrunc(inner, _) => collect_expr_patterns(inner, spans),
        Expr::ELet(bindings, body, _) => {
            for binding in bindings {
                if let Some(ty) = &binding.annotation {
                    collect_type_patterns(ty, spans);
                }
                collect_expr_patterns(&binding.value, spans);
            }
            collect_expr_patterns(body, spans);
        }
        Expr::EAsc(inner, ty, _) => {
            collect_expr_patterns(inner, spans);
            collect_type_patterns(ty, spans);
        }
        Expr::EPi(_, domain, codomain, _) | Expr::ESigma(_, domain, codomain, _) => {
            collect_type_patterns(domain, spans);
            collect_expr_patterns(codomain, spans);
        }
        Expr::EInfixSpine { operands, .. } | Expr::EPair(operands, _) => {
            for operand in operands {
                collect_expr_patterns(operand, spans);
            }
        }
        Expr::EIf {
            condition,
            then_branch,
            else_branch,
            ..
        } => {
            for branch in [condition, then_branch, else_branch] {
                collect_expr_patterns(branch, spans);
            }
        }
        Expr::ERecord { base, fields, .. } => {
            if let Some(base) = base {
                collect_expr_patterns(base, spans);
            }
            for field in fields {
                collect_expr_patterns(&field.value, spans);
            }
        }
        Expr::EVar(_, _)
        | Expr::ECon(_, _)
        | Expr::EUniv(_, _)
        | Expr::ENumLit(_, _)
        | Expr::EStr(_, _)
        | Expr::ECharLit(_, _)
        | Expr::EByteStr(_, _)
        | Expr::EAttachedProofRef { .. }
        | Expr::ERecursiveResult { .. } => {}
    }
}

fn collect_pattern_spans(pattern: &Pattern, spans: &mut Vec<Span>) {
    spans.push(pattern.span.clone());
    match &pattern.kind {
        PatKind::Ctor(_, patterns) | PatKind::Tuple(patterns) | PatKind::Or(patterns) => {
            for pattern in patterns {
                collect_pattern_spans(pattern, spans);
            }
        }
        PatKind::Record(fields) => {
            for field in fields {
                if let Some(pattern) = &field.pattern {
                    collect_pattern_spans(pattern, spans);
                }
            }
        }
        PatKind::As(inner, _) => collect_pattern_spans(inner, spans),
        PatKind::Wild | PatKind::Var(_) | PatKind::Literal(_) => {}
    }
}

fn flatten_application<'a>(expr: &'a Expr, arguments: &mut Vec<&'a Expr>) -> &'a Expr {
    if let Expr::EApp(function, argument, _) = expr {
        let head = flatten_application(function, arguments);
        arguments.push(argument);
        head
    } else {
        expr
    }
}

fn join(mut docs: Vec<Doc>, separator: Doc) -> Doc {
    if docs.is_empty() {
        return Doc::Nil;
    }
    let mut out = Vec::with_capacity(docs.len() * 2 - 1);
    out.push(docs.remove(0));
    for doc in docs {
        out.push(separator.clone());
        out.push(doc);
    }
    Doc::concat(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn group_is_binary_and_hard_lines_never_flatten() {
        let soft = Doc::concat([Doc::text("abc"), Doc::line(), Doc::text("def")]).group();
        assert_eq!(render(&soft, 7), "abc def");
        assert_eq!(render(&soft, 6), "abc\ndef");

        let hard = Doc::concat([Doc::text("a"), Doc::hard_line(), Doc::text("b")]).group();
        assert_eq!(hard.flatten(), None);
        assert_eq!(render(&hard, 80), "a\nb");

        let nested = Doc::concat([
            Doc::concat([Doc::text("abc"), Doc::line(), Doc::text("def")]).group(),
            Doc::text(";"),
        ]);
        assert_eq!(
            render(&nested, 7),
            "abc\ndef;",
            "a nested group fit includes the remaining line suffix"
        );
    }

    #[test]
    fn display_columns_are_not_utf8_bytes() {
        assert_eq!(display_width("λ → Ω"), 5);
        assert_eq!(display_width("e\u{301}"), 1);
        assert_eq!(display_width("界"), 2);
    }

    #[test]
    fn formats_blocks_with_two_space_relative_nesting() {
        let source = "module M { const a : Nat = Zero; const b : Nat = Zero; }";
        assert_eq!(
            format_ken(source).unwrap(),
            "module M {\n  const a : Nat = Zero;\n  const b : Nat = Zero;\n}\n"
        );
    }

    /// Durable invariant: distinct let scopes remain distinct on formatting.
    /// The assertions-off run distinguishes the old debug-only insertion.
    #[test]
    fn formatting_preserves_let_rebinding_scope() {
        let source = "const value : Nat = let x = Zero in let x = Suc x in x";
        let formatted = format_ken(source).expect("format nested let scopes");
        assert_eq!(
            format_ken(&formatted).unwrap_or_else(|error| {
                panic!("formatted rebinding must reparse: {error:?}\n{formatted}")
            }),
            formatted,
        );
        assert_eq!(
            formatted,
            "const value : Nat =\n  let\n    x = Zero\n  in\n    let x = Suc x in x\n"
        );
    }

    #[test]
    fn two_arm_match_is_mandatorily_broken() {
        let source = "fn choose (x : Bool) : Bool = match x { True |-> True; False |-> False }";
        assert_eq!(
            format_ken(source).unwrap(),
            "fn choose (x : Bool) : Bool =\n  match x {\n    True ↦ True;\n    False ↦ False\n  }\n"
        );
    }
}
