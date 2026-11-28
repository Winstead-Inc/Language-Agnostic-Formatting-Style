#![allow(non_snake_case, non_camel_case_types, non_upper_case_globals, dead_code)]

use std::io::Write;
use std::path::Path;
use std::process:: { Command, Stdio };

use Language_Agnostic_Formatting_Style as lafs;
use lafs::
{
    Config_Settings, FormatByName, FormatForLanguage, FormatForPath, FormatSource,
    FormatWithOptions, Format_Options, Kotlin_Style, Source_Formatter, Source_Language,
    SupportedLanguages,
};

fn AssertCrlfAndLfIdenticalAndIdempotent(Lang: Source_Language, LfInput: & str, ExtraConfig: impl Fn(& mut Config_Settings))
{
    let CrlfInput = LfInput.replace("\r\n", "\n").replace('\n', "\r\n");

    let mut Config = Config_Settings::default();
    Config.Language = Lang;
    ExtraConfig( & mut Config);

    let FromLf = Source_Formatter::Format(LfInput, & Config)
        .unwrap_or_else(| E | panic!("LF format failed for {:?}: {}", Lang, E));
    let FromCrlf = Source_Formatter::Format( & CrlfInput, & Config)
        .unwrap_or_else(| E | panic!("CRLF format failed for {:?}: {}", Lang, E));

    assert!( ! FromLf.contains('\r'), "{:?} LF formatted output contained stray CR: {:?}", Lang, FromLf);
    assert!( ! FromCrlf.contains('\r'), "{:?} CRLF formatted output contained stray CR: {:?}", Lang, FromCrlf);
    assert_eq!(FromCrlf, FromLf, "{:?} CRLF vs LF output diverged!", Lang);

    let Pass2 = Source_Formatter::Format( & FromCrlf, & Config)
        .unwrap_or_else(| E | panic!("Pass 2 failed for {:?}: {}", Lang, E));
    assert_eq!(Pass2, FromCrlf, "{:?} formatting is not idempotent!", Lang);
}

#[test]
fn Test_All_Languages_CRLF_Vs_LF_Byte_Identical_And_Idempotent()
{
    // 1. Rust (including line comments, block comments, multiline raw strings)
    AssertCrlfAndLfIdenticalAndIdempotent
    (
        Source_Language::Rust,
        "// header\n/* multi\n * block */\nfn Compute(X: i32) -> i32 {\n    let Raw = r#\"\n        line 1\n        line 2\n    \"#;\n    if X > 0 { X + 1 } else { 0 }\n}\n",
        | _ | {},
    );

    // 2. C & C++ (including multiline #define preprocessor macros)
    AssertCrlfAndLfIdenticalAndIdempotent
    (
        Source_Language::Cpp,
        "// C++ header\n#define WRAP(x) do { \\\n    Run(x); \\\n} while (0)\nint Main() {\n    return 0;\n}\n",
        | _ | {},
    );

    // 3. C# (including verbatim strings)
    AssertCrlfAndLfIdenticalAndIdempotent
    (
        Source_Language::CSharp,
        "// C# sample\nclass App {\n    void Run() {\n        var Path = @\"C:\\Work\\File\";\n    }\n}\n",
        | _ | {},
    );

    // 4. JavaScript / TypeScript / JSX / TSX
    AssertCrlfAndLfIdenticalAndIdempotent
    (
        Source_Language::Tsx,
        "// TSX component\nexport function Card<const T,>(props: { title: string }) {\n    return (\n        <div>\n            <span>{props.title}</span>\n        </div>\n    );\n}\n",
        | _ | {},
    );

    // 5. Kotlin (Allman & Official)
    AssertCrlfAndLfIdenticalAndIdempotent
    (
        Source_Language::Kotlin,
        "// Kotlin\nfun Greet(Name: String): String {\n    return \"Hi $Name\"\n}\n",
        | C | C.Kotlin_Style = Kotlin_Style::Allman,
    );
    AssertCrlfAndLfIdenticalAndIdempotent
    (
        Source_Language::KotlinOfficial,
        "// Kotlin Official\nfun Greet(Name: String): String {\n    return \"Hi $Name\"\n}\n",
        | C | C.Kotlin_Style = Kotlin_Style::Official,
    );

    // 6. Dart
    AssertCrlfAndLfIdenticalAndIdempotent
    (
        Source_Language::Dart,
        "// Dart\nvoid main() {\n  final items = [1, 2, 3];\n  print(items);\n}\n",
        | _ | {},
    );

    // 7. Go
    AssertCrlfAndLfIdenticalAndIdempotent
    (
        Source_Language::Go,
        "// Go\npackage main\nfunc main() {\n\tif true {\n\t\tprintln(\"ok\")\n\t}\n}\n",
        | _ | {},
    );

    // 8. PHP & HTML
    AssertCrlfAndLfIdenticalAndIdempotent
    (
        Source_Language::Html,
        "<!DOCTYPE html>\n<html>\n<head><style>.btn { color: #ff00aa; }</style></head>\n<body><script>function init() { return 1; }</script></body>\n</html>\n",
        | _ | {},
    );

    // 9. CSS
    AssertCrlfAndLfIdenticalAndIdempotent
    (
        Source_Language::Css,
        "/* CSS comment\n * line 2 */\n.card {\n  color: #7100ff;\n  padding: 8px;\n}\n",
        | _ | {},
    );

    // 10. Shell (including shebang, heredoc, and line continuation)
    AssertCrlfAndLfIdenticalAndIdempotent
    (
        Source_Language::Shell,
        "#!/bin/sh\n# Run script\nbuild_all() {\n    echo \"ok\" \\\n        \"done\"\n}\ncat <<EOF\nline one\nline two\nEOF\n",
        | _ | {},
    );

    // 11. Batch
    AssertCrlfAndLfIdenticalAndIdempotent
    (
        Source_Language::Batch,
        "@echo off\nrem comment\nif \"%1\"==\"\" (\n    echo empty\n) else (\n    echo ok\n)\n",
        | _ | {},
    );

    // 12. TOML & CargoLock
    AssertCrlfAndLfIdenticalAndIdempotent
    (
        Source_Language::Toml,
        "# Cargo manifest\n[package]\nname = \"demo\"\nfeatures = [\"a\", \"b\"]\n",
        | _ | {},
    );

    // 13. JSON (Generic)
    AssertCrlfAndLfIdenticalAndIdempotent
    (
        Source_Language::Generic,
        "{\n  \"name\": \"lafs\",\n  \"targets\": [\"windows\", \"macos\", \"linux\"]\n}\n",
        | _ | {},
    );

    // 14. Markdown (prose + fenced snippet + unwrap)
    AssertCrlfAndLfIdenticalAndIdempotent
    (
        Source_Language::Markdown,
        "# Title\n\nFirst line\nsecond line.\n\n```rust\nfn add(a: i32, b: i32) { return a + b; }\n```\n",
        | C | C.Unwrap_Markdown_Paragraphs = true,
    );

    // 15. Typst (markup, code, math, fenced raw)
    AssertCrlfAndLfIdenticalAndIdempotent
    (
        Source_Language::Typst,
        "= Heading\n\n#let Add(a, b) = {\n  a + b\n}\n\nInline $x + y$.\n\n```example\n#let F(x) = {\n  x + 1\n}\n```\n",
        | _ | {},
    );
}

#[test]
fn Test_Unix_Shebang_Autodetect_Never_Emits_CRLF()
{
    let CrlfScript = "#!/usr/bin/env bash\r\n# Script header\r\nrun_job() {\r\n    echo \"ok\"\r\n}\r\n";
    let Res = FormatSource(CrlfScript, & Config_Settings::default()).expect("Shebang formatting failed");
    assert_eq!(Res.Language, Source_Language::Shell);
    assert!(Res.Changed);
    assert!( ! Res.Formatted.contains('\r'), "Shebang script must NEVER contain CR bytes");
    assert!(Res.Formatted.starts_with("#!/usr/bin/env bash\n"));
}

#[test]
fn Test_Universal_Library_Embedding_API()
{
    let Langs = SupportedLanguages();
    assert!(Langs.contains( & Source_Language::Rust));
    assert!(Langs.contains( & Source_Language::Typst));
    assert!(Langs.contains( & Source_Language::Shell));

    let DefaultCfg = Config_Settings::default();

    // 1. FormatByName across aliases
    let TypRes = FormatByName("#let F(x) = {\n  x + 1\n}\n", "typst", & DefaultCfg).expect("typst alias failed");
    assert_eq!(TypRes.Language, Source_Language::Typst);
    assert_eq!(TypRes.Formatted, "#let F(x) = { x + 1 }\n");

    let CppRes = FormatByName("int Add(int a, int b) { return a + b; }\n", "c++", & DefaultCfg).expect("c++ alias failed");
    assert_eq!(CppRes.Language, Source_Language::Cpp);

    assert!(FormatByName("x", "unknown-nonexistent-lang", & DefaultCfg).is_err());

    // 2. FormatForPath across Windows & POSIX paths + case-insensitive extensions
    let PosixTyp = FormatForPath("#let X = (1,\n2,\n)\n", Path::new ("/Users/alice/docs/main.TYP"), & DefaultCfg).expect("POSIX typst path failed");
    assert_eq!(PosixTyp.Language, Source_Language::Typst);

    let LinuxSh = FormatForPath("#!/bin/zsh\r\necho hi\r\n", Path::new ("/home/bob/bin/deploy.sh"), & DefaultCfg).expect("Linux shell path failed");
    assert_eq!(LinuxSh.Language, Source_Language::Shell);
    assert!( ! LinuxSh.Formatted.contains('\r'));

    let WinTsx = FormatForPath("export const X = () => { return 1; };\n", Path::new ("C:\\Users\\Alice\\App.TSX"), & DefaultCfg).expect("Windows tsx path failed");
    assert_eq!(WinTsx.Language, Source_Language::Tsx);

    // 3. Header (.h) C++ detection via FormatForPath
    let CppHeader = FormatForPath("namespace demo {\nint Foo() { return 1; }\n}\n", Path::new ("include/demo.h"), & DefaultCfg).expect("C++ header detection failed");
    assert_eq!(CppHeader.Language, Source_Language::Cpp);

    // 4. FormatWithOptions builder + strict Typst failure propagation
    let StrictOpts = Format_Options::default()
        .WithFilePath("/Users/alice/broken.typ")
        .WithStrict(true);
    assert!(FormatWithOptions("#let broken( = {\n", & StrictOpts).is_err());

    let NonStrictOpts = Format_Options::default()
        .WithFilePath("/Users/alice/broken.typ")
        .WithStrict(false);
    let SafeRes = FormatWithOptions("#let broken( = {\n", & NonStrictOpts).expect("Fail-safe mode must return untouched");
    assert_eq!(SafeRes.Formatted, "#let broken( = {\n");
    assert!( ! SafeRes.Changed);

    // 5. FormatForLanguage
    let RsRes = FormatForLanguage("fn Main() { let A = 1; }\n", Source_Language::Rust, & DefaultCfg).expect("FormatForLanguage failed");
    assert_eq!(RsRes.Language, Source_Language::Rust);
}

#[test]
fn Test_CLI_Stdin_CRLF_Normalization_And_NO_COLOR()
{
    let BinPath = env!("CARGO_BIN_EXE_Language-Agnostic-Formatting-Style");
    let mut Child = Command::new (BinPath)
        .args(["--stdin-filepath", "/home/dev/script.sh", "-"])
        .env("NO_COLOR", "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("Failed to spawn LAFS binary");

    {
        let mut Stdin = Child.stdin.take().unwrap();
        Stdin.write_all(b"#!/bin/bash\r\nrun_it() {\r\n  echo \"hi\"\r\n}\r\n").unwrap();
    }

    let Output = Child.wait_with_output().expect("Failed to wait for LAFS binary");
    assert!(Output.status.success(), "CLI stdin failed: {}", String::from_utf8_lossy( & Output.stderr));

    let StdoutStr = String::from_utf8(Output.stdout).expect("Non-UTF8 stdout");
    assert!( ! StdoutStr.contains('\r'), "Piped stdout must never emit CR bytes");
    assert!( ! StdoutStr.contains('\x1b'), "NO_COLOR=1 must never emit ANSI escapes");
    assert!(StdoutStr.starts_with("#!/bin/bash\n"));
}

#[cfg(unix)]
#[test]
fn Test_CLI_InPlace_Preserves_Unix_Executable_Permissions()
{
    use std::os::unix::fs::PermissionsExt;

    let TempDir = std::env::temp_dir().join(format!("lafs_unix_exec_{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir_all( & TempDir).unwrap();
    let ScriptPath = TempDir.join("deploy.sh");
    std::fs::write( & ScriptPath, "#!/bin/sh\r\nrun_deploy() {\r\n    echo \"ok\"\r\n}\r\n").unwrap();
    std::fs::set_permissions( & ScriptPath, std::fs::Permissions::from_mode(0o755)).unwrap();

    let BinPath = env!("CARGO_BIN_EXE_Language-Agnostic-Formatting-Style");
    let Output = Command::new (BinPath)
        .current_dir( & TempDir)
        .args(["-f", "deploy.sh", "-y"])
        .output()
        .expect("Failed to execute LAFS CLI");
    assert!(Output.status.success(), "CLI failed: {}", String::from_utf8_lossy( & Output.stderr));

    let Mode = std::fs::metadata( & ScriptPath).unwrap().permissions().mode() & 0o777;
    assert_eq!(Mode, 0o755, "CLI in-place formatting must preserve executable bit 0o755");
    let Content = std::fs::read_to_string( & ScriptPath).unwrap();
    assert!( ! Content.contains('\r'), "Formatted shell script must use LF only");

    let _ = std::fs::remove_dir_all( & TempDir);
}
