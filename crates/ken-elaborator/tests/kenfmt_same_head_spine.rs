//! LANG-KENFMT-SAME-HEAD-SPINE-LAYOUT: a right-nested chain of applications
//! under one `conid` head with one argument count (`Suc`, `Cons Word32`,
//! `VCons T`, `J`) that does not fit flat lays its frames at one spine
//! column, in term and type position alike. Frames with no argument but the
//! next frame pack fill-style; frames with arguments of their own take a
//! line each. Chains under a term-name head, and mixed-head chains, keep the
//! per-level layout. The width rows, which run the formatter corpus's own
//! width check, are in `r_layer_tests::kenfmt_same_head_spine`.

use ken_elaborator::layout::format_ken;

fn suc_chain(depth: usize) -> String {
    format!("{}Zero{}", "(Suc ".repeat(depth), ")".repeat(depth))
}

fn formatted(source: &str) -> String {
    let output = format_ken(source).expect("fixture must format");
    assert_eq!(format_ken(&output).unwrap(), output, "not a fixed point");
    output
}

/// A line that ends in a frame head `(X` after other text, while the next
/// line is indented further: the head was left behind by its arguments.
fn dangling_frame_heads(output: &str) -> Vec<String> {
    let lines: Vec<&str> = output.lines().collect();
    let indent = |line: &str| line.len() - line.trim_start().len();
    lines
        .windows(2)
        .filter(|pair| {
            let (line, next) = (pair[0].trim_end(), pair[1]);
            let Some(open) = line.rfind('(') else {
                return false;
            };
            let head = &line[open + 1..];
            head.chars().next().is_some_and(char::is_uppercase)
                && head.chars().all(|ch| ch.is_alphanumeric() || ch == '_')
                && line.trim_start() != &line[open..]
                && indent(next) > indent(line)
        })
        .map(|pair| pair[0].to_string())
        .collect()
}

/// Promise class: normative compatibility vector. The bytes are the ruled
/// `sha256_length` rendering (Architect evt_3yrrhhxdf67pg Q2): a
/// type-position `Suc` spine at column 8, 17 frames, then 15, then the leaf
/// and closing run on their own line, which on the last frame line would
/// make it 119 columns. MEASURED: these bytes. CLAIMED: argument-free frames
/// pack greedily at the column of the outermost `(`. THE GAP: one depth.
#[test]
fn signature_type_suc_spine_is_the_ruled_greedy_fill() {
    let source = format!(
        "pub theorem sha256_length (xs : List Octet) : Equal Nat (length Octet (sha256 xs)) {} =\n  Refl\n",
        suc_chain(32)
    );
    let expected = concat!(
        "pub theorem sha256_length\n",
        "      (xs : List Octet)\n",
        "    : Equal Nat\n",
        "        (length Octet (sha256 xs))\n",
        "        (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc\n",
        "        (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc\n",
        "        Zero)))))))))))))))))))))))))))))))) =\n",
        "  Refl\n",
    );
    assert_eq!(formatted(&source), expected);
}

/// Promise class: normative compatibility vector. A frame whose own
/// arguments do not fit breaks them at the spine column plus
/// `INDENT_WIDTH`, and the next frame and the leaf each resume at the spine
/// column (the SHA-256 round-constant table shape). MEASURED: these bytes.
/// CLAIMED: the ruled element-frame layout. THE GAP: two frames.
#[test]
fn element_frames_break_their_arguments_one_indent_past_the_spine() {
    let word = |value: u32| {
        let bools: Vec<&str> = (0..32)
            .rev()
            .map(|bit| {
                if value >> bit & 1 == 1 {
                    "True"
                } else {
                    "False"
                }
            })
            .collect();
        (format!("(MkWord32 {})", bools.join(" ")), bools)
    };
    let (first, first_bools) = word(0x428a_2f98);
    let (second, second_bools) = word(0x7137_4491);
    let source = format!(
        "const table : List Word32 =\n  Cons Word32 {first} (Cons Word32 {second} (Nil Word32))\n"
    );
    let block = |bools: &[&str]| {
        let lines: Vec<String> = bools.iter().map(|bool| format!("      {bool}")).collect();
        lines.join("\n")
    };
    let expected = format!(
        "const table : List Word32 =\n  Cons\n    Word32\n    (MkWord32\n{})\n  (Cons\n    Word32\n    (MkWord32\n{})\n  (Nil Word32))\n",
        block(&first_bools),
        block(&second_bools),
    );
    assert_eq!(formatted(&source), expected);
}

/// Promise class: durable invariant (F6). MEASURED: the same non-fitting
/// `Suc` chain, starting at column 8 once in a signature type (token
/// printer) and once in a term (AST printer), renders to the same bytes up
/// to the end of its closing run. CLAIMED: the two membership tests and the
/// shared builder agree. THE GAP: one argument-free chain shape.
#[test]
fn suc_spine_formats_identically_in_term_and_type_position() {
    let chain = suc_chain(40);
    let in_type = formatted(&format!(
        "theorem t (xs : List Octet) : Equal Nat (length Octet (sha256 xs)) {chain} =\n  Refl\n"
    ));
    let in_term = formatted(&format!(
        "const t : Nat =\n  first (second (Equal Nat (length Octet (sha256 xs)) {chain}))\n"
    ));
    let spine = |output: &str| {
        let start = output.find("(Suc").expect("the chain is printed");
        let line_start = output[..start].rfind('\n').map_or(0, |index| index + 1);
        let end = output.find("Zero").expect("the leaf is printed") + "Zero".len() + 40;
        output[line_start..end].to_string()
    };
    assert!(
        spine(&in_type).starts_with("        (Suc (Suc"),
        "{in_type}"
    );
    assert_eq!(
        spine(&in_type),
        spine(&in_term),
        "type:\n{in_type}\nterm:\n{in_term}"
    );
}

/// Promise class: durable invariant (F5). MEASURED: a non-fitting chain
/// whose heads differ (`f`, `g`, `h`) keeps the per-level layout, byte for
/// byte as at base 5989067e5. CLAIMED: only same-head chains change. THE
/// GAP: one mixed-head shape.
#[test]
fn mixed_head_chain_keeps_the_per_level_layout() {
    let source = "const n : Nat =\n  f xxxxxxxxxxxxxxxxxxxxxxxxxxxxxx (g yyyyyyyyyyyyyyyyyyyyyyyyyyyyyy (h zzzzzzzzzzzzzzzzzzzzzzzzzzzzzz wwwwwwwwwwwwwwwwwwww))\n";
    let expected = concat!(
        "const n : Nat =\n",
        "  f\n",
        "    xxxxxxxxxxxxxxxxxxxxxxxxxxxxxx\n",
        "    (g yyyyyyyyyyyyyyyyyyyyyyyyyyyyyy (h zzzzzzzzzzzzzzzzzzzzzzzzzzzzzz wwwwwwwwwwwwwwwwwwww))\n",
    );
    assert_eq!(formatted(source), expected);
}

/// Promise class: durable invariant (F7). MEASURED: a non-fitting
/// right-nested chain under one term-name head (the `nc9_and` shape) keeps
/// the per-level layout, byte for byte as at base 5989067e5. CLAIMED:
/// membership needs a `conid` head, so nested evaluation keeps its
/// indentation. THE GAP: one `ident` head.
#[test]
fn ident_headed_same_head_chain_keeps_the_per_level_layout() {
    let source = "const n : Bool =\n  both alpha_alpha_alpha_alpha (both beta_beta_beta_beta_beta (both gamma_gamma_gamma_gamma (both delta_delta_delta_delta epsilon_epsilon)))\n";
    let expected = concat!(
        "const n : Bool =\n",
        "  both\n",
        "    alpha_alpha_alpha_alpha\n",
        "    (both\n",
        "      beta_beta_beta_beta_beta\n",
        "      (both gamma_gamma_gamma_gamma (both delta_delta_delta_delta epsilon_epsilon)))\n",
    );
    assert_eq!(formatted(source), expected);
}

/// Promise class: normative compatibility vector (F8). MEASURED: a
/// non-fitting four-element `VCons` chain renders one frame per line at the
/// spine column, and no frame head ends a line whose arguments fall below
/// it. CLAIMED: frames with arguments of their own are elements, one per
/// line (Architect evt_1fxmae68w2c6c). THE GAP: one element type.
#[test]
fn element_spine_renders_one_frame_per_line() {
    let source = "const address4 : SocketAddress =\n  socket_ipv4 (VCons UInt8 (Suc (Suc (Suc Zero))) (127 : UInt8) (VCons UInt8 (Suc (Suc Zero)) (0 : UInt8) (VCons UInt8 (Suc Zero) (0 : UInt8) (VCons UInt8 Zero (1 : UInt8) (VNil UInt8))))) (0 : UInt16)\n";
    let expected = concat!(
        "const address4 : SocketAddress =\n",
        "  socket_ipv4\n",
        "    (VCons UInt8 (Suc (Suc (Suc Zero))) (127 : UInt8)\n",
        "    (VCons UInt8 (Suc (Suc Zero)) (0 : UInt8)\n",
        "    (VCons UInt8 (Suc Zero) (0 : UInt8)\n",
        "    (VCons UInt8 Zero (1 : UInt8)\n",
        "    (VNil UInt8)))))\n",
        "    (0 : UInt16)\n",
    );
    let output = formatted(source);
    assert_eq!(
        dangling_frame_heads(&output),
        Vec::<String>::new(),
        "{output}"
    );
    assert_eq!(output, expected);
}

/// Promise class: normative compatibility vector (F9). MEASURED: a
/// non-fitting chain of `J` applications, each the last argument of the one
/// before (the `Arguments.ken.md` transport shape), lays its second frame
/// and its leaf at the spine column, where the per-level layout indents
/// them. CLAIMED: membership is lexical (`J` is a `conid`), with no
/// spelling exception (Architect evt_1fxmae68w2c6c). THE GAP: one
/// two-frame chain.
#[test]
fn j_chain_is_a_spine_by_lexical_membership() {
    let source = "theorem t (h : Equal Bool (leq_nat end (bytes_nat_length argument)) False) : Equal (Option ArgLocation) (slice start end) (None ArgLocation) =\n  J (λbounded _. Equal (Option ArgLocation) (match bounded { False ↦ None ArgLocation; True ↦ Some ArgLocation loc }) (None ArgLocation)) Proved (J (λright _. Equal Bool right (leq_nat end (bytes_nat_length argument))) Refl hout_of_bounds)\n";
    let expected = concat!(
        "theorem t\n",
        "      (h : Equal Bool (leq_nat end (bytes_nat_length argument)) False)\n",
        "    : Equal (Option ArgLocation) (slice start end) (None ArgLocation) =\n",
        "  J\n",
        "    (λbounded _.\n",
        "      Equal\n",
        "        (Option ArgLocation)\n",
        "        (match bounded {\n",
        "          False ↦ None ArgLocation;\n",
        "          True ↦ Some ArgLocation loc\n",
        "        })\n",
        "        (None ArgLocation))\n",
        "    Proved\n",
        "  (J (λright _. Equal Bool right (leq_nat end (bytes_nat_length argument))) Refl\n",
        "  hout_of_bounds)\n",
    );
    let output = formatted(source);
    assert_eq!(
        dangling_frame_heads(&output),
        Vec::<String>::new(),
        "{output}"
    );
    assert_eq!(output, expected);
}

/// Promise class: durable invariant. MEASURED: a constructor chain that
/// fits prints flat, as before. CLAIMED: only chains that do not fit
/// change. THE GAP: one fitting chain.
#[test]
fn fitting_same_head_spine_prints_flat() {
    let source = "const three : Nat = Suc (Suc (Suc Zero))\n";
    assert_eq!(formatted(source), source);
}
