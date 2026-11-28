#![allow(non_snake_case, non_camel_case_types, non_upper_case_globals, dead_code, unused_imports)]

pub mod emitter;
pub mod regime;
pub mod verifier;

use crate::types::Config_Settings;
use emitter::Typst_Cst_Emitter;
use verifier:: { VerifyIdempotence, VerifyLafsCompliance, VerifyParseValidity, VerifySemanticEquivalence };

pub struct Typst_Formatter;

impl Typst_Formatter
{
    /// Public fail-safe entry point:
    /// Parses input with `typst-syntax`, formats via exhaustive CST regimes,
    /// verifies Gate 1 (parse validity) and Gate 2 (semantic equivalence),
    /// and if a valid input would produce any parse error or lose semantic tokens,
    /// aborts cleanly and returns the original source untouched with zero log files.
    pub fn Format(Source: & str, Config: & Config_Settings) -> Result<String, String>
    {
        let Normalized = crate::types::NormalizeLineEndings(Source);
        let CleanSource = Normalized.as_ref();
        let InputRoot = typst_syntax::parse(CleanSource);
        if InputRoot.diagnosis().errors
        {
            return Ok(Source.to_string());
        }

        match Self::FormatStrict(CleanSource, Config)
        {
            Ok(Formatted) => Ok(Formatted),
            Err(_) => Ok(Source.to_string()),
        }
    }

    /// Strict formatting entry point used by verification harnesses and tests:
    /// Never falls back silently—returns `Err` if input is invalid or any gate fails.
    pub fn FormatStrict(Source: & str, Config: & Config_Settings) -> Result<String, String>
    {
        let Normalized = crate::types::NormalizeLineEndings(Source);
        let CleanSource = Normalized.as_ref();
        let InputRoot = typst_syntax::parse(CleanSource);
        let (Errors, _) = InputRoot.errors_and_warnings();
        if ! Errors.is_empty()
        {
            return Err(format!("E_INPUT: Input has {} typst-syntax parse error(s): {}", Errors.len(), Errors[0].message));
        }

        let Emitter = Typst_Cst_Emitter::New(Config);
        let Formatted = Emitter.EmitDocument( & InputRoot);

        // Fail-safe Gate 1 & Gate 2 runtime guard
        VerifyParseValidity( & Formatted)?;
        VerifySemanticEquivalence(CleanSource, & Formatted)?;

        Ok(Formatted)
    }

    /// Full 4-Gate strict verification (Parse Validity, Semantic Equivalence, Idempotence, LAFS Compliance).
    pub fn FormatAndVerifyAllGates(Source: & str, Config: & Config_Settings) -> Result<String, String>
    {
        let Formatted = Self::FormatStrict(Source, Config)?;
        VerifyIdempotence( & Formatted, | Next | Self::FormatStrict(Next, Config))?;
        VerifyLafsCompliance( & Formatted)?;
        Ok(Formatted)
    }

    pub fn IsFormatted(Source: & str, Config: & Config_Settings) -> bool
    {
        match Self::Format(Source, Config)
        {
            Ok(Formatted) => Formatted == Source,
            Err(_) => false,
        }
    }
}
