use rhai::{module_resolvers::FileModuleResolver, Dynamic, Engine, EvalAltResult};
use std::{env, fs, io, path::{Path, PathBuf}, process};

const PACKAGE_HEADER: &str = "MOUNTAIN_PROGRAM_2";

/// Translate Mountain's friendlier branch and boolean keywords without
/// changing string literals or line comments.
fn normalize_source(source: &str) -> String {
    let chars: Vec<char> = source.chars().collect();
    let mut out = String::with_capacity(source.len());
    let mut i = 0;
    let mut quote: Option<char> = None;
    let mut escaped = false;
    let mut comment = false;
    while i < chars.len() {
        let c = chars[i];
        if comment {
            out.push(c);
            if c == '\n' { comment = false; }
            i += 1;
            continue;
        }
        if let Some(q) = quote {
            out.push(c);
            if escaped { escaped = false; }
            else if c == char::from(92) { escaped = true; }
            else if c == q { quote = None; }
            i += 1;
            continue;
        }
        if c == '/' && i + 1 < chars.len() && chars[i + 1] == '/' {
            out.push('/'); out.push('/');
            i += 2; comment = true; continue;
        }
        if c == '"' || c == char::from(39) { quote = Some(c); out.push(c); i += 1; continue; }
        if c.is_ascii_alphabetic() || c == '_' {
            let start = i;
            while i < chars.len() && (chars[i].is_ascii_alphanumeric() || chars[i] == '_') { i += 1; }
            let word: String = chars[start..i].iter().collect();
            match word.as_str() {
                "elif" => out.push_str("else if"),
                "and" => out.push_str("&&"),
                "or" => out.push_str("||"),
                "not" => out.push('!'),
                _ => out.push_str(&word),
            }
            continue;
        }
        out.push(c);
        i += 1;
    }
    out
}

fn make_engine(base: &Path) -> Engine {
    let mut engine = Engine::new();
    engine.set_max_operations(2_000_000);
    engine.set_max_call_levels(128);
    engine.set_max_expr_depths(128, 64);

    // Imports resolve relative to the entry file and then the current directory.
    let resolver = FileModuleResolver::new_with_path_and_extension(base, "mtn");
    engine.set_module_resolver(resolver);

    engine.register_fn("read_text", |path: &str| -> Result<String, Box<EvalAltResult>> {
        fs::read_to_string(path).map_err(|e| format!("read_text('{path}'): {e}").into())
    });
    engine.register_fn("write_text", |path: &str, contents: &str| -> Result<(), Box<EvalAltResult>> {
        fs::write(path, contents).map_err(|e| format!("write_text('{path}'): {e}").into())
    });
    engine.register_fn("file_exists", |path: &str| Path::new(path).is_file());
    engine.register_fn("directory_exists", |path: &str| Path::new(path).is_dir());
    engine.register_fn("read_line", || -> Result<String, Box<EvalAltResult>> {
        let mut value = String::new();
        io::stdin().read_line(&mut value).map_err(|e| format!("input: {e}").into())?;
        while matches!(value.chars().last(), Some('\n' | '\r')) { value.pop(); }
        Ok(value)
    });
    engine.register_fn("to_number", |value: Dynamic| -> Result<f64, Box<EvalAltResult>> {
        if let Some(n) = value.clone().try_cast::<i64>() { return Ok(n as f64); }
        if let Some(n) = value.clone().try_cast::<f64>() { return Ok(n); }
        if let Some(s) = value.try_cast::<String>() {
            return s.parse::<f64>().map_err(|_| format!("cannot convert '{s}' to a number").into());
        }
        Err("value cannot be converted to a number".into())
    });
    engine.register_fn("to_text", |value: Dynamic| value.to_string());
    engine.register_fn("mountain_version", || "0.2.0".to_string());
    engine
}

fn encode_source(source: &str) -> String {
    let hex: String = source.as_bytes().iter().map(|b| format!("{b:02x}")).collect();
    format!("{PACKAGE_HEADER}\n{hex}\n")
}

fn decode_source(package: &str) -> Result<String, String> {
    let mut lines = package.lines();
    if lines.next() != Some(PACKAGE_HEADER) {
        return Err("not a Mountain 0.2 program package".into());
    }
    let hex = lines.next().ok_or("program package has no source payload")?;
    if hex.len() % 2 != 0 { return Err("invalid program package payload".into()); }
    let mut bytes = Vec::with_capacity(hex.len() / 2);
    for i in (0..hex.len()).step_by(2) {
        bytes.push(u8::from_str_radix(&hex[i..i + 2], 16).map_err(|_| "invalid program package payload")?);
    }
    String::from_utf8(bytes).map_err(|_| "program package is not valid UTF-8".into())
}

fn source_base(path: &Path) -> PathBuf {
    path.parent().filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new(".")).to_path_buf()
}

fn run_source(source: &str, filename: &str, base: &Path) -> Result<(), String> {
    let engine = make_engine(base);
    let mut scope = Scope::new();
    engine.run_with_scope(&mut scope, source)
        .map_err(|e| format!("{filename}: {e}"))
}

fn usage() {
    println!("Mountain 0.2.0 — Rust-powered programming language\n\nUSAGE:\n  mountain run <file.mtn>       Run a Mountain source file\n  mountain check <file.mtn>     Check syntax without running it\n  mountain compile <file.mtn>   Package a validated program as .mtbc\n  mountain exec <file.mtbc>     Run a packaged program\n  mountain help                 Show this help\n\nMountain uses Rhai's expression syntax. See README.md for examples.");
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let result: Result<(), String> = (|| {
        if args.len() < 2 { usage(); return Ok(()); }
        match args[1].as_str() {
            "help" | "--help" | "-h" => { usage(); Ok(()) }
            "run" | "check" | "compile" if args.len() == 3 => {
                let input = PathBuf::from(&args[2]);
                let source = fs::read_to_string(&input)
                    .map_err(|e| format!("{}: {e}", input.display()))?;
                let base = source_base(&input);
                let engine = make_engine(&base);
                let source = normalize_source(&source);
                engine.compile(&source)
                    .map_err(|e| format!("{}: {e}", input.display()))?;
                if args[1] == "check" {
                    println!("Syntax OK: {}", input.display());
                    return Ok(());
                }
                if args[1] == "compile" {
                    let output = input.with_extension("mtbc");
                    fs::write(&output, encode_source(&source))
                        .map_err(|e| format!("{}: {e}", output.display()))?;
                    println!("Packaged {} -> {}", input.display(), output.display());
                    println!("Note: .mtbc is currently a validated source package, not native machine bytecode.");
                    return Ok(());
                }
                run_source(&source, &input.display().to_string(), &base)
            }
            "exec" if args.len() == 3 => {
                let input = PathBuf::from(&args[2]);
                let package = fs::read_to_string(&input)
                    .map_err(|e| format!("{}: {e}", input.display()))?;
                let source = decode_source(&package)?;
                run_source(&normalize_source(&source), &input.display().to_string(), &source_base(&input))
            }
            _ => { usage(); Err("invalid command or arguments".into()) }
        }
    })();
    if let Err(error) = result {
        eprintln!("Mountain error: {error}");
        process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn engine() -> Engine {
        make_engine(Path::new("."))
    }

    #[test]
    fn booleans_comparisons_and_logic_work() {
        let e = engine();
        assert!(e.eval::<bool>(&normalize_source("true and (4 > 2) and not (3 == 9)")).unwrap());
        assert!(!e.eval::<bool>(&normalize_source("false or (2 > 5)")).unwrap());
    }

    #[test]
    fn functions_and_return_values_work() {
        let e = engine();
        let value = e.eval::<i64>("fn double(x) { x * 2 } double(21)").unwrap();
        assert_eq!(value, 42);
    }

    #[test]
    fn loops_and_arrays_work() {
        let e = engine();
        let value = e.eval::<i64>("let total = 0; for x in [1, 2, 3, 4] { total += x; } total").unwrap();
        assert_eq!(value, 10);
    }

    #[test]
    fn maps_and_indexing_work() {
        let e = engine();
        let value = e.eval::<String>(r#"let person = #{name: "Mountain"}; person.name"#).unwrap();
        assert_eq!(value, "Mountain");
    }

    #[test]
    fn while_and_break_work() {
        let e = engine();
        let value = e.eval::<i64>("let n = 0; while n < 10 { n += 1; if n == 4 { break; } } n").unwrap();
        assert_eq!(value, 4);
    }
}
