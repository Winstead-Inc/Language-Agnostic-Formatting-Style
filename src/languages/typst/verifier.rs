#![allow(non_snake_case, non_camel_case_types, non_upper_case_globals, dead_code)]

use typst_syntax:: { LinkedNode, SyntaxKind, SyntaxMode, SyntaxNode, ast, ast::AstNode };

use crate::languages::typst::regime:: { IsVerbatimLeafOrAtom };

/// Gate 1: Verify the formatted Typst text parses with zero syntax errors.
pub fn VerifyParseValidity(Formatted: & str) -> Result<(), String>
{
    let Parsed = typst_syntax::parse(Formatted);
    let (Errors, _) = Parsed.errors_and_warnings();
    if ! Errors.is_empty()
    {
        let First = & Errors[0];
        let Linked = LinkedNode::new( & Parsed);
        let FirstErrLoc = FindFirstErrorLine( & Linked, Formatted).unwrap_or_default();
        return Err(format!("E_VERIFY(TYPST_G1): Formatted output has {} typst-syntax parse error(s): {}{}", Errors.len(), First.message, FirstErrLoc));
    }
    Ok(())
}

fn FindFirstErrorLine(Node: & LinkedNode<'_>, Source: & str) -> Option<String>
{
    if Node.kind() == SyntaxKind::Error || (Node.diagnosis().errors && Node.children().count() == 0)
    {
        let Offset = Node.offset().min(Source.len());
        let LineNum = Source[..Offset].bytes().filter(| & B | B == b'\n').count() + 1;
        let LineStart = Source[..Offset].rfind('\n').map_or(0, | P | P + 1);
        let LineEnd = Source[Offset..].find('\n').map_or(Source.len(), | P | Offset + P);
        let PrevStart = if LineStart > 0 { Source[..LineStart - 1].rfind('\n').map_or(0, | P | P + 1) } else { LineStart };
        let Snippet = & Source[PrevStart..LineEnd];
        return Some(format!(" at line {} near {:?}", LineNum, TruncatePreview(Snippet)));
    }
    for Child in Node.children()
    {
        if let Some(Found) = FindFirstErrorLine( & Child, Source)
        { return Some(Found); }
    }
    None
}

/// Gate 2: Verify normalized CST/AST semantic equivalence between original and formatted Typst source.
pub fn VerifySemanticEquivalence(Original: & str, Formatted: & str) -> Result<(), String>
{
    let OrigRoot = typst_syntax::parse(Original);
    let FormRoot = typst_syntax::parse(Formatted);

    CompareSubtrees( & OrigRoot, & FormRoot, SyntaxMode::Markup, "root")
}

/// Gate 3: Verify strict byte-for-byte idempotence.
pub fn VerifyIdempotence<F>(Formatted: & str, FormatFn: F) -> Result<(), String>
where F: Fn(& str) -> Result<String, String>
{
    let Second = FormatFn(Formatted)?;
    if Second != Formatted
    {
        return Err(BuildFirstDiffMessage(Formatted, & Second));
    }
    Ok(())
}

fn BuildFirstDiffMessage(First: & str, Second: & str) -> String
{
    let Lines1: Vec<& str> = First.lines().collect();
    let Lines2: Vec<& str> = Second.lines().collect();
    for (LineIdx, (A, B)) in Lines1.iter().zip(Lines2.iter()).enumerate()
    {
        if A != B
        {
            let Start = LineIdx.saturating_sub(3);
            let End1 = (LineIdx + 3).min(Lines1.len());
            let End2 = (LineIdx + 3).min(Lines2.len());
            return format!
            (
                "E_VERIFY(TYPST_G3): Not idempotent at line {}: pass1={:?} vs pass2={:?}\n  pass1 ctx: {:?}\n  pass2 ctx: {:?}",
                LineIdx + 1, A, B, & Lines1[Start..End1], & Lines2[Start..End2]
            );
        }
    }
    format!
    (
        "E_VERIFY(TYPST_G3): Not idempotent (line/byte length mismatch: pass1={} bytes, pass2={} bytes)",
        First.len(), Second.len()
    )
}

fn CompareSubtrees(Orig: & SyntaxNode, Form: & SyntaxNode, Mode: SyntaxMode, Path: & str) -> Result<(), String>
{
    if Orig.kind() != Form.kind()
    {
        return Err
        (
            format!
            (
                "E_VERIFY(TYPST_G2): SyntaxKind mismatch at {}: expected {:?} ({:?}), got {:?} ({:?})",
                Path, Orig.kind(), TruncatePreview( & Orig.full_text()), Form.kind(), TruncatePreview( & Form.full_text())
            )
        );
    }

    let Kind = Orig.kind();

    if IsVerbatimLeafOrAtom(Kind)
    {
        let OrigText = Orig.full_text();
        let FormText = Form.full_text();
        if OrigText != FormText
        {
            return Err
            (
                format!
                (
                    "E_VERIFY(TYPST_G2): Verbatim token mismatch for {:?} at {}: expected {:?}, got {:?}",
                    Kind, Path, TruncatePreview( & OrigText), TruncatePreview( & FormText)
                )
            );
        }
        return Ok(());
    }

    // Check Equation inline vs block equivalence and edge space invariants.
    if Kind == SyntaxKind::Equation
    {
        let OrigBlock = ast::Equation::from_untyped(Orig).map(| E | E.block());
        let FormBlock = ast::Equation::from_untyped(Form).map(| E | E.block());
        if OrigBlock != FormBlock
        {
            return Err
            (
                format!
                (
                    "E_VERIFY(TYPST_G2): Inline/block math flip at {}: expected block={:?}, got block={:?}",
                    Path, OrigBlock, FormBlock
                )
            );
        }
    }

    // Check ContentBlock leading/trailing space presence invariant.
    if Kind == SyntaxKind::ContentBlock
    {
        let (OrigLead, OrigTrail) = ContentEdgeSpaceFlags(Orig);
        let (FormLead, FormTrail) = ContentEdgeSpaceFlags(Form);
        if (OrigLead, OrigTrail) != (FormLead, FormTrail)
        {
            return Err
            (
                format!
                (
                    "E_VERIFY(TYPST_G2): ContentBlock edge whitespace altered at {}: expected ({}, {}), got ({}, {})",
                    Path, OrigLead, OrigTrail, FormLead, FormTrail
                )
            );
        }
    }

    // Check operator/keyword leaf text equality for non-verbatim tokens that carry literal text (e.g. `-` vs `\u{2212}`).
    if Orig.children().len() == 0 && Form.children().len() == 0
    {
        if Kind != SyntaxKind::SpaceNoNewline && Kind != SyntaxKind::SpaceWithNewline && Kind != SyntaxKind::Parbreak
        {
            if Orig.leaf_text() != Form.leaf_text()
            {
                return Err
                (
                    format!
                    (
                        "E_VERIFY(TYPST_G2): Leaf text mismatch for {:?} at {}: expected {:?}, got {:?}",
                        Kind, Path, Orig.leaf_text(), Form.leaf_text()
                    )
                );
            }
        }
        return Ok(());
    }

    let OrigFiltered = CollectNormalizedChildren(Orig, Mode);
    let FormFiltered = CollectNormalizedChildren(Form, Mode);

    if OrigFiltered.len() != FormFiltered.len()
    {
        return Err
        (
            format!
            (
                "E_VERIFY(TYPST_G2): Child count mismatch in {:?} at {}: expected {} items, got {} items (orig={:?}, form={:?})",
                Kind, Path, OrigFiltered.len(), FormFiltered.len(),
                SummarizeNodes( & OrigFiltered), SummarizeNodes( & FormFiltered)
            )
        );
    }

    for (Idx, ((OChild, OChildMode), (FChild, _FChildMode))) in OrigFiltered.iter().zip(FormFiltered.iter()).enumerate()
    {
        let ChildPath = format!("{}/{:?}[{}]", Path, OChild.kind(), Idx);
        CompareSubtrees(OChild, FChild, * OChildMode, & ChildPath)?;
    }

    Ok(())
}

fn ContentEdgeSpaceFlags(ContentNode: & SyntaxNode) -> (bool, bool)
{
    let Some(MarkupNode) = ContentNode.children().find(| C | C.kind() == SyntaxKind::Markup)
    else
    { return (false, false); };

    let Children = MarkupNode.children().as_slice();
    let IsSpace = | N: Option<& SyntaxNode> |
    {
        matches!(N.map(| X | X.kind()), Some(SyntaxKind::SpaceNoNewline | SyntaxKind::SpaceWithNewline | SyntaxKind::Parbreak))
    };
    (IsSpace(Children.first()), IsSpace(Children.last()))
}

fn CollectNormalizedChildren<'a>(Parent: &'a SyntaxNode, ParentMode: SyntaxMode) -> Vec<(&'a SyntaxNode, SyntaxMode)>
{
    let Kind = Parent.kind();
    let RawChildren: Vec<&'a SyntaxNode> = Parent.children().collect();
    let mut Result: Vec<(&'a SyntaxNode, SyntaxMode)> = Vec::with_capacity(RawChildren.len());

    let mut CurrentMode = ChildBaseMode(Kind, ParentMode);
    let mut AfterHash = false;

    for (Idx, & Child) in RawChildren.iter().enumerate()
    {
        let CKind = Child.kind();

        let EffectiveMode = if AfterHash
        {
            AfterHash = false;
            SyntaxMode::Code
        }
        else if CKind == SyntaxKind::Hash
        {
            AfterHash = true;
            SyntaxMode::Code
        }
        else
        {
            CurrentMode
        };

        // In Code mode, drop pure whitespace trivia (SpaceNoNewline, SpaceWithNewline).
        // Inside `Code`, normalize statement-separating Semicolons while keeping every statement node and comment.
        if EffectiveMode == SyntaxMode::Code
        {
            if matches!(CKind, SyntaxKind::SpaceNoNewline | SyntaxKind::SpaceWithNewline)
            { continue; }

            if Kind == SyntaxKind::Code && CKind == SyntaxKind::Semicolon
            { continue; }

            if IsTrailingOptionalComma(Kind, & RawChildren, Idx)
            { continue; }
        }

        // In Markup or Math mode, an embedded Code expression (`#expr`) can terminate with a Semicolon sibling.
        // Keep that Semicolon if it's in Markup/Math, and compute mode for the child subtree.
        let SubtreeMode = match CKind
        {
            SyntaxKind::Markup | SyntaxKind::ContentBlock | SyntaxKind::Heading
            | SyntaxKind::ListItem | SyntaxKind::EnumItem | SyntaxKind::TermItem
            | SyntaxKind::Strong | SyntaxKind::Emph | SyntaxKind::Ref => SyntaxMode::Markup,
            SyntaxKind::Equation | SyntaxKind::Math | SyntaxKind::MathArgs
            | SyntaxKind::MathDelimited | SyntaxKind::MathCall | SyntaxKind::MathAttach
            | SyntaxKind::MathFrac | SyntaxKind::MathRoot | SyntaxKind::MathFieldAccess => SyntaxMode::Math,
            SyntaxKind::Code | SyntaxKind::CodeBlock | SyntaxKind::Parenthesized
            | SyntaxKind::Array | SyntaxKind::Dict | SyntaxKind::Args
            | SyntaxKind::Params | SyntaxKind::Destructuring | SyntaxKind::DestructAssignment
            | SyntaxKind::LetBinding | SyntaxKind::SetRule | SyntaxKind::ShowRule
            | SyntaxKind::Contextual | SyntaxKind::Conditional | SyntaxKind::WhileLoop
            | SyntaxKind::ForLoop | SyntaxKind::ModuleImport | SyntaxKind::ImportItems
            | SyntaxKind::ImportItemPath | SyntaxKind::RenamedImportItem | SyntaxKind::ModuleInclude
            | SyntaxKind::Closure | SyntaxKind::FuncCall | SyntaxKind::FieldAccess
            | SyntaxKind::Unary | SyntaxKind::Binary | SyntaxKind::Keyed
            | SyntaxKind::LoopBreak | SyntaxKind::LoopContinue | SyntaxKind::FuncReturn => SyntaxMode::Code,
            SyntaxKind::Named | SyntaxKind::Spread =>
            {
                if matches!(Kind, SyntaxKind::MathArgs)
                { SyntaxMode::Math }
                else
                { SyntaxMode::Code }
            }
            _ => EffectiveMode,
        };

        // If a semicolon follows an embedded hash expr in Markup/Math, reset mode back to parent after it.
        if CKind == SyntaxKind::Semicolon && matches!(Kind, SyntaxKind::Markup | SyntaxKind::Math | SyntaxKind::MathArgs)
        {
            CurrentMode = ChildBaseMode(Kind, ParentMode);
        }

        Result.push((Child, SubtreeMode));
    }

    Result
}

fn ChildBaseMode(ParentKind: SyntaxKind, Fallback: SyntaxMode) -> SyntaxMode
{
    match ParentKind
    {
        SyntaxKind::Markup | SyntaxKind::ContentBlock | SyntaxKind::Heading
        | SyntaxKind::ListItem | SyntaxKind::EnumItem | SyntaxKind::TermItem
        | SyntaxKind::Strong | SyntaxKind::Emph | SyntaxKind::Ref => SyntaxMode::Markup,
        SyntaxKind::Equation | SyntaxKind::Math | SyntaxKind::MathArgs
        | SyntaxKind::MathDelimited | SyntaxKind::MathCall | SyntaxKind::MathAttach
        | SyntaxKind::MathFrac | SyntaxKind::MathRoot | SyntaxKind::MathFieldAccess => SyntaxMode::Math,
        SyntaxKind::Code | SyntaxKind::CodeBlock | SyntaxKind::Parenthesized
        | SyntaxKind::Array | SyntaxKind::Dict | SyntaxKind::Args
        | SyntaxKind::Params | SyntaxKind::Destructuring | SyntaxKind::DestructAssignment
        | SyntaxKind::LetBinding | SyntaxKind::SetRule | SyntaxKind::ShowRule
        | SyntaxKind::Contextual | SyntaxKind::Conditional | SyntaxKind::WhileLoop
        | SyntaxKind::ForLoop | SyntaxKind::ModuleImport | SyntaxKind::ImportItems
        | SyntaxKind::ImportItemPath | SyntaxKind::RenamedImportItem | SyntaxKind::ModuleInclude
        | SyntaxKind::Closure | SyntaxKind::FuncCall | SyntaxKind::FieldAccess
        | SyntaxKind::Unary | SyntaxKind::Binary | SyntaxKind::Keyed => SyntaxMode::Code,
        _ => Fallback,
    }
}

fn IsTrailingOptionalComma(ParentKind: SyntaxKind, Children: & [& SyntaxNode], CommaIdx: usize) -> bool
{
    if Children[CommaIdx].kind() != SyntaxKind::Comma
    { return false; }

    let AllowsTrailing = match ParentKind
    {
        SyntaxKind::Args | SyntaxKind::Params | SyntaxKind::Dict => true,
        SyntaxKind::Array | SyntaxKind::Destructuring =>
        {
            let ItemCount = Children
                .iter()
                .filter(| C | ! C.kind().is_trivia() && ! matches!(C.kind(), SyntaxKind::LeftParen | SyntaxKind::RightParen | SyntaxKind::Comma))
                .count();
            let HasSpread = Children.iter().any(| C | C.kind() == SyntaxKind::Spread);
            let HasNamed = ParentKind == SyntaxKind::Destructuring && Children.iter().any(| C | C.kind() == SyntaxKind::Named);
            ItemCount != 1 || HasSpread || HasNamed
        }
        SyntaxKind::ImportItems =>
        {
            // Trailing comma in parenthesized `import "x": (a, b,)`
            true
        }
        _ => false,
    };

    if ! AllowsTrailing
    { return false; }

    // Check that only trivia or RightParen follow this Comma.
    for & After in & Children[CommaIdx + 1..]
    {
        if After.kind().is_trivia()
        { continue; }
        return After.kind() == SyntaxKind::RightParen;
    }
    true
}

fn SummarizeNodes(Nodes: & [(& SyntaxNode, SyntaxMode)]) -> Vec<SyntaxKind>
{
    Nodes.iter().map(| (N, _) | N.kind()).collect()
}

fn TruncatePreview(S: & str) -> String
{
    let MaxChars = 60;
    let mut Count = 0;
    let mut EndByte = S.len();
    for (Idx, _) in S.char_indices()
    {
        if Count == MaxChars
        {
            EndByte = Idx;
            break;
        }
        Count += 1;
    }
    if EndByte < S.len()
    { format!("{}...", & S[..EndByte]) }
    else
    { S.to_string() }
}

// ============================================================================
// GATE 4: LAFS STRUCTURAL COMPLIANCE VERIFIER
// ============================================================================

/// Gate 4: Verifies that multiline Code containers (`CodeBlock`, `Args`, `Params`,
/// `Array`, `Dict`, `Parenthesized`) in detachable Code contexts conform strictly
/// to LAFS geometry (zero K&R trailing opener hugs, translational parity X(open) == X(close),
/// and zero clumped closures).
pub fn VerifyLafsCompliance(Source: & str) -> Result<(), String>
{
    let Root = typst_syntax::parse(Source);
    let Linked = LinkedNode::new( & Root);
    let LineMap = LineIndex::New(Source);
    CheckLafsNode( & Linked, Source, & LineMap, false, false, false)
}

struct LineIndex
{
    LineStarts: Vec<usize>,
}

impl LineIndex
{
    fn New(Source: & str) -> Self
    {
        let mut LineStarts = vec![0];
        for (Idx, B) in Source.bytes().enumerate()
        {
            if B == b'\n'
            { LineStarts.push(Idx + 1); }
        }
        LineIndex { LineStarts }
    }

    fn LineAndCol(& self, ByteOffset: usize, Source: & str) -> (usize, usize)
    {
        let LineIdx = match self.LineStarts.binary_search( & ByteOffset)
        {
            Ok(I) => I,
            Err(I) => I.saturating_sub(1),
        };
        let LineStart = self.LineStarts[LineIdx];
        let Col = Source[LineStart..ByteOffset].chars().count();
        (LineIdx, Col)
    }

    fn LineSlice<'a>(& self, LineIdx: usize, Source: &'a str) -> &'a str
    {
        let Start = self.LineStarts[LineIdx];
        let End = if LineIdx + 1 < self.LineStarts.len()
        { self.LineStarts[LineIdx + 1].saturating_sub(1) }
        else
        { Source.len() };
        Source[Start..End].trim_end_matches('\r')
    }
}

fn CheckLafsNode
(
    Node: & LinkedNode<'_>,
    Source: & str,
    Lines: & LineIndex,
    Atomic: bool,
    HashAtLineStart: bool,
    InsideParens: bool,
)
-> Result<(), String>
{
    let Kind = Node.kind();

    match Kind
    {
        SyntaxKind::CodeBlock
        | SyntaxKind::Array
        | SyntaxKind::Dict
        | SyntaxKind::Parenthesized
        | SyntaxKind::Params
        | SyntaxKind::Destructuring =>
        {
            let Children: Vec<LinkedNode<'_>> = Node.children().collect();
            if let (Some(Open), Some(Close)) = (Children.first(), Children.last())
            {
                let IsValidOpen = matches!(Open.kind(), SyntaxKind::LeftBrace | SyntaxKind::LeftParen);
                let IsValidClose = matches!(Close.kind(), SyntaxKind::RightBrace | SyntaxKind::RightParen);
                if IsValidOpen && IsValidClose && IsContainerDetachable(Node, Atomic, HashAtLineStart, InsideParens, Source)
                {
                    VerifyPairGeometry(Open, Close, Node, Source, Lines)?;
                }
            }
        }
        SyntaxKind::Args =>
        {
            let Children: Vec<LinkedNode<'_>> = Node.children().collect();
            if let Some(Open) = Children.iter().find(| C | C.kind() == SyntaxKind::LeftParen)
            {
                if let Some(Close) = Children.iter().rev().find(| C | C.kind() == SyntaxKind::RightParen)
                {
                    if IsContainerDetachable(Node, Atomic, HashAtLineStart, InsideParens, Source)
                    {
                        VerifyPairGeometry(Open, Close, Node, Source, Lines)?;
                    }
                }
            }
        }
        _ => {}
    }

    // Recurse into children with exact context propagation.
    let Children: Vec<LinkedNode<'_>> = Node.children().collect();
    let ChildInsideParens = InsideParens || matches!
    (
        Kind,
        SyntaxKind::Parenthesized
        | SyntaxKind::Array
        | SyntaxKind::Dict
        | SyntaxKind::Args
        | SyntaxKind::Params
        | SyntaxKind::Destructuring
    );

    let CanIntroduceHashTarget = matches!(Kind, SyntaxKind::Markup | SyntaxKind::Math | SyntaxKind::MathArgs);
    let PropagateAtomicThroughExpr = matches!(Kind, SyntaxKind::FuncCall | SyntaxKind::FieldAccess);

    let mut NextAtomic = false;
    let mut NextHashLineStart = false;
    for Child in & Children
    {
        let CKind = Child.kind();
        if CKind == SyntaxKind::Hash && CanIntroduceHashTarget
        {
            let (LineIdx, _) = Lines.LineAndCol(Child.offset(), Source);
            let LineStart = Lines.LineStarts[LineIdx];
            let Prefix = & Source[LineStart..Child.offset()];
            NextAtomic = true;
            NextHashLineStart = Prefix.chars().all(| C | C == ' ' || C == '\t');
            continue;
        }

        let (ChildAtomic, ChildHashLineStart) = if NextAtomic && ! CKind.is_trivia()
        {
            NextAtomic = false;
            (true, NextHashLineStart)
        }
        else if PropagateAtomicThroughExpr
        {
            (Atomic, HashAtLineStart)
        }
        else
        {
            (false, false)
        };

        let ChildParens = if ChildAtomic || matches!(CKind, SyntaxKind::CodeBlock | SyntaxKind::Code | SyntaxKind::Markup | SyntaxKind::ContentBlock | SyntaxKind::Equation | SyntaxKind::Math)
        {
            false
        }
        else if PropagateAtomicThroughExpr
        {
            InsideParens
        }
        else
        {
            ChildInsideParens
        };

        CheckLafsNode(Child, Source, Lines, ChildAtomic, ChildHashLineStart, ChildParens)?;
    }

    Ok(())
}

fn IsInControlHeader(Node: & LinkedNode<'_>) -> bool
{
    let Some(mut Curr) = Node.parent().cloned()
    else
    { return false; };

    let mut Child = Node.clone();
    loop
    {
        match Curr.kind()
        {
            SyntaxKind::Conditional | SyntaxKind::WhileLoop | SyntaxKind::ForLoop =>
            {
                // In Control nodes, only the final block (or an `else` conditional/block) may detach at top level.
                // Conditions, `for` patterns, and `for` iterables must keep opening `(` attached.
                let ChildOffset = Child.offset();
                let IsBodyOrElse = Curr
                    .children()
                    .filter(| C | matches!(C.kind(), SyntaxKind::CodeBlock | SyntaxKind::ContentBlock | SyntaxKind::Conditional))
                    .any(| C | C.offset() == ChildOffset && ! IsBeforeInOrFirstCond( & Curr, & C));
                return ! IsBodyOrElse;
            }
            SyntaxKind::Args
            | SyntaxKind::Parenthesized
            | SyntaxKind::Array
            | SyntaxKind::Dict
            | SyntaxKind::CodeBlock
            | SyntaxKind::Code
            | SyntaxKind::Markup
            | SyntaxKind::ContentBlock
            | SyntaxKind::LetBinding => return false,
            _ =>
            {
                Child = Curr.clone();
                let Some(P) = Curr.parent().cloned()
                else
                { return false; };
                Curr = P;
            }
        }
    }
}

fn IsBeforeInOrFirstCond(Ctrl: & LinkedNode<'_>, Node: & LinkedNode<'_>) -> bool
{
    let Kind = Ctrl.kind();
    let Offset = Node.offset();
    if Kind == SyntaxKind::ForLoop
    {
        if let Some(InTok) = Ctrl.children().find(| C | C.kind() == SyntaxKind::In)
        {
            // Anything at or before `In`, OR before the first body after `In`...
            // Notice: in `for x in iter { body }`, `iter` could itself be a CodeBlock? Almost never, but safe!
            if Offset < InTok.offset()
            { return true; }
            let FirstNonTriviaAfterIn = Ctrl
                .children()
                .filter(| C | C.offset() > InTok.offset() && ! C.kind().is_trivia())
                .next();
            if FirstNonTriviaAfterIn.is_some_and(| F | F.offset() == Offset)
            { return true; }
        }
        return false;
    }

    // For Conditional and WhileLoop, the first non-trivia expr after `If`/`While` is the condition.
    let FirstKeyword = Ctrl.children().find(| C | matches!(C.kind(), SyntaxKind::If | SyntaxKind::While));
    if let Some(Kw) = FirstKeyword
    {
        let FirstExprAfterKw = Ctrl
            .children()
            .filter(| C | C.offset() > Kw.offset() && ! C.kind().is_trivia())
            .next();
        if FirstExprAfterKw.is_some_and(| F | F.offset() == Offset)
        { return true; }
    }
    false
}

fn IsContainerDetachable(Node: & LinkedNode<'_>, Atomic: bool, HashAtLineStart: bool, InsideParens: bool, Source: & str) -> bool
{
    let Some(Parent) = Node.parent()
    else
    { return true; };

    let Kind = Node.kind();
    let PK = Parent.kind();

    if ! InsideParens && IsInControlHeader(Node)
    {
        return false;
    }

    if Kind == SyntaxKind::Args
    {
        // Args inside FuncCall
        if PK == SyntaxKind::FuncCall
        {
            if Atomic && ! HashAtLineStart
            { return false; }

            // Chained call `f(a)(b)`: second `(` cannot detach onto a newline in typst-syntax.
            if let Some(Callee) = Parent.children().next()
            {
                if Callee.kind() == SyntaxKind::FuncCall
                { return false; }
            }

            // Inside parenthesized context (`nl_mode == Continue`), FuncCall `(` is detachable.
            if InsideParens
            { return true; }

            // Check if FuncCall is at statement start or direct RHS of newline `let`.
            return IsFuncCallAtStmtStart(Parent, Source);
        }
        // SetRule `set target\n(...)` is always detachable.
        return true;
    }

    // Containers directly embedded after a mid-line `#` (`Foo#{...}`, `Foo#(...)`) cannot detach across `#`.
    if Atomic && ! HashAtLineStart
    {
        return false;
    }

    // Non-`let` Binary assignment in ContextualContinue (`x = { ... }`) cannot break after `=`.
    if PK == SyntaxKind::Binary && ! InsideParens
    {
        return false;
    }

    true
}

fn IsFuncCallAtStmtStart(CallNode: & LinkedNode<'_>, Source: & str) -> bool
{
    let Some(Grand) = CallNode.parent()
    else
    { return true; };

    match Grand.kind()
    {
        SyntaxKind::Code | SyntaxKind::Markup | SyntaxKind::Math => true,
        SyntaxKind::LetBinding =>
        {
            // Detached only if `=` had a newline before RHS (`rhs_on_newline`).
            if let Some(EqNode) = Grand.children().find(| C | C.kind() == SyntaxKind::Eq)
            {
                let EqEnd = EqNode.offset() + EqNode.len();
                let CallStart = CallNode.offset();
                if CallStart > EqEnd && Source[EqEnd..CallStart].contains('\n')
                {
                    return true;
                }
            }
            false
        }
        SyntaxKind::Closure =>
        {
            // Function `let f(...) =\nfunc(...)` is a Closure inside LetBinding.
            if let Some(GreatGrand) = Grand.parent()
            {
                if GreatGrand.kind() == SyntaxKind::LetBinding
                {
                    if let Some(EqNode) = Grand.children().find(| C | C.kind() == SyntaxKind::Eq)
                    {
                        let EqEnd = EqNode.offset() + EqNode.len();
                        let CallStart = CallNode.offset();
                        if CallStart > EqEnd && Source[EqEnd..CallStart].contains('\n')
                        {
                            return true;
                        }
                    }
                }
            }
            false
        }
        _ => false,
    }
}

fn VerifyPairGeometry
(
    Open: & LinkedNode<'_>,
    Close: & LinkedNode<'_>,
    Container: & LinkedNode<'_>,
    Source: & str,
    Lines: & LineIndex,
)
-> Result<(), String>
{
    let (OpenLine, OpenCol) = Lines.LineAndCol(Open.offset(), Source);
    let (CloseLine, CloseCol) = Lines.LineAndCol(Close.offset(), Source);

    if OpenLine == CloseLine
    {
        return Ok(());
    }

    // 1. Zero K&R trailing opener hug: nothing may precede the opening delimiter run on OpenLine
    // except leading whitespace, optional `#` (for `#{` / `#(`), and fused opening delimiters `{`, `(`, `[`.
    let OpenLineStr = Lines.LineSlice(OpenLine, Source);
    let BeforeOpen = & Source[Lines.LineStarts[OpenLine]..Open.offset()];
    let FusedOpenPrefix = BeforeOpen.trim_start_matches(| C: char | C == ' ' || C == '\t');
    let ValidFusedOpenPrefix = FusedOpenPrefix
        .strip_prefix('#')
        .unwrap_or(FusedOpenPrefix)
        .chars()
        .all(| C | matches!(C, '{' | '(' | '['));

    if ! ValidFusedOpenPrefix
    {
        return Err
        (
            format!
            (
                "E_VERIFY(TYPST_G4): K&R trailing opener hug on {:?} at line {}: {:?}",
                Container.kind(), OpenLine + 1, OpenLineStr
            )
        );
    }

    // 2. Compute leftmost column of the opening threshold (including leading `#` when `#{` or `#(`).
    let AfterIndent = BeforeOpen.trim_start_matches(| C: char | C == ' ' || C == '\t');
    let OpenRunOffset = Lines.LineStarts[OpenLine] + (BeforeOpen.len() - AfterIndent.len());
    let (_, OpenRunCol) = Lines.LineAndCol(OpenRunOffset, Source);

    // 3. Before Close on CloseLine: only leading indent and fused closing delimiters `}`, `)`, `]`
    let BeforeClose = & Source[Lines.LineStarts[CloseLine]..Close.offset()];
    let FusedClosePrefix = BeforeClose.trim_start_matches(| C: char | C == ' ' || C == '\t');
    let ValidFusedClosePrefix = FusedClosePrefix.chars().all(| C | matches!(C, '}' | ')' | ']'));
    if ! ValidFusedClosePrefix
    {
        return Err
        (
            format!
            (
                "E_VERIFY(TYPST_G4): Closer for {:?} does not sit on its own aligned line at line {}: {:?}",
                Container.kind(), CloseLine + 1, Lines.LineSlice(CloseLine, Source)
            )
        );
    }

    let AfterCloseIndent = BeforeClose.trim_start_matches(| C: char | C == ' ' || C == '\t');
    let CloseRunOffset = Lines.LineStarts[CloseLine] + (BeforeClose.len() - AfterCloseIndent.len());
    let (_, CloseRunCol) = Lines.LineAndCol(CloseRunOffset, Source);

    if OpenRunCol != CloseRunCol
    {
        return Err
        (
            format!
            (
                "E_VERIFY(TYPST_G4): Translational symmetry violated for {:?}: opener col {} (line {}) != closer col {} (line {})",
                Container.kind(), OpenRunCol, OpenLine + 1, CloseRunCol, CloseLine + 1
            )
        );
    }

    // 4. Verify opener run mirrors closer run on OpenLine vs CloseLine (no clumped ungrouped closures!)
    let OpenRunStartByte = OpenRunOffset + if AfterIndent.starts_with('#') { 1 } else { 0 };
    let OpenLineRest = & Source[OpenRunStartByte..(Lines.LineStarts[OpenLine] + OpenLineStr.len()).min(Source.len())];
    let OpenRunStr: String = OpenLineRest
        .chars()
        .take_while(| C | matches!(C, '{' | '(' | '['))
        .collect();
    let CloseLineStr = Lines.LineSlice(CloseLine, Source);
    let CloseRunStartByte = Lines.LineStarts[CloseLine] + (BeforeClose.len() - AfterCloseIndent.len());
    let CloseLineRest = & Source[CloseRunStartByte..(Lines.LineStarts[CloseLine] + CloseLineStr.len()).min(Source.len())];
    let CloseRunStr: String = CloseLineRest
        .chars()
        .take_while(| C | matches!(C, '}' | ')' | ']'))
        .collect();

    let ExpectedCloseRun: String = OpenRunStr
        .chars()
        .rev()
        .map(| C | match C { '{' => '}', '(' => ')', '[' => ']', Other => Other })
        .collect();

    // Note: if CloseLine also has an inline trailing ContentBlock `[...]` (like `)[hi]`),
    // `CloseRunStr` stops at `)` because `[` is an opener, not a closer!
    // What if a grouped inner container is a ContentBlock `[` that wasn't fused? Then `ExpectedCloseRun` matches `CloseRunStr` cleanly!
    if ExpectedCloseRun != CloseRunStr
    {
        return Err
        (
            format!
            (
                "E_VERIFY(TYPST_G4): Clumped or asymmetric delimiter run on {:?} (open run {:?} at line {}, close run {:?} at line {}): {:?}",
                Container.kind(), OpenRunStr, OpenLine + 1, CloseRunStr, CloseLine + 1, CloseLineStr
            )
        );
    }

    let _ = (OpenCol, CloseCol);
    Ok(())
}
