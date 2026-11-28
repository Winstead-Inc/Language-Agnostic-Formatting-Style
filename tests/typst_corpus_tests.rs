#![allow(non_snake_case, non_camel_case_types, non_upper_case_globals, dead_code)]

use std::fs;
use std::path:: { Path, PathBuf };

use Language_Agnostic_Formatting_Style as lafs;
use lafs::languages::typst::Typst_Formatter;
use lafs::languages::typst::verifier::
{
    VerifyIdempotence,
    VerifyLafsCompliance,
    VerifyParseValidity,
    VerifySemanticEquivalence,
};
use lafs:: { Config_Settings, Source_Language };

fn CollectTypFiles(Dir: & Path, Out: & mut Vec<PathBuf>)
{
    if ! Dir.exists()
    { return ; }
    let Ok(Entries) = fs::read_dir(Dir)
    else
    { return ; };

    let mut Paths: Vec<PathBuf> = Entries.flatten().map(| E | E.path()).collect();
    Paths.sort();
    for P in Paths
    {
        if P.is_dir()
        { CollectTypFiles( & P, Out); }
        else if P.extension().and_then(| E | E.to_str()).is_some_and(| E | E.eq_ignore_ascii_case("typ"))
        { Out.push(P); }
    }
}

#[derive(Default)]
struct Corpus_Stats
{
    Total_Discovered: usize,
    Valid_Inputs: usize,
    Skipped_Invalid_Syntax: Vec<(String, String)>,
    Gate1_Pass: usize,
    Gate2_Pass: usize,
    Gate3_Pass: usize,
    Gate4_Pass: usize,
    Fail_Safe_Aborts: usize,
    Failures: Vec<String>,
}

fn RunCorpusDir(Root: & Path, Label: & str, Config: & Config_Settings) -> Corpus_Stats
{
    let mut Files = Vec::new ();
    CollectTypFiles(Root, & mut Files);

    let mut Stats = Corpus_Stats { Total_Discovered: Files.len(), ..Default::default() };

    for FilePath in & Files
    {
        let PathStr = FilePath.display().to_string();
        let Source = match fs::read_to_string(FilePath)
        {
            Ok(S) => S,
            Err(E) =>
            {
                Stats.Failures.push(format!("[{}] {}: failed to read file: {}", Label, PathStr, E));
                continue ;
            }
        };

        let InputRoot = typst_syntax::parse( & Source);
        let (InputErrors, _) = InputRoot.errors_and_warnings();
        if ! InputErrors.is_empty()
        {
            Stats.Skipped_Invalid_Syntax.push((PathStr, InputErrors[0].message.to_string()));
            continue ;
        }

        Stats.Valid_Inputs += 1;

        let Formatted = match Typst_Formatter::FormatStrict( & Source, Config)
        {
            Ok(F) =>
            {
                // FormatStrict runs Gate 1 & Gate 2 internally; verify explicitly here too for exact per-gate counts
                if let Err(E) = VerifyParseValidity( & F)
                {
                    Stats.Failures.push(format!("[{}] {} Gate 1 failed: {}", Label, PathStr, E));
                    continue ;
                }
                Stats.Gate1_Pass += 1;

                if let Err(E) = VerifySemanticEquivalence( & Source, & F)
                {
                    Stats.Failures.push(format!("[{}] {} Gate 2 failed: {}", Label, PathStr, E));
                    continue ;
                }
                Stats.Gate2_Pass += 1;
                F
            }
            Err(E) =>
            {
                // Determine whether Gate 1 or Gate 2 failed
                if E.contains("TYPST_G1")
                {
                    Stats.Failures.push(format!("[{}] {} Gate 1 failed: {}", Label, PathStr, E));
                }
                else
                {
                    Stats.Gate1_Pass += 1;
                    Stats.Failures.push(format!("[{}] {} Gate 2 failed: {}", Label, PathStr, E));
                }
                continue ;
            }
        };

        // Check zero silent fail-safe aborts
        match Typst_Formatter::Format( & Source, Config)
        {
            Ok(PublicOut) if PublicOut == Formatted => {}
            _ =>
            {
                Stats.Fail_Safe_Aborts += 1;
                Stats.Failures.push(format!("[{}] {} triggered fail-safe abort", Label, PathStr));
            }
        }

        // Gate 3: Idempotence
        if let Err(E) = VerifyIdempotence( & Formatted, | Next | Typst_Formatter::FormatStrict(Next, Config))
        {
            Stats.Failures.push(format!("[{}] {} Gate 3 failed: {}", Label, PathStr, E));
            continue ;
        }
        Stats.Gate3_Pass += 1;

        // Gate 4: LAFS Structural Compliance
        if let Err(E) = VerifyLafsCompliance( & Formatted)
        {
            Stats.Failures.push(format!("[{}] {} Gate 4 failed: {}", Label, PathStr, E));
            continue ;
        }
        Stats.Gate4_Pass += 1;
    }

    Stats
}

#[test]
fn Test_Typst_Corpus_Four_Gate_Torture()
{
    let CorpusRoot: Option<PathBuf> = std::env::var_os("TYPST_CORPUS_DIR")
        .filter(| V | ! V.is_empty())
        .map(PathBuf::from)
        .or_else(||
        {
            let Sibling = PathBuf::from("../Typst");
            if Sibling.join("docs").is_dir() && Sibling.join("tests").join("suite").is_dir()
            { Some(Sibling) }
            else
            { None }
        });

    let Some(Root) = CorpusRoot else
    {
        eprintln!("Skipping Typst corpus 4-gate test (set TYPST_CORPUS_DIR to a local Typst checkout to run).");
        return ;
    };

    let DocsDir = Root.join("docs");
    let SuiteDir = Root.join("tests").join("suite");
    if ! DocsDir.is_dir() || ! SuiteDir.is_dir()
    {
        eprintln!("Skipping Typst corpus 4-gate test (expected docs/ and tests/suite/ under {}).", Root.display());
        return ;
    }

    let mut Config = Config_Settings::default();
    Config.Language = Source_Language::Typst;
    Config.Canvas_Width = 160;

    let DocsStats = RunCorpusDir( & DocsDir, "docs", & Config);
    let SuiteStats = RunCorpusDir( & SuiteDir, "tests/suite", & Config);

    println!("=== CORPUS ACCOUNTING (Canvas=160) ===");
    println!
    (
        "docs/: total={}, valid={}, skipped_invalid_syntax={}, G1={}/{}, G2={}/{}, G3={}/{}, G4={}/{}, aborts={}",
        DocsStats.Total_Discovered,
        DocsStats.Valid_Inputs,
        DocsStats.Skipped_Invalid_Syntax.len(),
        DocsStats.Gate1_Pass, DocsStats.Valid_Inputs,
        DocsStats.Gate2_Pass, DocsStats.Valid_Inputs,
        DocsStats.Gate3_Pass, DocsStats.Valid_Inputs,
        DocsStats.Gate4_Pass, DocsStats.Valid_Inputs,
        DocsStats.Fail_Safe_Aborts
    );
    println!
    (
        "tests/suite/: total={}, valid={}, skipped_invalid_syntax={}, G1={}/{}, G2={}/{}, G3={}/{}, G4={}/{}, aborts={}",
        SuiteStats.Total_Discovered,
        SuiteStats.Valid_Inputs,
        SuiteStats.Skipped_Invalid_Syntax.len(),
        SuiteStats.Gate1_Pass, SuiteStats.Valid_Inputs,
        SuiteStats.Gate2_Pass, SuiteStats.Valid_Inputs,
        SuiteStats.Gate3_Pass, SuiteStats.Valid_Inputs,
        SuiteStats.Gate4_Pass, SuiteStats.Valid_Inputs,
        SuiteStats.Fail_Safe_Aborts
    );

    println!("--- Skipped intentionally invalid syntax files ({}) ---", DocsStats.Skipped_Invalid_Syntax.len() + SuiteStats.Skipped_Invalid_Syntax.len());
    for (P, ErrMsg) in DocsStats.Skipped_Invalid_Syntax.iter().chain(SuiteStats.Skipped_Invalid_Syntax.iter())
    {
        println!("  SKIP: {} -> {}", P, ErrMsg);
    }

    let mut AllFailures = Vec::new ();
    AllFailures.extend(DocsStats.Failures.iter().cloned());
    AllFailures.extend(SuiteStats.Failures.iter().cloned());

    if ! AllFailures.is_empty()
    {
        println!("--- FAILURES ({}) ---", AllFailures.len());
        for F in & AllFailures
        {
            println!("  FAIL: {}", F);
        }
    }

    assert_eq!(DocsStats.Fail_Safe_Aborts + SuiteStats.Fail_Safe_Aborts, 0, "Fail-safe aborts must be 0");
    assert!(AllFailures.is_empty(), "Corpus 4-gate failures detected ({}):\n{}", AllFailures.len(), AllFailures.join("\n"));
}

#[test]
fn Test_Typst_No_Passive_Passthrough_And_Active_LAFS()
{
    let Input = r#"#let compute(alpha, beta, gamma, delta) = {
  if alpha > 0 {
    let items = (alpha, beta, gamma, delta, "extra-long-element-to-trigger-canvas-expansion")
    items.map(x => { str(x) })
  } else {
    let fallback = (alpha, beta, gamma, delta, "second-long-element-for-multiline-else-branch")
    fallback
  }
}
#let tiny(x) = {
  if x > 0 { x } else { () }
}"#;
    let mut Config = Config_Settings::default();
    Config.Language = Source_Language::Typst;
    Config.Canvas_Width = 80;

    let Formatted = Typst_Formatter::FormatAndVerifyAllGates(Input, & Config).expect("4-gate verification failed");
    assert_ne!(Formatted, Input, "Formatter must actively transform K&R Typst code into LAFS, not pass through");
    assert!(Formatted.contains("#let compute(alpha, beta, gamma, delta) =\n{"), "Expected detached CodeBlock brace, got:\n{}", Formatted);
    assert!(Formatted.contains("if alpha > 0\n    {"), "Expected detached if brace, got:\n{}", Formatted);
    assert!(Formatted.contains("else\n    {"), "Expected detached else brace, got:\n{}", Formatted);
    assert!(Formatted.contains("#let tiny(x) = { if x > 0 { x } else { () } }"), "Expected Monolith-First tiny fn, got:\n{}", Formatted);
}
