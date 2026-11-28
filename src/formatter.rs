#![allow(non_snake_case, non_camel_case_types, non_upper_case_globals, dead_code)] use crate::container_tree::Container_Tree_Builder;
use crate::emitter::Code_Emitter;
use crate::lexer::Lexer_Scanner;
use crate::types:: { Config_Settings, Format_Result, NormalizeLineEndings, Source_Language };
use crate::verifier::Safety_Verifier;

pub struct Source_Formatter;

impl Source_Formatter
{
    pub fn ResolveLanguage(Source: & str, Language: Source_Language) -> Source_Language
    {
        if Language == Source_Language::Generic
        {
            let Detected = Source_Language::Detect(Source);
            if Detected != Source_Language::Generic
            { return Detected; }
        }
        Language
    }

    pub fn FormatWithResult(Source: & str, Config: & Config_Settings) -> Result<Format_Result, String>
    {
        let Normalized = NormalizeLineEndings(Source);
        let CleanSource = Normalized.as_ref();
        let EffectiveLanguage = Self::ResolveLanguage(CleanSource, Config.Language);
        let mut EffectiveConfig = Config.clone();
        EffectiveConfig.Language = EffectiveLanguage;

        let Formatted = Self::FormatClean(CleanSource, & EffectiveConfig)?;
        let Changed = Formatted != Source;
        Ok(Format_Result { Formatted, Changed, Language: EffectiveLanguage })
    }

    pub fn Format(Source: & str, Config: & Config_Settings) -> Result<String, String>
    {
        let Normalized = NormalizeLineEndings(Source);
        let CleanSource = Normalized.as_ref();
        let EffectiveLanguage = Self::ResolveLanguage(CleanSource, Config.Language);
        if EffectiveLanguage != Config.Language
        {
            let mut EffectiveConfig = Config.clone();
            EffectiveConfig.Language = EffectiveLanguage;
            return Self::FormatClean(CleanSource, & EffectiveConfig);
        }
        Self::FormatClean(CleanSource, Config)
    }

    fn FormatClean(Source: & str, Config: & Config_Settings) -> Result<String, String>
    {

        if Config.Language.IsJavaScriptOrTypeScript() { return crate::languages::js_ts::JS_TS_Formatter::Format(Source, Config); }

        if Config.Language.IsShell() { return crate::languages::shell::Shell_Formatter::Format(Source, Config); }

        if Config.Language == crate::types::Source_Language::Go { return crate::languages::go::Go_Formatter::Format(Source, Config); }

        if Config.Language.IsKotlin() { return crate::languages::kotlin::Kotlin_Formatter::Format(Source, Config); }

        if Config.Language.IsDart() { return crate::languages::dart::Dart_Formatter::Format(Source, Config); }

        if Config.Language.IsBatch() { return crate::languages::batch::Batch_Formatter::Format(Source, Config); }

        if matches!(Config.Language, crate::types::Source_Language::Html | crate::types::Source_Language::Php)
        {
            return crate::languages::polyglot::Polyglot_Formatter::Format(Source, Config);
        }

        if Config.Language.IsMarkdown()
        { return crate::languages::markdown::Markdown_Formatter::Format(Source, Config); }

        if Config.Language == crate::types::Source_Language::Css
        { return crate::languages::css::CSS_Formatter::Format(Source, Config); }

        if Config.Language.IsTypst()
        { return crate::languages::typst::Typst_Formatter::Format(Source, Config); }

        let mut Scanner = Lexer_Scanner::New(Source, Config.Language);
        let Tokens = Scanner.TokenizeAll();

        let mut Builder = Container_Tree_Builder::New(Tokens);
        let SyntaxNodes = match Builder.BuildTreeWithProfile(Config.Language.Profile())
        { Ok(Nodes) => Nodes, Err(MatchErr) => { return Err(format ! ("{}. Output aborted to prevent code corruption.", MatchErr)); } };

        let Emitter = Code_Emitter::New(Config);
        let Formatted = Emitter.Emit( & SyntaxNodes);
        // Safety gate verification (V1 Token preservation & V2 Pairing stability)
        if let Err(VerifyErr) = Safety_Verifier::VerifyAll(Source, & Formatted, Config.Language)
        {
            // Fail open: return original to prevent corrupting source code
            return Err(format ! ("{}. Output aborted to prevent code corruption.", VerifyErr));
        }

        Ok(Formatted)
    }

    pub fn IsFormatted(Source: & str, Config: & Config_Settings) -> bool { match Self::Format(Source, Config) { Ok(Formatted) => Formatted == Source, Err(_) => false, } }
}
