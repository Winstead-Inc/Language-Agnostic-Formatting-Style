#![allow(non_snake_case, non_camel_case_types, non_upper_case_globals, dead_code)]
use crate::types:: { Config_Settings, Container_Kind, Layout_State, Source_Language, Token_Info, Token_Kind, };

pub struct JS_TS_Formatter;

impl JS_TS_Formatter
{
    pub fn Format(Source: & str, Config: & Config_Settings) -> Result<String, String>
    {
        let Normalized = crate::types::NormalizeLineEndings(Source);
        let Source = Normalized.as_ref();
        let mut Lexer = JS_Lexer::New(Source, Config.Language);
        let Tokens = Lexer.TokenizeAll();

        let mut Builder = JS_Container_Builder::New(Tokens, Config.Column_Anchored_Hybrid);
        let Nodes = Builder.BuildTree();

        let Emitter = JS_Emitter::New(Config);
        let Formatted = Emitter.Emit( & Nodes);
        // Safety gate verification (V1 Token preservation)
        if let Err(VerifyErr) = VerifyJSTokenEquivalence(Source, & Formatted, Config.Language)
        {
            return Err(format ! ("{}. Output aborted to prevent code corruption.", VerifyErr));
        }
        // Safety gate verification (V2 Pairing stability)
        if let Err(VerifyErr) = crate::verifier::Safety_Verifier::VerifyPairingStability(Source, & Formatted, Config.Language)
        {
            return Err(format ! ("{}. Output aborted to prevent code corruption.", VerifyErr));
        }

        Ok(Formatted)
    }

    pub fn IsFormatted(Source: & str, Config: & Config_Settings) -> bool { match Self::Format(Source, Config) { Ok(Formatted) => Formatted == Source, Err(_) => false, } }
}

#[derive(Debug, Clone)]
struct Template_Context
{ Brace_Depth: usize, }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum JSX_Lex_Context
{ Tag, Expr { Brace_Depth: usize }, }

pub struct JS_Lexer<'a>
{
    Source: & 'a str,
    Chars: Vec<char>,
    Index: usize,
    Line: usize,
    Column: usize,
    Language: Source_Language,
    Expects_Expression: bool,
    Template_Stack: Vec<Template_Context>,
    JSX_Context_Stack: Vec<JSX_Lex_Context>,
    In_JSX_Tag_Header: usize,
    JSX_Brace_Depth: usize,
    JSX_Element_Depth: usize,
    In_JSX_Closing_Tag: bool,
    JSX_Child_Brace_Depth: usize,
    JSX_Generic_Depth: usize,
}

impl <'a> JS_Lexer<'a>
{
    pub fn New(Source: & 'a str, Language: Source_Language) -> Self
    {
        JS_Lexer
        {
            Source,
            Chars: Source.chars().collect(),
            Index: 0,
            Line: 1,
            Column: 0,
            Language,
            Expects_Expression: true,
            Template_Stack: Vec:: new (),
            JSX_Context_Stack: Vec:: new (),
            In_JSX_Tag_Header: 0,
            JSX_Brace_Depth: 0,
            JSX_Element_Depth: 0,
            In_JSX_Closing_Tag: false,
            JSX_Child_Brace_Depth: 0,
            JSX_Generic_Depth: 0,
        }
    }

    fn Peek( & self) -> Option<char> { if self.Index < self.Chars.len() { Some(self.Chars[self.Index]) } else { None } }

    fn PeekAhead( & self, Offset: usize) -> Option<char>
    {
        let Target = self.Index + Offset;
        if Target < self.Chars.len() { Some(self.Chars[Target]) } else { None }
    }

    fn Advance( & mut self) -> Option<char>
    {
        if self.Index >= self.Chars.len() { return None; }
        let Ch = self.Chars[self.Index];
        self.Index += 1;
        if Ch == '\n' { self.Line += 1; self.Column = 0; } else { self.Column += 1; }
        Some(Ch)
    }

    pub fn TokenizeAll( & mut self) -> Vec<Token_Info>
    {
        let mut RawTokens: Vec<Token_Info> = Vec:: new ();
        let mut PrecedingNewlines: usize = 0;

        while let Some(Ch) = self.Peek()
        {
            let StartLine = self.Line;
            let StartCol = self.Column;
            // 1. Newline
            if Ch == '\n' { self.Advance(); PrecedingNewlines += 1; continue ; }
            // 2. Horizontal Whitespace
            if Ch == ' ' || Ch == '\t' || Ch == '\r' { self.Advance(); continue ; }

            // 2.5 JSX Text Mode (Container Matching Law L6c)
            if self.JSX_Element_Depth > 0 && self.In_JSX_Tag_Header == 0 && ! self.In_JSX_Closing_Tag && self.JSX_Child_Brace_Depth == 0
            {
                if Ch != '<' && Ch != '{' && Ch != '\n' && Ch != '\r' && Ch != '>'
                {
                    let mut Text = String:: new ();
                    while let Some(C) = self.Peek()
                    {
                        if C == '<' || C == '{' || C == '\n' || C == '\r' || C == '>' { break ; }
                        Text.push(self.Advance().unwrap());
                    }
                    if ! Text.is_empty()
                    {
                        RawTokens.push(Token_Info::New(Token_Kind::String_Lit(Text.clone()), Text, StartLine, StartCol, PrecedingNewlines,));
                        PrecedingNewlines = 0;
                        self.Expects_Expression = false;
                        continue;
                    }
                }
            }
            // 3. Comments
            if Ch == '/' && self.PeekAhead(1) == Some('/')
            {
                let CommentText = self.ScanLineComment();
                RawTokens.push(Token_Info::New(Token_Kind::Comment_Line(CommentText.clone()), CommentText, StartLine, StartCol, PrecedingNewlines,));
                PrecedingNewlines = 0;
                continue;
            }

            if Ch == '/' && self.PeekAhead(1) == Some('*')
            {
                let CommentText = self.ScanBlockComment();
                RawTokens.push(Token_Info::New(Token_Kind::Comment_Block(CommentText.clone()), CommentText, StartLine, StartCol, PrecedingNewlines,));
                PrecedingNewlines = 0;
                continue;
            }
            // 4. Regular Expression Literal vs Division
            if Ch == '/' && self.Expects_Expression
            {
                if let Some(RegexText) = self.ScanRegexLiteral()
                {
                    RawTokens.push(Token_Info::New(Token_Kind::Regex_Lit(RegexText.clone()), RegexText, StartLine, StartCol, PrecedingNewlines,));
                    PrecedingNewlines = 0;
                    self.Expects_Expression = false;
                    continue;
                }
            }
            // 5. Template Literals (Backticks) with ${...} chunking
            if Ch == '`'
            {
                let (ChunkText, HasInterp) = self.ScanTemplateStart();
                if ! ChunkText.is_empty()
                {
                    RawTokens.push(Token_Info::New(Token_Kind::Template_Lit(ChunkText.clone()), ChunkText, StartLine, StartCol, PrecedingNewlines,));
                    PrecedingNewlines = 0;
                }
                if HasInterp
                {
                    self.Template_Stack.push(Template_Context { Brace_Depth: 0 });
                    RawTokens.push(Token_Info::New(Token_Kind::Open_Delim(Container_Kind::Brace), "${".to_string(), self.Line, self.Column, 0,));
                    self.Expects_Expression = true;
                }
                else
                { self.Expects_Expression = false; }
                continue;
            }
            // 6. Strings (Single and Double Quotes)
            if Ch == '"' || Ch == '\''
            {
                let QuoteChar = Ch;
                let StringText = self.ScanQuotedString(QuoteChar);
                RawTokens.push(Token_Info::New(Token_Kind::String_Lit(StringText.clone()), StringText, StartLine, StartCol, PrecedingNewlines,));
                PrecedingNewlines = 0;
                self.Expects_Expression = false;
                continue;
            }
            // 7. Delimiters
            if Ch == '('
            {
                self.Advance();
                RawTokens.push(Token_Info::New(Token_Kind::Open_Delim(Container_Kind::Paren), "(".to_string(), StartLine, StartCol, PrecedingNewlines,));
                PrecedingNewlines = 0;
                self.Expects_Expression = true;
                continue;
            }

            if Ch == ')'
            {
                self.Advance();
                RawTokens.push(Token_Info::New(Token_Kind::Close_Delim(Container_Kind::Paren), ")".to_string(), StartLine, StartCol, PrecedingNewlines,));
                PrecedingNewlines = 0;
                self.Expects_Expression = false;
                continue;
            }

            if Ch == '{'
            {
                self.Advance();
                if let Some(Ctx) = self.Template_Stack.last_mut()
                { Ctx.Brace_Depth += 1; }
                if let Some(top) = self.JSX_Context_Stack.last_mut()
                {
                    match top
                    {
                        JSX_Lex_Context::Tag =>
                        { self.JSX_Context_Stack.push(JSX_Lex_Context::Expr { Brace_Depth: 0 }); }
                        JSX_Lex_Context::Expr { ref mut Brace_Depth }
                        =>
                        { * Brace_Depth += 1; }
                    }
                }
                else if self.JSX_Element_Depth > 0
                { self.JSX_Context_Stack.push(JSX_Lex_Context::Expr { Brace_Depth: 0 }); }
                if self.In_JSX_Tag_Header > 0
                { self.JSX_Brace_Depth += 1; }
                else if self.JSX_Element_Depth > 0
                { self.JSX_Child_Brace_Depth += 1; }
                RawTokens.push(Token_Info::New(Token_Kind::Open_Delim(Container_Kind::Brace), "{".to_string(), StartLine, StartCol, PrecedingNewlines,));
                PrecedingNewlines = 0;
                self.Expects_Expression = true;
                continue;
            }

            if Ch == '}'
            {
                if let Some(top) = self.JSX_Context_Stack.last_mut()
                {
                    match top
                    {
                        JSX_Lex_Context::Expr { ref mut Brace_Depth }
                        =>
                        { if * Brace_Depth > 0 { * Brace_Depth -= 1; } else { self.JSX_Context_Stack.pop(); } }
                        _ => {}
                    }
                }
                if let Some(Ctx) = self.Template_Stack.last_mut()
                {
                    if Ctx.Brace_Depth > 0
                    {
                        Ctx.Brace_Depth -= 1;
                        self.Advance();
                        if self.In_JSX_Tag_Header > 0 && self.JSX_Brace_Depth > 0
                        { self.JSX_Brace_Depth -= 1; }
                        else if self.JSX_Element_Depth > 0 && self.JSX_Child_Brace_Depth > 0
                        { self.JSX_Child_Brace_Depth -= 1; }
                        RawTokens.push(Token_Info::New(Token_Kind::Close_Delim(Container_Kind::Brace), "}".to_string(), StartLine, StartCol, PrecedingNewlines,));
                        PrecedingNewlines = 0;
                        self.Expects_Expression = false;
                        continue;
                    }
                    else
                    {
                        self.Template_Stack.pop();
                        self.Advance();
                        RawTokens.push(Token_Info::New(Token_Kind::Close_Delim(Container_Kind::Brace), "}".to_string(), StartLine, StartCol, PrecedingNewlines,));
                        PrecedingNewlines = 0;

                        let (ResumeChunk, HasAnotherInterp) = self.ScanTemplateResume();
                        if ! ResumeChunk.is_empty()
                        {
                            RawTokens.push(Token_Info::New(Token_Kind::Template_Lit(ResumeChunk.clone()), ResumeChunk, self.Line, self.Column, 0,));
                        }
                        if HasAnotherInterp
                        {
                            self.Template_Stack.push(Template_Context { Brace_Depth: 0 });
                            RawTokens.push(Token_Info::New(Token_Kind::Open_Delim(Container_Kind::Brace), "${".to_string(), self.Line, self.Column, 0,));
                            self.Expects_Expression = true;
                        }
                        else
                        { self.Expects_Expression = false; }
                        continue;
                    }
                }
                else
                {
                    self.Advance();
                    if self.In_JSX_Tag_Header > 0 && self.JSX_Brace_Depth > 0
                    { self.JSX_Brace_Depth -= 1; }
                    else if self.JSX_Element_Depth > 0 && self.JSX_Child_Brace_Depth > 0
                    { self.JSX_Child_Brace_Depth -= 1; }
                    RawTokens.push(Token_Info::New(Token_Kind::Close_Delim(Container_Kind::Brace), "}".to_string(), StartLine, StartCol, PrecedingNewlines,));
                    PrecedingNewlines = 0;
                    self.Expects_Expression = false;
                    continue;
                }
            }

            if Ch == '['
            {
                self.Advance();
                RawTokens.push(Token_Info::New(Token_Kind::Open_Delim(Container_Kind::Bracket), "[".to_string(), StartLine, StartCol, PrecedingNewlines,));
                PrecedingNewlines = 0;
                self.Expects_Expression = true;
                continue;
            }

            if Ch == ']'
            {
                self.Advance();
                RawTokens.push(Token_Info::New(Token_Kind::Close_Delim(Container_Kind::Bracket), "]".to_string(), StartLine, StartCol, PrecedingNewlines,));
                PrecedingNewlines = 0;
                self.Expects_Expression = false;
                continue;
            }
            // 8. Numbers
            if Ch.is_ascii_digit() || (Ch == '.' && self.PeekAhead(1).map_or(false, | C | C.is_ascii_digit()))
            {
                let NumberText = self.ScanNumber();
                RawTokens.push(Token_Info::New(Token_Kind::Number(NumberText.clone()), NumberText, StartLine, StartCol, PrecedingNewlines,));
                PrecedingNewlines = 0;
                self.Expects_Expression = false;
                continue;
            }
            // 8.5. ECMAScript Private Identifier (#ident)
            if Ch == '#' && !(self.Line == 1 && self.Column == 0 && self.PeekAhead(1) == Some('!'))
            {
                let mut Offset = 1;
                while let Some(Ws) = self.PeekAhead(Offset)
                { if Ws == ' ' || Ws == '\t' { Offset += 1; } else { break ; } }
                if self.PeekAhead(Offset).map_or(false, | C | C.is_alphabetic() || C == '_')
                {
                    self.Advance();
                    while let Some(Ws) = self.Peek()
                    { if Ws == ' ' || Ws == '\t' { self.Advance(); } else { break ; } }
                    let IdentText = self.ScanIdentifier();
                    let FullIdent = format!("#{}", IdentText);
                    RawTokens.push(Token_Info::New(Token_Kind::Identifier(FullIdent.clone()), FullIdent, StartLine, StartCol, PrecedingNewlines,));
                    PrecedingNewlines = 0;
                    self.Expects_Expression = false;
                    continue;
                }
            }
            // 9. Identifiers and Keywords
            if Ch.is_alphabetic() || Ch == '_' || Ch == '$'
            {
                let IdentText = self.ScanIdentifier();
                let PrecededByDot = RawTokens.iter().rev().find( | T | ! T.IsTrivia() && ! T.IsComment()).map_or(false, | T | T.Text == "." || T.Text == "?.");
                let IsKw = ! PrecededByDot && IsJSKeyword( & IdentText);
                let Kind = if IsKw { Token_Kind::Keyword(IdentText.clone()) } else { Token_Kind::Identifier(IdentText.clone()) };
                // Expression context tracking
                if IsKw
                {
                    self.Expects_Expression = matches!(IdentText.as_str(), "return" | "throw" | "yield" | "case" | "typeof" | "delete" | "void" | "in" | "instanceof" | "of" | "new" | "await" | "else" | "do");
                }
                else { self.Expects_Expression = false; }

                RawTokens.push(Token_Info::New(Kind, IdentText, StartLine, StartCol, PrecedingNewlines,));
                PrecedingNewlines = 0;
                continue;
            }
            // 10. Punctuation
            if Ch == ';' || Ch == ',' || Ch == '.' || Ch == '?' || Ch == ':'
            {
                if Ch == '.' && self.PeekAhead(1) == Some('.') && self.PeekAhead(2) == Some('.')
                {
                    self.Advance();
                    self.Advance();
                    self.Advance();
                    RawTokens.push(Token_Info::New(Token_Kind::Operator("...".to_string()), "...".to_string(), StartLine, StartCol, PrecedingNewlines,));
                    PrecedingNewlines = 0;
                    self.Expects_Expression = true;
                    continue;
                }

                if Ch == '?' && self.PeekAhead(1) == Some('.')
                {
                    self.Advance();
                    self.Advance();
                    RawTokens.push(Token_Info::New(Token_Kind::Operator("?.".to_string()), "?.".to_string(), StartLine, StartCol, PrecedingNewlines,));
                    PrecedingNewlines = 0;
                    self.Expects_Expression = false;
                    continue;
                }

                if Ch == '?' && self.PeekAhead(1) == Some('?')
                {
                    self.Advance();
                    self.Advance();
                    let OpStr = if self.Peek() == Some('=') { self.Advance(); "??=" }
                    else { "??" };
                    RawTokens.push(Token_Info::New(Token_Kind::Operator(OpStr.to_string()), OpStr.to_string(), StartLine, StartCol, PrecedingNewlines,));
                    PrecedingNewlines = 0;
                    self.Expects_Expression = true;
                    continue;
                }

                self.Advance();
                RawTokens.push(Token_Info::New(Token_Kind::Punctuation(Ch), Ch.to_string(), StartLine, StartCol, PrecedingNewlines,));
                PrecedingNewlines = 0;
                self.Expects_Expression = matches!(Ch, ';' | ',' | ':' | '?');
                continue;
            }
            // 11. Operators and JSX
            if Ch == '<'
            {
                self.Advance();
                if self.Peek() == Some('=')
                {
                    self.Advance();
                    RawTokens.push(Token_Info::New(Token_Kind::Operator("<=".to_string()), "<=".to_string(), StartLine, StartCol, PrecedingNewlines,));
                    PrecedingNewlines = 0;
                    self.Expects_Expression = true;
                    continue;
                }
                if self.Peek() == Some('<')
                {
                    self.Advance();
                    let mut Op = "<<".to_string();
                    if self.Peek() == Some('=')
                    { self.Advance(); Op.push('='); }
                    RawTokens.push(Token_Info::New(Token_Kind::Operator(Op.clone()), Op, StartLine, StartCol, PrecedingNewlines,));
                    PrecedingNewlines = 0;
                    self.Expects_Expression = true;
                    continue;
                }
                if self.Peek() == Some('/')
                {
                    self.Advance();
                    while let Some(Ws) = self.Peek()
                    { if Ws == ' ' || Ws == '\t' { self.Advance(); } else { break ; } }
                    self.In_JSX_Closing_Tag = true;
                    RawTokens.push(Token_Info::New(Token_Kind::Operator("</".to_string()), "</".to_string(), StartLine, StartCol, PrecedingNewlines,));
                    PrecedingNewlines = 0;
                    self.Expects_Expression = true;
                    continue;
                }
                if self.In_JSX_Tag_Header > 0 && self.JSX_Brace_Depth == 0 && ! self.Expects_Expression
                { self.JSX_Generic_Depth += 1; }
                else if self.Language != Source_Language::TypeScript && (self.Expects_Expression || self.JSX_Element_Depth > 0)
                {
                    let mut Offset = 0;
                    while let Some(Ws) = self.PeekAhead(Offset)
                    { if Ws == ' ' || Ws == '\t' { Offset += 1; } else { break ; } }
                    if self.PeekAhead(Offset).map_or(false, | C | C.is_ascii_alphabetic() || C == '_' || C == '$' || C == '>')
                    {
                        let (IsGenericArrow, IsKeyword) =
                        {
                            let mut CheckOff = Offset;
                            let mut Name = String:: new ();
                            while let Some(C) = self.PeekAhead(CheckOff)
                            { if C.is_alphanumeric() || C == '_' || C == '$' { Name.push(C); CheckOff += 1; } else { break ; } }
                            while let Some(Ws) = self.PeekAhead(CheckOff)
                            { if Ws == ' ' || Ws == '\t' { CheckOff += 1; } else { break ; } }

                            let mut NextWord = String:: new ();
                            let mut WordOff = CheckOff;
                            while let Some(C) = self.PeekAhead(WordOff)
                            { if C.is_alphanumeric() || C == '_' || C == '$' { NextWord.push(C); WordOff += 1; } else { break ; } }

                            let mut is_arrow = self.PeekAhead(CheckOff) == Some(',')
                            || self.PeekAhead(CheckOff) == Some('=')
                            || NextWord == "extends"
                            || (Name == "const" && self.PeekAhead(CheckOff).map_or(false, | c | c.is_alphabetic()));

                            if ! is_arrow
                            {
                                let mut ScanOff = Offset;
                                let mut Depth = 1;
                                while let Some(C) = self.PeekAhead(ScanOff)
                                {
                                    if C == '\n' || ScanOff > Offset + 200 { break ; }
                                    if C == '<' { Depth += 1; }
                                    else if C == '>'
                                    {
                                        Depth -= 1;
                                        if Depth == 0
                                        {
                                            let mut AfterGt = ScanOff + 1;
                                            while let Some(Ws) = self.PeekAhead(AfterGt)
                                            { if Ws == ' ' || Ws == '\t' { AfterGt += 1; } else { break ; } }
                                            if self.PeekAhead(AfterGt) == Some('(')
                                            { is_arrow = true; }
                                            break;
                                        }
                                    }
                                    ScanOff += 1;
                                }
                            }

                            let is_kw = IsJSKeyword( & Name);
                            (is_arrow, is_kw)
                        };
                        if ! IsGenericArrow && ! IsKeyword && self.IsValidJsxTagHeaderLookahead(Offset)
                        {
                            for _ in 0..Offset { self.Advance(); }
                            self.In_JSX_Tag_Header += 1;
                            self.JSX_Context_Stack.push(JSX_Lex_Context::Tag);
                        }
                    }
                }
                RawTokens.push(Token_Info::New(Token_Kind::Operator("<".to_string()), "<".to_string(), StartLine, StartCol, PrecedingNewlines,));
                PrecedingNewlines = 0;
                self.Expects_Expression = true;
                continue;
            }

            let WasExpectingExpr = self.Expects_Expression;
            let OpText = self.ScanOperator();
            RawTokens.push(Token_Info::New(Token_Kind::Operator(OpText.clone()), OpText.clone(), StartLine, StartCol, PrecedingNewlines,));
            PrecedingNewlines = 0;
            if (OpText == "++" || OpText == "--") && ! WasExpectingExpr
            { self.Expects_Expression = false; }
            else
            { self.Expects_Expression = true; }
        }
        // Post-process generic angle brackets in TypeScript
        if self.Language.SupportsAngleGenerics() { ResolveJSAngleBrackets( & mut RawTokens, self.Language); }

        RawTokens
    }

    fn ScanLineComment( & mut self) -> String
    {
        let mut Result = String:: new ();
        while let Some(Ch) = self.Peek() { if Ch == '\n' || Ch == '\r' { break ; } Result.push(self.Advance().unwrap()); }
        Result
    }

    fn ScanBlockComment( & mut self) -> String
    {
        let mut Result = String:: new ();
        Result.push(self.Advance().unwrap());
        // '/'
        Result.push(self.Advance().unwrap());
        // '*'

        while let Some(Ch) = self.Peek()
        {
            if Ch == '*' && self.PeekAhead(1) == Some('/')
            {
                Result.push(self.Advance().unwrap());
                Result.push(self.Advance().unwrap());
                break;
            }
            Result.push(self.Advance().unwrap());
        }
        Result
    }

    fn ScanQuotedString( & mut self, QuoteChar: char) -> String
    {
        let mut Result = String:: new ();
        Result.push(self.Advance().unwrap());
        // Opening quote

        while let Some(Ch) = self.Peek()
        {
            if Ch == '\\'
            {
                Result.push(self.Advance().unwrap());
                if self.Peek().is_some() { Result.push(self.Advance().unwrap()); }
                continue;
            }
            if Ch == QuoteChar { Result.push(self.Advance().unwrap()); break ; }
            if Ch == '\n' || Ch == '\r'
            {
                // Unclosed string on newline
                break;
            }
            Result.push(self.Advance().unwrap());
        }
        Result
    }

    fn ScanTemplateStart( & mut self) -> (String, bool)
    {
        let mut Result = String:: new ();
        Result.push(self.Advance().unwrap());
        // '`'

        while let Some(Ch) = self.Peek()
        {
            if Ch == '\\'
            {
                Result.push(self.Advance().unwrap());
                if self.Peek().is_some() { Result.push(self.Advance().unwrap()); }
                continue;
            }
            if Ch == '$' && self.PeekAhead(1) == Some('{')
            { self.Advance(); self.Advance(); return (Result, true); }
            if Ch == '`'
            { Result.push(self.Advance().unwrap()); return (Result, false); }
            Result.push(self.Advance().unwrap());
        }
        (Result, false)
    }

    fn ScanTemplateResume( & mut self) -> (String, bool)
    {
        let mut Result = String:: new ();

        while let Some(Ch) = self.Peek()
        {
            if Ch == '\\'
            {
                Result.push(self.Advance().unwrap());
                if self.Peek().is_some() { Result.push(self.Advance().unwrap()); }
                continue;
            }
            if Ch == '$' && self.PeekAhead(1) == Some('{')
            { self.Advance(); self.Advance(); return (Result, true); }
            if Ch == '`'
            { Result.push(self.Advance().unwrap()); return (Result, false); }
            Result.push(self.Advance().unwrap());
        }
        (Result, false)
    }

    fn ScanRegexLiteral( & mut self) -> Option<String>
    {
        let mut TempIndex = self.Index;
        if TempIndex >= self.Chars.len() || self.Chars[TempIndex] != '/' { return None; }
        TempIndex += 1;
        // skip '/'

        let mut InCharClass = false;

        while TempIndex < self.Chars.len()
        {
            let Ch = self.Chars[TempIndex];
            if Ch == '\n' || Ch == '\r'
            {
                // Regex literals cannot contain raw unescaped newlines
                return None;
            }
            if Ch == '\\'
            {
                TempIndex += 2;
                // skip escape and escaped char
                continue;
            }
            if Ch == '[' { InCharClass = true; TempIndex += 1; continue ; }
            if Ch == ']' && InCharClass { InCharClass = false; TempIndex += 1; continue ; }
            if Ch == '/' && ! InCharClass
            {
                TempIndex += 1;
                // Scan trailing flags: g, i, m, s, u, y, d, v
                while TempIndex < self.Chars.len() && self.Chars[TempIndex].is_ascii_alphabetic() { TempIndex += 1; }
                // Valid regex! Advance lexer to TempIndex and build string
                let mut Result = String:: new ();
                while self.Index < TempIndex { Result.push(self.Advance().unwrap()); }
                return Some(Result);
            }
            TempIndex += 1;
        }

        None
    }

    fn ScanNumber( & mut self) -> String
    {
        let mut Result = String:: new ();
        // Check for 0x, 0b, 0o
        if self.Peek() == Some('0')
        {
            Result.push(self.Advance().unwrap());
            if let Some(Prefix) = self.Peek()
            {
                if matches!(Prefix, 'x' | 'X' | 'b' | 'B' | 'o' | 'O')
                {
                    Result.push(self.Advance().unwrap());
                    while let Some(Ch) = self.Peek() { if Ch.is_ascii_hexdigit() || Ch == '_' { Result.push(self.Advance().unwrap()); } else { break ; } }
                    if self.Peek() == Some('n') { Result.push(self.Advance().unwrap()); }
                    return Result;
                }
            }
        }

        while let Some(Ch) = self.Peek()
        {
            if Ch.is_ascii_digit() || Ch == '.' || Ch == '_' { Result.push(self.Advance().unwrap()); }
            else if Ch == 'e' || Ch == 'E'
            {
                Result.push(self.Advance().unwrap());
                if let Some(Sign) = self.Peek() { if Sign == '+' || Sign == '-' { Result.push(self.Advance().unwrap()); } }
            }
            else if Ch == 'n'
            {
                // BigInt suffix
                Result.push(self.Advance().unwrap());
                break;
            }
            else { break ; }
        }
        Result
    }

    fn ScanIdentifier( & mut self) -> String
    {
        let mut Result = String:: new ();
        while let Some(Ch) = self.Peek()
        {
            if Ch.is_alphanumeric() || Ch == '_' || Ch == '$'
            { Result.push(self.Advance().unwrap()); }
            else if Ch == '-' && (self.JSX_Context_Stack.last() == Some( & JSX_Lex_Context::Tag) || (self.In_JSX_Tag_Header > 0 && self.JSX_Brace_Depth == 0))
            {
                let mut Offset = 1;
                while let Some(Ws) = self.PeekAhead(Offset)
                { if Ws == ' ' || Ws == '\t' { Offset += 1; } else { break ; } }
                if self.PeekAhead(Offset).map_or(false, | C | C.is_alphabetic() || C == '_')
                {
                    self.Advance();
                    while let Some(Ws) = self.Peek()
                    { if Ws == ' ' || Ws == '\t' { self.Advance(); } else { break ; } }
                    Result.push('-');
                }
                else { break ; }
            }
            else { break ; }
        }
        Result
    }

    fn ScanOperator( & mut self) -> String
    {
        let mut Result = String:: new ();
        let First = self.Advance().unwrap();
        Result.push(First);

        let Next = self.Peek();
        if First == '/' && Next == Some('>')
        {
            Result.push(self.Advance().unwrap());
            if self.JSX_Context_Stack.last() == Some( & JSX_Lex_Context::Tag)
            { self.JSX_Context_Stack.pop(); }
            if self.In_JSX_Tag_Header > 0 && self.JSX_Brace_Depth == 0
            { self.In_JSX_Tag_Header -= 1; }
            return Result;
        }

        match (First, Next)
        {
            ('=', Some('='))
            =>
            { Result.push(self.Advance().unwrap()); if self.Peek() == Some('=') { Result.push(self.Advance().unwrap()); } }
            ('!', Some('='))
            =>
            { Result.push(self.Advance().unwrap()); if self.Peek() == Some('=') { Result.push(self.Advance().unwrap()); } }
            ('=', Some('>'))
            => { Result.push(self.Advance().unwrap()); }
            ('&', Some('&'))
            =>
            { Result.push(self.Advance().unwrap()); if self.Peek() == Some('=') { Result.push(self.Advance().unwrap()); } }
            ('|', Some('|'))
            =>
            { Result.push(self.Advance().unwrap()); if self.Peek() == Some('=') { Result.push(self.Advance().unwrap()); } }
            ('?', Some('?'))
            =>
            { Result.push(self.Advance().unwrap()); if self.Peek() == Some('=') { Result.push(self.Advance().unwrap()); } }
            ('<', Some('<')) =>
            {
                Result.push(self.Advance().unwrap());
                if self.Peek() == Some('=') { Result.push(self.Advance().unwrap()); }
            }
            ('>', Some('>')) =>
            {
                Result.push(self.Advance().unwrap());
                if self.Peek() == Some('>') { Result.push(self.Advance().unwrap()); }
                if self.Peek() == Some('=') { Result.push(self.Advance().unwrap()); }
            }
            ('<', Some('='))
            | ('>', Some('=')) => { Result.push(self.Advance().unwrap()); }
            ('+', Some('+'))
            | ('-', Some('-')) => { Result.push(self.Advance().unwrap()); }
            ('*', Some('*'))
            =>
            { Result.push(self.Advance().unwrap()); if self.Peek() == Some('=') { Result.push(self.Advance().unwrap()); } }
            ('+', Some('='))
            | ('-', Some('=')) | ('*', Some('=')) | ('/', Some('=')) | ('%', Some('=')) | ('&', Some('=')) | ('|', Some('=')) | ('^', Some('='))
            => { Result.push(self.Advance().unwrap()); }
            _ => {}
        }

        if Result == ">"
        {
            if self.JSX_Generic_Depth > 0
            { self.JSX_Generic_Depth -= 1; }
            else if self.In_JSX_Closing_Tag
            { self.In_JSX_Closing_Tag = false; if self.JSX_Element_Depth > 0 { self.JSX_Element_Depth -= 1; } }
            else if self.JSX_Context_Stack.last() == Some( & JSX_Lex_Context::Tag)
            {
                self.JSX_Context_Stack.pop();
                self.JSX_Element_Depth += 1;
                if self.In_JSX_Tag_Header > 0
                { self.In_JSX_Tag_Header -= 1; }
            }
            else if self.In_JSX_Tag_Header > 0 && self.JSX_Brace_Depth == 0
            { self.In_JSX_Tag_Header -= 1; self.JSX_Element_Depth += 1; }
        }

        Result
    }

    /// Verifies that a tentative `<` opens a syntactically plausible JSX tag header
    /// rather than a relational `<` comparison followed by `>` later in an expression.
    fn IsValidJsxTagHeaderLookahead( & self, StartOffset: usize) -> bool
    {
        let mut Idx = StartOffset;
        let mut BraceDepth: usize = 0;
        let mut AngleDepth: usize = 0;

        while let Some(C) = self.PeekAhead(Idx)
        {
            if C == '"' || C == '\''
            {
                let Quote = C;
                Idx += 1;
                while let Some(Sc) = self.PeekAhead(Idx)
                {
                    if Sc == '\\' { Idx += 2; continue ; }
                    Idx += 1;
                    if Sc == Quote || Sc == '\n' || Sc == '\r' { break ; }
                }
                continue;
            }
            if C == '`'
            {
                Idx += 1;
                let mut TemplateBraceDepth: usize = 0;
                while let Some(Tc) = self.PeekAhead(Idx)
                {
                    if Tc == '\\' { Idx += 2; continue ; }
                    if Tc == '$' && self.PeekAhead(Idx + 1) == Some('{')
                    {
                        TemplateBraceDepth += 1;
                        Idx += 2;
                        continue;
                    }
                    if TemplateBraceDepth > 0
                    {
                        if Tc == '{' { TemplateBraceDepth += 1; }
                        else if Tc == '}' { TemplateBraceDepth -= 1; }
                        Idx += 1;
                        continue;
                    }
                    Idx += 1;
                    if Tc == '`' { break ; }
                }
                continue;
            }
            if C == '/' && self.PeekAhead(Idx + 1) == Some('/')
            {
                Idx += 2;
                while let Some(Cc) = self.PeekAhead(Idx) { Idx += 1; if Cc == '\n' { break ; } }
                continue;
            }
            if C == '/' && self.PeekAhead(Idx + 1) == Some('*')
            {
                Idx += 2;
                while let Some(Cc) = self.PeekAhead(Idx)
                {
                    if Cc == '*' && self.PeekAhead(Idx + 1) == Some('/') { Idx += 2; break ; }
                    Idx += 1;
                }
                continue;
            }

            if BraceDepth > 0
            {
                if C == '{' { BraceDepth += 1; }
                else if C == '}' { BraceDepth -= 1; }
                Idx += 1;
                continue;
            }

            if C == '{' { BraceDepth += 1; Idx += 1; continue ; }
            if C == '}' || C == ';' || C == ')' || C == ']' { return false; }
            if C == ',' && AngleDepth == 0 { return false; }
            if (C == '&' && self.PeekAhead(Idx + 1) == Some('&'))
            || (C == '|' && self.PeekAhead(Idx + 1) == Some('|'))
            || (C == '=' && self.PeekAhead(Idx + 1) == Some('='))
            || (C == '!' && self.PeekAhead(Idx + 1) == Some('='))
            || (C == '<' && matches!(self.PeekAhead(Idx + 1), Some('=') | Some('<')))
            { return false; }

            if C == '<' { AngleDepth += 1; Idx += 1; continue ; }
            if C == '/' && self.PeekAhead(Idx + 1) == Some('>') { return true; }
            if C == '>'
            {
                if AngleDepth > 0 { AngleDepth -= 1; Idx += 1; continue ; }
                let mut AfterGt = Idx + 1;
                while let Some(Ws) = self.PeekAhead(AfterGt)
                { if Ws == ' ' || Ws == '\t' { AfterGt += 1; } else { break ; } }
                return self.PeekAhead(AfterGt) != Some('(');
            }
            Idx += 1;
        }
        false
    }
}

fn IsJSKeyword(Text: & str) -> bool
{
    matches!
    (
        Text, "async" | "await" | "break" | "case" | "catch" | "class" | "const" | "continue" | "debugger" | "default" | "delete" | "do" | "else" | "enum" | "export" | "extends" | "false" | "finally" | "for" | "from" | "function" | "get" | "if" | "implements" | "import" | "in" | "instanceof" | "interface" | "let" | "new" | "null" | "of" | "package" | "private" | "protected" | "public" | "readonly" | "return" | "set" | "static" | "super" | "switch" | "this" | "throw" | "true" | "try" | "type" | "typeof" | "var" | "void" | "while" | "with" | "yield" | "as" | "declare" | "namespace" | "module"
    )
}

fn OutputEndsWithControlKeyword(Output: & str) -> bool
{
    let ControlKeywords =
    [
        "if", "while", "for", "switch", "catch", "with", "return", "throw", "yield", "await", "case", "typeof", "void", "delete", "instanceof", "in", "of",
    ];

    for Kw in ControlKeywords
    {
        if Output.ends_with(Kw)
        {
            let PrefixLen = Output.len() - Kw.len();
            if PrefixLen == 0 { return true; }
            if let Some(Ch) = Output[..PrefixLen].chars().last()
            { if ! Ch.is_alphanumeric() && Ch != '_' && Ch != '$' && Ch != '.' && Ch != '#' { return true; } }
        }
    }

    false
}

fn IsHtmlTagName(name: & str) -> bool
{
    matches!
    (
        name,
        "a" | "abbr" | "address" | "area" | "article" | "aside" | "audio" | "b" | "base"
        | "bdi" | "bdo" | "blockquote" | "body" | "br" | "button" | "canvas" | "caption"
        | "cite" | "code" | "col" | "colgroup" | "data" | "datalist" | "dd" | "del"
        | "details" | "dfn" | "dialog" | "div" | "dl" | "dt" | "em" | "embed" | "fieldset"
        | "figcaption" | "figure" | "footer" | "form" | "h1" | "h2" | "h3" | "h4" | "h5"
        | "h6" | "head" | "header" | "hgroup" | "hr" | "html" | "i" | "iframe" | "img"
        | "input" | "ins" | "kbd" | "label" | "legend" | "li" | "link" | "main" | "map"
        | "mark" | "menu" | "meta" | "meter" | "nav" | "noscript" | "object" | "ol"
        | "optgroup" | "option" | "output" | "p" | "picture" | "pre" | "progress" | "q"
        | "rp" | "rt" | "ruby" | "s" | "samp" | "script" | "section" | "select" | "slot"
        | "small" | "source" | "span" | "strong" | "style" | "sub" | "summary" | "sup"
        | "table" | "tbody" | "td" | "template" | "textarea" | "tfoot" | "th" | "thead"
        | "time" | "title" | "tr" | "track" | "u" | "ul" | "var" | "video" | "wbr"
        | "svg" | "path" | "circle" | "rect" | "line" | "polyline" | "polygon"
    )
}

fn ResolveJSAngleBrackets(Tokens: & mut Vec<Token_Info>, Language: Source_Language)
{
    let Profile = Language.Profile();
    let mut I = 0;
    while I < Tokens.len()
    {
        if Tokens[I].Text != "<" { I += 1; continue ; }

        if I + 1 < Tokens.len() && IsHtmlTagName( & Tokens[I + 1].Text)
        { I += 1; continue ; }

        let PrecedingValid = if I == 0 { false }
        else
        {
            let Prev = & Tokens[I - 1];
            let IsArrowGeneric = Prev.Text == "=" &&
            {
                let mut d = 0;
                let mut found_close = None;
                for k in I..Tokens.len()
                {
                    if Tokens[k].Text == "<" { d += 1; }
                    else if Tokens[k].Text == ">" { d -= 1; if d == 0 { found_close = Some(k); break ; } }
                    else if Tokens[k].Text == ";" || Tokens[k].Text == "{" { break ; }
                }
                found_close.map_or(false, | close_idx | { close_idx + 1 < Tokens.len() && Tokens[close_idx + 1].Text == "(" })
            };
            Profile.IsTentativeAngleAdmitted( & Prev.Text, & Prev.Kind)
            || (Prev.Text == "=" && I + 2 < Tokens.len() && (Tokens[I + 2].Text == "," || Tokens[I + 2].Text == "extends"))
            || IsArrowGeneric
        };

        if ! PrecedingValid { I += 1; continue ; }

        let mut Depth: usize = 0;
        let mut MatchIndex: Option<usize> = None;
        let mut J = I;
        let mut ContainsInvalidTypeToken = false;
        let mut ParenDepth: usize = 0;
        let mut BracketDepth: usize = 0;
        let mut BraceDepth: usize = 0;
        let mut SplitTargets: Vec<(usize, usize)> = Vec:: new ();

        while J < Tokens.len()
        {
            let TText = Tokens[J].Text.as_str();
            if TText == "("
            { ParenDepth += 1; }
            else if TText == ")"
            { if ParenDepth > 0 { ParenDepth -= 1; } else { ContainsInvalidTypeToken = true; break ; } }
            else if TText == "["
            { BracketDepth += 1; }
            else if TText == "]"
            { if BracketDepth > 0 { BracketDepth -= 1; } else { ContainsInvalidTypeToken = true; break ; } }
            else if TText == "{" || TText == "${"
            { BraceDepth += 1; }
            else if TText == "}"
            { if BraceDepth > 0 { BraceDepth -= 1; } else { ContainsInvalidTypeToken = true; break ; } }
            else if TText == "<"
            { Depth += 1; }
            else if TText == ">"
            {
                if Depth > 0
                { Depth -= 1; if Depth == 0 && ParenDepth == 0 && BracketDepth == 0 && BraceDepth == 0 { MatchIndex = Some(J); break ; } }
            }
            else if Tokens[J].Text.chars().all( | c | c == '>') && Tokens[J].Text.len() > 1 && Depth >= 1
            {
                let Count = Tokens[J].Text.len();
                if Depth < Count
                { ContainsInvalidTypeToken = true; break ; }
                SplitTargets.push((J, Count));
                Depth -= Count;
                if Depth == 0 && ParenDepth == 0 && BracketDepth == 0 && BraceDepth == 0
                { MatchIndex = Some(J); break ; }
            }
            else if Profile.IsTentativeAngleTokenRejected(TText, ParenDepth, BraceDepth, BracketDepth)
            { ContainsInvalidTypeToken = true; break ; }
            J += 1;
        }

        if ContainsInvalidTypeToken { I += 1; continue ; }

        if let Some(M) = MatchIndex
        {
            let FollowValid = if M + 1 < Tokens.len()
            {
                let Next = & Tokens[M + 1];
                Profile.IsTentativeAngleFollowValid( & Next.Text, & Next.Kind, Next.Preceding_Newlines)
            }
            else
            { true };

            if FollowValid
            {
                let mut TotalInserted = 0;
                for (SplitIdx, Count) in SplitTargets.into_iter().rev()
                {
                    let Tok = Tokens[SplitIdx].clone();
                    Tokens[SplitIdx].Kind = Token_Kind::Operator(">".to_string());
                    Tokens[SplitIdx].Text = ">".to_string();
                    for Offset in 1..Count
                    {
                        Tokens.insert(SplitIdx + Offset, Token_Info::New(Token_Kind::Operator(">".to_string()), ">".to_string(), Tok.Line, Tok.Column + Offset, 0));
                    }
                    TotalInserted += Count - 1;
                }
                let FinalM = M + TotalInserted;
                Tokens[I].Kind = Token_Kind::Open_Delim(Container_Kind::Angle);
                Tokens[FinalM].Kind = Token_Kind::Close_Delim(Container_Kind::Angle);
            }
        }
        I += 1;
    }
}

#[derive(Debug, Clone)]
pub enum JS_Syntax_Node { Token(Token_Info), Container(JS_Container), }

#[derive(Debug, Clone)]
pub struct JS_Container
{
    pub Kind: Container_Kind, pub Open_Token: Token_Info, pub Close_Token: Option<Token_Info>, pub Children: Vec<JS_Syntax_Node>, pub Tail_Glue: Vec<Token_Info>,
    pub Has_Forced_Break: bool, pub Statement_Count: usize, pub Is_ASI_Hybrid: bool, pub Is_JSX_Expression: bool,
}

impl JS_Container
{
    pub fn New(Kind: Container_Kind, Open_Token: Token_Info, Is_ASI_Hybrid: bool) -> Self
    {
        JS_Container
        {
            Kind, Open_Token, Close_Token: None, Children: Vec:: new (), Tail_Glue: Vec:: new (), Has_Forced_Break: false, Statement_Count: 0, Is_ASI_Hybrid, Is_JSX_Expression: false,
        }
    }

    pub fn TotalStatements( & self) -> usize
    {
        let TailStmts = self.Children.iter().filter( | c | match c { JS_Syntax_Node::Container(c) => c.Tail_Glue.iter().any( | g | g.Text == ";"), _ => false, }).count();
        self.Statement_Count + TailStmts
    }

    pub fn IsSoleChildChain( & self) -> bool
    {
        if self.Children.len() == 1
        {
            if let JS_Syntax_Node::Container(ref C) = self.Children[0]
            {
                return C.Tail_Glue.is_empty() && self.Close_Token.is_some() && C.Close_Token.is_some();
            }
        }
        false
    }

    pub fn GetSoleChildContainer( & self) -> Option< & JS_Container>
    {
        if self.Children.len() == 1
        {
            if let JS_Syntax_Node::Container(ref C) = self.Children[0]
            { if C.Tail_Glue.is_empty() && self.Close_Token.is_some() && C.Close_Token.is_some() { return Some(C); } }
        }
        None
    }

    pub fn CollectChain( & self) -> Vec< & JS_Container>
    {
        let mut Chain = vec![self];
        let mut Current = self;
        while let Some(Child) = Current.GetSoleChildContainer()
        {
            if (Current.Kind == Container_Kind::Angle && ! matches ! (Child.Kind, Container_Kind::Brace | Container_Kind::Paren | Container_Kind::Bracket))
            || (Child.Kind == Container_Kind::Angle && Current.Kind != Container_Kind::Angle)
            { break ; }
            Chain.push(Child);
            Current = Child;
        }
        Chain
    }

    pub fn HasMultilineJSX( & self) -> bool
    {
        let mut InJSX = false;
        for Child in & self.Children
        {
            match Child
            {
                JS_Syntax_Node::Token(T) =>
                {
                    if T.Text == "<" || T.Text == "</"
                    { InJSX = true; if T.Preceding_Newlines > 0 { return true; } }
                    else if InJSX && T.Preceding_Newlines > 0
                    { return true; }
                }
                JS_Syntax_Node::Container(Sub) =>
                { if Sub.HasMultilineJSX() { return true; } }
            }
        }
        false
    }

    pub fn CalculateSingleLineSpan( & self) -> usize
    {
        if self.Has_Forced_Break || self.HasMultilineJSX() { return usize::MAX; }

        let mut Total = self.Kind.OpenGlyph().len() + self.Kind.CloseGlyph().len();
        for Glue in & self.Tail_Glue { Total += Glue.Text.len(); }

        let mut PrevTokenNeedsSpace = false;
        for Node in & self.Children
        {
            match Node
            {
                JS_Syntax_Node::Token(T) =>
                {
                    if T.IsTrivia() { continue ; }
                    if T.IsComment() && matches!(T.Kind, Token_Kind::Comment_Line(_)) { return usize::MAX; }
                    if PrevTokenNeedsSpace { Total += 1; }
                    Total += T.Text.len();
                    PrevTokenNeedsSpace = true;
                }
                JS_Syntax_Node::Container(C) =>
                {
                    let ChildSpan = C.CalculateSingleLineSpan();
                    if ChildSpan == usize::MAX { return usize::MAX; }
                    if PrevTokenNeedsSpace { Total += 1; }
                    Total += ChildSpan;
                    PrevTokenNeedsSpace = true;
                }
            }
        }

        Total
    }

    pub fn CalculateBlockDepth( & self) -> usize
    {
        let mut MaxChildDepth = 0;
        for Child in & self.Children
        {
            if let JS_Syntax_Node::Container(Sub) = Child
            {
                let SubDepth = Sub.CalculateBlockDepth();
                if SubDepth > MaxChildDepth { MaxChildDepth = SubDepth; }
            }
        }
        if self.Kind == Container_Kind::Brace { 1 + MaxChildDepth } else { MaxChildDepth }
    }

    pub fn CountTotalContainers( & self) -> usize
    {
        let mut Count = 1;
        for Child in & self.Children { if let JS_Syntax_Node::Container(Sub) = Child { Count += Sub.CountTotalContainers(); } }
        Count
    }
}

pub struct JS_Container_Builder
{ Tokens: Vec<Token_Info>, Index: usize, Enable_CAH: bool , In_JSX_Tag_Header: usize, JSX_Element_Depth: usize, In_JSX_Closing_Tag: bool , }

impl JS_Container_Builder
{
    pub fn New(Tokens: Vec<Token_Info>, Enable_CAH: bool) -> Self
    { JS_Container_Builder { Tokens, Index: 0, Enable_CAH, In_JSX_Tag_Header: 0, JSX_Element_Depth: 0, In_JSX_Closing_Tag: false, } }

    pub fn BuildTree( & mut self) -> Vec<JS_Syntax_Node>
    {
        let mut RootNodes = Vec:: new ();
        let mut Stack: Vec<JS_Container> = Vec:: new ();
        let mut LastSignificantWasReturn = false;
        let mut Idx = 0;

        while Idx < self.Tokens.len()
        {
            let Token = & self.Tokens[Idx];

            if let Some(Top) = Stack.last_mut()
            { if Token.Text.contains('\n') { Top.Has_Forced_Break = true; } }

            match & Token.Kind
            {
                Token_Kind::Open_Delim(Kind) =>
                {
                    let Is_ASI = self.Enable_CAH && LastSignificantWasReturn;
                    let mut Container = JS_Container::New( * Kind, Token.clone(), Is_ASI);
                    if * Kind == Container_Kind::Brace && (self.In_JSX_Tag_Header > 0 || self.JSX_Element_Depth > 0)
                    { Container.Is_JSX_Expression = true; }
                    Stack.push(Container);
                    LastSignificantWasReturn = false;
                    Idx += 1;
                }

                Token_Kind::Close_Delim(CloseKind) =>
                {
                    if Stack.is_empty() || Stack.last().unwrap().Kind != * CloseKind
                    {
                        let Node = JS_Syntax_Node::Token(Token.clone());
                        if let Some(Top) = Stack.last_mut()
                        { Top.Children.push(Node); }
                        else
                        { RootNodes.push(Node); }
                        Idx += 1;
                        continue;
                    }

                    let mut Container = Stack.pop().unwrap();
                    Container.Close_Token = Some(Token.clone());

                    // Tail glue (; or , or : or [] or [], or IIFE ())
                    Idx += 1;
                    while Idx < self.Tokens.len()
                    {
                        let NextToken = & self.Tokens[Idx];
                        if NextToken.Preceding_Newlines == 0
                        {
                            if NextToken.Text == ";" || NextToken.Text == "," || (NextToken.Text == ":" && Container.Kind == Container_Kind::Bracket)
                            {
                                Container.Tail_Glue.push(NextToken.clone());
                                Idx += 1;
                            }
                            else if Container.Kind == Container_Kind::Paren && NextToken.Text == "(" && Idx + 1 < self.Tokens.len() && self.Tokens[Idx + 1].Text == ")" && self.Tokens[Idx + 1].Preceding_Newlines == 0
                            {
                                Container.Tail_Glue.push(NextToken.clone());
                                Container.Tail_Glue.push(self.Tokens[Idx + 1].clone());
                                Idx += 2;
                            }
                            else if Container.Kind == Container_Kind::Angle && NextToken.Text == "[" && Idx + 1 < self.Tokens.len() && self.Tokens[Idx + 1].Text == "]" && self.Tokens[Idx + 1].Preceding_Newlines == 0
                            {
                                Container.Tail_Glue.push(NextToken.clone());
                                Container.Tail_Glue.push(self.Tokens[Idx + 1].clone());
                                Idx += 2;
                            }
                            else { break ; }
                        }
                        else { break ; }
                    }

                    LastSignificantWasReturn = false;

                    let Node = JS_Syntax_Node::Container(Container);
                    if let Some(Top) = Stack.last_mut()
                    { Top.Children.push(Node); }
                    else
                    { RootNodes.push(Node); }
                }

                Token_Kind::Comment_Line(_) =>
                {
                    let Node = JS_Syntax_Node::Token(Token.clone());
                    if let Some(Top) = Stack.last_mut()
                    { Top.Has_Forced_Break = true; Top.Children.push(Node); }
                    else
                    { RootNodes.push(Node); }
                    LastSignificantWasReturn = false;
                    Idx += 1;
                }

                _ =>
                {
                    if Token.Text == "<"
                    {
                        let PrecededByIdOrNum = Idx > 0 && match & self.Tokens[Idx - 1].Kind
                        {
                            Token_Kind::Identifier(_) | Token_Kind::Number(_) | Token_Kind::Close_Delim(Container_Kind::Paren) | Token_Kind::Close_Delim(Container_Kind::Bracket) => true,
                            _ => false,
                        };
                        let NextIsKw = Idx + 1 < self.Tokens.len() && match & self.Tokens[Idx + 1].Kind { Token_Kind::Keyword(_) => true, Token_Kind::Identifier(ref name) => IsJSKeyword(name), _ => false, };
                        let NextIsTagName = Idx + 1 < self.Tokens.len() &&
                        (
                            self.Tokens[Idx + 1].Text == ">" ||
                            match & self.Tokens[Idx + 1].Kind { Token_Kind::Identifier(ref name) => ! IsJSKeyword(name), _ => false, }
                        );
                        let IsGenericArrow =
                        {
                            let mut found = false;
                            if Idx + 2 < self.Tokens.len()
                            {
                                let T2 = & self.Tokens[Idx + 2].Text;
                                if T2 == "extends" || T2 == "," || T2 == "="
                                { found = true; }
                            }
                            if ! found && Idx + 1 < self.Tokens.len() && self.Tokens[Idx + 1].Text == "const"
                            { found = true; }
                            if ! found
                            {
                                let mut depth = 1;
                                let mut j = Idx + 1;
                                while j < self.Tokens.len() && j - Idx < 60
                                {
                                    if self.Tokens[j].Text == "<" { depth += 1; }
                                    else if self.Tokens[j].Text == ">"
                                    {
                                        depth -= 1;
                                        if depth == 0
                                        { if j + 1 < self.Tokens.len() && self.Tokens[j + 1].Text == "(" { found = true; } break ; }
                                    }
                                    else if self.Tokens[j].Text == "extends"
                                    { found = true; break ; }
                                    j += 1;
                                }
                            }
                            found
                        };
                        if ! PrecededByIdOrNum && ! NextIsKw && NextIsTagName && ! IsGenericArrow
                        { self.In_JSX_Tag_Header += 1; }
                    }
                    else if Token.Text == "</"
                    { self.In_JSX_Closing_Tag = true; }
                    else if Token.Text == "/>"
                    { if self.In_JSX_Tag_Header > 0 { self.In_JSX_Tag_Header -= 1; } }
                    else if Token.Text == ">"
                    {
                        if self.In_JSX_Closing_Tag
                        { self.In_JSX_Closing_Tag = false; if self.JSX_Element_Depth > 0 { self.JSX_Element_Depth -= 1; } }
                        else if self.In_JSX_Tag_Header > 0
                        { self.In_JSX_Tag_Header -= 1; self.JSX_Element_Depth += 1; }
                    }

                    if Token.Text == ";"
                    { if let Some(Top) = Stack.last_mut() { Top.Statement_Count += 1; } }

                    if ! Token.IsTrivia() && ! Token.IsComment()
                    {
                        LastSignificantWasReturn = matches!(Token.Kind, Token_Kind::Keyword(ref K) if matches!(K.as_str(), "return" | "throw" | "yield" | "default"))
                        || (Token.Text == "*" && LastSignificantWasReturn);
                    }

                    let Node = JS_Syntax_Node::Token(Token.clone());
                    if let Some(Top) = Stack.last_mut()
                    { Top.Children.push(Node); }
                    else
                    { RootNodes.push(Node); }
                    Idx += 1;
                }
            }
        }

        while let Some(Unclosed) = Stack.pop()
        {
            let Node = JS_Syntax_Node::Container(Unclosed);
            if let Some(Top) = Stack.last_mut()
            { Top.Children.push(Node); }
            else
            { RootNodes.push(Node); }
        }

        RootNodes
    }
}

pub struct JS_Layout_Planner<'a> { Config: & 'a Config_Settings, }

impl <'a> JS_Layout_Planner<'a>
{
    pub fn New(Config: & 'a Config_Settings) -> Self { JS_Layout_Planner { Config } }

    pub fn DecideLayout( & self, Container: & JS_Container, CurrentIndentLevel: usize, CurrentColumn: usize,) -> Layout_State
    {
        if Container.HasMultilineJSX()
        { return Layout_State::Expanded; }

        let HasComma = Container.Children.iter().any
        (
            | c | match c { JS_Syntax_Node::Token(t) => t.Text == ",", JS_Syntax_Node::Container(sub) => sub.Tail_Glue.iter().any( | g | g.Text == ","), }
        );

        // Switch to Monolith only for generic type containers (<{, <)
        if Container.Kind == Container_Kind::Angle && ! HasComma && ! Container.Has_Forced_Break
        { return Layout_State::Monolith; }

        // Variadic tuple in conditional extends
        if Container.Kind == Container_Kind::Bracket && Container.Children.iter().any( | c | match c { JS_Syntax_Node::Token(t) => t.Text == "infer", _ => false, }) && HasComma
        {
            return Layout_State::Expanded;
        }

        // Multiline function parameter list containing complex types / objects
        if Container.Kind == Container_Kind::Paren && Container.Children.iter().any( | c | match c { JS_Syntax_Node::Container(sub) => sub.Kind == Container_Kind::Brace, _ => false, }) && HasComma && Container.CalculateSingleLineSpan() > 70
        {
            return Layout_State::Expanded;
        }

        // Brace container with 3 or more statements/properties
        if Container.Kind == Container_Kind::Brace && Container.TotalStatements() >= 3
        { return Layout_State::Expanded; }

        // 1. Monolith First (Horizontal Density)
        if ! Container.Has_Forced_Break && Container.Statement_Count <= self.Config.Max_Statements_In_Monolith && Container.CalculateBlockDepth() <= self.Config.Max_Block_Depth && Container.CountTotalContainers()
        <= self.Config.Max_Containers_In_Monolith
        {
            let SingleSpan = Container.CalculateSingleLineSpan();
            if SingleSpan != usize::MAX
            {
                let BaseCol = if CurrentColumn > 0 { CurrentColumn } else { CurrentIndentLevel * self.Config.Indent_Width };
                let ProjectedCol = BaseCol + SingleSpan;
                if ProjectedCol <= self.Config.Canvas_Width { return Layout_State::Monolith; }
            }
        }

        // 2. Brace Grouping Second (Sole-Child Chain Compound Delimiters)
        if self.Config.Allow_Brace_Grouping && Container.IsSoleChildChain()
        {
            let Chain = Container.CollectChain();
            if Chain.len() >= 2 { return Layout_State::Grouped; }
        }
        // 3. Expanded Symmetry Last (Hierarchical Architecture)
        Layout_State::Expanded
    }
}

fn ContainerHasLineComment(C: & JS_Container) -> bool
{
    for child in & C.Children
    {
        match child
        {
            JS_Syntax_Node::Token(t) =>
            { if t.IsComment() && matches ! (t.Kind, Token_Kind::Comment_Line(_)) { return true; } }
            JS_Syntax_Node::Container(sub) =>
            { if ContainerHasLineComment(sub) { return true; } }
        }
    }
    false
}

fn IsInArrowHead(Nodes: & [JS_Syntax_Node], Index: usize) -> bool
{
    for Node in & Nodes[Index + 1..]
    {
        match Node
        {
            JS_Syntax_Node::Token(T) =>
            {
                if T.Text == "=>" { return true; }
                if T.Text == ";" || T.Text == "," { return false; }
                if matches!
                (
                    T.Text.as_str(), "const" | "let" | "var" | "function" | "class" | "interface" | "type" | "enum" | "export" | "import" | "return" | "if" | "while" | "for" | "switch" | "describe" | "it"
                )
                { return false; }
            }
            JS_Syntax_Node::Container(C) =>
            { if C.Tail_Glue.iter().any( | g | g.Text == ";" || g.Text == ",") { return false; } }
        }
    }
    false
}

fn IsNextTokenTernaryColon(Nodes: & [JS_Syntax_Node], Index: usize) -> bool
{
    if Index + 1 >= Nodes.len() { return false; }
    match & Nodes[Index + 1] { JS_Syntax_Node::Token(t) if t.Text == ":" => {} _ => return false, }
    let mut Depth: usize = 0;
    for k in (0..=Index).rev()
    {
        match & Nodes[k]
        {
            JS_Syntax_Node::Token(t) =>
            {
                if t.Text == ";" || t.Text == "{" || t.Text == "}" { break ; }
                if t.Text == ":" { Depth += 1; }
                else if t.Text == "?"
                {
                    let NextIsColon = k + 1 < Nodes.len() && match & Nodes[k + 1] { JS_Syntax_Node::Token(nt) => nt.Text == ":", _ => false, };
                    if ! NextIsColon { if Depth == 0 { return true; } else { Depth -= 1; } }
                }
            }
            _ => {}
        }
    }
    false
}

fn IsConstArrowFunction(Nodes: & [JS_Syntax_Node], Index: usize) -> bool
{
    let mut Start = Index;
    while Start > 0
    {
        match & Nodes[Start - 1]
        {
            JS_Syntax_Node::Token(T) if T.Text == ";" || T.Text == "," => break,
            JS_Syntax_Node::Container(C) if C.Tail_Glue.iter().any( | g | g.Text == ";" || g.Text == ",") => break,
            JS_Syntax_Node::Token(T) if matches!(T.Text.as_str(), "const" | "let" | "var") => { Start -= 1; break ; }
            _ => Start -= 1,
        }
    }
    let mut End = Index;
    while End < Nodes.len()
    {
        match & Nodes[End]
        {
            JS_Syntax_Node::Token(T) if T.Text == ";" || T.Text == "," => { End += 1; break ; }
            JS_Syntax_Node::Container(C) if C.Tail_Glue.iter().any( | g | g.Text == ";" || g.Text == ",") => { End += 1; break ; }
            _ => End += 1,
        }
    }

    let Slice = & Nodes[Start..End];

    let StartsWithVar = Slice.iter()
   .filter_map( | N | match N { JS_Syntax_Node::Token(T) if ! T.IsTrivia() => Some(T.Text.as_str()), _ => None })
   .take(3)
   .any( | Text | matches ! (Text, "const" | "let" | "var"));

    let IsTypeDecl = Slice.iter()
   .filter_map( | N | match N { JS_Syntax_Node::Token(T) if ! T.IsTrivia() => Some(T.Text.as_str()), _ => None })
   .take(3)
   .any( | Text | matches ! (Text, "type" | "interface"));

    let HasAssign = Slice.iter().any( | N | match N { JS_Syntax_Node::Token(T) => T.Text == "=", _ => false, });
    let HasArrow = Slice.iter().any( | N | match N { JS_Syntax_Node::Token(T) => T.Text == "=>", _ => false, });

    StartsWithVar && ! IsTypeDecl && HasAssign && HasArrow
}

fn IsArrowFunctionBody(Nodes: & [JS_Syntax_Node], Index: usize) -> bool
{
    if Index == 0 { return false; }
    for Node in Nodes[..Index].iter().rev()
    {
        match Node
        {
            JS_Syntax_Node::Token(T) =>
            {
                if T.Text == "=>" { return true; }
                if T.Text == ";" || T.Text == "," { return false; }
                if matches!(T.Text.as_str(), "const" | "let" | "var" | "function" | "class" | "return") { return false; }
            }
            JS_Syntax_Node::Container(C) =>
            { if C.Tail_Glue.iter().any( | g | g.Text == ";" || g.Text == ",") { return false; } }
        }
    }
    false
}

#[derive(Debug, Clone)]
struct JsxTagInfo
{ TagName: String, HeaderEndIndex: usize, CloseTagIndex: Option<usize>, IsSelfClosing: bool , IsMultiline: bool , }

pub struct JS_Emitter<'a>
{
    Config: & 'a Config_Settings,
    Planner: JS_Layout_Planner<'a>,
    Output: String,
    Current_Line_Len: usize,
    Line_Has_Content: bool,
    Base_Column_Offsets: Vec<usize>,
    JSX_Depth: usize,
    JSX_Open_Tags: Vec<String>,
    In_JSX_Tag_Header: bool,
    In_JSX_Closing_Tag: bool,
    Pending_Multiline_Tag_Open: bool,
    In_Function_Return_Type: bool,
    Current_JSX_Attr_Align_Max: Option<usize>,
    Current_JSX_Attr_Name_Len: Option<usize>,
}

impl <'a> JS_Emitter<'a>
{
    pub fn New(Config: & 'a Config_Settings) -> Self
    {
        JS_Emitter
        {
            Config,
            Planner: JS_Layout_Planner::New(Config),
            Output: String:: new (),
            Current_Line_Len: 0,
            Line_Has_Content: false,
            Base_Column_Offsets: Vec:: new (),
            JSX_Depth: 0,
            JSX_Open_Tags: Vec:: new (),
            In_JSX_Tag_Header: false,
            In_JSX_Closing_Tag: false,
            Pending_Multiline_Tag_Open: false,
            In_Function_Return_Type: false,
            Current_JSX_Attr_Align_Max: None,
            Current_JSX_Attr_Name_Len: None,
        }
    }

    pub fn Emit(mut self, Nodes: & [JS_Syntax_Node]) -> String
    {
        self.EmitNodeList(Nodes, 0);
        if ! self.Output.ends_with('\n') { self.Output.push('\n'); }
        self.Output
    }

    fn WriteNewline( & mut self)
    {
        while self.Output.ends_with(' ') { self.Output.pop(); }
        self.Output.push('\n');
        self.Current_Line_Len = 0;
        self.Line_Has_Content = false;
    }

    fn EnsureNewline( & mut self) { if self.Line_Has_Content { self.WriteNewline(); } }

    fn EnsureBlankLine( & mut self)
    {
        if self.Config.Max_Blank_Lines == 0 || self.Output.is_empty() { return ; }
        self.EnsureNewline();
        if ! self.Output.ends_with("\n\n")
        {
            if ! self.Config.Preserve_Empty_Lines
            && (self.Output.ends_with("{\n") || self.Output.ends_with("[\n") || self.Output.ends_with("(\n"))
            { return ; }
            self.WriteNewline();
        }
    }

    fn EmitIndent( & mut self, Level: usize)
    {
        if ! self.Line_Has_Content
        {
            let IndentStr = if let Some( & BaseCol) = self.Base_Column_Offsets.last()
            {
                let Additional = Level * self.Config.Indent_Width;
                " ".repeat(BaseCol + Additional)
            }
            else
            { self.Config.IndentString(Level) };
            self.Output.push_str( & IndentStr);
            self.Current_Line_Len = IndentStr.len();
            self.Line_Has_Content = true;
        }
    }

    fn EmitRaw( & mut self, Text: & str)
    {
        self.Output.push_str(Text);
        if Text.contains('\n')
        { self.Current_Line_Len = Text.rsplit('\n').next().map_or(0, | L | L.len()); }
        else
        { self.Current_Line_Len += Text.len(); }
        self.Line_Has_Content = true;
    }

    fn EmitSpace( & mut self)
    {
        if self.Line_Has_Content && self.Current_Line_Len > 0 && ! self.Output.ends_with(' ') && ! self.Output.ends_with('\n')
        {
            self.Output.push(' ');
            self.Current_Line_Len += 1;
        }
    }

    fn InspectJsxTag(Nodes: & [JS_Syntax_Node], Index: usize) -> Option<JsxTagInfo>
    {
        if Index >= Nodes.len() { return None; }
        match & Nodes[Index]
        { JS_Syntax_Node::Token(T) if T.Text == "<" => {} _ => return None, }

        // A JSX tag cannot be preceded by an identifier, number, string, ), ], ++, --
        if Index > 0
        {
            match & Nodes[Index - 1]
            {
                JS_Syntax_Node::Token(prev_t) =>
                {
                    let is_preceding_kw = matches!(prev_t.Text.as_str(), "return" | "default" | "yield" | "case" | "await" | "typeof");
                    if (matches ! (prev_t.Kind, Token_Kind::Identifier(_) | Token_Kind::Number(_) | Token_Kind::String_Lit(_) | Token_Kind::Template_Lit(_) | Token_Kind::Regex_Lit(_)) && ! is_preceding_kw)
                    || matches!(prev_t.Text.as_str(), "this" | "super" | "true" | "false" | "null" | ")" | "]" | "++" | "--")
                    { return None; }
                }
                JS_Syntax_Node::Container(prev_c) => { if prev_c.Kind == Container_Kind::Paren || prev_c.Kind == Container_Kind::Bracket { return None; } }
            }
        }

        let mut ScanIdx = Index + 1;
        let TagName = if ScanIdx < Nodes.len()
        {
            match & Nodes[ScanIdx]
            {
                JS_Syntax_Node::Token(T) if T.Text == ">" => String:: new (),
                JS_Syntax_Node::Token(T) if T.Text.chars().next().map_or(false, | c | c.is_ascii_alphabetic() || c == '_' || c == '$') =>
                {
                    if IsJSKeyword( & T.Text) { return None; }
                    let mut FullName = T.Text.clone();
                    ScanIdx += 1;
                    while ScanIdx < Nodes.len()
                    {
                        if let JS_Syntax_Node::Token(dot) = & Nodes[ScanIdx]
                        {
                            if dot.Text == "." && ScanIdx + 1 < Nodes.len()
                            {
                                if let JS_Syntax_Node::Token(sub_name) = & Nodes[ScanIdx + 1]
                                {
                                    FullName.push('.');
                                    FullName.push_str( & sub_name.Text);
                                    ScanIdx += 2;
                                    continue;
                                }
                            }
                        }
                        break;
                    }
                    FullName
                }
                _ => return None,
            }
        }
        else
        { return None; };

        let mut HeaderEndIndex = None;
        let mut IsSelfClosing = false;
        let mut HeaderHasNewlines = false;

        while ScanIdx < Nodes.len()
        {
            match & Nodes[ScanIdx]
            {
                JS_Syntax_Node::Token(T) =>
                {
                    if T.Preceding_Newlines > 0 { HeaderHasNewlines = true; }
                    if T.Text == "/>"
                    { HeaderEndIndex = Some(ScanIdx); IsSelfClosing = true; break ; }
                    if T.Text == ">"
                    { HeaderEndIndex = Some(ScanIdx); IsSelfClosing = false; break ; }
                }
                JS_Syntax_Node::Container(C) =>
                { if C.HasMultilineJSX() { HeaderHasNewlines = true; } }
            }
            ScanIdx += 1;
        }

        let HeaderEnd = HeaderEndIndex?;

        // A JSX tag header cannot contain the `extends` keyword or binary/statement delimiters
        for n in & Nodes[Index..=HeaderEnd]
        {
            if let JS_Syntax_Node::Token(t) = n
            { if matches!(t.Text.as_str(), "extends" | ";" | "&&" | "||" | "==" | "!=" | "===" | "!==") { return None; } }
        }
        // A JSX tag header closed by `>` cannot be immediately followed by `(` (e.g. `<T>(props) =>`)
        if ! IsSelfClosing && HeaderEnd + 1 < Nodes.len()
        {
            match & Nodes[HeaderEnd + 1]
            {
                JS_Syntax_Node::Token(t) if t.Text == "(" => return None,
                JS_Syntax_Node::Container(c) if c.Kind == Container_Kind::Paren => return None,
                _ => {}
            }
        }

        let mut HeaderTokenLen: usize = 0;
        let mut HeaderHasComment = false;
        for n in & Nodes[Index..=HeaderEnd]
        {
            match n
            {
                JS_Syntax_Node::Token(t) =>
                {
                    if t.IsComment() || t.Text.contains('\n') { HeaderHasComment = true; }
                    HeaderTokenLen = HeaderTokenLen.saturating_add(t.Text.len() + 1);
                }
                JS_Syntax_Node::Container(c) =>
                {
                    if c.Has_Forced_Break { HeaderHasComment = true; }
                    let span = c.CalculateSingleLineSpan();
                    if span == usize::MAX { HeaderHasComment = true; }
                    else { HeaderTokenLen = HeaderTokenLen.saturating_add(span); }
                }
            }
        }

        if IsSelfClosing
        {
            let IsMultiline = if ! HeaderHasComment && HeaderTokenLen <= 90 { false } else { HeaderHasNewlines };
            return Some(JsxTagInfo { TagName, HeaderEndIndex: HeaderEnd, CloseTagIndex: None, IsSelfClosing: true, IsMultiline, });
        }

        let mut Depth = 1;
        let mut SearchIdx = HeaderEnd + 1;
        let mut HasChildNewlines = false;

        while SearchIdx < Nodes.len()
        {
            match & Nodes[SearchIdx]
            {
                JS_Syntax_Node::Token(T) =>
                {
                    if T.Preceding_Newlines > 0 { HasChildNewlines = true; }
                    if T.Text == "<"
                    {
                        if SearchIdx + 1 < Nodes.len()
                        {
                            let IsOpen = match & Nodes[SearchIdx + 1]
                            {
                                JS_Syntax_Node::Token(name_tok) => name_tok.Text == ">" || name_tok.Text.chars().next().map_or(false, | c | c.is_ascii_alphabetic() || c == '_' || c == '$'),
                                _ => false,
                            };
                            if IsOpen
                            {
                                let mut CheckIdx = SearchIdx + 1;
                                let mut SelfClose = false;
                                while CheckIdx < Nodes.len()
                                {
                                    if let JS_Syntax_Node::Token(ct) = & Nodes[CheckIdx]
                                    { if ct.Text == "/>" { SelfClose = true; break ; } if ct.Text == ">" { break ; } }
                                    CheckIdx += 1;
                                }
                                if ! SelfClose { Depth += 1; }
                            }
                        }
                    }
                    else if T.Text == "</"
                    { Depth -= 1; if Depth == 0 { break ; } }
                }
                JS_Syntax_Node::Container(C) =>
                { if C.HasMultilineJSX() { HasChildNewlines = true; } }
            }
            SearchIdx += 1;
        }

        let CloseTagIdx = if Depth == 0 && SearchIdx < Nodes.len() { Some(SearchIdx) } else { None };

        let IsTrulyMultiline = HeaderHasNewlines || HasChildNewlines;

        Some(JsxTagInfo { TagName, HeaderEndIndex: HeaderEnd, CloseTagIndex: CloseTagIdx, IsSelfClosing: false, IsMultiline: IsTrulyMultiline, })
    }

    fn EmitNodeList( & mut self, Nodes: & [JS_Syntax_Node], Level: usize)
    {
        let Total = Nodes.len();
        let mut Index = 0;
        let mut InPropertyValue = false;

        let mut Multiline_Open_Indices = std::collections::HashSet:: new ();
        let mut Multiline_Close_Indices = std::collections::HashSet:: new ();
        for i in 0..Total
        {
            if let JS_Syntax_Node::Token(t) = & Nodes[i]
            {
                if t.Text == "<"
                {
                    if let Some(info) = Self::InspectJsxTag(Nodes, i)
                    {
                        if info.IsMultiline
                        {
                            Multiline_Open_Indices.insert(i);
                            if let Some(close_idx) = info.CloseTagIndex
                            { Multiline_Close_Indices.insert(close_idx); }
                        }
                    }
                }
            }
        }

        while Index < Total
        {
            let Node = & Nodes[Index];
            let EffectiveLevel = if InPropertyValue { Level + 1 } else { Level };

            match Node
            {
                JS_Syntax_Node::Token(T) =>
                {
                    if self.In_Function_Return_Type && T.Text == ":" && self.Output.ends_with(')')
                    {
                        self.EmitRaw(":");
                        self.EmitSpace();
                        Index += 1;
                        continue;
                    }
                    else if T.Text == "?" &&
                    (
                        InPropertyValue ||
                        (
                            Index + 1 < Total && matches!( & Nodes[Index + 1], JS_Syntax_Node::Container(c) if c.Kind == Container_Kind::Brace || c.Kind == Container_Kind::Paren)
                        )
                    )
                    { self.EnsureNewline(); self.EmitIndent(EffectiveLevel); self.EmitRaw("?"); self.WriteNewline(); }
                    else if T.Text == ":" && ! self.Line_Has_Content
                    { self.EmitIndent(EffectiveLevel); self.EmitRaw(":"); self.EmitSpace(); }
                    else
                    { self.EmitSingleToken(T, EffectiveLevel, Nodes, Index, & Multiline_Open_Indices, & Multiline_Close_Indices); }

                    if T.Text == ";"
                    { InPropertyValue = false; if Level == 0 { self.JSX_Depth = 0; } }
                }
                JS_Syntax_Node::Container(C) =>
                {
                    if C.Open_Token.Text == "${"
                    { self.EmitStringInterpolation(C, EffectiveLevel); Index += 1; continue ; }

                    let NextTokenText: Option< & str> = if Index + 1 < Total
                    {
                        match & Nodes[Index + 1]
                        { JS_Syntax_Node::Token(T) => Some(T.Text.as_str()), JS_Syntax_Node::Container(Sub) => Some(Sub.Open_Token.Text.as_str()), }
                    }
                    else
                    { None };

                    if (C.Kind == Container_Kind::Bracket || C.Kind == Container_Kind::Brace) && self.Output.ends_with(':')
                    { self.EmitSpace(); }
                    if self.In_Function_Return_Type && ! self.Output.ends_with(':') && ! self.Output.ends_with(": ")
                    { if C.Kind == Container_Kind::Brace && NextTokenText != Some("=>") { self.In_Function_Return_Type = false; self.EnsureNewline(); } }

                    if C.Kind != Container_Kind::Angle && C.Open_Token.Preceding_Newlines >= 2
                    { self.EnsureBlankLine(); }

                    let InArrowHead = IsInArrowHead(Nodes, Index);
                    let IsArrowBody = IsArrowFunctionBody(Nodes, Index);
                    let IsConstArrow = IsConstArrowFunction(Nodes, Index);

                    let EffectiveContainerLevel = if self.In_JSX_Tag_Header || InPropertyValue { Level + self.JSX_Depth + 1 }
                    else { Level + self.JSX_Depth };

                    let mut Layout = self.Planner.DecideLayout(C, EffectiveContainerLevel, self.Current_Line_Len);

                    let HasCommentOrForcedBreak = C.Has_Forced_Break || ContainerHasLineComment(C);

                    // Edge case: const ..... = ... => ... syntax (Monolith only)
                    if IsConstArrow && ! HasCommentOrForcedBreak
                    {
                        if InArrowHead
                        { Layout = Layout_State::Monolith; }
                        else if IsArrowBody && C.TotalStatements() <= 1 && ! C.HasMultilineJSX()
                        { Layout = Layout_State::Monolith; }
                    }
                    else if C.Kind == Container_Kind::Brace && NextTokenText == Some("=>") && ! HasCommentOrForcedBreak
                    {
                        // An object/type brace immediately preceding `=>` must be Monolith
                        // to prevent detaching `=>` onto its own line
                        Layout = Layout_State::Monolith;
                    }

                    let Saved_JSX_Depth = self.JSX_Depth;
                    let Saved_In_Header = self.In_JSX_Tag_Header;
                    let Saved_Pending_Open = self.Pending_Multiline_Tag_Open;

                    self.JSX_Depth = 0;
                    self.In_JSX_Tag_Header = false;
                    self.Pending_Multiline_Tag_Open = false;

                    let NextIsTernary = IsNextTokenTernaryColon(Nodes, Index);
                    let NextIsReturnTypeColon = C.Kind == Container_Kind::Paren && NextTokenText == Some(":") && ! NextIsTernary;

                    self.EmitContainerNodeWithLayout(C, EffectiveContainerLevel, Layout, NextTokenText, NextIsReturnTypeColon);

                    if NextIsReturnTypeColon
                    { self.In_Function_Return_Type = true; }

                    self.JSX_Depth = Saved_JSX_Depth;
                    self.In_JSX_Tag_Header = Saved_In_Header;
                    self.Pending_Multiline_Tag_Open = Saved_Pending_Open;

                    if Level == 0 && C.Kind == Container_Kind::Brace
                    { InPropertyValue = false; }

                    if C.Tail_Glue.iter().any( | g | g.Text == ",") && EffectiveLevel > 0
                    { self.EnsureNewline(); }

                    if C.Kind == Container_Kind::Bracket && C.Tail_Glue.iter().any( | g | g.Text == ":")
                    {
                        let HasMultiLineValue = Nodes[Index + 1..].iter()
                       .take_while( | n | match n { JS_Syntax_Node::Token(t) => t.Text != ";" && t.Text != ",", _ => true })
                       .any
                        (
                            | n | match n { JS_Syntax_Node::Container(_) => true, JS_Syntax_Node::Token(t) => t.Preceding_Newlines > 0 || t.Text == "?" || t.Text == ":", }
                        );

                        if HasMultiLineValue
                        { self.EnsureNewline(); InPropertyValue = true; }
                    }

                    // Check if followed by continuation keyword (else, catch, finally)
                    let NextContinuation = if Index + 1 < Total
                    {
                        match & Nodes[Index + 1] { JS_Syntax_Node::Token(T) if matches ! (T.Text.as_str(), "else" | "catch" | "finally") => { Some(T.Text.clone()) } _ => None, }
                    }
                    else { None };

                    let SuppressNewlineAfterBrace = match NextTokenText
                    {
                        Some("/>") | Some(">") | Some("</") | Some(")") | Some("]") | Some("}") | Some(",") | Some(":") | Some(";") | Some("as") | Some("satisfies") => true,
                        _ => false,
                    };

                    let PrecededByEquals = Index > 0 && matches!( & Nodes[Index - 1], JS_Syntax_Node::Token(t) if t.Text == "=");
                    let NextIsSameLineToken = Index + 1 < Total && match & Nodes[Index + 1] { JS_Syntax_Node::Token(t) => t.Preceding_Newlines == 0, _ => false, };

                    if NextContinuation.is_some() { self.EnsureNewline(); }
                    else if NextTokenText == Some("=>")
                    { if ! self.Output.ends_with(' ') { self.EmitSpace(); } }
                    else if C.Tail_Glue.iter().any( | G | G.Text == ";")
                    {
                        self.EnsureNewline();
                        if Level == 0 { self.JSX_Depth = 0; InPropertyValue = false; }
                    }
                    else if C.Kind == Container_Kind::Brace
                    {
                        if C.Is_JSX_Expression
                        {
                            let NextIsContainer = Index + 1 < Total && matches!( & Nodes[Index + 1], JS_Syntax_Node::Container(_));
                            let NextHasNewlines = Index + 1 < Total && match & Nodes[Index + 1] { JS_Syntax_Node::Token(t) => t.Preceding_Newlines > 0, JS_Syntax_Node::Container(c) => c.Open_Token.Preceding_Newlines > 0, };
                            if NextTokenText == Some("/>") && ! self.Output.ends_with(' ')
                            { self.EmitSpace(); }
                            else if NextHasNewlines
                            { self.EnsureNewline(); }
                            else if (PrecededByEquals || NextIsContainer) && ! self.Output.ends_with(' ') && NextTokenText != Some(">")
                            { self.EmitSpace(); }
                        }
                        else if SuppressNewlineAfterBrace
                        { if NextTokenText == Some("/>") && ! self.Output.ends_with(' ') { self.EmitSpace(); } }
                        else if PrecededByEquals && NextIsSameLineToken && NextTokenText != Some(">")
                        { if ! self.Output.ends_with(' ') { self.EmitSpace(); } }
                        else
                        { self.EnsureNewline(); }
                    }
                }
            }

            Index += 1;
        }
    }

    fn EmitSingleToken
    (
        & mut self,
        Token: & Token_Info,
        Level: usize,
        Nodes: & [JS_Syntax_Node],
        Index: usize,
        Multiline_Open_Indices: & std::collections::HashSet<usize>,
        Multiline_Close_Indices: & std::collections::HashSet<usize>,
    )
    {
        if let Token_Kind::Comment_Line(CommentText) = & Token.Kind
        {
            if Token.Preceding_Newlines > 0
            { self.EnsureNewline(); if Token.Preceding_Newlines >= 2 { self.EnsureBlankLine(); } }
            if self.Line_Has_Content { self.EmitSpace(); } else { self.EmitIndent(Level + self.JSX_Depth); }
            self.EmitRaw(CommentText);
            self.WriteNewline();
            return ;
        }

        if let Token_Kind::Comment_Block(CommentText) = & Token.Kind
        {
            if Token.Preceding_Newlines > 0
            { self.EnsureNewline(); if Token.Preceding_Newlines >= 2 { self.EnsureBlankLine(); } }
            if ! self.Line_Has_Content { self.EmitIndent(Level + self.JSX_Depth); } else { self.EmitSpace(); }
            self.EmitRaw(CommentText);
            if CommentText.contains("@jsx")
            { self.WriteNewline(); }
            return ;
        }

        if let Token_Kind::Template_Lit(ref Text) = & Token.Kind
        {
            if Text.starts_with("`\n") && ! Self::PrecedingNonTriviaIsASIBreak(Nodes, Index)
            {
                self.EnsureNewline();
                self.EmitIndent(Level + self.JSX_Depth);
                self.EmitRaw("`");
                let Rest = & Text[1..];
                self.EmitRaw(Rest);
                return ;
            }
        }

        if Token.IsTrivia() { return ; }

        let IsJsxTag = Token.Text == "<" && Self::InspectJsxTag(Nodes, Index).is_some();
        if IsJsxTag
        {
            self.In_JSX_Tag_Header = true;
            if Multiline_Open_Indices.contains( & Index)
            {
                if let Some(info) = Self::InspectJsxTag(Nodes, Index)
                {
                    let mut max_attr_len = 0;
                    for k in (Index + 1)..info.HeaderEndIndex
                    {
                        if let JS_Syntax_Node::Token(at) = & Nodes[k]
                        {
                            if at.Preceding_Newlines > 0 && k + 1 < Nodes.len()
                            {
                                if let JS_Syntax_Node::Token(next_t) = & Nodes[k + 1]
                                { if next_t.Text == "=" { max_attr_len = max_attr_len.max(at.Text.len()); } }
                            }
                        }
                    }
                    if max_attr_len > 0
                    { self.Current_JSX_Attr_Align_Max = Some(max_attr_len); }
                    if ! info.IsSelfClosing
                    { self.Pending_Multiline_Tag_Open = true; }
                }
            }
        }
        else if Token.Text == "</"
        {
            self.In_JSX_Closing_Tag = true;
            if Multiline_Close_Indices.contains( & Index)
            { self.JSX_Depth = self.JSX_Depth.saturating_sub(1); self.EnsureNewline(); }
        }

        if self.In_JSX_Tag_Header && Token.Preceding_Newlines > 0 && Index + 1 < Nodes.len()
        {
            if let JS_Syntax_Node::Token(next_t) = & Nodes[Index + 1]
            { if next_t.Text == "=" { self.Current_JSX_Attr_Name_Len = Some(Token.Text.len()); } }
        }

        let EffectiveTokenLevel = if Token.Text == "</" && Multiline_Close_Indices.contains( & Index)
        { Level + self.JSX_Depth }
        else if Token.Text == "<"
        { Level + self.JSX_Depth }
        else if self.In_JSX_Tag_Header
        {
            if Token.Text == ">" || Token.Text == "/>"
            { Level + self.JSX_Depth }
            else if Token.Preceding_Newlines > 0
            { Level + self.JSX_Depth + 1 }
            else
            { Level + self.JSX_Depth }
        }
        else
        { Level + self.JSX_Depth };

        if self.In_Function_Return_Type
        {
            if Token.Text == ":" && self.Output.ends_with(')')
            { self.EmitRaw(":"); self.EmitSpace(); return ; }
            if Token.Text == "=>" || Token.Text == ";"
            { self.In_Function_Return_Type = false; }
        }

        let PrecededByAssignment = Index > 0 && match & Nodes[Index - 1]
        { JS_Syntax_Node::Token(t) => matches ! (t.Text.as_str(), "=" | "+=" | "-=" | "*=" | "/=" | "%=" | "**=" | "??=" | "&&=" | "||=" | "<<=" | ">>=" | ">>>=" | "&=" | "|=" | "^="), _ => false, };

        if Token.Text == "=>"
        { if ! self.Output.ends_with(' ') { self.EmitSpace(); } }
        else if PrecededByAssignment
        { if ! self.Output.ends_with(' ') { self.EmitSpace(); } }
        else if Token.Preceding_Newlines > 0 && ! self.In_Function_Return_Type
        {
            self.EnsureNewline();
            if Token.Preceding_Newlines >= 2
            { self.EnsureBlankLine(); }
        }

        if ! self.Line_Has_Content
        { self.EmitIndent(EffectiveTokenLevel); }
        else
        {
            let NextIsColon = Index + 1 < Nodes.len() && match & Nodes[Index + 1] { JS_Syntax_Node::Token(next_t) => next_t.Text == ":", _ => false, };
            if !(Token.Text == "?" && NextIsColon)
            { self.EmitSpaceBeforeToken(Token, Nodes, Index); }
        }

        let WasInHeader = self.In_JSX_Tag_Header;
        let WasInClosing = self.In_JSX_Closing_Tag;

        if Token.Text == "=" && self.In_JSX_Tag_Header
        {
            if let (Some(max), Some(attr_len)) = (self.Current_JSX_Attr_Align_Max, self.Current_JSX_Attr_Name_Len)
            {
                if attr_len < max
                { let extra = max - attr_len; for _ in 0..extra { self.EmitRaw(" "); } }
            }
            self.Current_JSX_Attr_Name_Len = None;
        }

        if Token.Text == ";" && self.Line_Has_Content && self.Output.ends_with(' ')
        {
            let LastLine = self.Output.rsplit('\n').next().unwrap_or("");
            if ! LastLine.trim().is_empty()
            {
                while self.Output.ends_with(' ')
                {
                    self.Output.pop();
                    self.Current_Line_Len = self.Current_Line_Len.saturating_sub(1);
                }
            }
        }

        self.EmitRaw( & Token.Text);

        if Token.Text == ">" && self.In_JSX_Tag_Header
        {
            self.In_JSX_Tag_Header = false;
            self.Current_JSX_Attr_Align_Max = None;
            self.Current_JSX_Attr_Name_Len = None;
            if self.Pending_Multiline_Tag_Open
            { self.Pending_Multiline_Tag_Open = false; self.JSX_Depth += 1; self.EnsureNewline(); }
        }
        else if Token.Text == "/>" && self.In_JSX_Tag_Header
        {
            self.In_JSX_Tag_Header = false;
            self.Current_JSX_Attr_Align_Max = None;
            self.Current_JSX_Attr_Name_Len = None;
            self.Pending_Multiline_Tag_Open = false;
            if Index + 1 < Nodes.len()
            {
                match & Nodes[Index + 1]
                { JS_Syntax_Node::Token(next_t) if next_t.Preceding_Newlines > 0 => { self.EnsureNewline(); } _ => {} }
            }
        }
        else if Token.Text == ">" && self.In_JSX_Closing_Tag
        { self.In_JSX_Closing_Tag = false; }

        if Token.Text == ";" || (Token.Text == "," && Level > 0) { self.WriteNewline(); }
        else if let Token_Kind::Keyword(K) = & Token.Kind
        {
            if matches!
            (
                K.as_str(), "if" | "while" | "for" | "switch" | "catch" | "with" | "return" | "throw" | "yield" | "case" | "new" | "typeof" | "void" | "delete" | "as" | "from" | "export" | "import" | "const" | "let" | "var" | "function" | "class" | "interface" | "type" | "enum" | "extends" | "implements" | "async" | "await" | "default" | "else" | "readonly" | "infer" | "keyof" | "in"
            )
            {
                let PrecededByDot = Self::PrevNonTriviaToken(Nodes, Index).map_or(false, | (_, pt) | pt.Text == "." || pt.Text == "?.");
                let NextIsPunct = Self::NextNonTriviaToken(Nodes, Index).map_or
                (
                    false, | nt | matches!(nt.Text.as_str(), ":" | ";" | "," | ")" | "]" | "}" | ">" | "." | "?.")
                );
                if ! PrecededByDot && ! NextIsPunct { self.EmitSpace(); }
            }
        }
        else if let Token_Kind::Operator(Op) = & Token.Kind
        {
            if matches!
            (
                Op.as_str(),
                "<" | ">" | "=" | "=>" | "===" | "!==" | "==" | "!=" | "<=" | ">=" | "&&" | "||" | "??" | "??=" | "&&=" | "||=" | "+=" | "-=" | "*=" | "/=" | "%=" | "**=" | "&=" | "|=" | "^=" | "<<" | ">>" | ">>>" | "<<=" | ">>=" | ">>>=" | "+" | "-" | "*" | "/" | "%" | "**" | "&" | "|" | "^"
            )
            {
                if Op == "<" && IsJsxTag
                {
                    // JSX opening tag `<` does not get trailing space
                }
                else if (Op == "<" || Op == ">") && (WasInHeader || WasInClosing || self.In_JSX_Tag_Header || self.In_JSX_Closing_Tag)
                {
                    // inside tag header or tag close, `<` and `>` do not get automatic trailing space
                }
                else
                { self.EmitSpace(); }
            }
        }
    }

    fn PrevNonTriviaToken(Nodes: & [JS_Syntax_Node], Index: usize) -> Option<(usize, & Token_Info)>
    {
        for I in (0..Index).rev()
        {
            match & Nodes[I]
            {
                JS_Syntax_Node::Token(T) => { if ! T.IsTrivia() && ! T.IsComment() { return Some((I, T)); } }
                JS_Syntax_Node::Container(_) => return None,
            }
        }
        None
    }

    fn NextNonTriviaToken(Nodes: & [JS_Syntax_Node], Index: usize) -> Option< & Token_Info>
    {
        for Node in & Nodes[Index + 1..]
        {
            match Node
            {
                JS_Syntax_Node::Token(T) => { if ! T.IsTrivia() && ! T.IsComment() { return Some(T); } }
                JS_Syntax_Node::Container(_) => return None,
            }
        }
        None
    }

    /// Returns true if the preceding non-trivia token is `return`, `throw`, `yield`, or `yield *`,
    /// where inserting a newline before a template literal triggers JavaScript ASI or a syntax error.
    fn PrecedingNonTriviaIsASIBreak(Nodes: & [JS_Syntax_Node], Index: usize) -> bool
    {
        let mut SawStar = false;
        for Node in Nodes[..Index].iter().rev()
        {
            match Node
            {
                JS_Syntax_Node::Token(T) =>
                {
                    if T.IsTrivia() || T.IsComment() { continue ; }
                    if T.Text == "*" && ! SawStar { SawStar = true; continue ; }
                    return matches!(T.Kind, Token_Kind::Keyword(ref K) if matches!(K.as_str(), "return" | "throw" | "yield"));
                }
                JS_Syntax_Node::Container(_) => return false,
            }
        }
        false
    }

    fn NodeBeforeIsPostfixOperand(Nodes: & [JS_Syntax_Node], OpIndex: usize) -> bool
    {
        if OpIndex == 0 { return false; }
        for I in (0..OpIndex).rev()
        {
            match & Nodes[I]
            {
                JS_Syntax_Node::Token(T) =>
                {
                    if T.IsTrivia() || T.IsComment() { continue ; }
                    return matches!(T.Kind, Token_Kind::Identifier(_) | Token_Kind::Number(_) | Token_Kind::String_Lit(_) | Token_Kind::Template_Lit(_))
                    || matches!(T.Text.as_str(), ")" | "]" | "this" | "super");
                }
                JS_Syntax_Node::Container(C) =>
                { return matches!(C.Kind, Container_Kind::Paren | Container_Kind::Bracket); }
            }
        }
        false
    }

    fn EmitSpaceBeforeToken( & mut self, Token: & Token_Info, Nodes: & [JS_Syntax_Node], Index: usize)
    {
        // Postfix ++ / --
        if (Token.Text == "++" || Token.Text == "--")
        && Index > 0
        && matches!( & Nodes[Index - 1], JS_Syntax_Node::Token(ref prev_t) if matches ! (prev_t.Kind, Token_Kind::Identifier(_)) || prev_t.Text == ")")
        {
            return ;
        }

        let IsJsxTag = Token.Text == "<" && Self::InspectJsxTag(Nodes, Index).is_some();
        if ((Token.Text == "<" && IsJsxTag) || Token.Text == "</") && Index > 0
        { if matches ! ( & Nodes[Index - 1], JS_Syntax_Node::Token(ref prev_t) if matches ! (prev_t.Kind, Token_Kind::String_Lit(_))) { return ; } }
        if IsJsxTag
        { if self.Output.ends_with('(') || self.Output.ends_with('[') || self.Output.ends_with('{') { return ; } }
        if (Token.Text == "[" || Token.Text == "(")
        && Index > 0
        && matches!
        (
            & Nodes[Index - 1], JS_Syntax_Node::Token(ref prev_t) if matches!(prev_t.Kind, Token_Kind::Identifier(_)) || matches!(prev_t.Text.as_str(), ")" | "]" | ">" | "this" | "super")
        )
        { return ; }
        if matches!(Token.Kind, Token_Kind::String_Lit(_)) && self.Output.ends_with('}')
        { return ; }
        if matches!(Token.Kind, Token_Kind::Template_Lit(_))
        {
            if self.Output.ends_with(':') || self.Output.ends_with('?') || self.Output.ends_with('=') || self.Output.ends_with("*/")
            { self.EmitSpace(); }
            return ;
        }
        if Token.Text == ";" || Token.Text == "," || Token.Text == "." || Token.Text == "?." { return ; }
        if self.Output.ends_with('.') || self.Output.ends_with("?.") { return ; }
        if self.Output.ends_with('(') || self.Output.ends_with('[') { return ; }
        if self.Output.ends_with("</") { return ; }
        if self.Output.ends_with('<') && (self.In_JSX_Tag_Header || IsJsxTag) { return ; }
        if self.Output.ends_with('#') { return ; }
        if self.Output.ends_with("${") { return ; }
        if let Some((PrevIdx, PrevTok)) = Self::PrevNonTriviaToken(Nodes, Index)
        {
            if PrevTok.Text == "~" { return ; }
            if PrevTok.Text == "!"
            {
                let PrecededByOperand = Self::NodeBeforeIsPostfixOperand(Nodes, PrevIdx);
                let NextIsBinaryOp = (matches!(Token.Kind, Token_Kind::Operator(_)) && ! matches!(Token.Text.as_str(), "!" | "~" | "++" | "--"))
                || matches!(Token.Text.as_str(), "as" | "satisfies" | "in" | "instanceof" | "?" | ":");
                if ! (PrecededByOperand && NextIsBinaryOp)
                { return ; }
            }
        }
        if (Token.Text == ">" || Token.Text == "</") && self.In_JSX_Tag_Header { return ; }
        if Token.Text == "</" { return ; }
        if Token.Text == ">" && (self.In_JSX_Tag_Header || self.In_JSX_Closing_Tag)
        { return ; }
        if Token.Text == "/>" { self.EmitSpace(); return ; }
        if self.Output.ends_with('>') && ! self.Output.ends_with(" >") && ! self.Output.ends_with(" >>") && ! self.Output.ends_with(" >>>") && ! self.Output.ends_with("=>") && ! self.Output.ends_with("->")
        {
            if self.In_JSX_Tag_Header && (Token.Text == "<" || Token.Text == "</" || Token.Text == "/>")
            { return ; }
            if matches!(Token.Kind, Token_Kind::String_Lit(_))
            { return ; }
        }
        if self.Output.ends_with(' ') || Token.Text.starts_with(' ') { return ; }
        if self.Output.ends_with('}') && Token.Text.starts_with('\'') { return ; }
        if Token.Text == ":"
        {
            let IsTernaryColon =
            {
                let mut Depth: usize = 0;
                let mut Found = false;
                for k in (0..Index).rev()
                {
                    match & Nodes[k]
                    {
                        JS_Syntax_Node::Token(t) =>
                        {
                            if t.Text == ";" || t.Text == "," || t.Text == "{" || t.Text == "}" { break ; }
                            if t.Text == ":" { Depth += 1; }
                            else if t.Text == "?"
                            {
                                let NextIsColon = k + 1 < Nodes.len() && match & Nodes[k + 1] { JS_Syntax_Node::Token(nt) => nt.Text == ":", _ => false, };
                                if ! NextIsColon { if Depth == 0 { Found = true; break ; } else { Depth -= 1; } }
                            }
                        }
                        _ => {}
                    }
                }
                Found
            };
            if (IsTernaryColon && ! self.Output.ends_with('>')) || self.Output.ends_with('`') { self.EmitSpace(); }
            return ;
        }
        self.EmitSpace();
    }

    fn EmitContainerNodeWithLayout( & mut self, Container: & JS_Container, Level: usize, Layout: Layout_State, NextTokenText: Option< & str>, NextIsReturnTypeColon: bool)
    {
        if Container.Open_Token.Text == "${"
        { self.EmitStringInterpolation(Container, Level); return ; }

        match Layout
        {
            Layout_State::Monolith => { self.EmitMonolith(Container, Level); }
            Layout_State::Grouped => { self.EmitGrouped(Container, Level, NextTokenText, NextIsReturnTypeColon); }
            Layout_State::Expanded => { self.EmitExpanded(Container, Level, NextTokenText, NextIsReturnTypeColon); }
        }
    }

    fn EmitMonolith( & mut self, Container: & JS_Container, Level: usize)
    {
        if Container.Open_Token.Text == "${"
        { self.EmitStringInterpolation(Container, Level); return ; }

        let IsAlloy = Container.Kind == Container_Kind::Brace
        && Container.Children.len() == 1
        && matches!( & Container.Children[0], JS_Syntax_Node::Container(sub) if sub.Kind == Container_Kind::Brace);

        if ! self.Line_Has_Content { self.EmitIndent(Level); }
        else if Container.Kind == Container_Kind::Brace && ! Container.Is_JSX_Expression && ! self.Output.ends_with('<') && ! self.Output.ends_with('>')
        {
            self.EmitSpace();
        }
        else if Container.Kind == Container_Kind::Paren
        {
            if ! self.Output.ends_with(' ')
            {
                if OutputEndsWithControlKeyword( & self.Output)
                { self.EmitSpace(); }
                else
                {
                    let IsOperatorGtLt = self.Output.ends_with(" >")
                    || self.Output.ends_with(" >>")
                    || self.Output.ends_with(" >>>")
                    || self.Output.ends_with(" =>")
                    || self.Output.ends_with(" <")
                    || self.Output.ends_with(" <<");
                    let LastChar = self.Output.chars().last();
                    if let Some(Ch) = LastChar
                    {
                        if ! self.Output.ends_with("${")
                        && (IsOperatorGtLt || (! Ch.is_alphanumeric() && Ch != '_' && Ch != '$' && Ch != ')' && Ch != ']' && Ch != '.' && Ch != '<' && Ch != '>' && Ch != '(' && Ch != '[' && Ch != '!' && Ch != '~'))
                        { self.EmitSpace(); }
                    }
                }
            }
        }

        self.EmitRaw(Container.Kind.OpenGlyph());

        let mut JsxOpenIndices = std::collections::HashSet:: new ();
        let mut JsxCloseIndices = std::collections::HashSet:: new ();
        if Container.Children.iter().any( | c | matches ! (c, JS_Syntax_Node::Token(t) if t.Text == "<" || t.Text == "</"))
        {
            let mut InClosingTag = false;
            for i in 0..Container.Children.len()
            {
                if let JS_Syntax_Node::Token(t) = & Container.Children[i]
                {
                    if t.Text == "<"
                    {
                        if let Some(info) = Self::InspectJsxTag( & Container.Children, i)
                        {
                            JsxOpenIndices.insert(i);
                            JsxCloseIndices.insert(info.HeaderEndIndex);
                        }
                    }
                    else if t.Text == "</"
                    { InClosingTag = true; }
                    else if t.Text == ">" && InClosingTag
                    {
                        JsxCloseIndices.insert(i);
                        InClosingTag = false;
                    }
                }
            }
        }

        let mut PrevNeedsSpace = matches!(Container.Kind, Container_Kind::Brace) && ! IsAlloy;
        for (ChildIdx, Child) in Container.Children.iter().enumerate()
        {
            match Child
            {
                JS_Syntax_Node::Token(T) =>
                {
                    if T.IsTrivia() { continue ; }
                    if let Token_Kind::Comment_Line(ref Text) = T.Kind
                    {
                        if self.Line_Has_Content { self.EmitSpace(); }
                        self.EmitRaw(Text);
                        self.WriteNewline();
                        PrevNeedsSpace = false;
                        continue;
                    }
                    let PrevIsStringLit = ChildIdx > 0 && matches!( & Container.Children[ChildIdx - 1], JS_Syntax_Node::Token(ref prev_t) if matches ! (prev_t.Kind, Token_Kind::String_Lit(_)));
                    let NextIsColon = ChildIdx + 1 < Container.Children.len() && match & Container.Children[ChildIdx + 1] { JS_Syntax_Node::Token(next_t) => next_t.Text == ":", _ => false, };
                    let IsTemplateLit = matches!(T.Kind, Token_Kind::Template_Lit(_));

                    let IsTernaryColon = if T.Text == ":" && ! self.Output.ends_with('>')
                    {
                        let mut Depth: usize = 0;
                        let mut Found = false;
                        for k in (0..ChildIdx).rev()
                        {
                            match & Container.Children[k]
                            {
                                JS_Syntax_Node::Token(t) =>
                                {
                                    if t.Text == ";" || t.Text == "," || t.Text == "{" || t.Text == "}" { break ; }
                                    if t.Text == ":" { Depth += 1; }
                                    else if t.Text == "?"
                                    {
                                        let NextIsCol = k + 1 < Container.Children.len() && match & Container.Children[k + 1] { JS_Syntax_Node::Token(nt) => nt.Text == ":", _ => false, };
                                        if ! NextIsCol { if Depth == 0 { Found = true; break ; } else { Depth -= 1; } }
                                    }
                                }
                                _ => {}
                            }
                        }
                        Found
                    }
                    else { false };

                    let IsPostfix = (T.Text == "++" || T.Text == "--")
                    && ChildIdx > 0
                    && matches!
                    (
                        & Container.Children[ChildIdx - 1], JS_Syntax_Node::Token(ref prev_t) if matches!(prev_t.Kind, Token_Kind::Identifier(_)) || prev_t.Text == ")"
                    );

                    let IsJsxTagOpen = JsxOpenIndices.contains( & ChildIdx);
                    let IsJsxTagClose = JsxCloseIndices.contains( & ChildIdx) || T.Text == "/>";

                    let IsRelational = (T.Text == "<" && ! IsJsxTagOpen) || (T.Text == ">" && ! IsJsxTagClose);

                    let PrevWasRelational = ChildIdx > 0 && match & Container.Children[ChildIdx - 1]
                    {
                        JS_Syntax_Node::Token(prev_t) =>
                        {
                            (prev_t.Text == "<" && ! JsxOpenIndices.contains( & (ChildIdx - 1)))
                            || (prev_t.Text == ">" && ! JsxCloseIndices.contains( & (ChildIdx - 1)))
                        }
                        _ => false,
                    };

                    let IsPunct = T.Text == ";" || T.Text == "," || T.Text == "." || (T.Text == ":" && ! IsTernaryColon && ! self.Output.ends_with('`')) || T.Text == "?." || ( ! IsRelational && (T.Text == ">" || T.Text == "</")) || (T.Text == "?" && NextIsColon) || IsPostfix;
                    let TemplateNeedsSpace = IsTemplateLit && (self.Output.ends_with('?') || self.Output.ends_with(':') || self.Output.ends_with('=') || self.Output.ends_with('{'));
                    if ((PrevNeedsSpace && ! IsPunct) || TemplateNeedsSpace || (IsTernaryColon && ! self.Output.ends_with(' ')) || PrevWasRelational || IsRelational)
                    && ! self.Output.ends_with('.')
                    && ! self.Output.ends_with("?.")
                    && ! self.Output.ends_with('(')
                    && ! self.Output.ends_with('[')
                    && !(self.Output.ends_with('<') && ! PrevWasRelational)
                    && ! self.Output.ends_with("</")
                    && ! self.Output.ends_with('#')
                    && !(self.Output.ends_with('>') && ! self.Output.ends_with(" >") && ! self.Output.ends_with(" >>") && ! self.Output.ends_with(" >>>") && ! self.Output.ends_with("=>") && matches ! (T.Kind, Token_Kind::String_Lit(_)))
                    && !(((T.Text == "<" && IsJsxTagOpen) || T.Text == "</") && PrevIsStringLit)
                    { self.EmitSpace(); }
                    self.EmitRaw( & T.Text);

                    let NextIsRelational = ChildIdx + 1 < Container.Children.len() && match & Container.Children[ChildIdx + 1]
                    {
                        JS_Syntax_Node::Token(nt) =>
                        {
                            (nt.Text == "<" && ! JsxOpenIndices.contains( & (ChildIdx + 1)))
                            || (nt.Text == ">" && ! JsxCloseIndices.contains( & (ChildIdx + 1)))
                        }
                        _ => false,
                    };

                    let NextIsPunct = ! NextIsRelational && ChildIdx + 1 < Container.Children.len() && match & Container.Children[ChildIdx + 1] { JS_Syntax_Node::Token(nt) => matches ! (nt.Text.as_str(), ":" | ";" | "," | ")" | "]" | ">" | "." | "?."), _ => false, };

                    let IsPostfixBang = T.Text == "!"
                    && Self::NodeBeforeIsPostfixOperand( & Container.Children, ChildIdx)
                    && ChildIdx + 1 < Container.Children.len()
                    && match & Container.Children[ChildIdx + 1]
                    {
                        JS_Syntax_Node::Token(nt) =>
                        {
                            (matches!(nt.Kind, Token_Kind::Operator(_)) && ! matches!(nt.Text.as_str(), "!" | "~" | "++" | "--"))
                            || matches!(nt.Text.as_str(), "as" | "satisfies" | "in" | "instanceof" | "?" | ":")
                        }
                        _ => false,
                    };

                    PrevNeedsSpace = ( ! NextIsPunct && ! IsJsxTagOpen && ! matches!(T.Text.as_str(), "." | "?." | "(" | "[" | "!" | "~" | "#")) || IsPostfixBang;
                }
                JS_Syntax_Node::Container(Sub) =>
                {
                    if Sub.Open_Token.Text == "${"
                    { self.EmitStringInterpolation(Sub, Level); PrevNeedsSpace = false; continue ; }
                    if (Sub.Kind == Container_Kind::Bracket || Sub.Kind == Container_Kind::Brace) && self.Output.ends_with(':')
                    { self.EmitSpace(); }
                    let PrevIsIndexer = ChildIdx > 0 && matches!
                    (
                        & Container.Children[ChildIdx - 1], JS_Syntax_Node::Token(ref prev_t) if matches!(prev_t.Kind, Token_Kind::Identifier(_)) || matches!(prev_t.Text.as_str(), ")" | "]" | ">" | "this" | "super")
                    );
                    if ! IsAlloy && ! PrevIsIndexer && ! Sub.Is_JSX_Expression && PrevNeedsSpace && (Sub.Kind == Container_Kind::Brace || Sub.Kind == Container_Kind::Bracket) && ! self.Output.ends_with('<')
                    {
                        self.EmitSpace();
                    }
                    self.EmitMonolith(Sub, Level);
                    PrevNeedsSpace = true;
                }
            }
        }

        if matches!(Container.Kind, Container_Kind::Brace) && ! IsAlloy && ! self.Output.ends_with(' ') && ! self.Output.ends_with('{') { self.EmitSpace(); }

        self.EmitRaw(Container.Kind.CloseGlyph());
        for Glue in & Container.Tail_Glue { self.EmitRaw( & Glue.Text); }
    }

    fn EmitGrouped( & mut self, Container: & JS_Container, Level: usize, NextTokenText: Option< & str>, NextIsReturnTypeColon: bool)
    {
        let Chain = Container.CollectChain();
        let OpenRun: String = Chain.iter().map( | C | C.Kind.OpenGlyph()).collect();
        let CloseRun: String = Chain.iter().rev().map( | C | C.Kind.CloseGlyph()).collect();

        if Container.Is_ASI_Hybrid || (self.Config.Column_Anchored_Hybrid && OpenRun.starts_with('<'))
        {
            if ! OpenRun.starts_with('<') && ! self.Output.ends_with(' ') { self.EmitSpace(); }
            let OpenCol = self.Current_Line_Len;
            self.EmitRaw( & OpenRun);
            self.WriteNewline();

            self.Base_Column_Offsets.push(OpenCol);
            if let Some(Innermost) = Chain.last()
            { self.EmitNodeList( & Innermost.Children, 1); }
            self.Base_Column_Offsets.pop();

            self.EnsureNewline();
            let CloseIndent = " ".repeat(OpenCol);
            self.EmitRaw( & CloseIndent);
            self.EmitRaw( & CloseRun);
            if let Some(Outermost) = Chain.first()
            { for Glue in & Outermost.Tail_Glue { self.EmitRaw( & Glue.Text); } }
            if NextTokenText == Some("=>") || (Chain.first().map_or(false, | c | c.Kind == Container_Kind::Paren) && NextIsReturnTypeColon)
            { if ! self.Output.ends_with(' ') { self.EmitSpace(); } }
            else
            { self.WriteNewline(); }
            return ;
        }

        self.EnsureNewline();
        self.EmitIndent(Level);
        self.EmitRaw( & OpenRun);
        self.WriteNewline();

        if let Some(Innermost) = Chain.last() { self.EmitNodeList( & Innermost.Children, Level + 1); }

        self.EnsureNewline();
        self.EmitIndent(Level);
        self.EmitRaw( & CloseRun);

        if let Some(Outermost) = Chain.first() { for Glue in & Outermost.Tail_Glue { self.EmitRaw( & Glue.Text); } }
        if NextTokenText == Some("=>") || (Chain.first().map_or(false, | c | c.Kind == Container_Kind::Paren) && NextIsReturnTypeColon)
        { if ! self.Output.ends_with(' ') { self.EmitSpace(); } }
        else
        { self.WriteNewline(); }
    }

    fn EmitExpanded( & mut self, Container: & JS_Container, Level: usize, NextTokenText: Option< & str>, NextIsReturnTypeColon: bool)
    {
        if Container.Open_Token.Text == "${"
        { self.EmitStringInterpolation(Container, Level); return ; }

        // Check Column-Anchored Hybrid Exception (ASI protection after return / throw / yield)
        if Container.Is_ASI_Hybrid
        {
            let OpenGlyph = Container.Kind.OpenGlyph();
            let CloseGlyph = Container.Kind.CloseGlyph();

            if Container.Kind != Container_Kind::Angle && ! self.Output.ends_with(' ') { self.EmitSpace(); }
            let OpenCol = self.Current_Line_Len;
            self.EmitRaw(OpenGlyph);
            self.WriteNewline();

            self.Base_Column_Offsets.push(OpenCol);
            self.EmitNodeList( & Container.Children, 1);
            self.Base_Column_Offsets.pop();

            self.EnsureNewline();
            let CloseIndent = " ".repeat(OpenCol);
            self.EmitRaw( & CloseIndent);
            self.EmitRaw(CloseGlyph);
            for Glue in & Container.Tail_Glue { self.EmitRaw( & Glue.Text); }
            if Container.Kind == Container_Kind::Angle
            {
                if NextTokenText == Some("=") || Container.Tail_Glue.iter().any( | g | g.Text == ",")
                {
                    // do not write newline, keep `> =` or `>,` on same line
                }
                else
                { self.WriteNewline(); }
            }
            else
            { self.WriteNewline(); }
            return ;
        }
        // Standard LAFS Detached Delimiter Symmetry
        self.EnsureNewline();
        self.EmitIndent(Level);
        self.EmitRaw(Container.Kind.OpenGlyph());
        self.WriteNewline();

        self.EmitNodeList( & Container.Children, Level + 1);

        self.EnsureNewline();
        let HasPrecedingBlank = Container.Close_Token.as_ref().map_or(false, | T | T.Preceding_Newlines >= 2);
        if HasPrecedingBlank && self.Config.Preserve_Empty_Lines
        { if ! self.Output.ends_with("\n\n") { self.WriteNewline(); } }
        else if self.Output.ends_with("\n\n")
        { self.Output.pop(); }
        self.EmitIndent(Level);
        self.EmitRaw(Container.Kind.CloseGlyph());
        for Glue in & Container.Tail_Glue { self.EmitRaw( & Glue.Text); }
        if Container.Kind == Container_Kind::Angle
        {
            if NextTokenText == Some("=") || Container.Tail_Glue.iter().any( | g | g.Text == ",")
            {
                // do not write newline, keep `> =` or `>,` on same line
            }
            else
            { self.WriteNewline(); }
        }
        else if NextTokenText == Some("=>") || (Container.Kind == Container_Kind::Paren && NextIsReturnTypeColon)
        {
            // do not write newline before `=>` or before `:` return type
        }
        else
        { self.WriteNewline(); }
    }

    fn EmitStringInterpolation( & mut self, Container: & JS_Container, _Level: usize)
    {
        self.EmitRaw("${");

        let FirstChildHasNewline = Container.Children.first().map_or
        (
            false,
            | node | match node
            { JS_Syntax_Node::Token(t) => t.Preceding_Newlines > 0, JS_Syntax_Node::Container(c) => c.Open_Token.Preceding_Newlines > 0, }
        );

        let IsExpanded = FirstChildHasNewline || Container.Has_Forced_Break || Container.Statement_Count > 1 || Container.CalculateBlockDepth() > 1;

        if ! IsExpanded
        { self.EmitNodeList( & Container.Children, 0); if Container.Close_Token.is_some() { self.EmitRaw("}"); } }
        else
        {
            let LastNl = self.Output.rfind('\n').map_or(0, | idx | idx + 1);
            let CurrentLine = & self.Output[LastNl..];
            let LeadingSpaces = CurrentLine.chars().take_while( | c | * c == ' ').count();
            let BaseLevel = LeadingSpaces / self.Config.Indent_Width;

            self.WriteNewline();
            self.EmitNodeList( & Container.Children, BaseLevel + 1);
            self.EnsureNewline();
            let HasPrecedingBlank = Container.Close_Token.as_ref().map_or(false, | T | T.Preceding_Newlines >= 2);
            if HasPrecedingBlank && self.Config.Preserve_Empty_Lines
            { if ! self.Output.ends_with("\n\n") { self.WriteNewline(); } }
            else if self.Output.ends_with("\n\n")
            { self.Output.pop(); }
            self.EmitIndent(BaseLevel);
            self.EmitRaw("}");
        }

        for Glue in & Container.Tail_Glue
        { self.EmitRaw( & Glue.Text); }
    }
}

fn AreTokensEquivalent(Orig: & str, Form: & str) -> bool
{
    if Orig == Form { return true; }
    if (Orig.starts_with("//") && Form.starts_with("//")) || (Orig.starts_with("/*") && Form.starts_with("/*"))
    {
        return crate::types::NormalizeLineEndings(Orig.trim_end()) == crate::types::NormalizeLineEndings(Form.trim_end());
    }
    false
}

pub fn VerifyJSTokenEquivalence(OriginalSource: & str, FormattedSource: & str, Language: Source_Language,) -> Result < (), String >
{
    let mut OriginalScanner = JS_Lexer::New(OriginalSource, Language);
    let OriginalTokens = OriginalScanner.TokenizeAll();

    let mut FormattedScanner = JS_Lexer::New(FormattedSource, Language);
    let FormattedTokens = FormattedScanner.TokenizeAll();

    let OrigLiterals: Vec< & str> = OriginalTokens.iter().filter_map
    (
        | T | match & T.Kind { Token_Kind::String_Lit(S) | Token_Kind::Template_Lit(S) => Some(S.as_str()), _ => None }
    ).collect();
    let FormLiterals: Vec< & str> = FormattedTokens.iter().filter_map
    (
        | T | match & T.Kind { Token_Kind::String_Lit(S) | Token_Kind::Template_Lit(S) => Some(S.as_str()), _ => None }
    ).collect();

    if OrigLiterals.len() != FormLiterals.len()
    {
        return Err
        (
            format!
            (
                "E_VERIFY(V1): Safety Gate Failed: String/Template literal count mismatch! (Original: {}, Formatted: {})", OrigLiterals.len(), FormLiterals.len()
            )
        );
    }

    for (LitIdx, (OrigLit, FormLit)) in OrigLiterals.iter().zip(FormLiterals.iter()).enumerate()
    {
        if OrigLit != FormLit
        {
            return Err
            (
                format!
                (
                    "E_VERIFY(V1): Safety Gate Failed: String/Template literal #{} mutated! (Expected {:?}, Got {:?})", LitIdx, OrigLit, FormLit
                )
            );
        }
    }

    let OrigSignificant: Vec< & str> = OriginalTokens.iter().filter( | T | ! matches ! (T.Kind, Token_Kind::Whitespace(_) | Token_Kind::Newline)).map( | T | T.Text.as_str())
   .collect();

    let FormSignificant: Vec< & str> = FormattedTokens.iter().filter( | T | ! matches ! (T.Kind, Token_Kind::Whitespace(_) | Token_Kind::Newline)).map( | T | T.Text.as_str())
   .collect();

    if OrigSignificant.len() != FormSignificant.len()
    {
        let MinLen = OrigSignificant.len().min(FormSignificant.len());
        let mut DiffIdx = MinLen;
        for I in 0..MinLen
        { if OrigSignificant[I] != FormSignificant[I] && ! AreTokensEquivalent(OrigSignificant[I], FormSignificant[I]) { DiffIdx = I; break ; } }
        let OrigSlice: Vec<_> = OrigSignificant.iter().skip(DiffIdx.saturating_sub(2)).take(6).copied().collect();
        let FormSlice: Vec<_> = FormSignificant.iter().skip(DiffIdx.saturating_sub(2)).take(6).copied().collect();
        return Err
        (
            format!
            (
                "E_VERIFY(V1): Safety Gate Failed: Significant token count mismatch! (Original: {}, Formatted: {}). First diff at #{}: Orig {:?} vs Form {:?}", OrigSignificant.len(), FormSignificant.len(), DiffIdx, OrigSlice, FormSlice
            )
        );
    }

    for (Index, (Orig, Form)) in OrigSignificant.iter().zip(FormSignificant.iter()).enumerate()
    {
        if Orig != Form && ! AreTokensEquivalent(Orig, Form)
        {
            return Err(format ! ("E_VERIFY(V1): Safety Gate Failed: Token #{} mismatch! (Expected '{}', Got '{}')", Index, Orig, Form));
        }
    }

    Ok(())
}
