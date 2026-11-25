#![allow(non_snake_case, non_camel_case_types, non_upper_case_globals, dead_code)]

use Language_Agnostic_Formatting_Style as lafs;
use lafs:: { Config_Settings, Source_Formatter, Source_Language };

#[test]
fn Test_Typst_Monolith_Function()
{
    let Input = "#let Add(A, B) = A + B";
    let mut Config = Config_Settings:: default();
    Config.Language = Source_Language::Typst;
    Config.Canvas_Width = 120;

    let Formatted = Source_Formatter::Format(Input, & Config).expect("Typst formatting failed");
    assert_eq!(Formatted.trim(), "#let Add(A, B) = A + B");
}

#[test]
fn Test_Typst_Empty_Dict_And_Array()
{
    let Input = "#let Data = (:\n)\n#let Arr = (\n)";
    let mut Config = Config_Settings:: default();
    Config.Language = Source_Language::Typst;
    Config.Canvas_Width = 120;

    let Formatted = Source_Formatter::Format(Input, & Config).expect("Typst formatting failed");
    assert!(Formatted.contains("(:)"), "Empty dictionary must format as monolith (:)");
    assert!(Formatted.contains("()"), "Empty array must format as monolith ()");
}

#[test]
fn Test_Typst_Hyphenated_Identifiers()
{
    let Input = r#"#let Func(
  content-base: "/",
  extra-chapters: none,
) = {
  assert(content-base.starts-with("/"))
}"#;
    let mut Config = Config_Settings:: default();
    Config.Language = Source_Language::Typst;
    Config.Canvas_Width = 60;

    let Formatted = Source_Formatter::Format(Input, & Config).expect("Typst formatting failed");
    assert!(Formatted.contains("content-base"), "Hyphenated identifier must be preserved");
    assert!(Formatted.contains("extra-chapters"), "Hyphenated identifier must be preserved");
    assert!(Formatted.contains("starts-with"), "Hyphenated method name must be preserved");
}

#[test]
fn Test_Typst_Docs_Lib_File_Formatting()
{
    let Input = r#"#import "components/index.typ" as components

// Renders the documentation.
#let docs(
  // The base path for the documentation's content files in the bundle. Only
  // applies to the website output format.
  //
  // Should be an absolute path like `/docs/` and *must* start and end with a
  // forward slash.
  content-base: "/",

  // The base path for the documentation's asset files in the bundle. Only
  // applies to the website output format.
  //
  // Should be an absolute path like `/assets/` and *must* start and end with a
  // forward slash.
  asset-base: "/assets/",

  // Additional content that is appended to the end of the main docs content.
  extra-chapters: none,

  // Dictionary of external insertions that the chapters can use if present.
  insertions: (:),
) = {
  assert(content-base.starts-with("/") and content-base.ends-with("/"))
  assert(asset-base.starts-with("/") and asset-base.ends-with("/"))

  // The config element and the `docs` function can be merged once we have
  // custom types.
  set stdx.config(
    content-base: content-base,
    asset-base: asset-base,
    insertions: insertions,
  )

  show: components.styling

  context if target() == "bundle" {
    include "assets/index.typ"
  }

  include "content/index.typ"
  extra-chapters
}"#;

    let mut Config = Config_Settings:: default();
    Config.Language = Source_Language::Typst;
    Config.Canvas_Width = 160;

    let Formatted = Source_Formatter::Format(Input, & Config).expect("Typst lib.typ formatting failed");
    assert!( ! Formatted.is_empty());
    // Format a second time to ensure idempotency
    let ReFormatted = Source_Formatter::Format( & Formatted, & Config).expect("Typst re-formatting failed");
    assert_eq!(Formatted, ReFormatted, "Formatting must be idempotent");
}

#[test]
fn Test_Typst_Preserve_Empty_Lines()
{
    let CodeInput = r#"#{
    let A = 1

    let B = 2


    let C = 3
    let D = 4
    let E = 5
}"#;

    let mut Config = Config_Settings:: default();
    Config.Language = Source_Language::Typst;
    Config.Preserve_Empty_Lines = true;
    Config.Max_Blank_Lines = 1;

    let FormattedCode = Source_Formatter::Format(CodeInput, & Config).expect("Typst code empty line preservation failed");
    assert!(FormattedCode.contains("    let A = 1\n\n    let B = 2\n\n    let C = 3"), "Got:\n{}", FormattedCode);

    // Top-level Markup Parbreak preserves blank separation without altering document paragraphs
    let MarkupInput = "#let A = 1\n\n#let B = 2";
    let FormattedMarkup = Source_Formatter::Format(MarkupInput, & Config).expect("Typst markup preservation failed");
    assert_eq!(FormattedMarkup, MarkupInput);
}

#[test]
fn Test_Typst_Nested_Block_Comments()
{
    let Input = r#"/* outer /* inner */ comment */
#let Value = 42"#;

    let mut Config = Config_Settings:: default();
    Config.Language = Source_Language::Typst;

    let Formatted = Source_Formatter::Format(Input, & Config).expect("Typst nested block comments failed");
    assert!(Formatted.contains("/* outer /* inner */ comment */"));
    assert!(Formatted.contains("#let Value = 42"));
}

#[test]
fn Test_Typst_Labels()
{
    let Input = r#"#heading[Introduction] <sec:intro>
Reference to @sec:intro."#;

    let mut Config = Config_Settings:: default();
    Config.Language = Source_Language::Typst;

    let Formatted = Source_Formatter::Format(Input, & Config).expect("Typst labels failed");
    assert!(Formatted.contains("<sec:intro>"));
}

#[test]
fn Test_Typst_Content_Block_Single_Parens()
{
    let Input = r#"#{
  let a = [(]
  let b = [)]
  let c = [{]
  let d = [}]
}"#;

    let mut Config = Config_Settings:: default();
    Config.Language = Source_Language::Typst;
    Config.Canvas_Width = 160;

    let Formatted = Source_Formatter::Format(Input, & Config).expect("Typst single parens in content blocks failed");
    assert!(Formatted.contains("[(]"), "Content block [(] must be preserved without mismatch error");
    assert!(Formatted.contains("[)]"), "Content block [)] must be preserved without mismatch error");
}

#[test]
fn Test_Typst_Prose_Parens_Not_Code_Delimiters()
{
    let Input = r#"= Introduction <intro>
This is standard prose text (with normal parentheses) that should not be parsed as code.
"#;

    let mut Config = Config_Settings:: default();
    Config.Language = Source_Language::Typst;
    Config.Canvas_Width = 160;

    let Formatted = Source_Formatter::Format(Input, & Config).expect("Typst prose parens failed");
    assert!(Formatted.contains("(with normal parentheses)"));
}

#[test]
fn Test_Typst_Category_Pair_Stability()
{
    let Path = r"e:\Typst\docs\components\category.typ";
    if let Ok(Content) = std::fs::read_to_string(Path)
    {
        let mut Config = Config_Settings:: default();
        Config.Language = Source_Language::Typst;
        Config.Canvas_Width = 160;

        let Formatted = Source_Formatter::Format( & Content, & Config).expect("Category.typ formatting failed");
        assert!( ! Formatted.is_empty());
        let ReFormatted = Source_Formatter::Format( & Formatted, & Config).expect("Category.typ idempotency check failed");
        assert_eq!(Formatted, ReFormatted, "Formatting must be idempotent");
    }
}

#[test]
fn Test_Typst_Method_Chain_Indentation()
{
    let Input = r#"#{
  let skip = {
    groups
      .map(g => g.definitions.values())
      .filter(v => type(v) != function)
      .flatten()
    sub-categories.values()
  }
}"#;

    let mut Config = Config_Settings:: default();
    Config.Language = Source_Language::Typst;
    Config.Canvas_Width = 60;

    let Formatted = Source_Formatter::Format(Input, & Config).expect("Typst method chain failed");
    assert!( ! Formatted.contains("\n.map"), "Chained method .map must not be at column 0");
    assert!( ! Formatted.contains("\n.filter"), "Chained method .filter must not be at column 0");
    assert!( ! Formatted.contains("\n.flatten"), "Chained method .flatten must not be at column 0");
    assert!
    (
        Formatted.contains
        (
            "        groups\n            .map(g => g.definitions.values())\n            .filter(v => type(v) != function)\n            .flatten()\n        sub-categories.values()"
        )
    );
}

#[test]
fn Test_Typst_Compound_Assignment_Operators()
{
    let Input = r#"
#let Update(items, heading, scope) = {
    items += query(heading.where(outlined: true).within(scope)).map(m => (dest: m.location(), level: m.level, body: m.body))
    count -= 1
    total *= 2
    factor /= 4
}
"#;
    let mut Config = Config_Settings:: default();
    Config.Language = Source_Language::Typst;
    Config.Canvas_Width = 160;

    let Formatted = Source_Formatter::Format(Input, & Config).expect("Typst formatting failed");
    assert!( ! Formatted.contains("+ ="), "Operator '+=' must never be detached into '+ ='");
    assert!( ! Formatted.contains("- ="), "Operator '-=' must never be detached into '- ='");
    assert!( ! Formatted.contains("* ="), "Operator '*=' must never be detached into '* ='");
    assert!( ! Formatted.contains("/ ="), "Operator '/=' must never be detached into '/ ='");
    assert!(Formatted.contains("items += query("));
    assert!(Formatted.contains("count -= 1"));
    assert!(Formatted.contains("total *= 2"));
    assert!(Formatted.contains("factor /= 4"));
}

#[test]
fn Test_Typst_Markup_Prose_And_Punctuation_Spacing()
{
    let Input = r#"
#let section() = {
    [Requires the #raw(info.feature) feature]
    [ on #parent]
    with-tooltip[#heading-kinds #if nested { [ on #raw(parent)] }]
    [Functions and types can have associated #sentence-kinds. These are accessed by specifying the function or type, followed by a period, and then the #sentence-kind's name.]
    [That's the autocomplete panel. It can be very useful while you are writing your document: You can apply its suggestions by hitting the Return key or navigate to the desired completion with the arrow keys. The panel can be dismissed by hitting the Escape key and opened again by typing `#` or hitting #kbd("Ctrl") + #kbd("Space"). Use the autocomplete panel to discover the right arguments for functions. Most suggestions come with a small description of what they do.]
}
"#;
    let mut Config = Config_Settings:: default();
    Config.Language = Source_Language::Typst;
    Config.Canvas_Width = 300;

    let Formatted = Source_Formatter::Format(Input, & Config).expect("Typst markup spacing failed");
    assert!(Formatted.contains("[Requires the #raw(info.feature) feature]"));
    assert!(Formatted.contains("[ on #parent]"));
    assert!(Formatted.contains("with-tooltip[#heading-kinds #if nested { [ on #raw(parent)] }]"));
    assert!(Formatted.contains("associated #sentence-kinds. These are"));
    assert!(Formatted.contains("and then the #sentence-kind's name."));
    assert!(Formatted.contains("That's the autocomplete panel. It can"));
    assert!(Formatted.contains("or hitting #kbd(\"Ctrl\") + #kbd(\"Space\"). Use"));
}

#[test]
fn Test_Typst_Markup_Prose_Semantic_Preservation()
{
    let Input = r#"
Let's add a few more styles to our document. We want larger margins and a serif font. For the purposes of the example, we'll also set another page size.
Your teaching assistant does not yet know that you are using a new typesetting system, and you want your report to fit in with the other student's submissions. In this chapter, we will see how to format your report using Typst's styling system.
Wait, shouldn't all arguments of a function be specified within parentheses?
As seen above, that works. With the @text function, we can adjust the font.
"#;
    let mut Config = Config_Settings:: default();
    Config.Language = Source_Language::Typst;
    Config.Canvas_Width = 300;

    let Formatted = Source_Formatter::Format(Input, & Config).expect("Typst markup preservation failed");
    assert_eq!(Formatted, Input, "Pure valid Typst Markup prose must preserve exact semantic whitespace and punctuation");
}

#[test]
fn Test_Typst_Tutorial_Formatting_Preserves_Markup_And_Formats_Code()
{
    let Input = r#"
So far, you have written a report with some text, a few equations and images. However, it still looks very plain. Your teaching assistant does not yet know that you are using a new typesetting system, and you want your report to fit in with the other student's submissions. In this chapter, we will see how to format your report using Typst's styling system.

= Set rules <set-rules>
As we have seen in the previous chapter, Typst has functions that _insert_ content (e.g. the @image function) and others that _manipulate_ content that they received as arguments (e.g. the @align function).

#docs-figure("2-formatting-autocomplete.png", alt: "Autocomplete panel", shadow: false,)

Fortunately, Typst has a more elegant solution. With _set rules,_ you can apply style properties to all occurrences of some kind of content.
Instead, you could maybe @function:defining-functions[define a custom function] that always yields the logo with its image.
This can be observed in parameter lists, function definitions, and @reference:scripting[code blocks] yielding a 2D alignment.

#let Configure(body, font: "New Computer Modern", size: 10pt) = {
    set text(font: font, size: size)
    set par(justify: true)
    body
}
"#;

    let mut Config = Config_Settings:: default();
    Config.Language = Source_Language::Typst;
    Config.Canvas_Width = 300;

    let Formatted = Source_Formatter::Format(Input, & Config).expect("Typst tutorial formatting failed");
    assert!(Formatted.contains("_set rules,_ you can apply"));
    assert!(Formatted.contains("@function:defining-functions[define a custom function]"));
    assert!(Formatted.contains("@reference:scripting[code blocks] yielding a 2D alignment."));
    assert!(Formatted.contains("#docs-figure(\"2-formatting-autocomplete.png\", alt: \"Autocomplete panel\", shadow: false)"));
    assert!(Formatted.contains("#let Configure(body, font: \"New Computer Modern\", size: 10pt) = { set text(font: font, size: size); set par(justify: true); body }"));
}

#[test]
fn Test_Typst_Tutorial_Template_File()
{
    let Path = "E:\\Typst\\docs\\content\\tutorial\\4-template.typ";
    if let Ok(Content) = std::fs::read_to_string(Path)
    {
        let mut Config = Config_Settings:: default();
        Config.Language = Source_Language::Typst;
        Config.Canvas_Width = 160;

        let Formatted = Source_Formatter::Format( & Content, & Config).expect("Formatting 4-template.typ failed");
        assert!( ! Formatted.is_empty());
    }
}

#[test]
fn Test_Typst_Fail_Safe_Untouched_On_Syntax_Error()
{
    let Invalid = "#let broken( = {\n  unclosed(\n";
    let mut Config = Config_Settings:: default();
    Config.Language = Source_Language::Typst;
    Config.Canvas_Width = 160;

    let Res = Source_Formatter::Format(Invalid, & Config).expect("Fail-safe must return untouched source cleanly");
    assert_eq!(Res, Invalid, "Invalid Typst input must be returned byte-for-byte untouched");
}

#[test]
fn Test_Typst_Math_Inline_Vs_Block_And_Delimiters()
{
    let Input = r#"Inline $x + y$ vs block $ x + y $ and roots $(sqrt(2) + 3) = (root(3, x))$ and $#calc.max(1, 2)$."#;
    let mut Config = Config_Settings:: default();
    Config.Language = Source_Language::Typst;
    Config.Canvas_Width = 160;

    let Formatted = lafs::languages::typst::Typst_Formatter::FormatAndVerifyAllGates(Input, & Config)
        .expect("Math 4-gate verification failed");
    assert!(Formatted.contains("$x + y$"));
    assert!(Formatted.contains("$ x + y $"));
    assert!(Formatted.contains("$(sqrt(2) + 3) = (root(3, x))$"));
    assert!(Formatted.contains("$#calc.max(1, 2)$"));
}

#[test]
fn Test_Typst_Code_Monolith_Explicit_Semicolons()
{
    let Input = "#{\n  let a = 1\n  let b = 2\n  a + b\n}";
    let mut Config = Config_Settings:: default();
    Config.Language = Source_Language::Typst;
    Config.Canvas_Width = 160;

    let Formatted = lafs::languages::typst::Typst_Formatter::FormatAndVerifyAllGates(Input, & Config)
        .expect("Monolith semicolon 4-gate check failed");
    assert_eq!(Formatted, "#{ let a = 1; let b = 2; a + b }");
}

#[test]
fn Test_Typst_CLI_Zero_Log_Spam_Default_And_FailSafe()
{
    let TempDir = std::env::temp_dir().join(format!("lafs_cli_typst_{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir_all( & TempDir).unwrap();

    let SamplePath = TempDir.join("sample.typ");
    let BrokenPath = TempDir.join("broken.typ");
    let BrokenInput = "#let broken( = {\n";
    std::fs::write( & SamplePath, "#let f(x) = {\n  x + 1\n}\n").unwrap();
    std::fs::write( & BrokenPath, BrokenInput).unwrap();

    let BinPath = env!("CARGO_BIN_EXE_Language-Agnostic-Formatting-Style");
    let Output = std::process::Command::new(BinPath)
        .current_dir( & TempDir)
        .args(["-f", "sample.typ", "broken.typ", "-y"])
        .output()
        .expect("Failed to execute LAFS CLI binary");
    assert!(Output.status.success(), "CLI exited unsuccessfully: {}", String::from_utf8_lossy( & Output.stderr));

    // Default run must never create lafs*.log, lafs error*.log, or failed.txt
    let mut Names: Vec<String> = std::fs::read_dir( & TempDir)
        .unwrap()
        .flatten()
        .filter_map(| E | E.file_name().into_string().ok())
        .collect();
    Names.sort();
    assert_eq!(Names, vec!["broken.typ".to_string(), "sample.typ".to_string()], "Unexpected log/failed files created: {:?}", Names);

    let FormattedSample = std::fs::read_to_string( & SamplePath).unwrap();
    assert_eq!(FormattedSample, "#let f(x) = { x + 1 }\n");
    let UnchangedBroken = std::fs::read_to_string( & BrokenPath).unwrap();
    assert_eq!(UnchangedBroken, BrokenInput, "Invalid Typst file must remain untouched on disk");

    let _ = std::fs::remove_dir_all( & TempDir);
}
