#![allow(non_snake_case, non_camel_case_types, non_upper_case_globals, dead_code)]

use std::path::Path;

pub mod container_tree;
pub mod changelog;
pub mod emitter;
pub mod formatter;
pub mod languages;
pub mod lexer;
pub mod matcher;
pub mod planner;
pub mod profile;
pub mod types;
pub mod verifier;

// Re-export all language modules and formatters for clean top-level embedding API
pub use languages::batch;
pub use languages::css;
pub use languages::dart;
pub use languages::go;
pub use languages::js_ts;
pub use languages::kotlin;
pub use languages::markdown;
pub use languages::polyglot;
pub use languages::shell;
pub use languages::typst;

pub use languages::batch::Batch_Formatter;
pub use languages::css::CSS_Formatter;
pub use languages::dart::Dart_Formatter;
pub use languages::go::Go_Formatter;
pub use languages::js_ts::JS_TS_Formatter;
pub use languages::kotlin::Kotlin_Formatter;
pub use languages::markdown::Markdown_Formatter;
pub use languages::polyglot::Polyglot_Formatter;
pub use languages::shell::Shell_Formatter;
pub use languages::typst::Typst_Formatter;

pub use formatter::Source_Formatter;
pub use matcher:: { Container_Matcher, Match_Error, Match_Error_Code };
pub use types:: { Config_Settings, Container_Kind, Format_Options, Format_Result, Kotlin_Style, Layout_State, NormalizeLineEndings, Source_Language };
pub use verifier::Safety_Verifier;

pub fn SupportedLanguages() -> & 'static[Source_Language]
{
    Source_Language::ALL_SUPPORTED
}

pub fn FormatSource(Source: & str, Config: & Config_Settings) -> Result<Format_Result, String>
{
    Source_Formatter::FormatWithResult(Source, Config)
}

pub fn FormatForLanguage(Source: & str, Language: Source_Language, Config: & Config_Settings) -> Result<Format_Result, String>
{
    let mut EffectiveConfig = Config.clone();
    EffectiveConfig.Language = Language;
    Source_Formatter::FormatWithResult(Source, & EffectiveConfig)
}

pub fn FormatByName(Source: & str, LanguageNameOrAlias: & str, Config: & Config_Settings) -> Result<Format_Result, String>
{
    let Lang = Source_Language::FromName(LanguageNameOrAlias)
        .ok_or_else(|| format!("Unsupported LAFS language name or alias: '{}'", LanguageNameOrAlias))?;
    FormatForLanguage(Source, Lang, Config)
}

pub fn FormatForPath(Source: & str, FilePath: & Path, Config: & Config_Settings) -> Result<Format_Result, String>
{
    let Lang = Source_Language::DetectForPath(FilePath, Source);
    FormatForLanguage(Source, Lang, Config)
}

pub fn FormatWithOptions(Source: & str, Options: & Format_Options) -> Result<Format_Result, String>
{
    let ResolvedLanguage = if let Some(Lang) = Options.Language
    {
        if Lang == Source_Language::Generic
        {
            if let Some(ref PathRef) = Options.File_Path
            { Source_Language::DetectForPath(PathRef, Source) }
            else
            { Source_Formatter::ResolveLanguage(Source, Lang) }
        }
        else
        { Lang }
    }
    else if let Some(ref Name) = Options.Language_Name
    {
        let Parsed = Source_Language::FromName(Name)
            .ok_or_else(|| format!("Unsupported LAFS language name or alias: '{}'", Name))?;
        if Parsed == Source_Language::Generic
        {
            if let Some(ref PathRef) = Options.File_Path
            { Source_Language::DetectForPath(PathRef, Source) }
            else
            { Source_Formatter::ResolveLanguage(Source, Parsed) }
        }
        else
        { Parsed }
    }
    else if let Some(ref PathRef) = Options.File_Path
    {
        Source_Language::DetectForPath(PathRef, Source)
    }
    else
    {
        Source_Formatter::ResolveLanguage(Source, Options.Config.Language)
    };

    let mut EffectiveConfig = Options.Config.clone();
    EffectiveConfig.Language = ResolvedLanguage;
    if ResolvedLanguage == Source_Language::KotlinOfficial
    { EffectiveConfig.Kotlin_Style = Kotlin_Style::Official; }

    if Options.Strict && EffectiveConfig.Language.IsTypst()
    {
        let Formatted = Typst_Formatter::FormatStrict(Source, & EffectiveConfig)?;
        let Changed = Formatted != Source;
        return Ok(Format_Result { Formatted, Changed, Language: EffectiveConfig.Language });
    }

    Source_Formatter::FormatWithResult(Source, & EffectiveConfig)
}

pub fn IsSourceFormatted(Source: & str, Config: & Config_Settings) -> bool
{
    Source_Formatter::IsFormatted(Source, Config)
}
