#![allow(non_snake_case, non_camel_case_types, non_upper_case_globals, dead_code)]

use typst_syntax:: { LinkedNode, SyntaxKind, SyntaxMode, SyntaxNode, ast, ast::AstNode };

use crate::languages::typst::regime::
{
    BuildDocHarnessCompiledSource,
    BuildDocHarnessDisplaySource,
    Doc_Harness_Chunk,
    ExtractFormattableTypstRawBlockWithContext,
    ExtractTypstFencedRawBlockEnvelopeWithContext,
    HasDocHarnessDirective,
    IsRawInTypstDocExampleArgs,
    IsTypstDocExampleCallee,
    IsVerbatimLeafOrAtom,
    ParseTypstRawBody,
    PartitionDocHarnessChunks,
    Typst_Fenced_Raw_Block,
    Typst_Raw_Parse_Mode,
};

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

    CompareSubtrees( & OrigRoot, & FormRoot, SyntaxMode::Markup, "root", false)
}

/// Verifies Gate 1 (parse validity) and Gate 2 (semantic CST equivalence) for a
/// formatted Typst raw block body against its original dedented body.
pub fn VerifyRawInnerParseAndEquivalence(OrigBody: & str, FormBody: & str, RawMode: Typst_Raw_Parse_Mode) -> Result<(), String>
{
    let FormRoot = ParseTypstRawBody(FormBody, RawMode);
    let (Errors, _) = FormRoot.errors_and_warnings();
    if FormRoot.diagnosis().errors || ! Errors.is_empty()
    {
        return Err("E_VERIFY(TYPST_RAW_G1): Formatted raw body has parse error(s)".to_string());
    }

    let OrigRoot = ParseTypstRawBody(OrigBody, RawMode);
    let Mode = match RawMode
    {
        Typst_Raw_Parse_Mode::Markup => SyntaxMode::Markup,
        Typst_Raw_Parse_Mode::Code => SyntaxMode::Code,
    };
    CompareSubtrees( & OrigRoot, & FormRoot, Mode, "raw", false)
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

fn CompareSubtrees(Orig: & SyntaxNode, Form: & SyntaxNode, Mode: SyntaxMode, Path: & str, AllowUnlabeledRaw: bool) -> Result<(), String>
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

    if Kind == SyntaxKind::Raw
    {
        return VerifyRawSubtreeEquivalence(Orig, Form, Path, AllowUnlabeledRaw);
    }

    if IsVerbatimLeafOrAtom(Kind)
    {
        let OrigText = Orig.full_text();
        let FormText = Form.full_text();
        if crate::types::NormalizeLineEndings(OrigText.as_str()) != crate::types::NormalizeLineEndings(FormText.as_str())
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
            if crate::types::NormalizeLineEndings(Orig.leaf_text().as_str()) != crate::types::NormalizeLineEndings(Form.leaf_text().as_str())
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
        let ChildAllowUnlabeledRaw = match Kind
        {
            SyntaxKind::FuncCall if OChild.kind() == SyntaxKind::Args =>
            {
                IsTypstDocExampleCallee(Orig) && IsTypstDocExampleCallee(Form)
            }
            SyntaxKind::Args if AllowUnlabeledRaw => matches!(OChild.kind(), SyntaxKind::Raw | SyntaxKind::Named),
            SyntaxKind::Named if AllowUnlabeledRaw => OChild.kind() == SyntaxKind::Raw,
            _ => false,
        };
        CompareSubtrees(OChild, FChild, * OChildMode, & ChildPath, ChildAllowUnlabeledRaw)?;
    }

    Ok(())
}

fn VerifyRawMetaMatch(OrigBlock: & Typst_Fenced_Raw_Block<'_>, FormBlock: & Typst_Fenced_Raw_Block<'_>, Path: & str) -> Result<(), String>
{
    if OrigBlock.Delim != FormBlock.Delim
    {
        return Err
        (
            format!
            (
                "E_VERIFY(TYPST_G2): Raw delimiter mismatch at {}: expected {:?}, got {:?}",
                Path, OrigBlock.Delim, FormBlock.Delim
            )
        );
    }
    if OrigBlock.Lang != FormBlock.Lang
    {
        return Err
        (
            format!
            (
                "E_VERIFY(TYPST_G2): Raw lang tag mismatch at {}: expected {:?}, got {:?}",
                Path, OrigBlock.Lang, FormBlock.Lang
            )
        );
    }
    Ok(())
}

fn VerifyRawBodyEquivalence(OrigBody: & str, FormBody: & str, Mode: Typst_Raw_Parse_Mode, SubPath: & str) -> Result<(), String>
{
    let OrigInner = ParseTypstRawBody(OrigBody, Mode);
    let FormInner = ParseTypstRawBody(FormBody, Mode);
    let InnerMode = match Mode
    {
        Typst_Raw_Parse_Mode::Markup => SyntaxMode::Markup,
        Typst_Raw_Parse_Mode::Code => SyntaxMode::Code,
    };
    CompareSubtrees( & OrigInner, & FormInner, InnerMode, SubPath, false)
}

fn VerifyDocHarnessRawBlockEquivalence(OrigEnv: & Typst_Fenced_Raw_Block<'_>, FormEnv: & Typst_Fenced_Raw_Block<'_>, Path: & str) -> Result<(), String>
{
    VerifyRawMetaMatch(OrigEnv, FormEnv, Path)?;

    let (Some(OrigChunks), Some(FormChunks)) =
    (
        PartitionDocHarnessChunks( & OrigEnv.Dedented_Body, OrigEnv.Parse_Mode),
        PartitionDocHarnessChunks( & FormEnv.Dedented_Body, FormEnv.Parse_Mode),
    )
    else
    {
        return Err
        (
            format!
            (
                "E_VERIFY(TYPST_G2): Non-partitionable doc-harness Raw block modified at {}",
                Path
            )
        );
    };

    if OrigChunks.len() != FormChunks.len()
    {
        return Err
        (
            format!
            (
                "E_VERIFY(TYPST_G2): Doc-harness chunk count mismatch at {}: expected {}, got {}",
                Path, OrigChunks.len(), FormChunks.len()
            )
        );
    }

    for (Idx, (OChunk, FChunk)) in OrigChunks.iter().zip(FormChunks.iter()).enumerate()
    {
        match (OChunk, FChunk)
        {
            (Doc_Harness_Chunk::VerbatimLine(OLine), Doc_Harness_Chunk::VerbatimLine(FLine)) =>
            {
                if OLine != FLine
                {
                    return Err
                    (
                        format!
                        (
                            "E_VERIFY(TYPST_G2): Doc-harness directive/line altered at {} chunk {}: expected {:?}, got {:?}",
                            Path, Idx, OLine, FLine
                        )
                    );
                }
            }
            (Doc_Harness_Chunk::FormatSegment(OSeg), Doc_Harness_Chunk::FormatSegment(FSeg)) =>
            {
                let SubPath = format!("{}[raw:{}:seg{}]", Path, OrigEnv.Lang, Idx);
                VerifyRawBodyEquivalence(OSeg, FSeg, OrigEnv.Parse_Mode, & SubPath)?;
            }
            (Doc_Harness_Chunk::FormatDirectiveRun(ORun), Doc_Harness_Chunk::FormatDirectiveRun(FRun)) =>
            {
                if ORun.Marker != FRun.Marker || ORun.Base_Indent != FRun.Base_Indent
                {
                    return Err
                    (
                        format!
                        (
                            "E_VERIFY(TYPST_G2): Doc-harness directive run metadata mismatch at {} chunk {}",
                            Path, Idx
                        )
                    );
                }
                let SubPath = format!("{}[raw:{}:dir{}]", Path, OrigEnv.Lang, Idx);
                VerifyRawBodyEquivalence( & ORun.Stripped_Source, & FRun.Stripped_Source, OrigEnv.Parse_Mode, & SubPath)?;
            }
            _ =>
            {
                return Err
                (
                    format!
                    (
                        "E_VERIFY(TYPST_G2): Doc-harness chunk kind mismatch at {} chunk {}",
                        Path, Idx
                    )
                );
            }
        }
    }

    let CompiledOrig = BuildDocHarnessCompiledSource( & OrigEnv.Dedented_Body);
    let CompiledForm = BuildDocHarnessCompiledSource( & FormEnv.Dedented_Body);
    VerifyRawBodyEquivalence
    (
        & CompiledOrig,
        & CompiledForm,
        OrigEnv.Parse_Mode,
        & format!("{}[raw:{}:compiled]", Path, OrigEnv.Lang),
    )?;

    let DisplayOrig = BuildDocHarnessDisplaySource( & OrigEnv.Dedented_Body);
    let DisplayForm = BuildDocHarnessDisplaySource( & FormEnv.Dedented_Body);
    VerifyRawBodyEquivalence
    (
        & DisplayOrig,
        & DisplayForm,
        OrigEnv.Parse_Mode,
        & format!("{}[raw:{}:display]", Path, OrigEnv.Lang),
    )
}

fn VerifyRawSubtreeEquivalence(Orig: & SyntaxNode, Form: & SyntaxNode, Path: & str, AllowUnlabeledRaw: bool) -> Result<(), String>
{
    if let (Some(OrigBlock), Some(FormBlock)) =
    (
        ExtractFormattableTypstRawBlockWithContext(Orig, AllowUnlabeledRaw),
        ExtractFormattableTypstRawBlockWithContext(Form, AllowUnlabeledRaw),
    )
    {
        VerifyRawMetaMatch( & OrigBlock, & FormBlock, Path)?;
        let SubPath = format!("{}[raw:{}]", Path, OrigBlock.Lang);
        return VerifyRawBodyEquivalence( & OrigBlock.Dedented_Body, & FormBlock.Dedented_Body, OrigBlock.Parse_Mode, & SubPath);
    }

    if let (Some(OrigEnv), Some(FormEnv)) =
    (
        ExtractTypstFencedRawBlockEnvelopeWithContext(Orig, AllowUnlabeledRaw),
        ExtractTypstFencedRawBlockEnvelopeWithContext(Form, AllowUnlabeledRaw),
    )
    {
        if HasDocHarnessDirective( & OrigEnv.Dedented_Body) || HasDocHarnessDirective( & FormEnv.Dedented_Body)
        {
            if crate::types::NormalizeLineEndings(Orig.full_text().as_str()) == crate::types::NormalizeLineEndings(Form.full_text().as_str())
            {
                return Ok(());
            }
            return VerifyDocHarnessRawBlockEquivalence( & OrigEnv, & FormEnv, Path);
        }
    }

    let OrigText = Orig.full_text();
    let FormText = Form.full_text();
    if crate::types::NormalizeLineEndings(OrigText.as_str()) != crate::types::NormalizeLineEndings(FormText.as_str())
    {
        return Err
        (
            format!
            (
                "E_VERIFY(TYPST_G2): Verbatim token mismatch for Raw at {}: expected {:?}, got {:?}",
                Path, TruncatePreview( & OrigText), TruncatePreview( & FormText)
            )
        );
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
    VerifyLafsComplianceInMode(Source, Typst_Raw_Parse_Mode::Markup)
}

/// Gate 4 helper for validating an isolated snippet parsed in either Markup or Code mode.
pub fn VerifyLafsComplianceInMode(Source: & str, Mode: Typst_Raw_Parse_Mode) -> Result<(), String>
{
    let Root = ParseTypstRawBody(Source, Mode);
    let Linked = LinkedNode::new( & Root);
    let LineMap = LineIndex::New(Source);
    CheckLafsNode( & Linked, Source, & LineMap, false, false, false, false)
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
    InControlHeader: bool,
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
                if IsValidOpen && IsValidClose && IsContainerDetachable(Node, Atomic, HashAtLineStart, InsideParens, InControlHeader, Source)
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
                    if IsContainerDetachable(Node, Atomic, HashAtLineStart, InsideParens, InControlHeader, Source)
                    {
                        VerifyPairGeometry(Open, Close, Node, Source, Lines)?;
                    }
                }
            }
        }
        SyntaxKind::Raw =>
        {
            let AllowUnlabeled = IsRawInTypstDocExampleArgs(Node);
            if let Some(Block) = ExtractFormattableTypstRawBlockWithContext(Node.get(), AllowUnlabeled)
            {
                let InnerRoot = ParseTypstRawBody( & Block.Dedented_Body, Block.Parse_Mode);
                let InnerLinked = LinkedNode::new( & InnerRoot);
                let InnerLines = LineIndex::New( & Block.Dedented_Body);
                CheckLafsNode( & InnerLinked, & Block.Dedented_Body, & InnerLines, false, false, false, false)?;
            }
            else if let Some(Envelope) = ExtractTypstFencedRawBlockEnvelopeWithContext(Node.get(), AllowUnlabeled)
            {
                if HasDocHarnessDirective( & Envelope.Dedented_Body)
                {
                    if let Some(Chunks) = PartitionDocHarnessChunks( & Envelope.Dedented_Body, Envelope.Parse_Mode)
                    {
                        for Chunk in Chunks
                        {
                            match Chunk
                            {
                                Doc_Harness_Chunk::FormatSegment(Segment) =>
                                {
                                    VerifyLafsComplianceInMode( & Segment, Envelope.Parse_Mode)?;
                                }
                                Doc_Harness_Chunk::FormatDirectiveRun(Run) =>
                                {
                                    VerifyLafsComplianceInMode( & Run.Stripped_Source, Envelope.Parse_Mode)?;
                                }
                                Doc_Harness_Chunk::VerbatimLine(_) => {}
                            }
                        }
                    }
                }
            }
        }
        _ => {}
    }

    // Recurse into children with exact context propagation matching `emitter.rs` and `parser.rs`.
    let Children: Vec<LinkedNode<'_>> = Node.children().collect();
    let ChildInsideParens = if Kind == SyntaxKind::CodeBlock
    {
        false
    }
    else
    {
        InsideParens || matches!
        (
            Kind,
            SyntaxKind::Parenthesized
            | SyntaxKind::Array
            | SyntaxKind::Dict
            | SyntaxKind::Args
            | SyntaxKind::Params
            | SyntaxKind::Destructuring
        )
    };

    let CanIntroduceHashTarget = matches!(Kind, SyntaxKind::Markup | SyntaxKind::Math | SyntaxKind::MathArgs);
    let PropagateAtomicThroughExpr = matches!
    (
        Kind,
        SyntaxKind::FuncCall | SyntaxKind::FieldAccess | SyntaxKind::Contextual | SyntaxKind::ShowRule | SyntaxKind::Closure
    );
    let EffectiveParentInHeader = if matches!
    (
        Kind,
        SyntaxKind::CodeBlock
        | SyntaxKind::ContentBlock
        | SyntaxKind::Parenthesized
        | SyntaxKind::Array
        | SyntaxKind::Dict
        | SyntaxKind::Args
        | SyntaxKind::Params
        | SyntaxKind::Destructuring
    )
    { false }
    else
    { InControlHeader };

    let mut NextAtomic = false;
    let mut NextHashLineStart = false;
    let mut CtrlStage = 0u8;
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

        let ChildInHeader = ControlChildInHeader(Kind, EffectiveParentInHeader, & mut CtrlStage, CKind);

        let (ChildAtomic, ChildHashLineStart, ChildParens) = if NextAtomic && ! CKind.is_trivia()
        {
            NextAtomic = false;
            (true, NextHashLineStart, false)
        }
        else if PropagateAtomicThroughExpr
        {
            (Atomic, HashAtLineStart, ChildInsideParens)
        }
        else
        {
            (false, false, ChildInsideParens)
        };

        CheckLafsNode(Child, Source, Lines, ChildAtomic, ChildHashLineStart, ChildParens, ChildInHeader)?;
    }

    Ok(())
}

fn ControlChildInHeader(ParentKind: SyntaxKind, ParentInHeader: bool, Stage: & mut u8, ChildKind: SyntaxKind) -> bool
{
    if ChildKind.is_trivia()
    {
        return false;
    }

    match ParentKind
    {
        SyntaxKind::Conditional =>
        {
            if * Stage == 0
            {
                if ChildKind == SyntaxKind::If
                { * Stage = 1; }
                false
            }
            else if * Stage == 1
            {
                * Stage = 2;
                true
            }
            else
            {
                false
            }
        }
        SyntaxKind::WhileLoop =>
        {
            if * Stage == 0
            {
                if ChildKind == SyntaxKind::While
                { * Stage = 1; }
                false
            }
            else if * Stage == 1
            {
                * Stage = 2;
                true
            }
            else
            {
                false
            }
        }
        SyntaxKind::ForLoop =>
        {
            if * Stage == 0
            {
                if ChildKind == SyntaxKind::For
                { * Stage = 1; }
                false
            }
            else if * Stage == 1
            {
                if ChildKind == SyntaxKind::In
                {
                    * Stage = 2;
                    false
                }
                else
                {
                    true
                }
            }
            else if * Stage == 2
            {
                * Stage = 3;
                true
            }
            else
            {
                false
            }
        }
        _ => ParentInHeader,
    }
}

fn IsContainerDetachable
(
    Node: & LinkedNode<'_>,
    Atomic: bool,
    HashAtLineStart: bool,
    InsideParens: bool,
    InControlHeader: bool,
    Source: & str,
)
-> bool
{
    let Some(Parent) = Node.parent()
    else
    { return true; };

    let Kind = Node.kind();
    let PK = Parent.kind();

    if InControlHeader && ! InsideParens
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

            // Check if FuncCall is at statement start, newline `let`, or `context` body.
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
        SyntaxKind::Code | SyntaxKind::Markup | SyntaxKind::Math | SyntaxKind::Contextual => true,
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
        SyntaxKind::ShowRule =>
        {
            // Transform call after `:` (`show: docs-category.with\n(\n...\n)` or `show heading: block\n(\n...\n)`).
            if let Some(ColonNode) = Grand.children().find(| C | C.kind() == SyntaxKind::Colon)
            {
                let ColonEnd = ColonNode.offset() + ColonNode.len();
                if CallNode.offset() >= ColonEnd
                {
                    return true;
                }
            }
            false
        }
        SyntaxKind::Closure =>
        {
            // Arrow closure `it => func\n(\n...\n)` permits detached call Args (`is_valid_lafs_call`).
            if Grand.children().any(| C | C.kind() == SyntaxKind::Arrow)
            {
                return true;
            }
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
