#![allow(non_snake_case, non_camel_case_types, non_upper_case_globals, dead_code)]

use typst_syntax:: { SyntaxKind, SyntaxMode, SyntaxNode };

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Typst_Formatting_Regime
{
    CodeMode,
    MarkupMode,
    MathMode,
    VerbatimAtomic,
}

/// Exhaustively classifies every single `SyntaxKind` variant from `typst-syntax`
/// into one of the four formatting regimes given the active `SyntaxMode`.
/// Zero `_ =>` catch-all wildcards are permitted.
pub fn ClassifySyntaxKind(Kind: SyntaxKind, Mode: SyntaxMode) -> Typst_Formatting_Regime
{
    match Kind
    {
        // Sentinels & Diagnostics
        SyntaxKind::End => Typst_Formatting_Regime::VerbatimAtomic,
        SyntaxKind::Error => Typst_Formatting_Regime::VerbatimAtomic,

        // Trivia & Comments
        SyntaxKind::Shebang => Typst_Formatting_Regime::VerbatimAtomic,
        SyntaxKind::LineComment => Typst_Formatting_Regime::VerbatimAtomic,
        SyntaxKind::BlockComment => Typst_Formatting_Regime::VerbatimAtomic,
        SyntaxKind::SpaceNoNewline => match Mode
        {
            SyntaxMode::Code => Typst_Formatting_Regime::CodeMode,
            SyntaxMode::Markup => Typst_Formatting_Regime::MarkupMode,
            SyntaxMode::Math => Typst_Formatting_Regime::MathMode,
        },
        SyntaxKind::SpaceWithNewline => match Mode
        {
            SyntaxMode::Code => Typst_Formatting_Regime::CodeMode,
            SyntaxMode::Markup => Typst_Formatting_Regime::MarkupMode,
            SyntaxMode::Math => Typst_Formatting_Regime::MathMode,
        },
        SyntaxKind::Parbreak => Typst_Formatting_Regime::MarkupMode,

        // Markup & Content Nodes / Verbatim Leaves
        SyntaxKind::Markup => Typst_Formatting_Regime::MarkupMode,
        SyntaxKind::Text => Typst_Formatting_Regime::VerbatimAtomic,
        SyntaxKind::Linebreak => match Mode
        {
            SyntaxMode::Math => Typst_Formatting_Regime::MathMode,
            SyntaxMode::Markup | SyntaxMode::Code => Typst_Formatting_Regime::MarkupMode,
        },
        SyntaxKind::Escape => Typst_Formatting_Regime::VerbatimAtomic,
        SyntaxKind::Shorthand => Typst_Formatting_Regime::VerbatimAtomic,
        SyntaxKind::SmartQuote => Typst_Formatting_Regime::VerbatimAtomic,
        SyntaxKind::Strong => Typst_Formatting_Regime::MarkupMode,
        SyntaxKind::Emph => Typst_Formatting_Regime::MarkupMode,
        SyntaxKind::Raw => Typst_Formatting_Regime::VerbatimAtomic,
        SyntaxKind::RawLang => Typst_Formatting_Regime::VerbatimAtomic,
        SyntaxKind::RawDelim => Typst_Formatting_Regime::VerbatimAtomic,
        SyntaxKind::RawTrimmed => Typst_Formatting_Regime::VerbatimAtomic,
        SyntaxKind::Link => Typst_Formatting_Regime::VerbatimAtomic,
        SyntaxKind::Label => Typst_Formatting_Regime::VerbatimAtomic,
        SyntaxKind::Ref => Typst_Formatting_Regime::MarkupMode,
        SyntaxKind::RefMarker => Typst_Formatting_Regime::VerbatimAtomic,
        SyntaxKind::Heading => Typst_Formatting_Regime::MarkupMode,
        SyntaxKind::HeadingMarker => Typst_Formatting_Regime::VerbatimAtomic,
        SyntaxKind::ListItem => Typst_Formatting_Regime::MarkupMode,
        SyntaxKind::ListMarker => Typst_Formatting_Regime::VerbatimAtomic,
        SyntaxKind::EnumItem => Typst_Formatting_Regime::MarkupMode,
        SyntaxKind::EnumMarker => Typst_Formatting_Regime::VerbatimAtomic,
        SyntaxKind::TermItem => Typst_Formatting_Regime::MarkupMode,
        SyntaxKind::TermMarker => Typst_Formatting_Regime::VerbatimAtomic,

        // Math Nodes & Leaves
        SyntaxKind::Equation => Typst_Formatting_Regime::MathMode,
        SyntaxKind::Math => Typst_Formatting_Regime::MathMode,
        SyntaxKind::MathLetter => Typst_Formatting_Regime::VerbatimAtomic,
        SyntaxKind::MathSymbol => Typst_Formatting_Regime::VerbatimAtomic,
        SyntaxKind::MathNumber => Typst_Formatting_Regime::VerbatimAtomic,
        SyntaxKind::MathIdent => Typst_Formatting_Regime::VerbatimAtomic,
        SyntaxKind::MathFieldAccess => Typst_Formatting_Regime::MathMode,
        SyntaxKind::MathShorthand => Typst_Formatting_Regime::VerbatimAtomic,
        SyntaxKind::MathAlignPoint => Typst_Formatting_Regime::VerbatimAtomic,
        SyntaxKind::MathCall => Typst_Formatting_Regime::MathMode,
        SyntaxKind::MathArgs => Typst_Formatting_Regime::MathMode,
        SyntaxKind::MathOpening => Typst_Formatting_Regime::MathMode,
        SyntaxKind::MathClosing => Typst_Formatting_Regime::MathMode,
        SyntaxKind::MathDelimited => Typst_Formatting_Regime::MathMode,
        SyntaxKind::MathAttach => Typst_Formatting_Regime::MathMode,
        SyntaxKind::MathPrimes => Typst_Formatting_Regime::VerbatimAtomic,
        SyntaxKind::MathFrac => Typst_Formatting_Regime::MathMode,
        SyntaxKind::MathRoot => Typst_Formatting_Regime::MathMode,

        // Punctuation, Delimiters & Operators
        SyntaxKind::Hash => Typst_Formatting_Regime::CodeMode,
        SyntaxKind::LeftBrace => Typst_Formatting_Regime::CodeMode,
        SyntaxKind::RightBrace => Typst_Formatting_Regime::CodeMode,
        SyntaxKind::LeftBracket => match Mode
        {
            SyntaxMode::Code => Typst_Formatting_Regime::CodeMode,
            SyntaxMode::Markup | SyntaxMode::Math => Typst_Formatting_Regime::MarkupMode,
        },
        SyntaxKind::RightBracket => match Mode
        {
            SyntaxMode::Code => Typst_Formatting_Regime::CodeMode,
            SyntaxMode::Markup | SyntaxMode::Math => Typst_Formatting_Regime::MarkupMode,
        },
        SyntaxKind::LeftParen => match Mode
        {
            SyntaxMode::Math => Typst_Formatting_Regime::MathMode,
            SyntaxMode::Code | SyntaxMode::Markup => Typst_Formatting_Regime::CodeMode,
        },
        SyntaxKind::RightParen => match Mode
        {
            SyntaxMode::Math => Typst_Formatting_Regime::MathMode,
            SyntaxMode::Code | SyntaxMode::Markup => Typst_Formatting_Regime::CodeMode,
        },
        SyntaxKind::Comma => match Mode
        {
            SyntaxMode::Math => Typst_Formatting_Regime::MathMode,
            SyntaxMode::Code | SyntaxMode::Markup => Typst_Formatting_Regime::CodeMode,
        },
        SyntaxKind::Semicolon => match Mode
        {
            SyntaxMode::Math => Typst_Formatting_Regime::MathMode,
            SyntaxMode::Code | SyntaxMode::Markup => Typst_Formatting_Regime::CodeMode,
        },
        SyntaxKind::Colon => match Mode
        {
            SyntaxMode::Markup => Typst_Formatting_Regime::MarkupMode,
            SyntaxMode::Math => Typst_Formatting_Regime::MathMode,
            SyntaxMode::Code => Typst_Formatting_Regime::CodeMode,
        },
        SyntaxKind::Star => match Mode
        {
            SyntaxMode::Markup => Typst_Formatting_Regime::MarkupMode,
            SyntaxMode::Code | SyntaxMode::Math => Typst_Formatting_Regime::CodeMode,
        },
        SyntaxKind::Underscore => match Mode
        {
            SyntaxMode::Markup => Typst_Formatting_Regime::MarkupMode,
            SyntaxMode::Math => Typst_Formatting_Regime::MathMode,
            SyntaxMode::Code => Typst_Formatting_Regime::CodeMode,
        },
        SyntaxKind::Dollar => Typst_Formatting_Regime::MathMode,
        SyntaxKind::Plus => Typst_Formatting_Regime::CodeMode,
        SyntaxKind::Minus => Typst_Formatting_Regime::CodeMode,
        SyntaxKind::Slash => match Mode
        {
            SyntaxMode::Math => Typst_Formatting_Regime::MathMode,
            SyntaxMode::Code | SyntaxMode::Markup => Typst_Formatting_Regime::CodeMode,
        },
        SyntaxKind::Hat => Typst_Formatting_Regime::MathMode,
        SyntaxKind::Dot => match Mode
        {
            SyntaxMode::Math => Typst_Formatting_Regime::MathMode,
            SyntaxMode::Code | SyntaxMode::Markup => Typst_Formatting_Regime::CodeMode,
        },
        SyntaxKind::Eq => Typst_Formatting_Regime::CodeMode,
        SyntaxKind::EqEq => Typst_Formatting_Regime::CodeMode,
        SyntaxKind::ExclEq => Typst_Formatting_Regime::CodeMode,
        SyntaxKind::Lt => Typst_Formatting_Regime::CodeMode,
        SyntaxKind::LtEq => Typst_Formatting_Regime::CodeMode,
        SyntaxKind::Gt => Typst_Formatting_Regime::CodeMode,
        SyntaxKind::GtEq => Typst_Formatting_Regime::CodeMode,
        SyntaxKind::PlusEq => Typst_Formatting_Regime::CodeMode,
        SyntaxKind::HyphEq => Typst_Formatting_Regime::CodeMode,
        SyntaxKind::StarEq => Typst_Formatting_Regime::CodeMode,
        SyntaxKind::SlashEq => Typst_Formatting_Regime::CodeMode,
        SyntaxKind::Dots => match Mode
        {
            SyntaxMode::Math => Typst_Formatting_Regime::MathMode,
            SyntaxMode::Code | SyntaxMode::Markup => Typst_Formatting_Regime::CodeMode,
        },
        SyntaxKind::Arrow => Typst_Formatting_Regime::CodeMode,
        SyntaxKind::Root => Typst_Formatting_Regime::MathMode,
        SyntaxKind::Bang => Typst_Formatting_Regime::MathMode,

        // Code Keywords
        SyntaxKind::Not => Typst_Formatting_Regime::CodeMode,
        SyntaxKind::And => Typst_Formatting_Regime::CodeMode,
        SyntaxKind::Or => Typst_Formatting_Regime::CodeMode,
        SyntaxKind::None => Typst_Formatting_Regime::CodeMode,
        SyntaxKind::Auto => Typst_Formatting_Regime::CodeMode,
        SyntaxKind::Let => Typst_Formatting_Regime::CodeMode,
        SyntaxKind::Set => Typst_Formatting_Regime::CodeMode,
        SyntaxKind::Show => Typst_Formatting_Regime::CodeMode,
        SyntaxKind::Context => Typst_Formatting_Regime::CodeMode,
        SyntaxKind::If => Typst_Formatting_Regime::CodeMode,
        SyntaxKind::Else => Typst_Formatting_Regime::CodeMode,
        SyntaxKind::For => Typst_Formatting_Regime::CodeMode,
        SyntaxKind::In => Typst_Formatting_Regime::CodeMode,
        SyntaxKind::While => Typst_Formatting_Regime::CodeMode,
        SyntaxKind::Break => Typst_Formatting_Regime::CodeMode,
        SyntaxKind::Continue => Typst_Formatting_Regime::CodeMode,
        SyntaxKind::Return => Typst_Formatting_Regime::CodeMode,
        SyntaxKind::Import => Typst_Formatting_Regime::CodeMode,
        SyntaxKind::Include => Typst_Formatting_Regime::CodeMode,
        SyntaxKind::As => Typst_Formatting_Regime::CodeMode,

        // Code Literals & Composite Nodes
        SyntaxKind::Code => Typst_Formatting_Regime::CodeMode,
        SyntaxKind::Ident => Typst_Formatting_Regime::VerbatimAtomic,
        SyntaxKind::Bool => Typst_Formatting_Regime::VerbatimAtomic,
        SyntaxKind::Int => Typst_Formatting_Regime::VerbatimAtomic,
        SyntaxKind::Float => Typst_Formatting_Regime::VerbatimAtomic,
        SyntaxKind::Numeric => Typst_Formatting_Regime::VerbatimAtomic,
        SyntaxKind::Str => Typst_Formatting_Regime::VerbatimAtomic,
        SyntaxKind::CodeBlock => Typst_Formatting_Regime::CodeMode,
        SyntaxKind::ContentBlock => Typst_Formatting_Regime::MarkupMode,
        SyntaxKind::Parenthesized => Typst_Formatting_Regime::CodeMode,
        SyntaxKind::Array => Typst_Formatting_Regime::CodeMode,
        SyntaxKind::Dict => Typst_Formatting_Regime::CodeMode,
        SyntaxKind::Named => match Mode
        {
            SyntaxMode::Math => Typst_Formatting_Regime::MathMode,
            SyntaxMode::Code | SyntaxMode::Markup => Typst_Formatting_Regime::CodeMode,
        },
        SyntaxKind::Keyed => Typst_Formatting_Regime::CodeMode,
        SyntaxKind::Unary => Typst_Formatting_Regime::CodeMode,
        SyntaxKind::Binary => Typst_Formatting_Regime::CodeMode,
        SyntaxKind::FieldAccess => Typst_Formatting_Regime::CodeMode,
        SyntaxKind::FuncCall => Typst_Formatting_Regime::CodeMode,
        SyntaxKind::Args => Typst_Formatting_Regime::CodeMode,
        SyntaxKind::Spread => match Mode
        {
            SyntaxMode::Math => Typst_Formatting_Regime::MathMode,
            SyntaxMode::Code | SyntaxMode::Markup => Typst_Formatting_Regime::CodeMode,
        },
        SyntaxKind::Closure => Typst_Formatting_Regime::CodeMode,
        SyntaxKind::Params => Typst_Formatting_Regime::CodeMode,
        SyntaxKind::LetBinding => Typst_Formatting_Regime::CodeMode,
        SyntaxKind::SetRule => Typst_Formatting_Regime::CodeMode,
        SyntaxKind::ShowRule => Typst_Formatting_Regime::CodeMode,
        SyntaxKind::Contextual => Typst_Formatting_Regime::CodeMode,
        SyntaxKind::Conditional => Typst_Formatting_Regime::CodeMode,
        SyntaxKind::WhileLoop => Typst_Formatting_Regime::CodeMode,
        SyntaxKind::ForLoop => Typst_Formatting_Regime::CodeMode,
        SyntaxKind::ModuleImport => Typst_Formatting_Regime::CodeMode,
        SyntaxKind::ImportItems => Typst_Formatting_Regime::CodeMode,
        SyntaxKind::ImportItemPath => Typst_Formatting_Regime::CodeMode,
        SyntaxKind::RenamedImportItem => Typst_Formatting_Regime::CodeMode,
        SyntaxKind::ModuleInclude => Typst_Formatting_Regime::CodeMode,
        SyntaxKind::LoopBreak => Typst_Formatting_Regime::CodeMode,
        SyntaxKind::LoopContinue => Typst_Formatting_Regime::CodeMode,
        SyntaxKind::FuncReturn => Typst_Formatting_Regime::CodeMode,
        SyntaxKind::Destructuring => Typst_Formatting_Regime::CodeMode,
        SyntaxKind::DestructAssignment => Typst_Formatting_Regime::CodeMode,
    }
}

/// Returns true if a CST node is a leaf/atomic token whose exact text must never be rewritten.
pub fn IsVerbatimLeafOrAtom(Kind: SyntaxKind) -> bool
{
    matches!
    (
        Kind,
        SyntaxKind::End
        | SyntaxKind::Error
        | SyntaxKind::Shebang
        | SyntaxKind::LineComment
        | SyntaxKind::BlockComment
        | SyntaxKind::Text
        | SyntaxKind::Escape
        | SyntaxKind::Shorthand
        | SyntaxKind::SmartQuote
        | SyntaxKind::Raw
        | SyntaxKind::RawLang
        | SyntaxKind::RawDelim
        | SyntaxKind::RawTrimmed
        | SyntaxKind::Link
        | SyntaxKind::Label
        | SyntaxKind::RefMarker
        | SyntaxKind::HeadingMarker
        | SyntaxKind::ListMarker
        | SyntaxKind::EnumMarker
        | SyntaxKind::TermMarker
        | SyntaxKind::MathLetter
        | SyntaxKind::MathSymbol
        | SyntaxKind::MathNumber
        | SyntaxKind::MathIdent
        | SyntaxKind::MathShorthand
        | SyntaxKind::MathAlignPoint
        | SyntaxKind::MathPrimes
        | SyntaxKind::Ident
        | SyntaxKind::Bool
        | SyntaxKind::Int
        | SyntaxKind::Float
        | SyntaxKind::Numeric
        | SyntaxKind::Str
    )
}

/// Returns true if a CST subtree contains any forced line break (line comments,
/// multiline block comments, multiline strings, multiline raw blocks, or multiline content/math).
/// Note that manual `SpaceWithNewline` inside pure `Code` is NOT a forced break.
pub fn ContainsForcedBreak(Node: & SyntaxNode, Mode: SyntaxMode) -> bool
{
    match Node.kind()
    {
        SyntaxKind::LineComment => true,
        SyntaxKind::BlockComment | SyntaxKind::Str | SyntaxKind::Raw => Node.full_text().contains('\n'),
        SyntaxKind::Linebreak | SyntaxKind::Parbreak => true,
        SyntaxKind::Equation | SyntaxKind::Math => Node.full_text().contains('\n'),
        SyntaxKind::ContentBlock => Node.children().any(| C | ContainsForcedBreak(C, SyntaxMode::Markup)),
        SyntaxKind::SpaceWithNewline => Mode != SyntaxMode::Code,
        _ =>
        {
            let ChildMode = match Node.kind()
            {
                SyntaxKind::Code | SyntaxKind::CodeBlock | SyntaxKind::Args | SyntaxKind::Params
                | SyntaxKind::Array | SyntaxKind::Dict | SyntaxKind::Parenthesized | SyntaxKind::Destructuring => SyntaxMode::Code,
                SyntaxKind::Markup => SyntaxMode::Markup,
                SyntaxKind::MathArgs | SyntaxKind::MathDelimited => SyntaxMode::Math,
                _ => Mode,
            };
            for Child in Node.children()
            {
                if ContainsForcedBreak(Child, ChildMode)
                { return true; }
            }
            false
        }
    }
}

/// Checks if a `ContentBlock` has leading AND trailing newline trivia inside `[` and `]`
/// so that detaching `[` and `]` onto their own lines does not introduce new leading/trailing spaces.
pub fn IsDetachableMultilineContentBlock(Node: & SyntaxNode) -> bool
{
    if Node.kind() != SyntaxKind::ContentBlock
    { return false; }
    let Children = Node.children().as_slice();
    if Children.len() < 3
    { return false; }
    if Children[0].kind() != SyntaxKind::LeftBracket || Children[Children.len() - 1].kind() != SyntaxKind::RightBracket
    { return false; }

    let MarkupNode = match Children.iter().find(| C | C.kind() == SyntaxKind::Markup)
    {
        Some(M) => M,
        None => return false,
    };
    let MChildren = MarkupNode.children().as_slice();
    if MChildren.is_empty()
    { return false; }

    let StartsWithNewline = matches!(MChildren.first().map(| N | N.kind()), Some(SyntaxKind::SpaceWithNewline | SyntaxKind::Parbreak));
    let EndsWithNewline = matches!(MChildren.last().map(| N | N.kind()), Some(SyntaxKind::SpaceWithNewline | SyntaxKind::Parbreak));

    StartsWithNewline && EndsWithNewline
}

/// Counts statement expressions inside a `Code` or `CodeBlock` node.
pub fn CountCodeStatements(Node: & SyntaxNode) -> usize
{
    let CodeNode = if Node.kind() == SyntaxKind::CodeBlock
    {
        match Node.children().find(| C | C.kind() == SyntaxKind::Code)
        {
            Some(C) => C,
            None => return 0,
        }
    }
    else if Node.kind() == SyntaxKind::Code
    { Node }
    else
    { return 0; };

    CodeNode
        .children()
        .filter(| C | ! C.kind().is_trivia() && C.kind() != SyntaxKind::Semicolon)
        .count()
}

/// Counts maximum nested `CodeBlock` depth inside a CST node.
pub fn CalculateCodeBlockDepth(Node: & SyntaxNode) -> usize
{
    let mut MaxChild = 0;
    for Child in Node.children()
    {
        let D = CalculateCodeBlockDepth(Child);
        if D > MaxChild
        { MaxChild = D; }
    }
    if Node.kind() == SyntaxKind::CodeBlock
    { 1 + MaxChild }
    else
    { MaxChild }
}

/// Counts total LAFS Code containers (`CodeBlock`, `Parenthesized`, `Array`, `Dict`, `Args`, `Params`, `Destructuring`)
/// within a CST subtree.
pub fn CountCodeContainers(Node: & SyntaxNode) -> usize
{
    let SelfCount = match Node.kind()
    {
        SyntaxKind::CodeBlock
        | SyntaxKind::Parenthesized
        | SyntaxKind::Array
        | SyntaxKind::Dict
        | SyntaxKind::Params
        | SyntaxKind::Destructuring => 1,
        SyntaxKind::Args =>
        {
            if Node.children().any(| C | C.kind() == SyntaxKind::LeftParen)
            { 1 }
            else
            { 0 }
        }
        _ => 0,
    };

    let mut Total = SelfCount;
    for Child in Node.children()
    { Total += CountCodeContainers(Child); }
    Total
}
