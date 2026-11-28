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

fn ResolveTypstCorpusFile(RelativeSegments: & [ & str]) -> Option<std::path::PathBuf>
{
    let Base = std::env::var_os("TYPST_CORPUS_DIR")
        .filter(| V | ! V.is_empty())
        .map(std::path::PathBuf::from)
        .or_else(||
        {
            let Sibling = std::path::PathBuf::from("../Typst");
            if Sibling.is_dir() { Some(Sibling) } else { None }
        })?;
    let mut Full = Base;
    for Seg in RelativeSegments
    { Full.push(Seg); }
    if Full.is_file() { Some(Full) } else { None }
}

#[test]
fn Test_Typst_Category_Pair_Stability()
{
    let Some(Path) = ResolveTypstCorpusFile( & ["docs", "components", "category.typ"])
    else
    { eprintln!("Skipping category.typ corpus test (set TYPST_CORPUS_DIR to run)."); return ; };
    if let Ok(Content) = std::fs::read_to_string( & Path)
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
    let Some(Path) = ResolveTypstCorpusFile( & ["docs", "content", "tutorial", "4-template.typ"])
    else
    { eprintln!("Skipping 4-template.typ corpus test (set TYPST_CORPUS_DIR to run)."); return ; };
    if let Ok(Content) = std::fs::read_to_string( & Path)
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

#[test]
fn Test_Typst_Raw_Block_Example_And_Typ_Formatting()
{
    let Input = r####"= Examples

```example
#let Add(a, b) = {
  a + b
}
```

```typ
#let LongCompute(alpha, beta, gamma, delta) = {
  let items = (alpha, beta, gamma, delta, "extra-long-item-to-force-expansion")
  if items.len() > 0 {
    items.map(x => { str(x) + "-long-item-for-canvas-limit" })
  }
}
```

```typst
#let Pair = (1,
  2,
)
```

Inline `#let InlineK = { 1 }` stays untouched.

```
#let Unlabeled = {
  1
}
```

```rust
fn main() {
  println!("untouched");
}
```
"####;

    let mut Config = Config_Settings:: default();
    Config.Language = Source_Language::Typst;
    Config.Canvas_Width = 80;

    let Formatted = lafs::languages::typst::Typst_Formatter::FormatAndVerifyAllGates(Input, & Config)
        .expect("Typst raw block example/typ/typst 4-gate check failed");

    assert!(Formatted.contains("```example\n#let Add(a, b) = { a + b }\n```"), "Got:\n{}", Formatted);
    assert!(Formatted.contains("#let LongCompute(alpha, beta, gamma, delta) =\n{"), "Got:\n{}", Formatted);
    assert!(Formatted.contains("    if items.len() > 0\n    {"), "Got:\n{}", Formatted);
    assert!(Formatted.contains("```typst\n#let Pair = (1, 2)\n```"), "Got:\n{}", Formatted);
    assert!(Formatted.contains("Inline `#let InlineK = { 1 }` stays untouched."));
    assert!(Formatted.contains("```\n#let Unlabeled = {\n  1\n}\n```"));
    assert!(Formatted.contains("```rust\nfn main() {\n  println!(\"untouched\");\n}\n```"));
}

#[test]
fn Test_Typst_Raw_Block_Code_Mode_Typc_And_Examplec()
{
    let Input = r####"```examplec
let DoubleSum(x) = {
  let y = x + 1
  y * 2
}
```

```typc
// compute list
let compute(alpha, beta, gamma, delta) = {
  let items = (alpha, beta, gamma, delta, "exceeds-width-limit-70-chars-inside-code-fence")
  items
}
```

```typc
// comment only
```

```typc let SingleLine(x) = { x + 1 }```
"####;

    let mut Config = Config_Settings:: default();
    Config.Language = Source_Language::Typst;
    Config.Canvas_Width = 70;

    let Formatted = lafs::languages::typst::Typst_Formatter::FormatAndVerifyAllGates(Input, & Config)
        .expect("Typst raw block examplec/typc 4-gate check failed");

    assert!(Formatted.contains("```examplec\nlet DoubleSum(x) = { let y = x + 1; y * 2 }\n```"), "Got:\n{}", Formatted);
    assert!(Formatted.contains("```typc\n// compute list\nlet compute(alpha, beta, gamma, delta) =\n{"), "Got:\n{}", Formatted);
    assert!(Formatted.contains("```typc\n// comment only\n```"), "Trailing comment must not insert phantom blank line:\n{}", Formatted);
    assert!(Formatted.contains("```typc let SingleLine(x) = { x + 1 }```"), "Single-line fenced raw must stay untouched:\n{}", Formatted);
}

#[test]
fn Test_Typst_Raw_Block_Indented_Inside_List_And_Function()
{
    let Input = r#####"- First item:

  ```example
  #let Small(a, b) = {
    a + b
  }
  ```

#block[
  ````example
  #let Wrap(alpha, beta, gamma, delta) = {
    let items = (alpha, beta, gamma, delta, "extra-long-payload-to-force-array-expansion-inside-indented-raw")
    items
  }
  ````
]
"#####;

    let mut Config = Config_Settings:: default();
    Config.Language = Source_Language::Typst;
    Config.Canvas_Width = 80;

    let Formatted = lafs::languages::typst::Typst_Formatter::FormatAndVerifyAllGates(Input, & Config)
        .expect("Indented Typst raw block 4-gate check failed");

    assert!(Formatted.contains("  ```example\n  #let Small(a, b) = { a + b }\n  ```"), "Got:\n{}", Formatted);
    assert!(Formatted.contains("    ````example\n    #let Wrap(alpha, beta, gamma, delta) =\n    {\n"), "Got:\n{}", Formatted);
    assert!(Formatted.contains("    ````\n]"), "Got:\n{}", Formatted);
}

#[test]
fn Test_Typst_Raw_Block_Syntax_Error_And_Doc_Harness_Preserved()
{
    let Input = r####"```example
#let Broken( = {
  unclosed(
```

```typ
#let Polyfill = if "x" in std { x } else { none }

...
```

```example
>>> #set page(margin: (left: 3em))
#let Special(t) = {
  t
}

<<< $ chevron.l(x) $
>>> $ chevron.l (x) $
```

```typ
#let CleanAfterInvalid(x) = {
  x + 1
}
```
"####;

    let mut Config = Config_Settings:: default();
    Config.Language = Source_Language::Typst;
    Config.Canvas_Width = 160;

    let Formatted = lafs::languages::typst::Typst_Formatter::FormatAndVerifyAllGates(Input, & Config)
        .expect("Mixed broken/doc-harness/valid Typst raw block 4-gate check failed");

    assert!(Formatted.contains("```example\n#let Broken( = {\n  unclosed(\n```"), "Syntax-error raw block must stay untouched");
    assert!(Formatted.contains("```typ\n#let Polyfill = if \"x\" in std { x } else { none }\n\n...\n```"), "Ellipsis doc snippet must stay untouched");
    assert!
    (
        Formatted.contains("```example\n>>> #set page(margin: (left: 3em))\n#let Special(t) = { t }\n\n<<< $ chevron.l(x) $\n>>> $ chevron.l (x) $\n```"),
        "Doc-harness >>>/<<< lines must remain verbatim while standalone visible code formats cleanly:\n{}",
        Formatted
    );
    assert!(Formatted.contains("```typ\n#let CleanAfterInvalid(x) = { x + 1 }\n```"), "Valid Typst raw block after invalid block must still format");
}

#[test]
fn Test_Typst_Contextual_Call_And_For_Header_Compliance()
{
    let Input = r#"#{
  context big-nav-button(
    icon: "tutorial-c",
    href: "https://example.org/tutorial",
    title: "Tutorial",
    description: [Step-by-step guide to help you get started.],
  )
}

#for c in (
  red,
  red.lighten(10%),
  luma(50%),
  cmyk(10%, 20%, 30%, 40%),
  oklab(27%, 20%, -3%, 50%),
  color.linear-rgb(20%, 30%, 40%, 50%),
  color.hsl(20deg, 10%, 20%),
  color.hsv(30deg, 20%, 30%),
) {
  html.link(color: c)
}

#let variant = rect.with(width: 20pt, height: 10pt)
#let items = for (i, item) in (
  variant(stroke: none),
  variant(),
  variant(fill: none),
  variant(stroke: 2pt),
  variant(stroke: eastern),
  variant(stroke: eastern + 2pt),
  variant(fill: eastern),
  variant(fill: eastern, stroke: none),
).enumerate() {
  (i, item)
}
"#;

    let mut Config = Config_Settings:: default();
    Config.Language = Source_Language::Typst;
    Config.Canvas_Width = 100;

    let Formatted = lafs::languages::typst::Typst_Formatter::FormatAndVerifyAllGates(Input, & Config)
        .expect("Contextual call & for-loop header 4-gate check failed");

    assert!(Formatted.contains("    context big-nav-button\n    ("), "Expected detached paren after context call:\n{}", Formatted);
    assert!(Formatted.contains("#for c in (\n"), "Parser forbids newline after `in` before `(`:\n{}", Formatted);
    assert!(Formatted.contains("#let items = for (i, item) in (\n"), "Parser forbids newline after `in` before `(` on chained iterable:\n{}", Formatted);
}

#[test]
fn Test_Typst_Contextual_Sole_CodeBlock_Arg_And_ContentBlock_Trailing_Compliance()
{
    let Input = r#"#let c = counter("hi")
#context c.update({
  // Hint: keep comments to prevent monolith collapse
  let v = c.final()
  v + (1 + v.last() * 2,)
})

#let fs = state("fader", red)
#let trait(title) = block[
  #context text(fill: fs.get())[
    *#title:* #lorem(1)
  ]
  #fs.update(color => color.lighten(30%))
]

#context text(
  fill: fs.get(),
  size: 10pt,
  weight: "bold",
  style: "italic",
  tracking: 0.5pt,
  spacing: 100%,
)[
  *Styled:* #lorem(1)
]
"#;

    let mut Config = Config_Settings:: default();
    Config.Language = Source_Language::Typst;
    Config.Canvas_Width = 100;

    let Formatted = lafs::languages::typst::Typst_Formatter::FormatAndVerifyAllGates(Input, & Config)
        .expect("Contextual sole CodeBlock arg & trailing ContentBlock 4-gate check failed");

    assert!
    (
        Formatted.contains("#context c.update\n(\n    {"),
        "Expected expanded Args wrapper around sole CodeBlock inside context call:\n{}",
        Formatted
    );
    assert!
    (
        Formatted.contains("    #context text(fill: fs.get())[\n"),
        "Expected trailing ContentBlock to stay attached after context call:\n{}",
        Formatted
    );
    assert!
    (
        Formatted.contains("#context text\n(\n"),
        "Expected multiline paren args inside context call to remain detached:\n{}",
        Formatted
    );
    assert!
    (
        Formatted.contains(")[\n    *Styled:* #lorem(1)\n]"),
        "Expected trailing ContentBlock after multiline context call parens to stay attached:\n{}",
        Formatted
    );
}

#[test]
fn Test_Typst_Show_Rule_And_Closure_Detachment_With_Gate4_Verification()
{
    let Input = r#"#show: docs-category.with(
  title: "Layout",
  description: "Documentation for layout functionality that enables precise page arrangement and alignment across documents.",
  category: "layout",
)

#show: docs-chapter.with(
  title: "Typst Studio Guide",
  route: "/guides/typst-studio",
  description: "Comprehensive guide to Typst Studio: desktop environment, physical paper dark mode, and native LAFS formatting.",
)

#{
  show strong: it => box({
    set text(navy)
    it.body
  })

  show heading: it => block(
    below: 1.2em,
    breakable: false,
    {
      if it.numbering != none {
        set text(size: 10pt, weight: "regular")
        let nums = counter(heading).at(it.location())
        box(width: 3em, small(numbering("1.1", ..nums)))
      }
      it.body
    },
  )

  show figure: it => block({
    // Render figure body centered with standard padding
    set align(center)
    it.body
  })
}

#show heading: it => block[
  \~
  #emph(it.body)
  \~
]

This list is affected: #[
  #set list(marker: [--])
  - Dash
]
"#;

    let mut Config = Config_Settings:: default();
    Config.Language = Source_Language::Typst;
    Config.Canvas_Width = 100;

    let Formatted = lafs::languages::typst::Typst_Formatter::FormatAndVerifyAllGates(Input, & Config)
        .expect("ShowRule & Closure body 4-gate check failed");

    assert!
    (
        Formatted.contains("#show: docs-category.with\n(\n    title: \"Layout\","),
        "Expected detached paren for #show: docs-category.with:\n{}",
        Formatted
    );
    assert!
    (
        Formatted.contains("#show: docs-chapter.with\n(\n    title: \"Typst Studio Guide\","),
        "Expected detached paren for #show: docs-chapter.with:\n{}",
        Formatted
    );
    assert!
    (
        Formatted.contains("    show strong: it => box({ set text(navy); it.body })"),
        "Expected compact closure body call inside ShowRule to remain a State 1 Monolith:\n{}",
        Formatted
    );
    assert!
    (
        Formatted.contains("    show heading: it => block\n    (\n        below: 1.2em,"),
        "Expected multiline multi-arg closure body call inside ShowRule to detach paren:\n{}",
        Formatted
    );
    assert!
    (
        Formatted.contains("    show figure: it => block\n    (\n        {"),
        "Expected sole CodeBlock closure body call with forced break to expand Args without fusing ({{:\n{}",
        Formatted
    );
    assert!
    (
        Formatted.contains("#show heading: it => block[\n    \\~\n"),
        "Closure body ContentBlock must stay parser-safe while indenting interior:\n{}",
        Formatted
    );
    assert!
    (
        Formatted.contains("This list is affected: #[\n    #set list(marker: [--])\n"),
        "Inline mid-prose #[ ... ] must stay untouched across #:\n{}",
        Formatted
    );

    // Gate 4 must actively reject K&R trailing opener hugs on ShowRule transforms and Closure bodies.
    let HuggedShow = "#show: docs-category.with(\n    title: \"Layout\",\n    category: \"layout\",\n)\n";
    assert!
    (
        lafs::languages::typst::verifier::VerifyLafsCompliance(HuggedShow).is_err(),
        "Gate 4 must catch K&R opener hug on ShowRule transform call"
    );

    let HuggedClosure = "#{\n    show heading: it => block(\n        {\n            it.body\n        },\n    )\n}\n";
    assert!
    (
        lafs::languages::typst::verifier::VerifyLafsCompliance(HuggedClosure).is_err(),
        "Gate 4 must catch K&R opener hug on arrow Closure body call"
    );
}

#[test]
fn Test_Typst_Doc_Harness_Example_Formats_Visible_And_Preserves_Directives()
{
    let Input = r####"```example
>>> #set page(width: 300pt, margin: 30pt)
>>> #set text(font: "Libertinus Serif", 11pt)
#show title: set text(size: 17pt)
#show title: set align(center)

#title[
  A Fluid Dynamic Model
  for Glacier Flow
]
```

```example
>>> #set page(width: 300pt, margin: 30pt)
#grid(
<<<   // ...
>>>   columns: (1fr, 1fr),
  [A],
  [B],
)
```
"####;

    let mut Config = Config_Settings:: default();
    Config.Language = Source_Language::Typst;
    Config.Canvas_Width = 120;

    let Formatted = lafs::languages::typst::Typst_Formatter::FormatAndVerifyAllGates(Input, & Config)
        .expect("Doc-harness >>>/<<< formatting 4-gate check failed");

    assert!
    (
        Formatted.contains("```example\n>>> #set page(width: 300pt, margin: 30pt)\n>>> #set text(font: \"Libertinus Serif\", 11pt)\n#show title: set text(size: 17pt)\n#show title: set align(center)\n\n#title\n[\n    A Fluid Dynamic Model\n    for Glacier Flow\n]\n```"),
        "Expected leading >>> directives untouched and visible #title[...] formatted in LAFS:\n{}",
        Formatted
    );
    assert!
    (
        Formatted.contains("```example\n>>> #set page(width: 300pt, margin: 30pt)\n#grid(\n<<<   // ...\n>>>   columns: (1fr, 1fr),\n  [A],\n  [B],\n)\n```"),
        "Expected block with mid-call <<< / >>> directive split to stay byte-for-byte untouched via fail-safe:\n{}",
        Formatted
    );
}

#[test]
fn Test_Typst_Doc_Harness_Nested_ContentBlock_Indentation()
{
    let Input = r####"#show: docs-category.with(
    title: "Foundations",
    docs:
    [
        ```example
        >>> #set page(margin: (left: 3em))
        #let par = [My special paragraph.]
        #let special(text) = {
          // Apply italic emphasis and line numbering
          set std.text(style: "italic")
          set std.par.line(numbering: "1")
          text
        }

        #special(par)
        ```
    ],
)
"####;

    let mut Config = Config_Settings:: default();
    Config.Language = Source_Language::Typst;
    Config.Canvas_Width = 120;

    let Formatted = lafs::languages::typst::Typst_Formatter::FormatAndVerifyAllGates(Input, & Config)
        .expect("Nested doc-harness >>> raw block 4-gate check failed");

    assert!
    (
        Formatted.contains("        ```example\n        >>> #set page(margin: (left: 3em))\n        #let par = [My special paragraph.]\n        #let special(text) =\n        {\n            // Apply italic emphasis and line numbering\n            set std.text(style: \"italic\")\n            set std.par.line(numbering: \"1\")\n            text\n        }\n\n        #special(par)\n        ```"),
        "Expected 8-space indented >>> directive and visible code aligned without double-indentation:\n{}",
        Formatted
    );
    assert!
    (
        ! Formatted.contains("                >>>"),
        "Directive line must never be double-indented to 16 spaces:\n{}",
        Formatted
    );
}

#[test]
fn Test_Typst_Unlabeled_Example_Raw_And_Contiguous_Directive_Runs()
{
    let Input = r####"#example(single: true, ```
  >>> #let conf(
  >>>   title: none,
  >>>   authors: (),
  >>>   abstract: [],
  >>>   doc,
  >>> ) =
  >>> {
  >>>   set text(font: "Libertinus Serif", 11pt)
  >>>   set par(justify: true)
  >>>   set page(
  >>>     "us-letter",
  >>>     margin: auto,
  >>>     header: align(
  >>>       right + horizon,
  >>>       title
  >>>     ),
  >>>     numbering: "1",
  >>>     columns: 2
  >>>   )
  >>>
  >>>   show heading.where(
  >>>     level: 1
  >>>   ): it => block(
  >>>     align(center,
  >>>       text(
  >>>         13pt,
  >>>         weight: "regular",
  >>>         smallcaps(it.body),
  >>>       )
  >>>     ),
  >>>   )
  >>>   show heading.where(
  >>>     level: 2
  >>>   ): it => box(
  >>>     text(
  >>>       11pt,
  >>>       weight: "regular",
  >>>       style: "italic",
  >>>       it.body + [.],
  >>>     )
  >>>   )
  >>>
  >>>   place(top, float: true, scope: "parent",
  >>>   {
  >>>     set align(center)
  >>>     text(17pt, title)
  >>>
  >>>     let count = calc.min(authors.len(), 3)
  >>>     grid(
  >>>       columns: (1fr,) * count,
  >>>       row-gutter: 24pt,
  >>>       ..authors.map(
  >>>         author =>
  >>>         [
  >>>         #author.name \
  >>>         #author.affiliation \
  >>>         #link("mailto:" + author.email)
  >>>         ]
  >>>       ),
  >>>     )
  >>>
  >>>     par(justify: false)
  >>>     [
  >>>       *Abstract* \
  >>>       #abstract
  >>>     ]
  >>>   })
  >>>
  >>>   set align(left)
  >>>   doc
  >>> }
  <<< #import "conf.typ": conf
  #show: conf.with(
    title: [
      Towards Improved Modelling
    ],
    authors:
    (
      (
        name: "Theresa Tungsten",
        affiliation: "Artos Institute",
        email: "tung@artos.edu",
      ),
      (
        name: "Eugene Deklan",
        affiliation: "Honduras State",
        email: "e.deklan@hstate.hn",
      ),
    ),
    abstract: lorem(80),
  )

  Let's get started writing this
  article by putting insightful
  paragraphs right here!
  >>> #lorem(500)
  ```)
"####;

    let mut Config = Config_Settings:: default();
    Config.Language = Source_Language::Typst;
    Config.Canvas_Width = 100;

    let Formatted = lafs::languages::typst::Typst_Formatter::FormatAndVerifyAllGates(Input, & Config)
        .expect("Unlabeled #example(single: true, ```...```) with >>>/<<< runs failed 4-gate check");

    assert!
    (
        Formatted.contains("#example\n(\n    single: true,\n    ```\n    >>> #let conf(title: none, authors: (), abstract: [], doc) =\n    >>> {\n"),
        "Expected #example call and unlabeled raw block >>> #let conf header & detached {{ to be LAFS-formatted:\n{}",
        Formatted
    );
    assert!
    (
        Formatted.contains("    >>>     set page\n    >>>     (\n"),
        "Expected K&R set page( inside >>> run to detach paren in LAFS geometry:\n{}",
        Formatted
    );
    assert!
    (
        Formatted.contains("\n    >>>\n"),
        "Expected bare >>> blank directive lines without trailing space:\n{}",
        Formatted
    );
    assert!
    (
        Formatted.contains("    >>>     place\n    >>>     (\n"),
        "Expected place( inside >>> run to detach paren in LAFS geometry:\n{}",
        Formatted
    );
    assert!
    (
        Formatted.contains("    >>>             grid\n    >>>             (\n"),
        "Expected grid( inside >>> run to detach paren:\n{}",
        Formatted
    );
    assert!
    (
        Formatted.contains("    <<< #import \"conf.typ\": conf\n    #show: conf.with\n    (\n"),
        "Expected <<< import line and visible #show: conf.with(...) to format cleanly:\n{}",
        Formatted
    );
    assert!
    (
        Formatted.contains("    >>> #lorem(500)\n    ```,\n)"),
        "Expected trailing >>> #lorem(500) and unlabeled closing fence:\n{}",
        Formatted
    );
    assert!
    (
        ! Formatted.contains(">>>   set page(") && ! Formatted.contains(">>>     grid("),
        "Zero K&R opener hugs may remain inside formatted >>> run:\n{}",
        Formatted
    );

    // Gate 4 must reject unformatted K&R opener hugs inside unlabeled #example(...) >>> runs.
    assert!
    (
        lafs::languages::typst::verifier::VerifyLafsCompliance(Input).is_err(),
        "Gate 4 must catch K&R opener hugs inside unlabeled #example(...) raw block >>> runs"
    );
}

#[test]
fn Test_Typst_Preview_Source_Unlabeled_Raw_And_Run_Failsafe()
{
    let Input = r####"#preview(```
  #let f(x) = {
    x + 1
  }
```)

#docs.source(
    body: ```
    <<< #let helper(x) = {
    <<<   let y = x + 1
    <<<   y * 2
    <<< }
    #helper(3)
    ```
)

#custom-example(```
  >>> #let ok(x) = {
  >>>   x + 1
  >>> }
  #ok(1)
  >>> #let kept(y) = {
  >>>   y + 1
  >>> }
  >>> #rect[
  Hello *world*
  >>> ]
  #let nums = (
    1,
    2,
  )
```)

```
#let top-level-untagged = {
  1 + 2
}
```

#note(```
#let non-doc-call = {
  3 + 4
}
```)

#example[
```
#let prose-embedded-untagged = {
  5 + 6
}
```
]
"####;

    let mut Config = Config_Settings:: default();
    Config.Language = Source_Language::Typst;
    Config.Canvas_Width = 120;

    let Formatted = lafs::languages::typst::Typst_Formatter::FormatAndVerifyAllGates(Input, & Config)
        .expect("Preview/source unlabeled raw & run fail-safe 4-gate check failed");

    assert!
    (
        Formatted.contains("#preview\n(\n    ```\n    #let f(x) = { x + 1 }\n    ```,\n)"),
        "Expected unlabeled raw inside #preview(...) to format in Markup mode aligned to fence:\n{}",
        Formatted
    );
    assert!
    (
        Formatted.contains("#docs.source\n(\n    body: ```\n    <<< #let helper(x) = { let y = x + 1; y * 2 }\n    #helper(3)\n    ```,\n)"),
        "Expected named unlabeled raw inside #docs.source(body: ...) and <<< run to format:\n{}",
        Formatted
    );
    assert!
    (
        Formatted.contains("    >>> #let ok(x) = { x + 1 }\n    #ok(1)\n    >>> #let kept(y) = {\n    >>>   y + 1\n    >>> }\n    >>> #rect[\n    Hello *world*\n    >>> ]\n    #let nums = (1, 2)\n"),
        "Expected valid >>> and visible runs to format aligned to fence while partial >>> run preserves verbatim:\n{}",
        Formatted
    );
    assert!
    (
        Formatted.contains("```\n#let top-level-untagged = {\n  1 + 2\n}\n```"),
        "Top-level unlabeled raw block must stay untouched:\n{}",
        Formatted
    );
    assert!
    (
        Formatted.contains("```\n#let non-doc-call = {\n  3 + 4\n}\n```,"),
        "Unlabeled raw block inside non-example/preview/source call must stay untouched:\n{}",
        Formatted
    );
    assert!
    (
        Formatted.contains("```\n#let prose-embedded-untagged = {\n  5 + 6\n}\n```"),
        "Unlabeled raw block inside ContentBlock prose of #example[...] must stay untouched:\n{}",
        Formatted
    );
}

#[test]
fn Test_Typst_CodeBlock_Monolith_Preserves_Semicolon_Before_Bracket_Or_Paren()
{
    let Input = r#"#{
  box(it.fill, width: 1fr)

  [ ]
}

#{
  box(it.fill, width: 1fr); []
}

#{
  foo(1)

  (a, b)
}
"#;

    let mut Config = Config_Settings:: default();
    Config.Language = Source_Language::Typst;
    Config.Canvas_Width = 120;

    let Formatted = lafs::languages::typst::Typst_Formatter::FormatAndVerifyAllGates(Input, & Config)
        .expect("CodeBlock monolith semicolon preservation 4-gate check failed");

    assert!
    (
        Formatted.contains("#{ box(it.fill, width: 1fr); [ ] }"),
        "Expected semicolon between box(...) and [ ] when collapsing CodeBlock to Monolith:\n{}",
        Formatted
    );
    assert!
    (
        Formatted.contains("#{ box(it.fill, width: 1fr); [] }"),
        "Expected explicit semicolon preserved between box(...) and [] in Monolith:\n{}",
        Formatted
    );
    assert!
    (
        Formatted.contains("#{ foo(1); (a, b) }"),
        "Expected semicolon between foo(1) and (a, b) when collapsing CodeBlock to Monolith:\n{}",
        Formatted
    );

    let mut NoEmptyConfig = Config.clone();
    NoEmptyConfig.Preserve_Empty_Lines = false;
    NoEmptyConfig.Max_Blank_Lines = 0;
    let ExpandedMultiline = "#{ \n  box(it.fill, width: 1fr)\n\n  [ ]\n  alpha\n  beta\n  gamma\n  delta\n}\n";
    let FormattedExpanded = lafs::languages::typst::Typst_Formatter::FormatAndVerifyAllGates(ExpandedMultiline, & NoEmptyConfig)
        .expect("Expanded CodeBlock semicolon guard with Preserve_Empty_Lines=false failed");
    assert!
    (
        FormattedExpanded.contains("    box(it.fill, width: 1fr);\n    [ ]"),
        "Expected semicolon inserted when collapsing Parbreak before [ ] in expanded CodeBlock:\n{}",
        FormattedExpanded
    );
}
