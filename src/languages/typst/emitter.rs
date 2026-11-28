#![allow(non_snake_case, non_camel_case_types, non_upper_case_globals, dead_code)]

use typst_syntax:: { SyntaxKind, SyntaxMode, SyntaxNode };

use crate::types::Config_Settings;
use crate::languages::typst::regime::
{
    BuildDocHarnessCompiledSource,
    BuildDocHarnessDisplaySource,
    CalculateCodeBlockDepth,
    ContainsForcedBreak,
    CountCodeContainers,
    CountCodeStatements,
    Doc_Harness_Chunk,
    ExtractFormattableTypstRawBlockWithContext,
    ExtractTypstFencedRawBlockEnvelopeWithContext,
    HasDocHarnessDirective,
    IsDetachableMultilineContentBlock,
    IsTypstDocExampleCallee,
    ParseTypstRawBody,
    PartitionDocHarnessChunks,
    Typst_Fenced_Raw_Block,
    Typst_Raw_Parse_Mode,
};
use crate::languages::typst::verifier:: { VerifyLafsComplianceInMode, VerifyRawInnerParseAndEquivalence };

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Emit_Context
{
    pub Mode: SyntaxMode,
    pub Indent_Level: usize,
    pub Atomic: bool,
    pub Hash_At_Line_Start: bool,
    pub Inside_Parens: bool,
    pub At_Stmt_Start: bool,
    pub In_Method_Chain: bool,
    pub In_Control_Header: bool,
    pub In_Interior_Expr: bool,
    pub Monolith_Only: bool,
    pub Allow_Unlabeled_Raw_Doc_Arg: bool,
}

impl Emit_Context
{
    pub fn Root() -> Self
    {
        Emit_Context
        {
            Mode: SyntaxMode::Markup,
            Indent_Level: 0,
            Atomic: false,
            Hash_At_Line_Start: false,
            Inside_Parens: false,
            At_Stmt_Start: true,
            In_Method_Chain: false,
            In_Control_Header: false,
            In_Interior_Expr: false,
            Monolith_Only: false,
            Allow_Unlabeled_Raw_Doc_Arg: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Delim_Shape
{
    Brace,
    Paren,
    Bracket,
}

impl Delim_Shape
{
    fn Open(self) -> &'static str
    {
        match self
        {
            Delim_Shape::Brace => "{",
            Delim_Shape::Paren => "(",
            Delim_Shape::Bracket => "[",
        }
    }

    fn Close(self) -> &'static str
    {
        match self
        {
            Delim_Shape::Brace => "}",
            Delim_Shape::Paren => ")",
            Delim_Shape::Bracket => "]",
        }
    }
}

pub struct Typst_Cst_Emitter<'a>
{
    Config: &'a Config_Settings,
    Output: String,
    Current_Col: usize,
    Line_Has_Content: bool,
    Monolith_Aborted: bool,
    Max_Monolith_Col: usize,
    Prev_Line_Indent_Hint: Option<usize>,
}

impl <'a> Typst_Cst_Emitter<'a>
{
    pub fn New(Config: &'a Config_Settings) -> Self
    {
        Typst_Cst_Emitter
        {
            Config,
            Output: String::new (),
            Current_Col: 0,
            Line_Has_Content: false,
            Monolith_Aborted: false,
            Max_Monolith_Col: Config.Canvas_Width,
            Prev_Line_Indent_Hint: None,
        }
    }

    pub fn EmitDocument(mut self, Root: & SyntaxNode) -> String
    {
        let Ctx = Emit_Context::Root();
        self.EmitNode(Root, Ctx);
        self.Output
    }

    // ========================================================================
    // LOW-LEVEL BUFFER HELPERS
    // ========================================================================

    fn EmitRaw(& mut self, Text: & str)
    {
        if self.Monolith_Aborted
        { return ; }

        self.Output.push_str(Text);
        if let Some(LastNl) = Text.rfind('\n')
        {
            self.Current_Col = Text[LastNl + 1..].chars().count();
            self.Line_Has_Content = ! Text[LastNl + 1..].chars().all(| C | C == ' ' || C == '\t');
        }
        else
        {
            self.Current_Col += Text.chars().count();
            if ! Text.chars().all(| C | C == ' ' || C == '\t')
            { self.Line_Has_Content = true; }
        }
    }

    fn EmitCodeRaw(& mut self, Text: & str, Level: usize)
    {
        if ! self.Line_Has_Content && self.Current_Col == 0 && Level > 0
        { self.EmitIndent(Level); }
        self.EmitRaw(Text);
    }

    fn EmitSpaceInCode(& mut self)
    {
        if self.Line_Has_Content && ! self.Output.ends_with(' ') && ! self.Output.ends_with('\n')
        {
            self.Output.push(' ');
            self.Current_Col += 1;
        }
    }

    fn EmitIndent(& mut self, Level: usize)
    {
        if self.Monolith_Aborted
        { return ; }
        if ! self.Line_Has_Content && self.Current_Col == 0
        {
            let Indent = self.Config.IndentString(Level);
            self.Output.push_str( & Indent);
            self.Current_Col = Indent.chars().count();
        }
    }

    fn WriteCodeNewline(& mut self)
    {
        if self.Monolith_Aborted
        { return ; }
        while self.Output.ends_with(' ') || self.Output.ends_with('\t')
        { self.Output.pop(); }
        self.Output.push('\n');
        self.Current_Col = 0;
        self.Line_Has_Content = false;
    }

    fn EnsureCodeNewline(& mut self)
    {
        if self.Line_Has_Content
        {
            self.WriteCodeNewline();
        }
        else
        {
            while self.Output.ends_with(' ') || self.Output.ends_with('\t')
            { self.Output.pop(); }
            self.Current_Col = 0;
        }
    }

    fn EmitCodeBlankLine(& mut self)
    {
        if ! self.Config.Preserve_Empty_Lines || self.Config.Max_Blank_Lines == 0 || self.Output.is_empty()
        { return ; }
        self.EnsureCodeNewline();
        if ! self.Output.ends_with("\n\n")
        {
            self.Output.push('\n');
            self.Current_Col = 0;
            self.Line_Has_Content = false;
        }
    }

    fn TrimCodeTrailingSpaceBeforePunct(& mut self)
    {
        while self.Output.ends_with(' ')
        {
            self.Output.pop();
            self.Current_Col = self.Current_Col.saturating_sub(1);
        }
    }

    fn EffectiveStartCol(& self, Level: usize) -> usize
    {
        if self.Line_Has_Content
        { self.Current_Col }
        else
        { Level * self.Config.Indent_Width }
    }

    // ========================================================================
    // EXHAUSTIVE CST DISPATCHER (ZERO WILDCARDS)
    // ========================================================================

    fn EmitNode(& mut self, Node: & SyntaxNode, Ctx: Emit_Context)
    {
        if self.Monolith_Aborted
        { return ; }

        if Ctx.Monolith_Only && (self.Output.contains('\n') || self.Current_Col > self.Max_Monolith_Col)
        {
            self.Monolith_Aborted = true;
            return ;
        }

        match Node.kind()
        {
            // Sentinels & Diagnostics
            SyntaxKind::End => {}
            SyntaxKind::Error => self.EmitRaw( & Node.full_text()),

            // Verbatim Leaves & Comments
            SyntaxKind::Shebang
            | SyntaxKind::LineComment
            | SyntaxKind::BlockComment
            | SyntaxKind::Text
            | SyntaxKind::Escape
            | SyntaxKind::Shorthand
            | SyntaxKind::SmartQuote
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
            | SyntaxKind::Str => self.EmitVerbatimNode(Node, Ctx),
            SyntaxKind::Raw => self.EmitRawNode(Node, Ctx),

            // Mode Trivia & Breaks
            SyntaxKind::SpaceNoNewline | SyntaxKind::SpaceWithNewline | SyntaxKind::Parbreak | SyntaxKind::Linebreak =>
            {
                self.EmitRaw( & Node.full_text());
            }

            // Markup / Content Nodes
            SyntaxKind::Markup => self.EmitMarkup(Node, Ctx, None),
            SyntaxKind::Strong | SyntaxKind::Emph | SyntaxKind::Heading | SyntaxKind::ListItem
            | SyntaxKind::EnumItem | SyntaxKind::TermItem | SyntaxKind::Ref =>
            {
                self.EmitMarkupComposite(Node, Ctx);
            }
            SyntaxKind::ContentBlock => self.EmitContentBlock(Node, Ctx),

            // Math Nodes
            SyntaxKind::Equation
            | SyntaxKind::Math
            | SyntaxKind::MathFieldAccess
            | SyntaxKind::MathCall
            | SyntaxKind::MathArgs
            | SyntaxKind::MathOpening
            | SyntaxKind::MathClosing
            | SyntaxKind::MathDelimited
            | SyntaxKind::MathAttach
            | SyntaxKind::MathFrac
            | SyntaxKind::MathRoot => self.EmitMathComposite(Node, Ctx),

            // Raw Punctuation, Operators & Keywords (when emitted directly)
            SyntaxKind::Hash
            | SyntaxKind::LeftBrace
            | SyntaxKind::RightBrace
            | SyntaxKind::LeftBracket
            | SyntaxKind::RightBracket
            | SyntaxKind::LeftParen
            | SyntaxKind::RightParen
            | SyntaxKind::Comma
            | SyntaxKind::Semicolon
            | SyntaxKind::Colon
            | SyntaxKind::Star
            | SyntaxKind::Underscore
            | SyntaxKind::Dollar
            | SyntaxKind::Plus
            | SyntaxKind::Minus
            | SyntaxKind::Slash
            | SyntaxKind::Hat
            | SyntaxKind::Dot
            | SyntaxKind::Eq
            | SyntaxKind::EqEq
            | SyntaxKind::ExclEq
            | SyntaxKind::Lt
            | SyntaxKind::LtEq
            | SyntaxKind::Gt
            | SyntaxKind::GtEq
            | SyntaxKind::PlusEq
            | SyntaxKind::HyphEq
            | SyntaxKind::StarEq
            | SyntaxKind::SlashEq
            | SyntaxKind::Dots
            | SyntaxKind::Arrow
            | SyntaxKind::Root
            | SyntaxKind::Bang
            | SyntaxKind::Not
            | SyntaxKind::And
            | SyntaxKind::Or
            | SyntaxKind::None
            | SyntaxKind::Auto
            | SyntaxKind::Let
            | SyntaxKind::Set
            | SyntaxKind::Show
            | SyntaxKind::Context
            | SyntaxKind::If
            | SyntaxKind::Else
            | SyntaxKind::For
            | SyntaxKind::In
            | SyntaxKind::While
            | SyntaxKind::Break
            | SyntaxKind::Continue
            | SyntaxKind::Return
            | SyntaxKind::Import
            | SyntaxKind::Include
            | SyntaxKind::As => self.EmitRaw( & Node.full_text()),

            // Code Mode Composite Nodes
            SyntaxKind::Code => self.EmitCodeSequence(Node, Ctx),
            SyntaxKind::CodeBlock
            | SyntaxKind::Parenthesized
            | SyntaxKind::Array
            | SyntaxKind::Dict
            | SyntaxKind::Params
            | SyntaxKind::Destructuring => self.EmitCodeContainer(Node, Ctx, true),
            SyntaxKind::Args => self.EmitArgs(Node, Ctx, true),
            SyntaxKind::Named => self.EmitNamed(Node, Ctx),
            SyntaxKind::Keyed => self.EmitKeyed(Node, Ctx),
            SyntaxKind::Spread => self.EmitSpread(Node, Ctx),
            SyntaxKind::Unary => self.EmitUnary(Node, Ctx),
            SyntaxKind::Binary => self.EmitBinary(Node, Ctx),
            SyntaxKind::FieldAccess => self.EmitFieldAccess(Node, Ctx),
            SyntaxKind::FuncCall => self.EmitFuncCall(Node, Ctx),
            SyntaxKind::Closure => self.EmitClosure(Node, Ctx),
            SyntaxKind::LetBinding => self.EmitLetBinding(Node, Ctx),
            SyntaxKind::SetRule => self.EmitSetRule(Node, Ctx),
            SyntaxKind::ShowRule => self.EmitShowRule(Node, Ctx),
            SyntaxKind::Contextual => self.EmitContextual(Node, Ctx),
            SyntaxKind::Conditional => self.EmitConditional(Node, Ctx),
            SyntaxKind::WhileLoop => self.EmitWhileLoop(Node, Ctx),
            SyntaxKind::ForLoop => self.EmitForLoop(Node, Ctx),
            SyntaxKind::ModuleImport => self.EmitModuleImport(Node, Ctx),
            SyntaxKind::ImportItems => self.EmitImportItems(Node, Ctx, false),
            SyntaxKind::ImportItemPath => self.EmitImportItemPath(Node, Ctx),
            SyntaxKind::RenamedImportItem => self.EmitRenamedImportItem(Node, Ctx),
            SyntaxKind::ModuleInclude => self.EmitModuleInclude(Node, Ctx),
            SyntaxKind::LoopBreak => self.EmitCodeRaw("break", Ctx.Indent_Level),
            SyntaxKind::LoopContinue => self.EmitCodeRaw("continue", Ctx.Indent_Level),
            SyntaxKind::FuncReturn => self.EmitFuncReturn(Node, Ctx),
            SyntaxKind::DestructAssignment => self.EmitDestructAssignment(Node, Ctx),
        }
    }

    fn EmitVerbatimNode(& mut self, Node: & SyntaxNode, Ctx: Emit_Context)
    {
        let Text = Node.full_text();
        if Ctx.Mode == SyntaxMode::Code && ! self.Line_Has_Content && self.Current_Col == 0 && Ctx.Indent_Level > 0
        { self.EmitIndent(Ctx.Indent_Level); }
        self.EmitRaw( & Text);
    }

    fn EmitRawNode(& mut self, Node: & SyntaxNode, Ctx: Emit_Context)
    {
        if Ctx.Mode == SyntaxMode::Code && ! self.Line_Has_Content && self.Current_Col == 0 && Ctx.Indent_Level > 0
        { self.EmitIndent(Ctx.Indent_Level); }

        if ! Ctx.Monolith_Only
        {
            if let Some(FormattedRaw) = self.TryFormatTypstRawBlock(Node, Ctx.Allow_Unlabeled_Raw_Doc_Arg)
            {
                self.EmitRaw( & FormattedRaw);
                return ;
            }
        }

        self.EmitRaw( & Node.full_text());
    }

    fn ComputeRawBlockIndentAndConfig(& self, ClosingIndent: & str) -> (String, Config_Settings)
    {
        let TargetBodyIndent: String = if self.IsCurrentLineOnlyWhitespace()
        {
            if let Some(LastNl) = self.Output.rfind('\n')
            { self.Output[LastNl + 1..].to_string() }
            else
            { self.Output.clone() }
        }
        else
        {
            ClosingIndent.to_string()
        };

        let TargetIndentCols: usize = TargetBodyIndent
            .chars()
            .map(| C | if C == '\t' { self.Config.Indent_Width } else { 1 })
            .sum();
        let EffectiveCanvas = self.Config.Canvas_Width
            .saturating_sub(TargetIndentCols)
            .max(self.Config.Indent_Width.max(1) * 4);

        let mut InnerConfig = self.Config.clone();
        InnerConfig.Canvas_Width = EffectiveCanvas;
        (TargetBodyIndent, InnerConfig)
    }

    fn AssembleFencedRawBlock(Block: & Typst_Fenced_Raw_Block<'_>, TargetBodyIndent: & str, FormattedInner: & str) -> String
    {
        let mut Assembled = String::new ();
        Assembled.push_str(Block.Delim);
        Assembled.push_str(Block.Lang);
        Assembled.push('\n');
        for Line in FormattedInner.split('\n')
        {
            if ! Line.is_empty()
            {
                Assembled.push_str(TargetBodyIndent);
                Assembled.push_str(Line);
            }
            Assembled.push('\n');
        }
        Assembled.push_str(TargetBodyIndent);
        Assembled.push_str(Block.Delim);
        Assembled
    }

    fn FormatRawSnippetIfValid(Source: & str, Mode: Typst_Raw_Parse_Mode, Config: & Config_Settings, RequireLafs: bool) -> Option<String>
    {
        let OrigRoot = ParseTypstRawBody(Source, Mode);
        let mut Formatted = Typst_Cst_Emitter::New(Config).EmitDocument( & OrigRoot);
        if Mode == Typst_Raw_Parse_Mode::Code || ! Source.ends_with('\n')
        {
            while Formatted.ends_with('\n')
            { Formatted.pop(); }
        }
        if VerifyRawInnerParseAndEquivalence(Source, & Formatted, Mode).is_err()
        { return None; }
        if RequireLafs && VerifyLafsComplianceInMode( & Formatted, Mode).is_err()
        { return None; }
        Some(Formatted)
    }

    fn TryFormatTypstRawBlock(& self, Node: & SyntaxNode, AllowUnlabeled: bool) -> Option<String>
    {
        let Envelope = ExtractTypstFencedRawBlockEnvelopeWithContext(Node, AllowUnlabeled)?;
        if HasDocHarnessDirective( & Envelope.Dedented_Body)
        {
            return self.TryFormatDocHarnessRawBlock( & Envelope, AllowUnlabeled);
        }

        let Block = ExtractFormattableTypstRawBlockWithContext(Node, AllowUnlabeled)?;
        let (TargetBodyIndent, InnerConfig) = self.ComputeRawBlockIndentAndConfig( & Block.Closing_Indent);
        let FormattedInner = Self::FormatRawSnippetIfValid( & Block.Dedented_Body, Block.Parse_Mode, & InnerConfig, false)?;

        let Assembled = Self::AssembleFencedRawBlock( & Block, & TargetBodyIndent, & FormattedInner);

        // Re-parse the assembled fenced block to confirm dedent, fence delim/lang, and inner CST round-trip cleanly.
        let Wrapped = format!("{}{}", TargetBodyIndent, Assembled);
        let ReParsed = typst_syntax::parse( & Wrapped);
        let (ReErrors, _) = ReParsed.errors_and_warnings();
        if ReParsed.diagnosis().errors || ! ReErrors.is_empty()
        { return None; }

        let ReRaw = ReParsed.children().find(| N | N.kind() == SyntaxKind::Raw)?;
        let ReBlock = ExtractFormattableTypstRawBlockWithContext(ReRaw, AllowUnlabeled)?;
        if ReBlock.Delim != Block.Delim || ReBlock.Lang != Block.Lang
        { return None; }
        if VerifyRawInnerParseAndEquivalence( & Block.Dedented_Body, & ReBlock.Dedented_Body, Block.Parse_Mode).is_err()
        { return None; }

        Some(Assembled)
    }

    fn TryFormatDocHarnessRawBlock(& self, Block: & Typst_Fenced_Raw_Block<'_>, AllowUnlabeled: bool) -> Option<String>
    {
        let Chunks = PartitionDocHarnessChunks( & Block.Dedented_Body, Block.Parse_Mode)?;
        let (TargetBodyIndent, InnerConfig) = self.ComputeRawBlockIndentAndConfig( & Block.Closing_Indent);

        let mut OutLines: Vec<String> = Vec::new ();
        for Chunk in Chunks
        {
            match Chunk
            {
                Doc_Harness_Chunk::VerbatimLine(Line) => OutLines.push(Line),
                Doc_Harness_Chunk::FormatSegment(Segment) =>
                {
                    let FormattedSeg = Self::FormatRawSnippetIfValid( & Segment, Block.Parse_Mode, & InnerConfig, true)?;
                    for Line in FormattedSeg.split('\n')
                    { OutLines.push(Line.to_string()); }
                }
                Doc_Harness_Chunk::FormatDirectiveRun(Run) =>
                {
                    let MarkerStr = Run.Marker.AsStr();
                    let BaseCols: usize = Run.Base_Indent
                        .chars()
                        .map(| C | if C == '\t' { self.Config.Indent_Width } else { 1 })
                        .sum();
                    let PrefixCols = BaseCols + MarkerStr.len() + 1;
                    let mut RunConfig = InnerConfig.clone();
                    RunConfig.Canvas_Width = InnerConfig.Canvas_Width
                        .saturating_sub(PrefixCols)
                        .max(InnerConfig.Indent_Width.max(1) * 4);

                    if let Some(FormattedRun) = Self::FormatRawSnippetIfValid( & Run.Stripped_Source, Block.Parse_Mode, & RunConfig, true)
                    {
                        for Line in FormattedRun.split('\n')
                        {
                            if Line.trim().is_empty()
                            { OutLines.push(format!("{}{}", Run.Base_Indent, MarkerStr)); }
                            else
                            { OutLines.push(format!("{}{} {}", Run.Base_Indent, MarkerStr, Line)); }
                        }
                    }
                    else
                    {
                        for OrigLine in Run.Original_Lines
                        { OutLines.push(OrigLine); }
                    }
                }
            }
        }

        let FormattedInner = OutLines.join("\n");
        let CompiledOrig = BuildDocHarnessCompiledSource( & Block.Dedented_Body);
        let CompiledForm = BuildDocHarnessCompiledSource( & FormattedInner);
        if VerifyRawInnerParseAndEquivalence( & CompiledOrig, & CompiledForm, Block.Parse_Mode).is_err()
        { return None; }

        let DisplayOrig = BuildDocHarnessDisplaySource( & Block.Dedented_Body);
        let DisplayForm = BuildDocHarnessDisplaySource( & FormattedInner);
        if VerifyRawInnerParseAndEquivalence( & DisplayOrig, & DisplayForm, Block.Parse_Mode).is_err()
        { return None; }

        let Assembled = Self::AssembleFencedRawBlock(Block, & TargetBodyIndent, & FormattedInner);

        let Wrapped = format!("{}{}", TargetBodyIndent, Assembled);
        let ReParsed = typst_syntax::parse( & Wrapped);
        let (ReErrors, _) = ReParsed.errors_and_warnings();
        if ReParsed.diagnosis().errors || ! ReErrors.is_empty()
        { return None; }

        let ReRaw = ReParsed.children().find(| N | N.kind() == SyntaxKind::Raw)?;
        let ReBlock = ExtractTypstFencedRawBlockEnvelopeWithContext(ReRaw, AllowUnlabeled)?;
        if ReBlock.Delim != Block.Delim || ReBlock.Lang != Block.Lang
        { return None; }

        let ReCompiled = BuildDocHarnessCompiledSource( & ReBlock.Dedented_Body);
        if VerifyRawInnerParseAndEquivalence( & CompiledOrig, & ReCompiled, Block.Parse_Mode).is_err()
        { return None; }

        let ReDisplay = BuildDocHarnessDisplaySource( & ReBlock.Dedented_Body);
        if VerifyRawInnerParseAndEquivalence( & DisplayOrig, & ReDisplay, Block.Parse_Mode).is_err()
        { return None; }

        Some(Assembled)
    }

    // ========================================================================
    // REGIME 2: MARKUP & CONTENT MODE
    // ========================================================================

    fn ComputeLinePrefixLenBeforeCurrentPos(& self) -> usize
    {
        if let Some(LastNl) = self.Output.rfind('\n')
        { self.Output[LastNl + 1..].chars().count() }
        else
        { self.Output.chars().count() }
    }

    fn IsCurrentLineOnlyWhitespace(& self) -> bool
    {
        let Tail = if let Some(LastNl) = self.Output.rfind('\n')
        { & self.Output[LastNl + 1..] }
        else
        { & self.Output };
        Tail.chars().all(| C | C == ' ' || C == '\t')
    }

    fn EmitMarkup(& mut self, Node: & SyntaxNode, Ctx: Emit_Context, ReindentDelta: Option<(usize, usize)>)
    {
        let Children = Node.children().as_slice();
        let mut I = 0;

        while I < Children.len()
        {
            let Child = & Children[I];
            let CKind = Child.kind();

            if CKind == SyntaxKind::Hash
            {
                let AtLineStart = self.IsCurrentLineOnlyWhitespace();
                self.EmitRaw("#");
                if I + 1 < Children.len()
                {
                    let Next = & Children[I + 1];
                    if Next.kind().is_trivia() || Next.kind() == SyntaxKind::Error
                    {
                        I += 1;
                        continue;
                    }
                    let CodeCtx = Emit_Context
                    {
                        Mode: SyntaxMode::Code,
                        Indent_Level: Ctx.Indent_Level,
                        Atomic: true,
                        Hash_At_Line_Start: AtLineStart,
                        Inside_Parens: false,
                        At_Stmt_Start: true,
                        In_Method_Chain: false,
                        In_Control_Header: false,
                        In_Interior_Expr: false,
                        Monolith_Only: Ctx.Monolith_Only,
                        Allow_Unlabeled_Raw_Doc_Arg: false,
                    };
                    self.EmitNode(Next, CodeCtx);
                    I += 2;
                    // Preserve immediately attached Semicolon if present in Markup (`#x;`)
                    if I < Children.len() && Children[I].kind() == SyntaxKind::Semicolon
                    {
                        self.EmitRaw(";");
                        I += 1;
                    }
                    continue;
                }
                I += 1;
                continue;
            }

            if matches!(CKind, SyntaxKind::SpaceWithNewline | SyntaxKind::Parbreak)
            {
                if let Some((OldBase, NewBase)) = ReindentDelta
                {
                    let Text = Child.leaf_text();
                    let IsLastClosingEdge = I + 1 == Children.len() && Node.kind() == SyntaxKind::Markup;
                    if IsLastClosingEdge
                    {
                        // Preserve exact newline count, strip trailing indent (closer emits its own indent)
                        let NewlinesOnly = ExtractNewlinesOnly(Text);
                        self.EmitRaw( & NewlinesOnly);
                    }
                    else
                    {
                        let Reindented = ReindentMarkupTrivia(Text, OldBase, NewBase, self.Config);
                        self.EmitRaw( & Reindented);
                    }
                    I += 1;
                    continue;
                }
            }

            if CKind == SyntaxKind::ContentBlock
            {
                // ContentBlock inside Markup directly (not code): check if nested or Ref
                self.EmitContentBlock(Child, Ctx);
            }
            else if matches!(CKind, SyntaxKind::Strong | SyntaxKind::Emph | SyntaxKind::Heading | SyntaxKind::ListItem | SyntaxKind::EnumItem | SyntaxKind::TermItem | SyntaxKind::Ref)
            {
                self.EmitMarkupCompositeWithDelta(Child, Ctx, ReindentDelta);
            }
            else
            {
                self.EmitNode(Child, Ctx);
            }

            I += 1;
        }
    }

    fn EmitMarkupComposite(& mut self, Node: & SyntaxNode, Ctx: Emit_Context)
    {
        self.EmitMarkupCompositeWithDelta(Node, Ctx, None);
    }

    fn EmitMarkupCompositeWithDelta(& mut self, Node: & SyntaxNode, Ctx: Emit_Context, ReindentDelta: Option<(usize, usize)>)
    {
        let Children = Node.children().as_slice();
        for Child in Children
        {
            if Child.kind() == SyntaxKind::Markup
            {
                self.EmitMarkup(Child, Ctx, ReindentDelta);
            }
            else if Child.kind() == SyntaxKind::ContentBlock
            {
                self.EmitContentBlock(Child, Ctx);
            }
            else if matches!(Child.kind(), SyntaxKind::Strong | SyntaxKind::Emph | SyntaxKind::Heading | SyntaxKind::ListItem | SyntaxKind::EnumItem | SyntaxKind::TermItem | SyntaxKind::Ref)
            {
                self.EmitMarkupCompositeWithDelta(Child, Ctx, ReindentDelta);
            }
            else if matches!(Child.kind(), SyntaxKind::SpaceWithNewline | SyntaxKind::Parbreak)
            {
                if let Some((OldBase, NewBase)) = ReindentDelta
                {
                    let Reindented = ReindentMarkupTrivia(Child.leaf_text(), OldBase, NewBase, self.Config);
                    self.EmitRaw( & Reindented);
                }
                else
                {
                    self.EmitRaw(Child.leaf_text());
                }
            }
            else
            {
                self.EmitNode(Child, Ctx);
            }
        }
    }

    fn EmitContentBlock(& mut self, Node: & SyntaxNode, Ctx: Emit_Context)
    {
        let Children = Node.children().as_slice();
        let IsDetachable = IsDetachableMultilineContentBlock(Node);

        if Ctx.Monolith_Only
        {
            for Child in Children
            {
                if self.Monolith_Aborted
                { return ; }
                if Child.kind() == SyntaxKind::Markup
                { self.EmitMarkup(Child, Emit_Context { Mode: SyntaxMode::Markup, In_Interior_Expr: false, ..Ctx }, None); }
                else
                { self.EmitRaw( & Child.full_text()); }
            }
            return ;
        }

        if IsDetachable
        {
            self.Prev_Line_Indent_Hint = None;
            if ! self.Line_Has_Content && self.Current_Col == 0 && Ctx.Indent_Level > 0
            { self.EmitIndent(Ctx.Indent_Level); }
            self.EmitRaw("[");

            let NewBaseIndent = (Ctx.Indent_Level + 1) * self.Config.Indent_Width;
            if let Some(MarkupNode) = Children.iter().find(| C | C.kind() == SyntaxKind::Markup)
            {
                let OldBase = ComputeMarkupInteriorBaseIndent(MarkupNode);
                let InnerCtx = Emit_Context
                {
                    Mode: SyntaxMode::Markup,
                    Indent_Level: Ctx.Indent_Level + 1,
                    Atomic: false,
                    Hash_At_Line_Start: false,
                    Inside_Parens: false,
                    At_Stmt_Start: false,
                    In_Method_Chain: false,
                    In_Control_Header: false,
                    In_Interior_Expr: false,
                    Monolith_Only: false,
                    Allow_Unlabeled_Raw_Doc_Arg: false,
                };
                self.EmitMarkup(MarkupNode, InnerCtx, Some((OldBase, NewBaseIndent)));
            }

            if ! self.Line_Has_Content && self.Current_Col == 0
            { self.EmitIndent(Ctx.Indent_Level); }
            self.EmitRaw("]");
            return ;
        }

        // Non-detachable ContentBlock (single-line `[foo]` or edge-attached `[line1\n  line2]`):
        // Preserve Markup edges untouched, except shift list/enum/term items when opening `[` column shifted.
        let OpenHint = if ! self.Line_Has_Content { self.Prev_Line_Indent_Hint.take() } else { self.Prev_Line_Indent_Hint = None; None };
        let NewOpenCol = if Ctx.Mode == SyntaxMode::Code && ! self.Line_Has_Content && self.Current_Col == 0 && Ctx.Indent_Level > 0
        { Ctx.Indent_Level * self.Config.Indent_Width }
        else
        { self.Current_Col };

        let EdgeShiftDelta: Option<(usize, usize)> = if Node.full_text().contains('\n')
        {
            Children.iter().find(| C | C.kind() == SyntaxKind::Markup).and_then(| MarkupNode |
            {
                let HasIndentSensitiveList = MarkupNode.children().any(| M | matches!(M.kind(), SyntaxKind::ListItem | SyntaxKind::EnumItem | SyntaxKind::TermItem));
                if ! HasIndentSensitiveList
                { return None; }
                let OldOpenCol = OpenHint?;
                if NewOpenCol > OldOpenCol
                { Some((0, NewOpenCol - OldOpenCol)) }
                else if OldOpenCol > NewOpenCol
                {
                    let Diff = OldOpenCol - NewOpenCol;
                    let MinIndent = ComputeMarkupInteriorBaseIndent(MarkupNode);
                    if MinIndent >= Diff { Some((Diff, 0)) } else { None }
                }
                else
                { None }
            })
        }
        else
        { None };

        for Child in Children
        {
            if Child.kind() == SyntaxKind::Markup
            {
                let InnerCtx = Emit_Context
                {
                    Mode: SyntaxMode::Markup,
                    Indent_Level: Ctx.Indent_Level,
                    Atomic: false,
                    Hash_At_Line_Start: false,
                    Inside_Parens: false,
                    At_Stmt_Start: false,
                    In_Method_Chain: false,
                    In_Control_Header: false,
                    In_Interior_Expr: false,
                    Monolith_Only: false,
                    Allow_Unlabeled_Raw_Doc_Arg: false,
                };
                self.EmitMarkup(Child, InnerCtx, EdgeShiftDelta);
            }
            else if Child.kind() == SyntaxKind::LeftBracket
            {
                if Ctx.Mode == SyntaxMode::Code && ! self.Line_Has_Content && self.Current_Col == 0 && Ctx.Indent_Level > 0
                { self.EmitIndent(Ctx.Indent_Level); }
                self.EmitRaw("[");
            }
            else if Child.kind() == SyntaxKind::RightBracket
            {
                if EdgeShiftDelta.is_some() && ! self.Line_Has_Content && self.Current_Col == 0
                { self.EmitIndent(Ctx.Indent_Level); }
                self.EmitRaw("]");
            }
            else
            {
                self.EmitRaw( & Child.full_text());
            }
        }
    }

    // ========================================================================
    // REGIME 3: MATH MODE
    // ========================================================================

    fn EmitMathComposite(& mut self, Node: & SyntaxNode, Ctx: Emit_Context)
    {
        let Children = Node.children().as_slice();
        if Children.is_empty()
        {
            self.EmitRaw(Node.leaf_text());
            return ;
        }

        let MathCtx = Emit_Context
        {
            Mode: SyntaxMode::Math,
            Indent_Level: Ctx.Indent_Level,
            Atomic: false,
            Hash_At_Line_Start: false,
            Inside_Parens: false,
            At_Stmt_Start: false,
            In_Method_Chain: false,
            In_Control_Header: false,
            In_Interior_Expr: false,
            Monolith_Only: Ctx.Monolith_Only,
            Allow_Unlabeled_Raw_Doc_Arg: false,
        };

        let mut I = 0;
        while I < Children.len()
        {
            let Child = & Children[I];
            let CKind = Child.kind();

            if CKind == SyntaxKind::Hash
            {
                let AtLineStart = self.IsCurrentLineOnlyWhitespace();
                self.EmitRaw("#");
                if I + 1 < Children.len()
                {
                    let Next = & Children[I + 1];
                    if Next.kind().is_trivia() || Next.kind() == SyntaxKind::Error
                    {
                        I += 1;
                        continue;
                    }
                    let CodeCtx = Emit_Context
                    {
                        Mode: SyntaxMode::Code,
                        Indent_Level: Ctx.Indent_Level,
                        Atomic: true,
                        Hash_At_Line_Start: AtLineStart,
                        Inside_Parens: false,
                        At_Stmt_Start: true,
                        In_Method_Chain: false,
                        In_Control_Header: false,
                        In_Interior_Expr: false,
                        Monolith_Only: Ctx.Monolith_Only,
                        Allow_Unlabeled_Raw_Doc_Arg: false,
                    };
                    self.EmitNode(Next, CodeCtx);
                    I += 2;
                    if I < Children.len() && Children[I].kind() == SyntaxKind::Semicolon
                    {
                        self.EmitRaw(";");
                        I += 1;
                    }
                    continue;
                }
                I += 1;
                continue;
            }

            if CKind == SyntaxKind::Dollar
            {
                if I == 0 && ! self.Line_Has_Content && self.Current_Col == 0 && Ctx.Mode == SyntaxMode::Code && Ctx.Indent_Level > 0
                { self.EmitIndent(Ctx.Indent_Level); }
                self.EmitRaw("$");
            }
            else if (CKind == SyntaxKind::Named || CKind == SyntaxKind::Spread) && Node.kind() == SyntaxKind::MathArgs
            {
                self.EmitMathComposite(Child, MathCtx);
            }
            else if matches!
            (
                CKind,
                SyntaxKind::Math
                | SyntaxKind::MathFieldAccess
                | SyntaxKind::MathCall
                | SyntaxKind::MathArgs
                | SyntaxKind::MathOpening
                | SyntaxKind::MathClosing
                | SyntaxKind::MathDelimited
                | SyntaxKind::MathAttach
                | SyntaxKind::MathFrac
                | SyntaxKind::MathRoot
            )
            {
                self.EmitMathComposite(Child, MathCtx);
            }
            else if Child.kind().is_trivia()
            {
                self.EmitRaw(Child.leaf_text());
            }
            else if Child.children().len() == 0
            {
                self.EmitRaw(Child.leaf_text());
            }
            else
            {
                self.EmitNode(Child, MathCtx);
            }

            I += 1;
        }
    }

    // ========================================================================
    // REGIME 1: CODE MODE & LAFS CONTAINER ENGINE
    // ========================================================================

    fn TryRenderMonolith(& self, Node: & SyntaxNode, Mode: SyntaxMode, MaxWidth: usize) -> Option<String>
    {
        if ContainsForcedBreak(Node, Mode)
        { return None; }
        if CalculateCodeBlockDepth(Node) > self.Config.Max_Block_Depth
        { return None; }
        if CountCodeContainers(Node) > self.Config.Max_Containers_In_Monolith
        { return None; }
        if HasOversizedNestedCodeBlock(Node, self.Config.Max_Statements_In_Monolith)
        { return None; }

        let mut Trial = Typst_Cst_Emitter::New(self.Config);
        Trial.Max_Monolith_Col = MaxWidth;
        let Ctx = Emit_Context
        {
            Mode,
            Indent_Level: 0,
            Atomic: false,
            Hash_At_Line_Start: false,
            Inside_Parens: false,
            At_Stmt_Start: true,
            In_Method_Chain: false,
            In_Control_Header: false,
            In_Interior_Expr: false,
            Monolith_Only: true,
            Allow_Unlabeled_Raw_Doc_Arg: false,
        };
        Trial.EmitNode(Node, Ctx);
        if Trial.Monolith_Aborted || Trial.Output.contains('\n') || Trial.Current_Col > MaxWidth
        { None }
        else
        { Some(Trial.Output) }
    }

    fn CollectSoleChildChain<'n>(& self, Node: &'n SyntaxNode) -> Option<Vec<(Delim_Shape, &'n SyntaxNode)>>
    {
        if ! self.Config.Allow_Brace_Grouping
        { return None; }

        let mut Chain: Vec<(Delim_Shape, &'n SyntaxNode)> = Vec::new ();
        let mut Current = Node;

        loop
        {
            let Shape = match Current.kind()
            {
                SyntaxKind::CodeBlock => Delim_Shape::Brace,
                SyntaxKind::Parenthesized | SyntaxKind::Array | SyntaxKind::Dict | SyntaxKind::Destructuring => Delim_Shape::Paren,
                SyntaxKind::Params =>
                {
                    if ! Current.children().any(| C | C.kind() == SyntaxKind::LeftParen)
                    { break ; }
                    Delim_Shape::Paren
                }
                SyntaxKind::Args =>
                {
                    let HasParen = Current.children().any(| C | C.kind() == SyntaxKind::LeftParen);
                    let HasContent = Current.children().any(| C | C.kind() == SyntaxKind::ContentBlock);
                    if ! HasParen || HasContent
                    { break ; }
                    Delim_Shape::Paren
                }
                SyntaxKind::ContentBlock =>
                {
                    if IsDetachableMultilineContentBlock(Current)
                    { Delim_Shape::Bracket }
                    else
                    { break ; }
                }
                _ => break,
            };

            Chain.push((Shape, Current));

            let NextSole = Self::FindSoleLinkableChild(Current);
            match NextSole
            {
                Some(Child) => Current = Child,
                None => break,
            }
        }

        if Chain.len() >= 2
        { Some(Chain) }
        else
        { None }
    }

    fn FindSoleLinkableChild<'n>(Container: &'n SyntaxNode) -> Option<&'n SyntaxNode>
    {
        match Container.kind()
        {
            SyntaxKind::CodeBlock =>
            {
                let OuterNonWs: Vec<& SyntaxNode> = Container
                    .children()
                    .filter(| C | ! matches!(C.kind(), SyntaxKind::SpaceNoNewline | SyntaxKind::SpaceWithNewline | SyntaxKind::LeftBrace | SyntaxKind::RightBrace))
                    .collect();
                if OuterNonWs.len() != 1 || OuterNonWs[0].kind() != SyntaxKind::Code
                { return None; }
                let CodeNode = OuterNonWs[0];
                let NonWs: Vec<& SyntaxNode> = CodeNode
                    .children()
                    .filter(| C | ! matches!(C.kind(), SyntaxKind::SpaceNoNewline | SyntaxKind::SpaceWithNewline))
                    .collect();
                if NonWs.len() == 1 && Self::IsChainableInner(NonWs[0])
                { Some(NonWs[0]) }
                else
                { None }
            }
            SyntaxKind::Parenthesized | SyntaxKind::Array | SyntaxKind::Params | SyntaxKind::Destructuring | SyntaxKind::Args =>
            {
                let NonWs: Vec<& SyntaxNode> = Container
                    .children()
                    .filter(| C | ! matches!(C.kind(), SyntaxKind::SpaceNoNewline | SyntaxKind::SpaceWithNewline | SyntaxKind::LeftParen | SyntaxKind::RightParen))
                    .collect();
                if NonWs.len() == 1 && Self::IsChainableInner(NonWs[0])
                { Some(NonWs[0]) }
                else
                { None }
            }
            SyntaxKind::Dict =>
            {
                // Dict with leading colon `(: ...)` or `Named`/`Keyed` cannot be an outer sole-child link
                None
            }
            _ => None,
        }
    }

    fn IsChainableInner(Node: & SyntaxNode) -> bool
    {
        match Node.kind()
        {
            SyntaxKind::CodeBlock
            | SyntaxKind::Parenthesized
            | SyntaxKind::Array
            | SyntaxKind::Dict
            | SyntaxKind::Destructuring => true,
            SyntaxKind::Params => Node.children().any(| C | C.kind() == SyntaxKind::LeftParen),
            SyntaxKind::Args => Node.children().any(| C | C.kind() == SyntaxKind::LeftParen)
                && ! Node.children().any(| C | C.kind() == SyntaxKind::ContentBlock),
            SyntaxKind::ContentBlock => IsDetachableMultilineContentBlock(Node),
            _ => false,
        }
    }

    fn TryRenderParenSliceMonolith(& self, Node: & SyntaxNode, MaxWidth: usize) -> Option<String>
    {
        if Node.kind() == SyntaxKind::Params && ! Node.children().any(| C | C.kind() == SyntaxKind::LeftParen)
        {
            return self.TryRenderMonolith(Node, SyntaxMode::Code, MaxWidth);
        }
        if Node.kind() != SyntaxKind::Args
        {
            return self.TryRenderMonolith(Node, SyntaxMode::Code, MaxWidth);
        }

        let Children = Node.children().as_slice();
        let EndIdx = Children.iter().rposition(| C | C.kind() == SyntaxKind::RightParen)?;
        let Slice = & Children[..= EndIdx];

        let mut TotalContainers = 1usize;
        for Child in Slice
        {
            if ContainsForcedBreak(Child, SyntaxMode::Code)
            { return None; }
            if CalculateCodeBlockDepth(Child) > self.Config.Max_Block_Depth
            { return None; }
            if HasOversizedNestedCodeBlock(Child, self.Config.Max_Statements_In_Monolith)
            { return None; }
            TotalContainers += CountCodeContainers(Child);
        }
        if TotalContainers > self.Config.Max_Containers_In_Monolith
        { return None; }

        let mut Trial = Typst_Cst_Emitter::New(self.Config);
        Trial.Max_Monolith_Col = MaxWidth;
        let Ctx = Emit_Context
        {
            Mode: SyntaxMode::Code,
            Indent_Level: 0,
            Atomic: false,
            Hash_At_Line_Start: false,
            Inside_Parens: true,
            At_Stmt_Start: true,
            In_Method_Chain: false,
            In_Control_Header: false,
            In_Interior_Expr: false,
            Monolith_Only: true,
            Allow_Unlabeled_Raw_Doc_Arg: false,
        };
        Trial.EmitContainerAsMonolith(Node, Ctx);
        if Trial.Monolith_Aborted || Trial.Output.contains('\n') || Trial.Current_Col > MaxWidth
        { None }
        else
        { Some(Trial.Output) }
    }

    fn EmitCodeContainer(& mut self, Node: & SyntaxNode, Ctx: Emit_Context, Detachable: bool)
    {
        let Kind = Node.kind();
        if Kind == SyntaxKind::Params && ! Node.children().any(| C | C.kind() == SyntaxKind::LeftParen)
        {
            for Child in Node.children()
            {
                if ! matches!(Child.kind(), SyntaxKind::SpaceNoNewline | SyntaxKind::SpaceWithNewline)
                { self.EmitNode(Child, Ctx); }
            }
            return ;
        }
        let Shape = if Kind == SyntaxKind::CodeBlock { Delim_Shape::Brace } else { Delim_Shape::Paren };

        // 1. Monolith First
        if Ctx.Monolith_Only
        {
            self.EmitContainerAsMonolith(Node, Ctx);
            return ;
        }

        let EffectiveDetachable = Detachable
            && (! Ctx.Atomic || Ctx.Hash_At_Line_Start || Ctx.Inside_Parens)
            && (! Ctx.In_Control_Header || Ctx.Inside_Parens);

        let CurrentStart = self.EffectiveStartCol(Ctx.Indent_Level);
        let Remaining = self.Config.Canvas_Width.saturating_sub(CurrentStart);
        let MaxTry = Remaining.max(self.Config.Canvas_Width.saturating_sub(Ctx.Indent_Level * self.Config.Indent_Width));
        if let Some(Mono) = self.TryRenderParenSliceMonolith(Node, MaxTry)
        {
            // Keep compact single-line inline `#func(...)` calls in Markup prose intact even if preceding prose pushes past Canvas_Width.
            let IsInlineMarkupAtomic = Ctx.Atomic && ! Ctx.Hash_At_Line_Start && ! Ctx.Inside_Parens && ! Node.full_text().contains('\n');
            // Check whether Mono fits on the *current* line vs needing a newline before detached opener!
            if CurrentStart + Mono.chars().count() <= self.Config.Canvas_Width || IsInlineMarkupAtomic
            {
                self.EmitCodeRaw( & Mono, Ctx.Indent_Level);
                return ;
            }
            // If it's a pure data/code container (not Args, 0 statements, fits at Indent_Level) and Detachable,
            // check if putting it on its own line at `Indent_Level` fits cleanly.
            if EffectiveDetachable && Kind != SyntaxKind::Args && CountCodeStatements(Node) == 0 && (Ctx.Indent_Level * self.Config.Indent_Width) + Mono.chars().count() <= self.Config.Canvas_Width
            {
                self.EnsureCodeNewline();
                self.EmitIndent(Ctx.Indent_Level);
                self.EmitRaw( & Mono);
                return ;
            }
        }

        // 2. State 2: Container Grouping / Simplified Symmetry (Sole-Child Chain)
        // Inside `Contextual`, `ShowRule` transforms, and arrow `Closure` bodies (or any interior call without
        // statement-start / paren context), `typst-syntax`'s `is_valid_lafs_call` requires a direct call signal
        // (`SpaceWithNewline`, `Comma`, `Named`, etc.) inside detached `Args`, so `Args` must expand directly.
        let AllowGrouping = EffectiveDetachable
            && ! (Kind == SyntaxKind::Args && (Ctx.In_Interior_Expr || (! Ctx.Inside_Parens && ! Ctx.At_Stmt_Start)));
        if AllowGrouping
        {
            if let Some(Chain) = self.CollectSoleChildChain(Node)
            {
                let OpenRun: String = Chain.iter().map(| (S, _) | S.Open()).collect();
                let CloseRun: String = Chain.iter().rev().map(| (S, _) | S.Close()).collect();
                let (InnerShape, Innermost) = * Chain.last().unwrap();

                if ! (Ctx.Atomic && ( ! self.Line_Has_Content || self.Output.ends_with('#')))
                {
                    self.EnsureCodeNewline();
                }
                self.EmitIndent(Ctx.Indent_Level);
                self.EmitRaw( & OpenRun);

                if InnerShape == Delim_Shape::Bracket
                {
                    let NewBaseIndent = (Ctx.Indent_Level + 1) * self.Config.Indent_Width;
                    if let Some(MarkupNode) = Innermost.children().find(| C | C.kind() == SyntaxKind::Markup)
                    {
                        let OldBase = ComputeMarkupInteriorBaseIndent(MarkupNode);
                        let InnerCtx = Emit_Context
                        {
                            Mode: SyntaxMode::Markup,
                            Indent_Level: Ctx.Indent_Level + 1,
                            Atomic: false,
                            Hash_At_Line_Start: false,
                            Inside_Parens: false,
                            At_Stmt_Start: false,
                            In_Method_Chain: false,
                            In_Control_Header: false,
                            In_Interior_Expr: false,
                            Monolith_Only: false,
                            Allow_Unlabeled_Raw_Doc_Arg: false,
                        };
                        self.EmitMarkup(MarkupNode, InnerCtx, Some((OldBase, NewBaseIndent)));
                    }
                    if ! self.Line_Has_Content && self.Current_Col == 0
                    { self.EmitIndent(Ctx.Indent_Level); }
                    self.EmitRaw( & CloseRun);
                    return ;
                }

                self.WriteCodeNewline();
                let InnerCtx = Emit_Context
                {
                    Mode: SyntaxMode::Code,
                    Indent_Level: Ctx.Indent_Level + 1,
                    Atomic: false,
                    Hash_At_Line_Start: false,
                    Inside_Parens: Innermost.kind() != SyntaxKind::CodeBlock,
                    At_Stmt_Start: true,
                    In_Method_Chain: false,
                    In_Control_Header: false,
                    In_Interior_Expr: false,
                    Monolith_Only: false,
                    Allow_Unlabeled_Raw_Doc_Arg: false,
                };
                self.EmitContainerInteriorExpanded(Innermost, InnerCtx);
                self.EnsureCodeNewline();
                self.EmitIndent(Ctx.Indent_Level);
                self.EmitRaw( & CloseRun);
                return ;
            }
        }

        // 3. State 3: Expanded Symmetry (or attached opener if non-detachable)
        if EffectiveDetachable
        {
            let JustAfterHash = Ctx.Atomic && self.Output.ends_with('#');
            if ! JustAfterHash
            { self.EnsureCodeNewline(); }
            self.EmitIndent(Ctx.Indent_Level);
            self.EmitRaw(Shape.Open());
        }
        else
        {
            self.EmitRaw(Shape.Open());
        }
        self.WriteCodeNewline();

        let InnerCtx = Emit_Context
        {
            Mode: SyntaxMode::Code,
            Indent_Level: Ctx.Indent_Level + 1,
            Atomic: false,
            Hash_At_Line_Start: false,
            Inside_Parens: Kind != SyntaxKind::CodeBlock,
            At_Stmt_Start: true,
            In_Method_Chain: false,
            In_Control_Header: false,
            In_Interior_Expr: false,
            Monolith_Only: false,
            Allow_Unlabeled_Raw_Doc_Arg: Kind == SyntaxKind::Args && Ctx.Allow_Unlabeled_Raw_Doc_Arg,
        };
        self.EmitContainerInteriorExpanded(Node, InnerCtx);

        self.EnsureCodeNewline();
        self.EmitIndent(Ctx.Indent_Level);
        self.EmitRaw(Shape.Close());
    }

    fn EmitContainerAsMonolith(& mut self, Node: & SyntaxNode, Ctx: Emit_Context)
    {
        let Kind = Node.kind();
        match Kind
        {
            SyntaxKind::CodeBlock =>
            {
                let Children = Node.children().as_slice();
                let StartIdx = Children.iter().position(| C | C.kind() == SyntaxKind::LeftBrace).map_or(0, | P | P + 1);
                let EndIdx = Children.iter().rposition(| C | C.kind() == SyntaxKind::RightBrace).unwrap_or(Children.len());
                let Interior = & Children[StartIdx..EndIdx];

                let HasContent = Interior.iter().any(| Ch |
                {
                    if Ch.kind() == SyntaxKind::Code
                    { Ch.children().any(| C2 | ! matches!(C2.kind(), SyntaxKind::SpaceNoNewline | SyntaxKind::SpaceWithNewline | SyntaxKind::LineComment)) }
                    else
                    { ! matches!(Ch.kind(), SyntaxKind::SpaceNoNewline | SyntaxKind::SpaceWithNewline | SyntaxKind::LineComment) }
                });
                self.EmitCodeRaw("{", Ctx.Indent_Level);
                if HasContent
                {
                    self.EmitRaw(" ");
                    let mut FirstItem = true;
                    for Ch in Interior
                    {
                        match Ch.kind()
                        {
                            SyntaxKind::SpaceNoNewline | SyntaxKind::SpaceWithNewline => {}
                            SyntaxKind::BlockComment =>
                            {
                                if ! FirstItem { self.EmitSpaceInCode(); }
                                self.EmitRaw(Ch.leaf_text());
                                FirstItem = false;
                            }
                            SyntaxKind::Code =>
                            {
                                let HadCodeItems = Ch.children().any(| C2 | ! matches!(C2.kind(), SyntaxKind::SpaceNoNewline | SyntaxKind::SpaceWithNewline));
                                if HadCodeItems
                                {
                                    if ! FirstItem { self.EmitSpaceInCode(); }
                                    self.EmitCodeSequenceMonolith(Ch, Ctx);
                                    FirstItem = false;
                                }
                            }
                            SyntaxKind::LineComment => { self.Monolith_Aborted = true; return ; }
                            _ =>
                            {
                                if ! FirstItem { self.EmitSpaceInCode(); }
                                self.EmitNode(Ch, Ctx);
                                FirstItem = false;
                            }
                        }
                    }
                    self.TrimCodeTrailingSpaceBeforePunct();
                    self.EmitRaw(" ");
                }
                self.EmitRaw("}");
            }
            SyntaxKind::Parenthesized =>
            {
                self.EmitCodeRaw("(", Ctx.Indent_Level);
                for Child in Node.children()
                {
                    if matches!(Child.kind(), SyntaxKind::LeftParen | SyntaxKind::RightParen | SyntaxKind::SpaceNoNewline | SyntaxKind::SpaceWithNewline)
                    { continue ; }
                    self.EmitNode(Child, Emit_Context { Inside_Parens: true, Atomic: false, In_Interior_Expr: false, ..Ctx });
                }
                self.EmitRaw(")");
            }
            SyntaxKind::Array | SyntaxKind::Dict | SyntaxKind::Params | SyntaxKind::Destructuring | SyntaxKind::Args =>
            {
                self.EmitParenListMonolith(Node, Ctx);
            }
            _ => {}
        }
    }

    fn EmitParenListMonolith(& mut self, Node: & SyntaxNode, Ctx: Emit_Context)
    {
        let Kind = Node.kind();
        let Children = Node.children().as_slice();
        let StartIdx = Children.iter().position(| C | C.kind() == SyntaxKind::LeftParen).map_or(0, | P | P + 1);
        let EndIdx = Children.iter().rposition(| C | C.kind() == SyntaxKind::RightParen).unwrap_or(Children.len());
        let Slice = & Children[StartIdx..EndIdx];

        let HasLeadingColon = Kind == SyntaxKind::Dict && Slice.iter().any(| C | C.kind() == SyntaxKind::Colon);
        let ItemsAndComments: Vec<& SyntaxNode> = Slice
            .iter()
            .filter(| C | ! matches!(C.kind(), SyntaxKind::SpaceNoNewline | SyntaxKind::SpaceWithNewline | SyntaxKind::Comma | SyntaxKind::Colon))
            .collect();
        let RealItemCount = ItemsAndComments.iter().filter(| C | C.kind() != SyntaxKind::BlockComment).count();
        let FirstRealIsSpread = ItemsAndComments.iter().find(| C | C.kind() != SyntaxKind::BlockComment).is_some_and(| C | C.kind() == SyntaxKind::Spread);

        if Kind == SyntaxKind::Dict && HasLeadingColon && ItemsAndComments.is_empty()
        {
            self.EmitCodeRaw("(:)", Ctx.Indent_Level);
            return ;
        }
        if ItemsAndComments.is_empty()
        {
            self.EmitCodeRaw("()", Ctx.Indent_Level);
            return ;
        }

        self.EmitCodeRaw("(", Ctx.Indent_Level);
        if HasLeadingColon
        {
            self.EmitRaw(": ");
        }

        let ItemCtx = Emit_Context
        {
            Mode: SyntaxMode::Code,
            Indent_Level: Ctx.Indent_Level,
            Atomic: false,
            Hash_At_Line_Start: false,
            Inside_Parens: true,
            At_Stmt_Start: true,
            In_Method_Chain: false,
            In_Control_Header: false,
            In_Interior_Expr: false,
            Monolith_Only: true,
            Allow_Unlabeled_Raw_Doc_Arg: false,
        };

        let MustKeepSingleTrailingComma = matches!(Kind, SyntaxKind::Array | SyntaxKind::Destructuring)
            && RealItemCount == 1
            && ! FirstRealIsSpread;

        let mut EmittedRealItems = 0usize;
        let mut NeedCommaBeforeNextRealItem = false;
        for Token in & ItemsAndComments
        {
            if Token.kind() == SyntaxKind::BlockComment
            {
                if NeedCommaBeforeNextRealItem
                {
                    self.EmitRaw(", ");
                    NeedCommaBeforeNextRealItem = false;
                }
                else if EmittedRealItems > 0 || HasLeadingColon
                {
                    self.EmitSpaceInCode();
                }
                self.EmitRaw(Token.leaf_text());
                if EmittedRealItems == 0
                { self.EmitRaw(" "); }
                continue;
            }

            if NeedCommaBeforeNextRealItem
            {
                self.EmitRaw(", ");
            }
            self.EmitNode(Token, ItemCtx);
            EmittedRealItems += 1;
            NeedCommaBeforeNextRealItem = true;
        }

        if MustKeepSingleTrailingComma
        { self.EmitRaw(","); }

        self.EmitRaw(")");
    }

    fn EmitContainerInteriorExpanded(& mut self, Node: & SyntaxNode, InnerCtx: Emit_Context)
    {
        let Kind = Node.kind();
        if Kind == SyntaxKind::CodeBlock
        {
            let Children = Node.children().as_slice();
            let StartIdx = Children.iter().position(| C | C.kind() == SyntaxKind::LeftBrace).map_or(0, | P | P + 1);
            let EndIdx = Children.iter().rposition(| C | C.kind() == SyntaxKind::RightBrace).unwrap_or(Children.len());
            let mut BlankLinesPending = 0usize;
            let mut FirstEmitted = false;
            for Child in & Children[StartIdx..EndIdx]
            {
                match Child.kind()
                {
                    SyntaxKind::SpaceNoNewline => {}
                    SyntaxKind::SpaceWithNewline =>
                    {
                        self.Prev_Line_Indent_Hint = Some(ComputeTrailIndentWidth(Child.leaf_text(), self.Config));
                        let Nls = CountNewlinesInText(Child.leaf_text());
                        if Nls >= 2 && FirstEmitted
                        { BlankLinesPending = (Nls - 1).min(self.Config.Max_Blank_Lines); }
                    }
                    SyntaxKind::LineComment =>
                    {
                        self.Prev_Line_Indent_Hint = None;
                        self.EnsureCodeNewline();
                        if BlankLinesPending > 0
                        { self.EmitCodeBlankLine(); }
                        BlankLinesPending = 0;
                        self.EmitIndent(InnerCtx.Indent_Level);
                        self.EmitRaw(Child.leaf_text());
                        self.WriteCodeNewline();
                        FirstEmitted = true;
                    }
                    SyntaxKind::BlockComment =>
                    {
                        self.EnsureCodeNewline();
                        if BlankLinesPending > 0
                        { self.EmitCodeBlankLine(); }
                        BlankLinesPending = 0;
                        self.EmitIndent(InnerCtx.Indent_Level);
                        self.EmitRaw(Child.leaf_text());
                        FirstEmitted = true;
                    }
                    SyntaxKind::Code =>
                    {
                        if BlankLinesPending > 0
                        { self.EmitCodeBlankLine(); }
                        BlankLinesPending = 0;
                        self.EmitCodeSequence(Child, InnerCtx);
                        FirstEmitted = true;
                    }
                    _ =>
                    {
                        if BlankLinesPending > 0
                        { self.EmitCodeBlankLine(); }
                        BlankLinesPending = 0;
                        self.EnsureCodeNewline();
                        self.EmitIndent(InnerCtx.Indent_Level);
                        self.EmitNode(Child, InnerCtx);
                        self.Prev_Line_Indent_Hint = None;
                        FirstEmitted = true;
                    }
                }
            }
            return ;
        }

        if Kind == SyntaxKind::Parenthesized
        {
            self.EmitExpandedSingleChildContainer(Node, InnerCtx);
            return ;
        }

        if matches!(Kind, SyntaxKind::Array | SyntaxKind::Dict | SyntaxKind::Params | SyntaxKind::Destructuring | SyntaxKind::Args)
        {
            self.EmitExpandedCommaList(Node, InnerCtx);
        }
    }

    fn EmitExpandedSingleChildContainer(& mut self, Node: & SyntaxNode, InnerCtx: Emit_Context)
    {
        let Children = Node.children().as_slice();
        let mut BlankLinesPending = 0usize;
        for Child in Children
        {
            match Child.kind()
            {
                SyntaxKind::LeftParen | SyntaxKind::RightParen | SyntaxKind::SpaceNoNewline => {}
                SyntaxKind::SpaceWithNewline =>
                {
                    self.Prev_Line_Indent_Hint = Some(ComputeTrailIndentWidth(Child.leaf_text(), self.Config));
                    let Nls = CountNewlinesInText(Child.leaf_text());
                    if Nls >= 2
                    { BlankLinesPending = (Nls - 1).min(self.Config.Max_Blank_Lines); }
                }
                SyntaxKind::LineComment =>
                {
                    self.Prev_Line_Indent_Hint = None;
                    if self.Line_Has_Content
                    { self.EmitSpaceInCode(); }
                    else
                    {
                        if BlankLinesPending > 0
                        { self.EmitCodeBlankLine(); BlankLinesPending = 0; }
                        self.EmitIndent(InnerCtx.Indent_Level);
                    }
                    self.EmitRaw(Child.leaf_text());
                    self.WriteCodeNewline();
                }
                SyntaxKind::BlockComment =>
                {
                    if BlankLinesPending > 0 && ! self.Line_Has_Content
                    { self.EmitCodeBlankLine(); }
                    BlankLinesPending = 0;
                    if self.Line_Has_Content
                    { self.EmitSpaceInCode(); }
                    else
                    { self.EmitIndent(InnerCtx.Indent_Level); }
                    self.EmitRaw(Child.leaf_text());
                }
                _ =>
                {
                    if BlankLinesPending > 0
                    { self.EmitCodeBlankLine(); }
                    BlankLinesPending = 0;
                    self.EnsureCodeNewline();
                    self.EmitIndent(InnerCtx.Indent_Level);
                    self.EmitNode(Child, InnerCtx);
                    self.Prev_Line_Indent_Hint = None;
                }
            }
        }
    }

    fn EmitExpandedCommaList(& mut self, Node: & SyntaxNode, InnerCtx: Emit_Context)
    {
        let Kind = Node.kind();
        let Children = Node.children().as_slice();

        // Collect all nodes strictly between LeftParen and RightParen
        let StartIdx = Children.iter().position(| C | C.kind() == SyntaxKind::LeftParen).map_or(0, | P | P + 1);
        let EndIdx = Children.iter().rposition(| C | C.kind() == SyntaxKind::RightParen).unwrap_or(Children.len());
        let Slice = & Children[StartIdx..EndIdx];

        let mut I = 0;
        let mut BlankLinesPending = 0usize;
        let mut FirstEmitted = false;

        while I < Slice.len()
        {
            let Child = & Slice[I];
            let CKind = Child.kind();

            match CKind
            {
                SyntaxKind::SpaceNoNewline => { I += 1; continue ; }
                SyntaxKind::SpaceWithNewline =>
                {
                    self.Prev_Line_Indent_Hint = Some(ComputeTrailIndentWidth(Child.leaf_text(), self.Config));
                    let Nls = CountNewlinesInText(Child.leaf_text());
                    if Nls >= 2 && FirstEmitted
                    { BlankLinesPending = (Nls - 1).min(self.Config.Max_Blank_Lines); }
                    I += 1;
                    continue ;
                }
                SyntaxKind::Colon if Kind == SyntaxKind::Dict =>
                {
                    self.Prev_Line_Indent_Hint = None;
                    self.EnsureCodeNewline();
                    self.EmitIndent(InnerCtx.Indent_Level);
                    self.EmitRaw(":");
                    FirstEmitted = true;
                    I += 1;
                    continue ;
                }
                SyntaxKind::LineComment =>
                {
                    self.Prev_Line_Indent_Hint = None;
                    // If no newline preceded this comment and Line_Has_Content is true, keep it trailing on the same line.
                    let HadNewlineBefore = I > 0 && Slice[I - 1].kind() == SyntaxKind::SpaceWithNewline;
                    if HadNewlineBefore || ! self.Line_Has_Content
                    {
                        self.EnsureCodeNewline();
                        if BlankLinesPending > 0
                        { self.EmitCodeBlankLine(); }
                        BlankLinesPending = 0;
                        self.EmitIndent(InnerCtx.Indent_Level);
                    }
                    else
                    {
                        self.EmitSpaceInCode();
                    }
                    self.EmitRaw(Child.leaf_text());
                    self.WriteCodeNewline();
                    FirstEmitted = true;
                    I += 1;
                    continue ;
                }
                SyntaxKind::BlockComment =>
                {
                    let HadNewlineBefore = I > 0 && Slice[I - 1].kind() == SyntaxKind::SpaceWithNewline;
                    if HadNewlineBefore || ! self.Line_Has_Content
                    {
                        self.EnsureCodeNewline();
                        if BlankLinesPending > 0
                        { self.EmitCodeBlankLine(); }
                        BlankLinesPending = 0;
                        self.EmitIndent(InnerCtx.Indent_Level);
                    }
                    else
                    {
                        self.EmitSpaceInCode();
                    }
                    self.EmitRaw(Child.leaf_text());
                    FirstEmitted = true;
                    I += 1;
                    continue ;
                }
                SyntaxKind::Comma =>
                {
                    // Handled when emitting the preceding item, or emit if orphan
                    I += 1;
                    continue ;
                }
                _ => {}
            }

            // Item expression (pos/named/keyed/spread/param/import-items)
            self.EnsureCodeNewline();
            if BlankLinesPending > 0
            { self.EmitCodeBlankLine(); }
            BlankLinesPending = 0;

            self.EmitIndent(InnerCtx.Indent_Level);
            let ItemCtx = Emit_Context
            {
                Allow_Unlabeled_Raw_Doc_Arg: Kind == SyntaxKind::Args
                    && InnerCtx.Allow_Unlabeled_Raw_Doc_Arg
                    && matches!(Child.kind(), SyntaxKind::Raw | SyntaxKind::Named),
                ..InnerCtx
            };
            self.EmitNode(Child, ItemCtx);
            self.Prev_Line_Indent_Hint = None;

            // Look ahead past inline spaces/block-comments for Comma and inline LineComment
            let mut J = I + 1;
            let mut FoundComma = false;
            while J < Slice.len()
            {
                let Look = & Slice[J];
                match Look.kind()
                {
                    SyntaxKind::SpaceNoNewline => { J += 1; }
                    SyntaxKind::BlockComment =>
                    {
                        self.EmitSpaceInCode();
                        self.EmitRaw(Look.leaf_text());
                        J += 1;
                    }
                    SyntaxKind::Comma =>
                    {
                        FoundComma = true;
                        J += 1;
                        break ;
                    }
                    _ => break,
                }
            }

            // Emit comma cleanly after item (for ImportItems inside ModuleImport parens, comma is valid; for Array/Dict/Args/Params/Destructuring, comma is always valid and idempotent)
            let _ = FoundComma;
            if Kind != SyntaxKind::Parenthesized
            {
                self.TrimCodeTrailingSpaceBeforePunct();
                self.EmitRaw(",");
            }

            // Check if a trailing same-line LineComment or BlockComment follows on the same line after Comma
            while J < Slice.len()
            {
                match Slice[J].kind()
                {
                    SyntaxKind::SpaceNoNewline => { J += 1; }
                    SyntaxKind::BlockComment =>
                    {
                        self.EmitSpaceInCode();
                        self.EmitRaw(Slice[J].leaf_text());
                        J += 1;
                    }
                    SyntaxKind::LineComment =>
                    {
                        self.EmitSpaceInCode();
                        self.EmitRaw(Slice[J].leaf_text());
                        J += 1;
                        break ;
                    }
                    _ => break,
                }
            }

            self.WriteCodeNewline();
            FirstEmitted = true;
            I = J;
        }
    }

    fn EmitCodeSequenceMonolith(& mut self, CodeNode: & SyntaxNode, Ctx: Emit_Context)
    {
        let Children = CodeNode.children().as_slice();
        let StmtCtx = Emit_Context
        {
            Mode: SyntaxMode::Code,
            Indent_Level: Ctx.Indent_Level,
            Atomic: false,
            Hash_At_Line_Start: false,
            Inside_Parens: false,
            At_Stmt_Start: true,
            In_Method_Chain: false,
            In_Control_Header: false,
            In_Interior_Expr: false,
            Monolith_Only: true,
            Allow_Unlabeled_Raw_Doc_Arg: false,
        };

        let mut EmittedExprCount = 0usize;
        let mut NeedSemiBeforeNextExpr = false;
        let mut EndedWithSemicolon = false;

        for Child in Children
        {
            match Child.kind()
            {
                SyntaxKind::SpaceNoNewline | SyntaxKind::SpaceWithNewline => {}
                SyntaxKind::LineComment =>
                {
                    self.Monolith_Aborted = true;
                    return ;
                }
                SyntaxKind::BlockComment =>
                {
                    if NeedSemiBeforeNextExpr
                    {
                        self.TrimCodeTrailingSpaceBeforePunct();
                        self.EmitRaw("; ");
                        NeedSemiBeforeNextExpr = false;
                        EndedWithSemicolon = true;
                    }
                    else if EmittedExprCount > 0 || self.Line_Has_Content
                    {
                        self.EmitSpaceInCode();
                    }
                    self.EmitRaw(Child.leaf_text());
                    self.EmitSpaceInCode();
                }
                SyntaxKind::Semicolon =>
                {
                    if EmittedExprCount > 0 && ! EndedWithSemicolon
                    {
                        self.TrimCodeTrailingSpaceBeforePunct();
                        self.EmitRaw(";");
                        EndedWithSemicolon = true;
                        NeedSemiBeforeNextExpr = false;
                    }
                }
                _ =>
                {
                    if NeedSemiBeforeNextExpr
                    {
                        self.TrimCodeTrailingSpaceBeforePunct();
                        self.EmitRaw("; ");
                    }
                    else if EndedWithSemicolon
                    {
                        self.EmitSpaceInCode();
                    }
                    self.EmitNode(Child, StmtCtx);
                    EmittedExprCount += 1;
                    NeedSemiBeforeNextExpr = true;
                    EndedWithSemicolon = false;
                }
            }
        }
    }

    fn EmitCodeSequence(& mut self, CodeNode: & SyntaxNode, Ctx: Emit_Context)
    {
        if Ctx.Monolith_Only
        {
            self.EmitCodeSequenceMonolith(CodeNode, Ctx);
            return ;
        }

        let Children = CodeNode.children().as_slice();
        let mut I = 0;
        let mut BlankLinesPending = 0usize;
        let mut FirstEmitted = false;

        let StmtCtx = Emit_Context
        {
            Mode: SyntaxMode::Code,
            Indent_Level: Ctx.Indent_Level,
            Atomic: false,
            Hash_At_Line_Start: false,
            Inside_Parens: false,
            At_Stmt_Start: true,
            In_Method_Chain: false,
            In_Control_Header: false,
            In_Interior_Expr: false,
            Monolith_Only: false,
            Allow_Unlabeled_Raw_Doc_Arg: false,
        };

        while I < Children.len()
        {
            let Child = & Children[I];
            let CKind = Child.kind();

            match CKind
            {
                SyntaxKind::SpaceNoNewline => { I += 1; continue ; }
                SyntaxKind::SpaceWithNewline =>
                {
                    self.Prev_Line_Indent_Hint = Some(ComputeTrailIndentWidth(Child.leaf_text(), self.Config));
                    let Nls = CountNewlinesInText(Child.leaf_text());
                    if Nls >= 2 && FirstEmitted
                    { BlankLinesPending = (Nls - 1).min(self.Config.Max_Blank_Lines); }
                    I += 1;
                    continue ;
                }
                SyntaxKind::Semicolon =>
                {
                    self.Prev_Line_Indent_Hint = None;
                    self.TrimCodeTrailingSpaceBeforePunct();
                    self.EmitRaw(";");
                    I += 1;
                    continue ;
                }
                SyntaxKind::LineComment =>
                {
                    self.Prev_Line_Indent_Hint = None;
                    let HadNewlineBefore = I > 0 && Children[I - 1].kind() == SyntaxKind::SpaceWithNewline;
                    if HadNewlineBefore || ! self.Line_Has_Content
                    {
                        self.EnsureCodeNewline();
                        if BlankLinesPending > 0
                        { self.EmitCodeBlankLine(); }
                        BlankLinesPending = 0;
                        self.EmitIndent(Ctx.Indent_Level);
                    }
                    else
                    {
                        self.EmitSpaceInCode();
                    }
                    self.EmitRaw(Child.leaf_text());
                    self.WriteCodeNewline();
                    FirstEmitted = true;
                    I += 1;
                    continue ;
                }
                SyntaxKind::BlockComment =>
                {
                    let HadNewlineBefore = I > 0 && Children[I - 1].kind() == SyntaxKind::SpaceWithNewline;
                    if HadNewlineBefore || ! self.Line_Has_Content
                    {
                        self.EnsureCodeNewline();
                        if BlankLinesPending > 0
                        { self.EmitCodeBlankLine(); }
                        BlankLinesPending = 0;
                        self.EmitIndent(Ctx.Indent_Level);
                    }
                    else
                    {
                        self.EmitSpaceInCode();
                    }
                    self.EmitRaw(Child.leaf_text());
                    FirstEmitted = true;
                    I += 1;
                    continue ;
                }
                _ => {}
            }

            self.EnsureCodeNewline();
            if BlankLinesPending > 0
            { self.EmitCodeBlankLine(); }
            BlankLinesPending = 0;

            self.EmitIndent(Ctx.Indent_Level);
            self.EmitNode(Child, StmtCtx);
            self.Prev_Line_Indent_Hint = None;

            // Check for directly trailing `;` and same-line comments
            let mut J = I + 1;
            let mut SawSemicolon = false;
            while J < Children.len()
            {
                match Children[J].kind()
                {
                    SyntaxKind::SpaceNoNewline => { J += 1; }
                    SyntaxKind::Semicolon =>
                    {
                        self.TrimCodeTrailingSpaceBeforePunct();
                        self.EmitRaw(";");
                        SawSemicolon = true;
                        J += 1;
                    }
                    SyntaxKind::BlockComment =>
                    {
                        self.EmitSpaceInCode();
                        self.EmitRaw(Children[J].leaf_text());
                        J += 1;
                    }
                    SyntaxKind::LineComment =>
                    {
                        self.EmitSpaceInCode();
                        self.EmitRaw(Children[J].leaf_text());
                        J += 1;
                        break ;
                    }
                    _ => break,
                }
            }

            if ! SawSemicolon && (! self.Config.Preserve_Empty_Lines || self.Config.Max_Blank_Lines == 0) && NextCodeItemStartsWithBracketOrParen( & Children[J..])
            {
                self.TrimCodeTrailingSpaceBeforePunct();
                self.EmitRaw(";");
            }

            FirstEmitted = true;
            I = J;
        }
    }

    // ========================================================================
    // SPECIFIC CODE COMPOSITE HANDLERS
    // ========================================================================

    fn EmitArgs(& mut self, Node: & SyntaxNode, Ctx: Emit_Context, DetachableParen: bool)
    {
        let Children = Node.children().as_slice();
        let HasParen = Children.iter().any(| C | C.kind() == SyntaxKind::LeftParen);

        if HasParen
        {
            // Emit paren portion via EmitCodeContainer
            self.EmitCodeContainer(Node, Ctx, DetachableParen);
        }

        // Emit any trailing ContentBlock arguments `[...]`
        let ContentStart = if HasParen
        { Children.iter().rposition(| C | C.kind() == SyntaxKind::RightParen).map_or(0, | P | P + 1) }
        else
        { 0 };

        // Inside `Contextual`, `ShowRule` transforms, and arrow `Closure` bodies, `typst-syntax` evaluates the
        // body as an interior expr (`StopParBreak` without advancing `stmt_node_start`), so trailing `[...]`
        // cannot detach onto a newline (`at_bracket` / `allow_newline_bracket` reject `\n[`).
        let AllowContentBreak = (! Ctx.Atomic || Ctx.Hash_At_Line_Start)
            && (Ctx.Inside_Parens || Ctx.At_Stmt_Start)
            && ! Ctx.In_Interior_Expr;

        for Child in & Children[ContentStart..]
        {
            match Child.kind()
            {
                SyntaxKind::SpaceNoNewline | SyntaxKind::SpaceWithNewline => {}
                SyntaxKind::LineComment =>
                {
                    self.EmitSpaceInCode();
                    self.EmitRaw(Child.leaf_text());
                    self.WriteCodeNewline();
                }
                SyntaxKind::BlockComment =>
                {
                    self.EmitSpaceInCode();
                    self.EmitRaw(Child.leaf_text());
                }
                SyntaxKind::ContentBlock =>
                {
                    if Ctx.Monolith_Only
                    {
                        self.EmitContentBlock(Child, Ctx);
                    }
                    else if IsDetachableMultilineContentBlock(Child) && AllowContentBreak
                    {
                        self.EnsureCodeNewline();
                        self.EmitContentBlock(Child, Emit_Context { Atomic: false, Allow_Unlabeled_Raw_Doc_Arg: false, ..Ctx });
                    }
                    else
                    {
                        self.EmitContentBlock(Child, Emit_Context { Atomic: false, Allow_Unlabeled_Raw_Doc_Arg: false, ..Ctx });
                    }
                }
                _ => self.EmitNode(Child, Emit_Context { Allow_Unlabeled_Raw_Doc_Arg: false, ..Ctx }),
            }
        }
    }

    fn EmitFuncCall(& mut self, Node: & SyntaxNode, Ctx: Emit_Context)
    {
        let Children = Node.children().as_slice();
        let Some(Callee) = Children.first()
        else
        { return ; };

        let DetachableCall = (! Ctx.Atomic || Ctx.Hash_At_Line_Start)
            && (Ctx.Inside_Parens || Ctx.At_Stmt_Start)
            && Callee.kind() != SyntaxKind::FuncCall;

        let CalleeCtx = Emit_Context
        {
            At_Stmt_Start: Ctx.At_Stmt_Start,
            Allow_Unlabeled_Raw_Doc_Arg: false,
            ..Ctx
        };

        let CalleeBrokeToDotIndent = if Callee.kind() == SyntaxKind::FieldAccess
        {
            self.EmitFieldAccessInner(Callee, CalleeCtx)
        }
        else
        {
            self.EmitNode(Callee, CalleeCtx);
            false
        };
        let ArgsIndent = if CalleeBrokeToDotIndent { Ctx.Indent_Level + 1 } else { Ctx.Indent_Level };
        let AllowUnlabeledArgs = IsTypstDocExampleCallee(Node);

        let mut HadLineCommentBeforeArgs = false;
        for Child in & Children[1..]
        {
            match Child.kind()
            {
                SyntaxKind::SpaceNoNewline | SyntaxKind::SpaceWithNewline => {}
                SyntaxKind::LineComment =>
                {
                    self.EmitSpaceInCode();
                    self.EmitRaw(Child.leaf_text());
                    self.WriteCodeNewline();
                    HadLineCommentBeforeArgs = true;
                }
                SyntaxKind::BlockComment =>
                {
                    self.EmitSpaceInCode();
                    self.EmitRaw(Child.leaf_text());
                }
                SyntaxKind::Args =>
                {
                    let EffectiveDetachable = if HadLineCommentBeforeArgs
                    {
                        // If a line comment preceded Args, we MUST be allowed to detach, or it couldn't have parsed unless detachable!
                        DetachableCall || (Child.children().any(| C | C.kind() == SyntaxKind::LeftParen))
                    }
                    else
                    { DetachableCall };

                    self.EmitArgs
                    (
                        Child,
                        Emit_Context
                        {
                            Indent_Level: ArgsIndent,
                            In_Method_Chain: false,
                            Allow_Unlabeled_Raw_Doc_Arg: AllowUnlabeledArgs,
                            ..Ctx
                        },
                        EffectiveDetachable,
                    );
                }
                _ => self.EmitNode(Child, Emit_Context { Allow_Unlabeled_Raw_Doc_Arg: false, ..Ctx }),
            }
        }
    }

    fn EmitFieldAccess(& mut self, Node: & SyntaxNode, Ctx: Emit_Context)
    {
        self.EmitFieldAccessInner(Node, Ctx);
    }

    fn EmitFieldAccessInner(& mut self, Node: & SyntaxNode, Ctx: Emit_Context) -> bool
    {
        let Children = Node.children().as_slice();
        let Some(Target) = Children.first()
        else
        { return false; };

        // Determine if this FieldAccess broke onto a new line before Dot in original source
        let HadNewlineBeforeDot = Children
            .iter()
            .take_while(| C | C.kind() != SyntaxKind::Dot)
            .any(| C | matches!(C.kind(), SyntaxKind::SpaceWithNewline | SyntaxKind::LineComment));

        let TargetAlreadyBreaks = Target.kind() == SyntaxKind::FuncCall && Target.full_text().contains('\n');
        let BreakBeforeDot = ! Ctx.Atomic && ! Ctx.Monolith_Only && ! (Ctx.In_Control_Header && ! Ctx.Inside_Parens) && (HadNewlineBeforeDot || TargetAlreadyBreaks);

        let TargetCtx = Emit_Context
        {
            In_Method_Chain: BreakBeforeDot || Ctx.In_Method_Chain,
            ..Ctx
        };
        self.EmitNode(Target, TargetCtx);

        let DotIndent = Ctx.Indent_Level + 1;

        let mut EmittedDotNewline = false;
        for Child in & Children[1..]
        {
            match Child.kind()
            {
                SyntaxKind::SpaceNoNewline | SyntaxKind::SpaceWithNewline => {}
                SyntaxKind::LineComment =>
                {
                    self.EmitSpaceInCode();
                    self.EmitRaw(Child.leaf_text());
                    self.WriteCodeNewline();
                    EmittedDotNewline = true;
                }
                SyntaxKind::BlockComment =>
                {
                    if BreakBeforeDot && ! EmittedDotNewline
                    {
                        self.EnsureCodeNewline();
                        self.EmitIndent(DotIndent);
                        EmittedDotNewline = true;
                    }
                    self.EmitRaw(Child.leaf_text());
                }
                SyntaxKind::Dot =>
                {
                    if BreakBeforeDot
                    {
                        if ! EmittedDotNewline
                        { self.EnsureCodeNewline(); }
                        self.EmitIndent(DotIndent);
                    }
                    self.EmitRaw(".");
                }
                SyntaxKind::Ident =>
                {
                    self.EmitRaw(Child.leaf_text());
                }
                _ => self.EmitNode(Child, Ctx),
            }
        }
        BreakBeforeDot
    }

    fn EmitNamed(& mut self, Node: & SyntaxNode, Ctx: Emit_Context)
    {
        let Children = Node.children().as_slice();
        let mut SeenColon = false;
        for Child in Children
        {
            match Child.kind()
            {
                SyntaxKind::SpaceNoNewline | SyntaxKind::SpaceWithNewline => {}
                SyntaxKind::Colon =>
                {
                    self.EmitRaw(":");
                    SeenColon = true;
                }
                SyntaxKind::LineComment =>
                {
                    self.EmitSpaceInCode();
                    self.EmitRaw(Child.leaf_text());
                    self.WriteCodeNewline();
                }
                SyntaxKind::BlockComment =>
                {
                    self.EmitSpaceInCode();
                    self.EmitRaw(Child.leaf_text());
                }
                _ if ! SeenColon =>
                {
                    self.EmitNode(Child, Ctx);
                }
                _ =>
                {
                    self.EmitNamedOrKeyedValue(Child, Ctx);
                }
            }
        }
    }

    fn EmitKeyed(& mut self, Node: & SyntaxNode, Ctx: Emit_Context)
    {
        self.EmitNamed(Node, Ctx);
    }

    fn EmitNamedOrKeyedValue(& mut self, Val: & SyntaxNode, Ctx: Emit_Context)
    {
        if Ctx.Monolith_Only
        {
            self.EmitSpaceInCode();
            self.EmitNode(Val, Ctx);
            return ;
        }

        let CurrentStart = self.EffectiveStartCol(Ctx.Indent_Level);
        let Remaining = self.Config.Canvas_Width.saturating_sub(CurrentStart + 1);
        if let Some(Mono) = self.TryRenderMonolith(Val, SyntaxMode::Code, Remaining)
        {
            self.EmitSpaceInCode();
            self.EmitRaw( & Mono);
            return ;
        }

        // Value is multiline!
        // Inside Named/Keyed (`Args`/`Dict`/`Params`/`Destructuring`), `nl_mode` is `AtNewline::Continue`.
        // Direct container or detachable ContentBlock detaches cleanly onto a new line after `:`!
        let ValAllowUnlabeled = Ctx.Allow_Unlabeled_Raw_Doc_Arg && Val.kind() == SyntaxKind::Raw;
        if matches!
        (
            Val.kind(),
            SyntaxKind::CodeBlock | SyntaxKind::Array | SyntaxKind::Dict | SyntaxKind::Parenthesized | SyntaxKind::Params | SyntaxKind::Destructuring
        )
        || (Val.kind() == SyntaxKind::ContentBlock && IsDetachableMultilineContentBlock(Val))
        {
            self.EnsureCodeNewline();
            self.EmitNode(Val, Emit_Context { Atomic: false, At_Stmt_Start: true, Allow_Unlabeled_Raw_Doc_Arg: false, ..Ctx });
        }
        else
        {
            self.EmitSpaceInCode();
            self.EmitNode(Val, Emit_Context { Atomic: false, At_Stmt_Start: false, Allow_Unlabeled_Raw_Doc_Arg: ValAllowUnlabeled, ..Ctx });
        }
    }

    fn EmitSpread(& mut self, Node: & SyntaxNode, Ctx: Emit_Context)
    {
        for Child in Node.children()
        {
            match Child.kind()
            {
                SyntaxKind::SpaceNoNewline | SyntaxKind::SpaceWithNewline => {}
                SyntaxKind::Dots => self.EmitCodeRaw("..", Ctx.Indent_Level),
                _ => self.EmitNode(Child, Ctx),
            }
        }
    }

    fn EmitUnary(& mut self, Node: & SyntaxNode, Ctx: Emit_Context)
    {
        let mut NeedSpaceAfterOp = false;
        for Child in Node.children()
        {
            match Child.kind()
            {
                SyntaxKind::SpaceNoNewline | SyntaxKind::SpaceWithNewline => {}
                SyntaxKind::Not =>
                {
                    self.EmitCodeRaw("not", Ctx.Indent_Level);
                    NeedSpaceAfterOp = true;
                }
                SyntaxKind::Plus | SyntaxKind::Minus =>
                {
                    self.EmitCodeRaw(Child.leaf_text(), Ctx.Indent_Level);
                    NeedSpaceAfterOp = false;
                }
                SyntaxKind::LineComment =>
                {
                    self.EmitSpaceInCode();
                    self.EmitRaw(Child.leaf_text());
                    self.WriteCodeNewline();
                }
                SyntaxKind::BlockComment =>
                {
                    self.EmitSpaceInCode();
                    self.EmitRaw(Child.leaf_text());
                }
                _ =>
                {
                    if NeedSpaceAfterOp || (Child.kind() == SyntaxKind::Unary && self.Output.ends_with('-'))
                    { self.EmitSpaceInCode(); }
                    self.EmitNode(Child, Emit_Context { At_Stmt_Start: false, ..Ctx });
                }
            }
        }
    }

    fn EmitBinary(& mut self, Node: & SyntaxNode, Ctx: Emit_Context)
    {
        let Children = Node.children().as_slice();
        let IsAssign = Children.iter().any
        (
            | C | matches!(C.kind(), SyntaxKind::Eq | SyntaxKind::PlusEq | SyntaxKind::HyphEq | SyntaxKind::StarEq | SyntaxKind::SlashEq)
        );

        let NonTrivia: Vec<& SyntaxNode> = Children
            .iter()
            .filter(| C | ! matches!(C.kind(), SyntaxKind::SpaceNoNewline | SyntaxKind::SpaceWithNewline))
            .collect();

        if NonTrivia.is_empty()
        { return ; }

        let mut I = 0;
        let mut SeenOp = false;
        while I < Children.len()
        {
            let Child = & Children[I];
            match Child.kind()
            {
                SyntaxKind::SpaceNoNewline => {}
                SyntaxKind::SpaceWithNewline =>
                {
                    // Inside parens (`Inside_Parens`), preserve multiline binary breaks if present before/after operator!
                    if Ctx.Inside_Parens && ! Ctx.Monolith_Only && ! IsAssign
                    {
                        self.WriteCodeNewline();
                        self.EmitIndent(Ctx.Indent_Level + 1);
                    }
                }
                SyntaxKind::LineComment =>
                {
                    self.EmitSpaceInCode();
                    self.EmitRaw(Child.leaf_text());
                    self.WriteCodeNewline();
                }
                SyntaxKind::BlockComment =>
                {
                    self.EmitSpaceInCode();
                    self.EmitRaw(Child.leaf_text());
                }
                SyntaxKind::Not =>
                {
                    self.EmitSpaceInCode();
                    self.EmitRaw("not");
                }
                SyntaxKind::Plus | SyntaxKind::Minus | SyntaxKind::Star | SyntaxKind::Slash
                | SyntaxKind::And | SyntaxKind::Or | SyntaxKind::EqEq | SyntaxKind::ExclEq
                | SyntaxKind::Lt | SyntaxKind::LtEq | SyntaxKind::Gt | SyntaxKind::GtEq
                | SyntaxKind::Eq | SyntaxKind::In | SyntaxKind::PlusEq | SyntaxKind::HyphEq
                | SyntaxKind::StarEq | SyntaxKind::SlashEq =>
                {
                    self.EmitSpaceInCode();
                    self.EmitRaw(Child.leaf_text());
                    SeenOp = true;
                }
                _ =>
                {
                    if SeenOp
                    { self.EmitSpaceInCode(); }
                    let SubCtx = if SeenOp
                    {
                        Emit_Context { At_Stmt_Start: false, Atomic: false, ..Ctx }
                    }
                    else
                    { Ctx };
                    self.EmitNode(Child, SubCtx);
                }
            }
            I += 1;
        }
    }

    fn EmitClosure(& mut self, Node: & SyntaxNode, Ctx: Emit_Context)
    {
        let Children = Node.children().as_slice();
        let HasArrow = Children.iter().any(| C | C.kind() == SyntaxKind::Arrow);
        let HasEq = Children.iter().any(| C | C.kind() == SyntaxKind::Eq);

        let mut SeenSep = false;
        for Child in Children
        {
            match Child.kind()
            {
                SyntaxKind::SpaceNoNewline | SyntaxKind::SpaceWithNewline => {}
                SyntaxKind::Ident if ! SeenSep =>
                {
                    // Function definition name `f` in `let f(x) = ...`
                    self.EmitCodeRaw(Child.leaf_text(), Ctx.Indent_Level);
                }
                SyntaxKind::Params if ! SeenSep =>
                {
                    self.EmitCodeContainer(Child, Emit_Context { Atomic: false, At_Stmt_Start: true, ..Ctx }, true);
                }
                SyntaxKind::Arrow =>
                {
                    self.EmitSpaceInCode();
                    self.EmitRaw("=>");
                    SeenSep = true;
                }
                SyntaxKind::Eq =>
                {
                    self.EmitSpaceInCode();
                    self.EmitRaw("=");
                    SeenSep = true;
                }
                SyntaxKind::LineComment =>
                {
                    self.EmitSpaceInCode();
                    self.EmitRaw(Child.leaf_text());
                    self.WriteCodeNewline();
                }
                SyntaxKind::BlockComment =>
                {
                    self.EmitSpaceInCode();
                    self.EmitRaw(Child.leaf_text());
                }
                _ if SeenSep =>
                {
                    if HasArrow
                    {
                        self.EmitInteriorExprBody(Child, Ctx);
                    }
                    else
                    {
                        let IsInLetClosure = HasEq;
                        self.EmitRhsBody(Child, Ctx, IsInLetClosure);
                    }
                }
                _ if Child.kind() == SyntaxKind::CodeBlock =>
                {
                    // Parameter block syntax without `=` (`let f(x) { ... }`)
                    self.EmitRhsBody(Child, Ctx, true);
                }
                _ => self.EmitNode(Child, Ctx),
            }
        }
    }

    fn EmitLetBinding(& mut self, Node: & SyntaxNode, Ctx: Emit_Context)
    {
        let Children = Node.children().as_slice();
        let mut SeenEq = false;
        let mut IsClosure = false;

        for Child in Children
        {
            match Child.kind()
            {
                SyntaxKind::SpaceNoNewline | SyntaxKind::SpaceWithNewline => {}
                SyntaxKind::Let =>
                {
                    self.EmitCodeRaw("let", Ctx.Indent_Level);
                }
                SyntaxKind::Closure =>
                {
                    self.EmitSpaceInCode();
                    IsClosure = true;
                    self.EmitClosure(Child, Emit_Context { Atomic: false, ..Ctx });
                }
                SyntaxKind::Eq =>
                {
                    self.EmitSpaceInCode();
                    self.EmitRaw("=");
                    SeenEq = true;
                }
                SyntaxKind::LineComment =>
                {
                    self.EmitSpaceInCode();
                    self.EmitRaw(Child.leaf_text());
                    self.WriteCodeNewline();
                }
                SyntaxKind::BlockComment =>
                {
                    self.EmitSpaceInCode();
                    self.EmitRaw(Child.leaf_text());
                }
                _ if SeenEq =>
                {
                    self.EmitRhsBody(Child, Ctx, true);
                }
                _ =>
                {
                    if ! IsClosure
                    { self.EmitSpaceInCode(); }
                    self.EmitNode(Child, Emit_Context { Atomic: false, ..Ctx });
                }
            }
        }
    }

    fn EmitDestructAssignment(& mut self, Node: & SyntaxNode, Ctx: Emit_Context)
    {
        let mut SeenEq = false;
        for Child in Node.children()
        {
            match Child.kind()
            {
                SyntaxKind::SpaceNoNewline | SyntaxKind::SpaceWithNewline => {}
                SyntaxKind::Eq =>
                {
                    self.EmitSpaceInCode();
                    self.EmitRaw("=");
                    SeenEq = true;
                }
                SyntaxKind::LineComment =>
                {
                    self.EmitSpaceInCode();
                    self.EmitRaw(Child.leaf_text());
                    self.WriteCodeNewline();
                }
                SyntaxKind::BlockComment =>
                {
                    self.EmitSpaceInCode();
                    self.EmitRaw(Child.leaf_text());
                }
                _ if SeenEq =>
                {
                    self.EmitRhsBody(Child, Ctx, false);
                }
                _ => self.EmitNode(Child, Emit_Context { Atomic: false, ..Ctx }),
            }
        }
    }

    /// Emits a RHS body after `=`, `=>`, or `:` (`LetBinding`, `Closure`, `DestructAssignment`, `ShowRule`, `Contextual`).
    /// `CanResetStmtStart` is true ONLY for `LetBinding` (where `rhs_on_newline` resets `stmt_node_start`).
    fn EmitRhsBody(& mut self, Body: & SyntaxNode, Ctx: Emit_Context, CanResetStmtStart: bool)
    {
        if Ctx.Monolith_Only
        {
            self.EmitSpaceInCode();
            self.EmitNode(Body, Emit_Context { Atomic: false, At_Stmt_Start: CanResetStmtStart, ..Ctx });
            return ;
        }

        let CurrentStart = self.EffectiveStartCol(Ctx.Indent_Level);
        let Remaining = self.Config.Canvas_Width.saturating_sub(CurrentStart + 1);
        if let Some(Mono) = self.TryRenderMonolith(Body, SyntaxMode::Code, Remaining)
        {
            self.EmitSpaceInCode();
            self.EmitRaw( & Mono);
            return ;
        }

        let IsDirectContainer = matches!
        (
            Body.kind(),
            SyntaxKind::CodeBlock
            | SyntaxKind::Array
            | SyntaxKind::Dict
            | SyntaxKind::Parenthesized
            | SyntaxKind::Params
            | SyntaxKind::Destructuring
        )
        || (Body.kind() == SyntaxKind::ContentBlock && IsDetachableMultilineContentBlock(Body));

        if IsDirectContainer
        {
            self.EnsureCodeNewline();
            self.EmitNode(Body, Emit_Context { Atomic: false, At_Stmt_Start: true, ..Ctx });
            return ;
        }

        // If Body is a multiline FuncCall inside a LetBinding (`rhs_on_newline` resets `stmt_node_start`),
        // put `\n` after `=` so `callee\n(\n...\n)` attaches cleanly in `typst-syntax`!
        if CanResetStmtStart && Body.kind() == SyntaxKind::FuncCall
        {
            self.EnsureCodeNewline();
            let SubCtx = Emit_Context
            {
                Mode: SyntaxMode::Code,
                Indent_Level: Ctx.Indent_Level + 1,
                Atomic: false,
                Hash_At_Line_Start: false,
                Inside_Parens: false,
                At_Stmt_Start: true,
                In_Method_Chain: false,
                In_Control_Header: false,
                In_Interior_Expr: false,
                Monolith_Only: false,
                Allow_Unlabeled_Raw_Doc_Arg: false,
            };
            self.EmitIndent(SubCtx.Indent_Level);
            self.EmitFuncCall(Body, SubCtx);
            return ;
        }

        self.EmitSpaceInCode();
        self.EmitNode(Body, Emit_Context { Atomic: Ctx.Atomic && ! Ctx.Hash_At_Line_Start, At_Stmt_Start: false, ..Ctx });
    }

    /// Emits the body expression inside `Contextual`, `ShowRule` transforms, or arrow `Closure` bodies
    /// (`is_interior_expr == true` under `StopParBreak`), allowing multiline `FuncCall` parens to detach cleanly
    /// while preserving `In_Interior_Expr: true`.
    fn EmitInteriorExprBody(& mut self, Body: & SyntaxNode, Ctx: Emit_Context)
    {
        let InteriorCtx = Emit_Context { In_Interior_Expr: true, ..Ctx };
        if Body.kind() == SyntaxKind::FuncCall
            && (! Ctx.Atomic || Ctx.Hash_At_Line_Start)
            && ! Ctx.In_Control_Header
            && ! Ctx.Monolith_Only
        {
            let CurrentStart = self.EffectiveStartCol(Ctx.Indent_Level);
            let Remaining = self.Config.Canvas_Width.saturating_sub(CurrentStart + 1);
            if let Some(Mono) = self.TryRenderMonolith(Body, SyntaxMode::Code, Remaining)
            {
                self.EmitSpaceInCode();
                self.EmitRaw( & Mono);
            }
            else
            {
                self.EmitSpaceInCode();
                self.EmitNode(Body, Emit_Context { Atomic: false, At_Stmt_Start: true, ..InteriorCtx });
            }
        }
        else
        {
            self.EmitRhsBody(Body, InteriorCtx, false);
        }
    }

    fn EmitSetRule(& mut self, Node: & SyntaxNode, Ctx: Emit_Context)
    {
        let mut SeenIf = false;
        for Child in Node.children()
        {
            match Child.kind()
            {
                SyntaxKind::SpaceNoNewline | SyntaxKind::SpaceWithNewline => {}
                SyntaxKind::Set => self.EmitCodeRaw("set", Ctx.Indent_Level),
                SyntaxKind::If =>
                {
                    self.EmitSpaceInCode();
                    self.EmitRaw("if");
                    SeenIf = true;
                }
                SyntaxKind::LineComment =>
                {
                    self.EmitSpaceInCode();
                    self.EmitRaw(Child.leaf_text());
                    self.WriteCodeNewline();
                }
                SyntaxKind::BlockComment =>
                {
                    self.EmitSpaceInCode();
                    self.EmitRaw(Child.leaf_text());
                }
                SyntaxKind::Ident | SyntaxKind::FieldAccess if ! SeenIf =>
                {
                    self.EmitSpaceInCode();
                    self.EmitNode(Child, Emit_Context { Atomic: true, ..Ctx });
                }
                SyntaxKind::Args =>
                {
                    self.EmitArgs(Child, Emit_Context { Atomic: false, At_Stmt_Start: true, Allow_Unlabeled_Raw_Doc_Arg: false, ..Ctx }, true);
                }
                _ =>
                {
                    self.EmitSpaceInCode();
                    self.EmitNode(Child, Emit_Context { Atomic: false, At_Stmt_Start: false, ..Ctx });
                }
            }
        }
    }

    fn EmitShowRule(& mut self, Node: & SyntaxNode, Ctx: Emit_Context)
    {
        let mut SeenColon = false;
        for Child in Node.children()
        {
            match Child.kind()
            {
                SyntaxKind::SpaceNoNewline | SyntaxKind::SpaceWithNewline => {}
                SyntaxKind::Show => self.EmitCodeRaw("show", Ctx.Indent_Level),
                SyntaxKind::Colon =>
                {
                    self.TrimCodeTrailingSpaceBeforePunct();
                    self.EmitRaw(":");
                    SeenColon = true;
                }
                SyntaxKind::LineComment =>
                {
                    self.EmitSpaceInCode();
                    self.EmitRaw(Child.leaf_text());
                    self.WriteCodeNewline();
                }
                SyntaxKind::BlockComment =>
                {
                    self.EmitSpaceInCode();
                    self.EmitRaw(Child.leaf_text());
                }
                _ if ! SeenColon =>
                {
                    self.EmitSpaceInCode();
                    self.EmitNode(Child, Emit_Context { Atomic: false, At_Stmt_Start: false, ..Ctx });
                }
                _ =>
                {
                    self.EmitInteriorExprBody(Child, Ctx);
                }
            }
        }
    }

    fn EmitContextual(& mut self, Node: & SyntaxNode, Ctx: Emit_Context)
    {
        for Child in Node.children()
        {
            match Child.kind()
            {
                SyntaxKind::SpaceNoNewline | SyntaxKind::SpaceWithNewline => {}
                SyntaxKind::Context => self.EmitCodeRaw("context", Ctx.Indent_Level),
                SyntaxKind::LineComment =>
                {
                    self.EmitSpaceInCode();
                    self.EmitRaw(Child.leaf_text());
                    self.WriteCodeNewline();
                }
                SyntaxKind::BlockComment =>
                {
                    self.EmitSpaceInCode();
                    self.EmitRaw(Child.leaf_text());
                }
                _ =>
                {
                    self.EmitInteriorExprBody(Child, Ctx);
                }
            }
        }
    }

    fn EmitConditional(& mut self, Node: & SyntaxNode, Ctx: Emit_Context)
    {
        if ! Ctx.Monolith_Only
        {
            let CurrentStart = self.EffectiveStartCol(Ctx.Indent_Level);
            let Remaining = self.Config.Canvas_Width.saturating_sub(CurrentStart);
            if let Some(Mono) = self.TryRenderMonolith(Node, SyntaxMode::Code, Remaining)
            {
                self.EmitCodeRaw( & Mono, Ctx.Indent_Level);
                return ;
            }
        }

        let Children = Node.children().as_slice();
        let mut Stage = 0u8;
        // Stage 0: before If, Stage 1: cond, Stage 2: if_body, Stage 3: else keyword/body
        for Child in Children
        {
            match Child.kind()
            {
                SyntaxKind::SpaceNoNewline | SyntaxKind::SpaceWithNewline => {}
                SyntaxKind::If if Stage == 0 =>
                {
                    self.EmitCodeRaw("if", Ctx.Indent_Level);
                    Stage = 1;
                }
                SyntaxKind::Else =>
                {
                    if Ctx.Monolith_Only
                    {
                        self.EmitSpaceInCode();
                    }
                    else
                    {
                        self.EnsureCodeNewline();
                        self.EmitIndent(Ctx.Indent_Level);
                    }
                    self.EmitRaw("else");
                    Stage = 3;
                }
                SyntaxKind::LineComment =>
                {
                    if self.Line_Has_Content
                    { self.EmitSpaceInCode(); }
                    else
                    { self.EmitIndent(Ctx.Indent_Level); }
                    self.EmitRaw(Child.leaf_text());
                    self.WriteCodeNewline();
                }
                SyntaxKind::BlockComment =>
                {
                    if self.Line_Has_Content
                    { self.EmitSpaceInCode(); }
                    else
                    { self.EmitIndent(Ctx.Indent_Level); }
                    self.EmitRaw(Child.leaf_text());
                }
                _ if Stage == 1 =>
                {
                    self.EmitSpaceInCode();
                    self.EmitNode(Child, Emit_Context { Atomic: false, At_Stmt_Start: false, In_Control_Header: true, ..Ctx });
                    Stage = 2;
                }
                _ if Stage == 2 =>
                {
                    self.EmitBranchBlock(Child, Emit_Context { In_Control_Header: false, ..Ctx });
                }
                _ =>
                {
                    // After `else`: either `Conditional` (`else if`) or `CodeBlock`/`ContentBlock`
                    if Child.kind() == SyntaxKind::Conditional
                    {
                        self.EmitSpaceInCode();
                        self.EmitConditional(Child, Emit_Context { Atomic: false, In_Control_Header: false, ..Ctx });
                    }
                    else
                    {
                        self.EmitBranchBlock(Child, Emit_Context { In_Control_Header: false, ..Ctx });
                    }
                }
            }
        }
    }

    fn EmitBranchBlock(& mut self, Block: & SyntaxNode, Ctx: Emit_Context)
    {
        if Ctx.Monolith_Only
        {
            self.EmitSpaceInCode();
            self.EmitNode(Block, Ctx);
            return ;
        }

        let CurrentStart = self.EffectiveStartCol(Ctx.Indent_Level);
        let Remaining = self.Config.Canvas_Width.saturating_sub(CurrentStart + 1);
        if let Some(Mono) = self.TryRenderMonolith(Block, SyntaxMode::Code, Remaining)
        {
            self.EmitSpaceInCode();
            self.EmitRaw( & Mono);
            return ;
        }

        if Block.kind() == SyntaxKind::ContentBlock && ! IsDetachableMultilineContentBlock(Block)
        {
            self.EmitSpaceInCode();
            self.EmitContentBlock(Block, Emit_Context { Atomic: false, ..Ctx });
            return ;
        }

        self.EnsureCodeNewline();
        self.EmitNode(Block, Emit_Context { Atomic: false, At_Stmt_Start: true, In_Control_Header: false, ..Ctx });
    }

    fn EmitWhileLoop(& mut self, Node: & SyntaxNode, Ctx: Emit_Context)
    {
        let mut SeenCond = false;
        let mut SeenWhile = false;
        for Child in Node.children()
        {
            match Child.kind()
            {
                SyntaxKind::SpaceNoNewline | SyntaxKind::SpaceWithNewline => {}
                SyntaxKind::While =>
                {
                    self.EmitCodeRaw("while", Ctx.Indent_Level);
                    SeenWhile = true;
                }
                SyntaxKind::LineComment =>
                {
                    self.EmitSpaceInCode();
                    self.EmitRaw(Child.leaf_text());
                    self.WriteCodeNewline();
                }
                SyntaxKind::BlockComment =>
                {
                    self.EmitSpaceInCode();
                    self.EmitRaw(Child.leaf_text());
                }
                _ if SeenWhile && ! SeenCond =>
                {
                    self.EmitSpaceInCode();
                    self.EmitNode(Child, Emit_Context { Atomic: false, At_Stmt_Start: false, In_Control_Header: true, ..Ctx });
                    SeenCond = true;
                }
                _ =>
                {
                    self.EmitBranchBlock(Child, Emit_Context { In_Control_Header: false, ..Ctx });
                }
            }
        }
    }

    fn EmitForLoop(& mut self, Node: & SyntaxNode, Ctx: Emit_Context)
    {
        let mut Stage = 0u8;
        // 0: For, 1: Pattern, 2: In, 3: Iterable, 4: Body
        for Child in Node.children()
        {
            match Child.kind()
            {
                SyntaxKind::SpaceNoNewline | SyntaxKind::SpaceWithNewline => {}
                SyntaxKind::For =>
                {
                    self.EmitCodeRaw("for", Ctx.Indent_Level);
                    Stage = 1;
                }
                SyntaxKind::In =>
                {
                    self.EmitSpaceInCode();
                    self.EmitRaw("in");
                    Stage = 3;
                }
                SyntaxKind::LineComment =>
                {
                    self.EmitSpaceInCode();
                    self.EmitRaw(Child.leaf_text());
                    self.WriteCodeNewline();
                }
                SyntaxKind::BlockComment =>
                {
                    self.EmitSpaceInCode();
                    self.EmitRaw(Child.leaf_text());
                }
                _ if Stage == 1 =>
                {
                    self.EmitSpaceInCode();
                    self.EmitNode(Child, Emit_Context { Atomic: false, At_Stmt_Start: false, In_Control_Header: true, ..Ctx });
                    Stage = 2;
                }
                _ if Stage == 3 =>
                {
                    self.EmitSpaceInCode();
                    self.EmitNode(Child, Emit_Context { Atomic: false, At_Stmt_Start: false, In_Control_Header: true, ..Ctx });
                    Stage = 4;
                }
                _ =>
                {
                    self.EmitBranchBlock(Child, Emit_Context { In_Control_Header: false, ..Ctx });
                }
            }
        }
    }

    fn EmitModuleImport(& mut self, Node: & SyntaxNode, Ctx: Emit_Context)
    {
        let Children = Node.children().as_slice();
        let HasParen = Children.iter().any(| C | C.kind() == SyntaxKind::LeftParen);

        let mut I = 0;
        let mut SeenColon = false;
        while I < Children.len()
        {
            let Child = & Children[I];
            match Child.kind()
            {
                SyntaxKind::SpaceNoNewline | SyntaxKind::SpaceWithNewline => { I += 1; }
                SyntaxKind::Import =>
                {
                    self.EmitCodeRaw("import", Ctx.Indent_Level);
                    I += 1;
                }
                SyntaxKind::As =>
                {
                    self.EmitSpaceInCode();
                    self.EmitRaw("as");
                    I += 1;
                }
                SyntaxKind::Colon =>
                {
                    self.TrimCodeTrailingSpaceBeforePunct();
                    self.EmitRaw(":");
                    SeenColon = true;
                    I += 1;
                }
                SyntaxKind::Star if SeenColon =>
                {
                    self.EmitSpaceInCode();
                    self.EmitRaw("*");
                    I += 1;
                }
                SyntaxKind::LeftParen if SeenColon && HasParen =>
                {
                    // Format parenthesized `(ImportItems)` as LAFS Paren container
                    let EndIdx = Children.iter().rposition(| C | C.kind() == SyntaxKind::RightParen).unwrap_or(Children.len() - 1);
                    let ParenSlice = & Children[I..= EndIdx];
                    self.EmitModuleImportParenGroup(ParenSlice, Ctx);
                    I = EndIdx + 1;
                }
                SyntaxKind::ImportItems =>
                {
                    self.EmitSpaceInCode();
                    self.EmitImportItems(Child, Ctx, false);
                    I += 1;
                }
                SyntaxKind::LineComment =>
                {
                    self.EmitSpaceInCode();
                    self.EmitRaw(Child.leaf_text());
                    self.WriteCodeNewline();
                    I += 1;
                }
                SyntaxKind::BlockComment =>
                {
                    self.EmitSpaceInCode();
                    self.EmitRaw(Child.leaf_text());
                    I += 1;
                }
                _ =>
                {
                    self.EmitSpaceInCode();
                    self.EmitNode(Child, Emit_Context { Atomic: false, ..Ctx });
                    I += 1;
                }
            }
        }
    }

    fn EmitModuleImportParenGroup(& mut self, ParenSlice: & [SyntaxNode], Ctx: Emit_Context)
    {
        let ItemsNode = ParenSlice.iter().find(| C | C.kind() == SyntaxKind::ImportItems);
        let HasComments = ParenSlice.iter().any(| C | matches!(C.kind(), SyntaxKind::LineComment | SyntaxKind::BlockComment))
            || ItemsNode.is_some_and(| N | ContainsForcedBreak(N, SyntaxMode::Code));

        if let Some(Items) = ItemsNode
        {
            if ! HasComments
            {
                let mut Mono = String::from("(");
                let mut Trial = Typst_Cst_Emitter::New(self.Config);
                Trial.EmitImportItems(Items, Emit_Context { Monolith_Only: true, ..Ctx }, false);
                Mono.push_str( & Trial.Output);
                Mono.push(')');

                let CurrentStart = self.EffectiveStartCol(Ctx.Indent_Level);
                if Ctx.Monolith_Only || CurrentStart + 1 + Mono.chars().count() <= self.Config.Canvas_Width
                {
                    self.EmitSpaceInCode();
                    self.EmitRaw( & Mono);
                    return ;
                }
            }
        }

        if Ctx.Monolith_Only
        {
            self.Monolith_Aborted = true;
            return ;
        }

        self.EnsureCodeNewline();
        self.EmitIndent(Ctx.Indent_Level);
        self.EmitRaw("(");
        self.WriteCodeNewline();

        let InnerCtx = Emit_Context
        {
            Indent_Level: Ctx.Indent_Level + 1,
            Inside_Parens: true,
            ..Ctx
        };

        for Child in ParenSlice
        {
            match Child.kind()
            {
                SyntaxKind::LeftParen | SyntaxKind::RightParen | SyntaxKind::SpaceNoNewline | SyntaxKind::SpaceWithNewline => {}
                SyntaxKind::LineComment =>
                {
                    self.EnsureCodeNewline();
                    self.EmitIndent(InnerCtx.Indent_Level);
                    self.EmitRaw(Child.leaf_text());
                    self.WriteCodeNewline();
                }
                SyntaxKind::BlockComment =>
                {
                    self.EnsureCodeNewline();
                    self.EmitIndent(InnerCtx.Indent_Level);
                    self.EmitRaw(Child.leaf_text());
                }
                SyntaxKind::ImportItems =>
                {
                    self.EmitImportItems(Child, InnerCtx, true);
                }
                _ => self.EmitNode(Child, InnerCtx),
            }
        }

        self.EnsureCodeNewline();
        self.EmitIndent(Ctx.Indent_Level);
        self.EmitRaw(")");
    }

    fn EmitImportItems(& mut self, Node: & SyntaxNode, Ctx: Emit_Context, Expanded: bool)
    {
        let Children = Node.children().as_slice();
        if ! Expanded
        {
            let mut First = true;
            for Child in Children
            {
                match Child.kind()
                {
                    SyntaxKind::SpaceNoNewline | SyntaxKind::SpaceWithNewline | SyntaxKind::Comma => {}
                    SyntaxKind::LineComment =>
                    {
                        self.EmitSpaceInCode();
                        self.EmitRaw(Child.leaf_text());
                        self.WriteCodeNewline();
                    }
                    SyntaxKind::BlockComment =>
                    {
                        self.EmitSpaceInCode();
                        self.EmitRaw(Child.leaf_text());
                    }
                    _ =>
                    {
                        if ! First
                        { self.EmitRaw(", "); }
                        self.EmitNode(Child, Ctx);
                        First = false;
                    }
                }
            }
            return ;
        }

        let mut I = 0;
        while I < Children.len()
        {
            let Child = & Children[I];
            match Child.kind()
            {
                SyntaxKind::SpaceNoNewline | SyntaxKind::SpaceWithNewline | SyntaxKind::Comma => { I += 1; }
                SyntaxKind::LineComment =>
                {
                    self.EnsureCodeNewline();
                    self.EmitIndent(Ctx.Indent_Level);
                    self.EmitRaw(Child.leaf_text());
                    self.WriteCodeNewline();
                    I += 1;
                }
                SyntaxKind::BlockComment =>
                {
                    self.EnsureCodeNewline();
                    self.EmitIndent(Ctx.Indent_Level);
                    self.EmitRaw(Child.leaf_text());
                    I += 1;
                }
                _ =>
                {
                    self.EnsureCodeNewline();
                    self.EmitIndent(Ctx.Indent_Level);
                    self.EmitNode(Child, Ctx);
                    self.EmitRaw(",");
                    let mut J = I + 1;
                    while J < Children.len()
                    {
                        match Children[J].kind()
                        {
                            SyntaxKind::SpaceNoNewline | SyntaxKind::Comma => { J += 1; }
                            SyntaxKind::BlockComment =>
                            {
                                self.EmitSpaceInCode();
                                self.EmitRaw(Children[J].leaf_text());
                                J += 1;
                            }
                            SyntaxKind::LineComment =>
                            {
                                self.EmitSpaceInCode();
                                self.EmitRaw(Children[J].leaf_text());
                                J += 1;
                                break ;
                            }
                            _ => break,
                        }
                    }
                    self.WriteCodeNewline();
                    I = J;
                }
            }
        }
    }

    fn EmitImportItemPath(& mut self, Node: & SyntaxNode, _Ctx: Emit_Context)
    {
        for Child in Node.children()
        {
            match Child.kind()
            {
                SyntaxKind::SpaceNoNewline | SyntaxKind::SpaceWithNewline => {}
                SyntaxKind::Dot => self.EmitRaw("."),
                SyntaxKind::Ident => self.EmitRaw(Child.leaf_text()),
                _ => self.EmitRaw( & Child.full_text()),
            }
        }
    }

    fn EmitRenamedImportItem(& mut self, Node: & SyntaxNode, Ctx: Emit_Context)
    {
        for Child in Node.children()
        {
            match Child.kind()
            {
                SyntaxKind::SpaceNoNewline | SyntaxKind::SpaceWithNewline => {}
                SyntaxKind::As =>
                {
                    self.EmitSpaceInCode();
                    self.EmitRaw("as");
                }
                SyntaxKind::ImportItemPath => self.EmitImportItemPath(Child, Ctx),
                SyntaxKind::Ident =>
                {
                    self.EmitSpaceInCode();
                    self.EmitRaw(Child.leaf_text());
                }
                _ => self.EmitNode(Child, Ctx),
            }
        }
    }

    fn EmitModuleInclude(& mut self, Node: & SyntaxNode, Ctx: Emit_Context)
    {
        for Child in Node.children()
        {
            match Child.kind()
            {
                SyntaxKind::SpaceNoNewline | SyntaxKind::SpaceWithNewline => {}
                SyntaxKind::Include => self.EmitCodeRaw("include", Ctx.Indent_Level),
                SyntaxKind::LineComment =>
                {
                    self.EmitSpaceInCode();
                    self.EmitRaw(Child.leaf_text());
                    self.WriteCodeNewline();
                }
                SyntaxKind::BlockComment =>
                {
                    self.EmitSpaceInCode();
                    self.EmitRaw(Child.leaf_text());
                }
                _ =>
                {
                    self.EmitSpaceInCode();
                    self.EmitNode(Child, Emit_Context { Atomic: false, ..Ctx });
                }
            }
        }
    }

    fn EmitFuncReturn(& mut self, Node: & SyntaxNode, Ctx: Emit_Context)
    {
        for Child in Node.children()
        {
            match Child.kind()
            {
                SyntaxKind::SpaceNoNewline | SyntaxKind::SpaceWithNewline => {}
                SyntaxKind::Return => self.EmitCodeRaw("return", Ctx.Indent_Level),
                SyntaxKind::LineComment =>
                {
                    self.EmitSpaceInCode();
                    self.EmitRaw(Child.leaf_text());
                    self.WriteCodeNewline();
                }
                SyntaxKind::BlockComment =>
                {
                    self.EmitSpaceInCode();
                    self.EmitRaw(Child.leaf_text());
                }
                _ =>
                {
                    self.EmitSpaceInCode();
                    self.EmitNode(Child, Emit_Context { Atomic: false, At_Stmt_Start: false, ..Ctx });
                }
            }
        }
    }
}

// ============================================================================
// HELPER FUNCTIONS
// ============================================================================

fn FirstNonTriviaLeafKind(Node: & SyntaxNode) -> Option<SyntaxKind>
{
    if Node.children().len() == 0
    {
        if Node.kind().is_trivia()
        { None }
        else
        { Some(Node.kind()) }
    }
    else
    {
        for Child in Node.children()
        {
            if let Some(Kind) = FirstNonTriviaLeafKind(Child)
            { return Some(Kind); }
        }
        None
    }
}

fn NextCodeItemStartsWithBracketOrParen(Rest: & [SyntaxNode]) -> bool
{
    for Node in Rest
    {
        let Kind = Node.kind();
        if Kind.is_trivia() || Kind == SyntaxKind::Semicolon
        { continue ; }
        return matches!(FirstNonTriviaLeafKind(Node), Some(SyntaxKind::LeftBracket | SyntaxKind::LeftParen));
    }
    false
}

fn HasOversizedNestedCodeBlock(Node: & SyntaxNode, MaxStmts: usize) -> bool
{
    if Node.kind() == SyntaxKind::CodeBlock && CountCodeStatements(Node) > MaxStmts
    { return true; }
    for Child in Node.children()
    {
        if HasOversizedNestedCodeBlock(Child, MaxStmts)
        { return true; }
    }
    false
}

fn CountNewlinesInText(Text: & str) -> usize
{
    let mut Count = 0usize;
    let mut PrevCr = false;
    for C in Text.chars()
    {
        if C == '\r'
        {
            Count += 1;
            PrevCr = true;
        }
        else if C == '\n'
        {
            if ! PrevCr
            { Count += 1; }
            PrevCr = false;
        }
        else if typst_syntax::is_newline(C)
        {
            Count += 1;
            PrevCr = false;
        }
        else
        {
            PrevCr = false;
        }
    }
    Count
}

fn ExtractNewlinesOnly(Text: & str) -> String
{
    Text.chars().filter(| & C | typst_syntax::is_newline(C)).collect()
}

fn ComputeTrailIndentWidth(Text: & str, Config: & Config_Settings) -> usize
{
    let Trail: & str = match Text.rfind('\n').or_else(|| Text.rfind('\r'))
    {
        Some(P) => & Text[P + 1..],
        None => "",
    };
    Trail.chars().map(| C | if C == '\t' { Config.Indent_Width } else { 1 }).sum()
}

fn ReindentMarkupTrivia(Text: & str, OldBase: usize, NewBase: usize, Config: & Config_Settings) -> String
{
    let Newlines = ExtractNewlinesOnly(Text);
    let OldIndentWidth = ComputeTrailIndentWidth(Text, Config);
    let Extra = OldIndentWidth.saturating_sub(OldBase);
    let TargetSpaces = NewBase + Extra;

    let mut Out = Newlines;
    if Config.Use_Tabs
    {
        let Tabs = TargetSpaces / Config.Indent_Width.max(1);
        let Rem = TargetSpaces % Config.Indent_Width.max(1);
        for _ in 0..Tabs { Out.push('\t'); }
        for _ in 0..Rem { Out.push(' '); }
    }
    else
    {
        for _ in 0..TargetSpaces { Out.push(' '); }
    }
    Out
}

fn ComputeMarkupInteriorBaseIndent(MarkupNode: & SyntaxNode) -> usize
{
    let Children = MarkupNode.children().as_slice();
    let mut MinIndent: Option<usize> = None;

    for (Idx, Child) in Children.iter().enumerate()
    {
        if matches!(Child.kind(), SyntaxKind::SpaceWithNewline | SyntaxKind::Parbreak)
        {
            // Ignore the trailing edge whitespace right before `]`
            if Idx + 1 == Children.len()
            { continue ; }
            let Text = Child.leaf_text();
            let Trail = match Text.rfind('\n').or_else(|| Text.rfind('\r'))
            {
                Some(P) => & Text[P + 1..],
                None => "",
            };
            let Width = Trail.chars().count();
            MinIndent = Some(match MinIndent { Some(M) => M.min(Width), None => Width });
        }
        else if matches!(Child.kind(), SyntaxKind::Strong | SyntaxKind::Emph | SyntaxKind::Heading | SyntaxKind::ListItem | SyntaxKind::EnumItem | SyntaxKind::TermItem | SyntaxKind::Ref)
        {
            for Inner in Child.children()
            {
                if Inner.kind() == SyntaxKind::Markup
                {
                    let Sub = ComputeMarkupInteriorBaseIndent(Inner);
                    if Inner.children().any(| C | matches!(C.kind(), SyntaxKind::SpaceWithNewline | SyntaxKind::Parbreak))
                    {
                        MinIndent = Some(match MinIndent { Some(M) => M.min(Sub), None => Sub });
                    }
                }
            }
        }
    }

    MinIndent.unwrap_or(0)
}
