#![allow(non_snake_case, non_camel_case_types, non_upper_case_globals, dead_code)]

use std::borrow::Cow;
use std::path:: { Path, PathBuf };

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Source_Language
{
    C, Cpp, CSharp, JavaScript, TypeScript, Jsx, Tsx, Shell, Go, Php, Html, Css, Rust, Kotlin, KotlinOfficial, Batch, Toml, CargoLock, Dart, Markdown, Typst, Generic,
}

pub fn NormalizeLineEndings(Source: & str) -> Cow<'_, str>
{
    if ! Source.contains('\r')
    { return Cow::Borrowed(Source); }
    Cow::Owned(Source.replace("\r\n", "\n").replace('\r', "\n"))
}

impl Source_Language
{
    pub const ALL_SUPPORTED: & 'static[Source_Language] = &
    [
        Source_Language::C,
        Source_Language::Cpp,
        Source_Language::CSharp,
        Source_Language::JavaScript,
        Source_Language::TypeScript,
        Source_Language::Jsx,
        Source_Language::Tsx,
        Source_Language::Shell,
        Source_Language::Go,
        Source_Language::Php,
        Source_Language::Html,
        Source_Language::Css,
        Source_Language::Rust,
        Source_Language::Kotlin,
        Source_Language::KotlinOfficial,
        Source_Language::Batch,
        Source_Language::Toml,
        Source_Language::CargoLock,
        Source_Language::Dart,
        Source_Language::Markdown,
        Source_Language::Typst,
    ];

    pub fn FromName(Name: & str) -> Option<Self>
    {
        let Clean = Name.trim().trim_start_matches('.').to_ascii_lowercase();
        match Clean.as_str()
        {
            "c" => Some(Source_Language::C),
            "cpp" | "c++" | "cc" | "cxx" | "hpp" | "hxx" | "hh" | "inl" | "cu" => Some(Source_Language::Cpp),
            "cs" | "csharp" | "c#" => Some(Source_Language::CSharp),
            "js" | "javascript" | "mjs" | "cjs" => Some(Source_Language::JavaScript),
            "ts" | "typescript" | "mts" | "cts" => Some(Source_Language::TypeScript),
            "jsx" => Some(Source_Language::Jsx),
            "tsx" => Some(Source_Language::Tsx),
            "sh" | "shell" | "bash" | "zsh" | "ksh" => Some(Source_Language::Shell),
            "go" | "golang" => Some(Source_Language::Go),
            "php" | "phtml" => Some(Source_Language::Php),
            "polyglot" | "html" | "htm" | "xhtml" | "vue" | "svelte" => Some(Source_Language::Html),
            "css" | "scss" | "less" => Some(Source_Language::Css),
            "rs" | "rust" => Some(Source_Language::Rust),
            "bat" | "cmd" | "batch" => Some(Source_Language::Batch),
            "toml" => Some(Source_Language::Toml),
            "cargo-lock" | "cargolock" | "lock" | "cargo.lock" => Some(Source_Language::CargoLock),
            "dart" | "flutter" => Some(Source_Language::Dart),
            "md" | "markdown" | "mdown" | "mkd" => Some(Source_Language::Markdown),
            "typ" | "typst" => Some(Source_Language::Typst),
            "kt" | "kts" | "kotlin" | "kotlin-allman" | "kt-allman" | "kotlin-v1" | "kt-v1" => Some(Source_Language::Kotlin),
            "kt-official" | "kotlin-official" | "kotlin-v2" | "kt-v2" => Some(Source_Language::KotlinOfficial),
            "json" | "jsonc" | "json5" | "generic" | "c-like" => Some(Source_Language::Generic),
            _ => None,
        }
    }

    pub fn FromPath(FilePath: & Path) -> Self
    {
        let Lossy = FilePath.to_string_lossy();
        Self::FromExtension( & Lossy)
    }

    pub fn FromExtensionOrAlias(Spec: & str) -> Option<Self>
    {
        if let Some(Lang) = Self::FromName(Spec)
        { return Some(Lang); }
        let Detected = Self::FromExtension(Spec);
        if Detected != Source_Language::Generic
        { Some(Detected) }
        else
        { None }
    }

    pub fn IsCppHeaderContent(Content: & str) -> bool
    {
        let mut End = Content.len().min(8192);
        while End > 0 && ! Content.is_char_boundary(End) { End -= 1; }
        let CheckSlice = & Content[..End];
        CheckSlice.contains("-*-C++-*-")
        || CheckSlice.contains("-*- C++ -*-")
        || CheckSlice.contains("-*-c++-*-")
        || CheckSlice.contains("ft=cpp")
        || CheckSlice.contains("extern \"C++\"")
        || CheckSlice.contains("namespace ")
        || CheckSlice.contains("template<")
        || CheckSlice.contains("template <")
        || CheckSlice.contains("nullptr")
        || CheckSlice.contains("constexpr")
        || CheckSlice.contains("reinterpret_cast<")
        || CheckSlice.contains("static_cast<")
        || CheckSlice.contains("dynamic_cast<")
        || CheckSlice.contains("std::")
    }

    pub fn DetectForPath(FilePath: & Path, Content: & str) -> Self
    {
        let Lossy = FilePath.to_string_lossy();
        let ExtLang = Self::FromExtension( & Lossy);
        if ExtLang == Source_Language::C && (Lossy.ends_with(".h") || Lossy.ends_with(".H"))
        { if Self::IsCppHeaderContent(Content) { return Source_Language::Cpp; } }
        if ExtLang == Source_Language::Generic
        { return Self::Detect(Content); }
        ExtLang
    }

    pub fn FromExtension(PathString: & str) -> Self
    {
        let Lower = PathString.to_lowercase();
        if Lower.ends_with(".cs") { return Source_Language::CSharp; }
        if Lower.ends_with(".cpp") || Lower.ends_with(".cxx") || Lower.ends_with(".cc") || Lower.ends_with(".hpp") || Lower.ends_with(".hxx") || Lower.ends_with(".hh")
        || Lower.ends_with(".inl") || Lower.ends_with(".cu") { return Source_Language::Cpp; }
        if Lower.ends_with(".c") || Lower.ends_with(".h") { return Source_Language::C; }
        if Lower.ends_with(".rs") { return Source_Language::Rust; }
        if Lower.ends_with(".tsx") { return Source_Language::Tsx; }
        if Lower.ends_with(".jsx") { return Source_Language::Jsx; }
        if Lower.ends_with(".ts") || Lower.ends_with(".mts") || Lower.ends_with(".cts") { return Source_Language::TypeScript; }
        if Lower.ends_with(".js") || Lower.ends_with(".mjs") || Lower.ends_with(".cjs") { return Source_Language::JavaScript; }
        if Lower.ends_with(".sh") || Lower.ends_with(".bash") || Lower.ends_with(".zsh") || Lower.ends_with(".ksh") { return Source_Language::Shell; }
        if Lower.ends_with(".go") { return Source_Language::Go; }
        if Lower.ends_with(".php") || Lower.ends_with(".phtml") { return Source_Language::Php; }
        if Lower.ends_with(".html") || Lower.ends_with(".htm") || Lower.ends_with(".xhtml") || Lower.ends_with(".vue") || Lower.ends_with(".svelte")
        {
            return Source_Language::Html;
        }
        if Lower.ends_with(".css") || Lower.ends_with(".scss") || Lower.ends_with(".less") { return Source_Language::Css; }
        if Lower.ends_with(".kt") || Lower.ends_with(".kts") { return Source_Language::Kotlin; }
        if Lower.ends_with(".bat") || Lower.ends_with(".cmd") { return Source_Language::Batch; }
        if Lower.ends_with("cargo.lock") || Lower.ends_with(".lock") || Lower == "lock" { return Source_Language::CargoLock; }
        if Lower.ends_with(".toml") || Lower == "toml" { return Source_Language::Toml; }
        if Lower.ends_with(".dart") { return Source_Language::Dart; }
        if Lower.ends_with(".typ") { return Source_Language::Typst; }
        if Lower.ends_with(".md") || Lower.ends_with(".markdown") || Lower.ends_with(".mdown") || Lower.ends_with(".mkd")
        {
            return Source_Language::Markdown;
        }
        Source_Language::Generic
    }

    pub fn Detect(Source: & str) -> Self
    {
        let Trimmed = Source.trim();
        if let Some(FirstLine) = Trimmed.lines().next()
        {
            if let Some(AfterShebang) = FirstLine.strip_prefix("#!")
            {
                let Cmd = AfterShebang.trim();
                let Tokens: Vec< & str> = Cmd.split_whitespace().collect();
                let Interpreter = if Tokens.first().is_some_and(| T | T.ends_with("/env") || * T == "env")
                {
                    Tokens.iter().skip(1).find(| T | ! T.starts_with('-') && ! T.contains('=')).copied().unwrap_or("")
                }
                else
                {
                    Tokens.first().copied().unwrap_or("")
                };
                let BaseName = Interpreter.rsplit('/').next().unwrap_or(Interpreter);
                if matches!(BaseName, "sh" | "bash" | "zsh" | "ksh" | "dash" | "ash")
                { return Source_Language::Shell; }
                if BaseName == "php"
                { return Source_Language::Php; }
                if matches!(BaseName, "node" | "nodejs" | "deno" | "bun")
                { return Source_Language::JavaScript; }
            }
        }
        let Lower = Trimmed.to_lowercase();
        if Lower.starts_with("<!doctype") || Lower.starts_with("<html") || (Lower.contains("<script") && Lower.contains("</script>")) || (Lower.contains("<style") && Lower.contains("</style>"))
        {
            return Source_Language::Html;
        }
        if Lower.starts_with("<?php") || Lower.starts_with("<?=")
        { return Source_Language::Php; }
        if (Lower.contains("@media") || Lower.contains("@keyframes") || Lower.contains("@import"))
        ||
        (
            Lower.contains('{') && Lower.contains('}') && (Lower.contains("margin:") || Lower.contains("padding:") || Lower.contains("color:") || Lower.contains("background:"))
        )
        { return Source_Language::Css; }
        if Lower.starts_with("#import ") || Lower.starts_with("#let ") || Lower.starts_with("#set ") || Lower.starts_with("#show ")
        || Lower.contains("#align(") || Lower.contains("#rect(") || Lower.contains("#counter(")
        { return Source_Language::Typst; }
        Source_Language::Generic
    }

    pub fn Profile( & self) -> & 'static crate::profile::Language_Profile
    { crate::profile::Language_Profile::For( * self) }

    pub fn SupportsAngleGenerics( & self) -> bool
    { self.Profile().Tentative.Angle_Generics }

    pub fn SupportsPreprocessor( & self) -> bool
    { self.Profile().Directives.Enabled }

    pub fn IsJavaScriptOrTypeScript( & self) -> bool { matches ! (self, Source_Language::JavaScript | Source_Language::TypeScript | Source_Language::Jsx | Source_Language::Tsx) }

    pub fn IsJsxOrTsx( & self) -> bool { matches ! (self, Source_Language::Jsx | Source_Language::Tsx) }

    pub fn IsShell( & self) -> bool { matches ! (self, Source_Language::Shell) }

    pub fn IsKotlin( & self) -> bool { matches ! (self, Source_Language::Kotlin | Source_Language::KotlinOfficial) }

    pub fn IsBatch( & self) -> bool { matches ! (self, Source_Language::Batch) }

    pub fn IsToml( & self) -> bool { matches ! (self, Source_Language::Toml | Source_Language::CargoLock) }

    pub fn IsCargoLock( & self) -> bool { matches ! (self, Source_Language::CargoLock) }

    pub fn IsDart( & self) -> bool { matches ! (self, Source_Language::Dart) }

    pub fn IsMarkdown( & self) -> bool { matches ! (self, Source_Language::Markdown) }

    pub fn IsTypst( & self) -> bool { matches ! (self, Source_Language::Typst) }

    pub fn DefaultExtensions( & self) -> & 'static[ & 'static str]
    {
        match self
        {
            Source_Language::C => & ["c", "h"], Source_Language::Cpp => & ["cpp", "hpp", "cc", "cxx", "hh", "hxx", "inl", "cu", "h"], Source_Language::CSharp => & ["cs"],
            Source_Language::JavaScript => & ["js", "mjs", "cjs"], Source_Language::TypeScript => & ["ts", "mts", "cts"],
            Source_Language::Jsx => & ["jsx"], Source_Language::Tsx => & ["tsx"], Source_Language::Shell => & ["sh", "bash", "zsh", "ksh"],
            Source_Language::Go => & ["go"], Source_Language::Php => & ["php"], Source_Language::Html => & ["html", "htm"], Source_Language::Css => & ["css"], Source_Language::Rust => & ["rs"],
            Source_Language::Kotlin | Source_Language::KotlinOfficial => & ["kt", "kts"],
            Source_Language::Batch => & ["bat", "cmd"],
            Source_Language::Toml => & ["toml"],
            Source_Language::CargoLock => & ["lock"],
            Source_Language::Dart => & ["dart"],
            Source_Language::Markdown => & ["md", "markdown", "mdown", "mkd"],
            Source_Language::Typst => & ["typ"],
            Source_Language::Generic => & [],
        }
    }

    pub fn ShortName( & self) -> & 'static str
    {
        match self
        {
            Source_Language::C => "c", Source_Language::Cpp => "cpp", Source_Language::CSharp => "cs", Source_Language::JavaScript => "js", Source_Language::TypeScript => "ts", Source_Language::Jsx => "jsx", Source_Language::Tsx => "tsx", Source_Language::Shell => "sh", Source_Language::Go => "go", Source_Language::Php => "php", Source_Language::Html => "html", Source_Language::Css => "css", Source_Language::Rust => "rs", Source_Language::Kotlin => "kt", Source_Language::KotlinOfficial => "kt-official", Source_Language::Batch => "bat", Source_Language::Toml => "toml", Source_Language::CargoLock => "cargo-lock", Source_Language::Dart => "dart", Source_Language::Markdown => "md", Source_Language::Typst => "typ", Source_Language::Generic => "generic",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Container_Kind { Paren, Brace, Bracket, Angle, }

impl Container_Kind
{
    pub fn OpenGlyph( & self) -> & 'static str { match self { Container_Kind::Paren => "(", Container_Kind::Brace => "{", Container_Kind::Bracket => "[", Container_Kind::Angle => "<", } }

    pub fn CloseGlyph( & self) -> & 'static str { match self { Container_Kind::Paren => ")", Container_Kind::Brace => "}", Container_Kind::Bracket => "]", Container_Kind::Angle => ">", } }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Token_Kind
{
    Identifier(String), Keyword(String), Number(String), String_Lit(String), Char_Lit(String), Template_Lit(String), Regex_Lit(String), Comment_Line(String), Comment_Block(String),
    Preprocessor(String), Open_Delim(Container_Kind), Close_Delim(Container_Kind), Operator(String), Punctuation(char), Whitespace(String), Newline, Eof, Virtual_Semicolon,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token_Info { pub Kind: Token_Kind, pub Text: String, pub Line: usize, pub Column: usize, pub Preceding_Newlines: usize, pub Leading_Whitespace: String, }

impl Token_Info
{
    pub fn New(Kind: Token_Kind, Text: String, Line: usize, Column: usize, Preceding_Newlines: usize,) -> Self { Token_Info { Kind, Text, Line, Column, Preceding_Newlines, Leading_Whitespace: String::new (), } }

    pub fn NewWithIndent(Kind: Token_Kind, Text: String, Line: usize, Column: usize, Preceding_Newlines: usize, Leading_Whitespace: String,) -> Self { Token_Info { Kind, Text, Line, Column, Preceding_Newlines, Leading_Whitespace, } }

    pub fn IsTrivia( & self) -> bool { matches ! (self.Kind, Token_Kind::Whitespace(_) | Token_Kind::Newline) }

    pub fn IsComment( & self) -> bool { matches ! (self.Kind, Token_Kind::Comment_Line(_) | Token_Kind::Comment_Block(_)) }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layout_State { Monolith, Grouped, Expanded, }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kotlin_Style
{
    Allman, // Version 1: Pure Allman style for all containers
    Official, // Version 2: Official Kotlin (Column-Anchored Hybrid where required by Kotlin compiler grammar / Brain K&R)
}

#[derive(Debug, Clone)]
pub struct Config_Settings
{
    pub Canvas_Width: usize,
    pub Indent_Width: usize,
    pub Use_Tabs: bool,
    pub Max_Statements_In_Monolith: usize,
    pub Max_Block_Depth: usize,
    pub Max_Containers_In_Monolith: usize,
    pub Max_Blank_Lines: usize,
    pub Preserve_Empty_Lines: bool,
    pub Language: Source_Language,
    pub Allow_Brace_Grouping: bool,
    pub Kotlin_Style: Kotlin_Style,
    pub Column_Anchored_Hybrid: bool,
    pub Unwrap_Markdown_Paragraphs: bool,
}

impl Default for Config_Settings
{
    fn default() -> Self
    {
        Config_Settings
        {
            Canvas_Width: 160,
            Indent_Width: 4,
            Use_Tabs: false,
            Max_Statements_In_Monolith: 4,
            Max_Block_Depth: 2,
            Max_Containers_In_Monolith: 12,
            Max_Blank_Lines: 1,
            Preserve_Empty_Lines: true,
            Language: Source_Language::Generic,
            Allow_Brace_Grouping: true,
            Kotlin_Style: Kotlin_Style::Allman,
            Column_Anchored_Hybrid: true,
            Unwrap_Markdown_Paragraphs: false,
        }
    }
}

impl Config_Settings
{
    pub fn IndentString( & self, Level: usize) -> String { if self.Use_Tabs { "\t".repeat(Level) } else { " ".repeat(Level * self.Indent_Width) } }
}

#[derive(Debug, Clone)]
pub struct Format_Options
{
    pub Config: Config_Settings,
    pub Language: Option<Source_Language>,
    pub Language_Name: Option<String>,
    pub File_Path: Option<PathBuf>,
    pub Strict: bool,
}

impl Default for Format_Options
{
    fn default() -> Self
    {
        Format_Options
        {
            Config: Config_Settings::default(),
            Language: None,
            Language_Name: None,
            File_Path: None,
            Strict: false,
        }
    }
}

impl Format_Options
{
    pub fn WithLanguage(mut self, Language: Source_Language) -> Self
    {
        self.Language = Some(Language);
        self
    }

    pub fn WithLanguageName(mut self, Name: impl Into<String>) -> Self
    {
        self.Language_Name = Some(Name.into());
        self
    }

    pub fn WithFilePath(mut self, FilePath: impl Into<PathBuf>) -> Self
    {
        self.File_Path = Some(FilePath.into());
        self
    }

    pub fn WithStrict(mut self, Strict: bool) -> Self
    {
        self.Strict = Strict;
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Format_Result
{
    pub Formatted: String,
    pub Changed: bool,
    pub Language: Source_Language,
}
