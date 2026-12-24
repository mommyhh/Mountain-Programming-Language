use rhai::{grain::{Compiler, Program, Vm}, module_resolvers::FileModuleResolver, Dynamic, Engine, EvalAltResult, Scope};
use std::{env, fs, io, path::{Path, PathBuf}, process};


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
        if c == '#' || (c == '/' && i + 1 < chars.len() && chars[i + 1] == '/') {
            out.push('/'); out.push('/');
            if c == '/' { i += 2; } else { i += 1; }
            comment = true; continue;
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



fn json_to_dynamic(value: serde_json::Value) -> Dynamic {
    match value {
        serde_json::Value::Null => Dynamic::UNIT,
        serde_json::Value::Bool(v) => Dynamic::from(v),
        serde_json::Value::Number(v) => {
            if let Some(n) = v.as_i64() { Dynamic::from(n) }
            else { Dynamic::from(v.as_f64().unwrap_or(0.0)) }
        }
        serde_json::Value::String(v) => Dynamic::from(v),
        serde_json::Value::Array(values) => Dynamic::from_array(values.into_iter().map(json_to_dynamic).collect()),
        serde_json::Value::Object(values) => {
            let mut map = rhai::Map::new();
            for (key, value) in values { map.insert(key.into(), json_to_dynamic(value)); }
            Dynamic::from_map(map)
        }
    }
}

fn dynamic_to_json(value: Dynamic) -> Result<serde_json::Value, String> {
    if value.is_unit() { return Ok(serde_json::Value::Null); }
    if let Some(v) = value.clone().try_cast::<bool>() { return Ok(v.into()); }
    if let Some(v) = value.clone().try_cast::<i64>() { return Ok(v.into()); }
    if let Some(v) = value.clone().try_cast::<f64>() {
        return serde_json::Number::from_f64(v).map(serde_json::Value::Number)
            .ok_or_else(|| "JSON cannot represent NaN or infinity".to_string());
    }
    if let Some(v) = value.clone().try_cast::<String>() { return Ok(v.into()); }
    if let Some(values) = value.clone().try_cast::<rhai::Array>() {
        return values.into_iter().map(dynamic_to_json).collect::<Result<Vec<_>, _>>()
            .map(serde_json::Value::Array);
    }
    if let Some(values) = value.try_cast::<rhai::Map>() {
        let mut object = serde_json::Map::new();
        for (key, value) in values { object.insert(key.to_string(), dynamic_to_json(value)?); }
        return Ok(serde_json::Value::Object(object));
    }
    Err("value cannot be converted to JSON".to_string())
}

fn register_standard_library(engine: &mut Engine) {
    engine.register_fn("len", |v: Dynamic| -> Result<i64, Box<EvalAltResult>> {
        if let Some(x) = v.clone().try_cast::<String>() { Ok(x.chars().count() as i64) }
        else if let Some(x) = v.clone().try_cast::<rhai::Array>() { Ok(x.len() as i64) }
        else if let Some(x) = v.try_cast::<rhai::Map>() { Ok(x.len() as i64) }
        else { Err("len expects a string, list, or dictionary".into()) }
    });
    engine.register_fn("type", |v: Dynamic| -> String {
        if v.is_unit() { "null" } else if v.is_bool() { "bool" }
        else if v.is_int() { "int" } else if v.is_float() { "float" }
        else if v.is_string() { "string" } else if v.is_array() { "list" }
        else if v.is_map() { "dictionary" } else { v.type_name() }.to_string()
    });
    engine.register_fn("str", |v: Dynamic| v.to_string());
    engine.register_fn("int", |v: Dynamic| -> Result<i64, Box<EvalAltResult>> {
        if let Some(x) = v.clone().try_cast::<i64>() { Ok(x) }
        else if let Some(x) = v.clone().try_cast::<f64>() { Ok(x as i64) }
        else if let Some(x) = v.try_cast::<String>() { x.parse().map_err(|_| format!("cannot convert '{x}' to int").into()) }
        else { Err("int expects a number or numeric string".into()) }
    });
    engine.register_fn("float", |v: Dynamic| -> Result<f64, Box<EvalAltResult>> {
        if let Some(x) = v.clone().try_cast::<f64>() { Ok(x) }
        else if let Some(x) = v.clone().try_cast::<i64>() { Ok(x as f64) }
        else if let Some(x) = v.try_cast::<String>() { x.parse().map_err(|_| format!("cannot convert '{x}' to float").into()) }
        else { Err("float expects a number or numeric string".into()) }
    });
    engine.register_fn("bool", |v: Dynamic| -> bool {
        if v.is_unit() { false }
        else if let Some(x) = v.clone().try_cast::<bool>() { x }
        else if let Some(x) = v.clone().try_cast::<i64>() { x != 0 }
        else if let Some(x) = v.clone().try_cast::<f64>() { x != 0.0 }
        else if let Some(x) = v.clone().try_cast::<String>() { !x.is_empty() }
        else if let Some(x) = v.clone().try_cast::<rhai::Array>() { !x.is_empty() }
        else if let Some(x) = v.try_cast::<rhai::Map>() { !x.is_empty() } else { true }
    });
    engine.register_fn("range", |end: i64| -> Result<rhai::Array, Box<EvalAltResult>> {
        if !(0..=100_000).contains(&end) { return Err("range supports 0..=100000".into()); }
        Ok((0..end).map(Dynamic::from).collect())
    });
    engine.register_fn("range", |start: i64, end: i64| -> Result<rhai::Array, Box<EvalAltResult>> {
        if end.saturating_sub(start).unsigned_abs() > 100_000 { return Err("range may contain at most 100000 items".into()); }
        let values: Vec<i64> = if start <= end { (start..end).collect() } else { (end+1..=start).rev().collect() };
        Ok(values.into_iter().map(Dynamic::from).collect())
    });
    engine.register_fn("enumerate", |values: rhai::Array| -> rhai::Array {
        values.into_iter().enumerate().map(|(i, v)| Dynamic::from_array(vec![Dynamic::from(i as i64), v])).collect()
    });
    engine.register_fn("sum", |values: rhai::Array| -> Result<f64, Box<EvalAltResult>> {
        values.into_iter().try_fold(0.0, |total, v| {
            if let Some(x) = v.clone().try_cast::<i64>() { Ok(total + x as f64) }
            else if let Some(x) = v.try_cast::<f64>() { Ok(total + x) }
            else { Err("sum expects a list of numbers".into()) }
        })
    });
    engine.register_fn("abs", |v: i64| -> Result<i64, Box<EvalAltResult>> { v.checked_abs().ok_or_else(|| "abs overflow".into()) });
    engine.register_fn("abs", |v: f64| v.abs());
    engine.register_fn("round", |v: f64| v.round() as i64);
    engine.register_fn("json_parse", |source: &str| -> Result<Dynamic, Box<EvalAltResult>> {
        let parsed: serde_json::Value = serde_json::from_str(source)
            .map_err(|e| format!("json_parse: {e}"))?;
        Ok(json_to_dynamic(parsed))
    });
    engine.register_fn("json_stringify", |value: Dynamic| -> Result<String, Box<EvalAltResult>> {
        let json = dynamic_to_json(value).map_err(|e| -> Box<EvalAltResult> { e.into() })?;
        serde_json::to_string(&json).map_err(|e| e.to_string().into())
    });
    engine.register_fn("json_pretty", |value: Dynamic| -> Result<String, Box<EvalAltResult>> {
        let json = dynamic_to_json(value).map_err(|e| -> Box<EvalAltResult> { e.into() })?;
        serde_json::to_string_pretty(&json).map_err(|e| e.to_string().into())
    });
    engine.register_fn("assert_type", |value: Dynamic, expected: &str| -> Result<Dynamic, Box<EvalAltResult>> {
        let actual = if value.is_unit() { "null" } else if value.is_bool() { "bool" }
            else if value.is_int() { "int" } else if value.is_float() { "float" }
            else if value.is_string() { "string" } else if value.is_array() { "list" }
            else if value.is_map() { "dictionary" } else { value.type_name() };
        if actual == expected { Ok(value) }
        else { Err(format!("type error: expected {expected}, got {actual}").into()) }
    });

}

fn make_engine(base: &Path) -> Engine {
    let mut engine = Engine::new();
    engine.set_max_operations(2_000_000);
    engine.set_max_call_levels(128);
    engine.set_max_expr_depths(128, 64);

    // Imports resolve relative to the entry file and then the current directory.
    let resolver = FileModuleResolver::new_with_path_and_extension(base, "mtn");
    engine.set_module_resolver(resolver);

    register_standard_library(&mut engine);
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
        io::stdin().read_line(&mut value).map_err(|e| -> Box<EvalAltResult> { format!("input: {e}").into() })?;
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


fn run_repl() -> Result<(), String> {
    use std::io::Write;
    let engine = make_engine(Path::new("."));
    let mut scope = Scope::new();
    println!("Mountain 0.2.0 interactive shell (:help, :quit)");
    let stdin = io::stdin();
    loop {
        print!("mtn> ");
        io::stdout().flush().map_err(|e| e.to_string())?;
        let mut line = String::new();
        if stdin.read_line(&mut line).map_err(|e| e.to_string())? == 0 { break; }
        let line = line.trim();
        if line.is_empty() { continue; }
        if line == ":quit" || line == ":exit" { break; }
        if line == ":help" { println!("Enter Mountain code. Commands: :help, :quit"); continue; }
        match engine.eval_with_scope::<Dynamic>(&mut scope, line) {
            Ok(value) if !value.is_unit() => println!("{value}"),
            Ok(_) => {},
            Err(error) => eprintln!("error: {error}"),
        }
    }
    Ok(())
}

fn init_project() -> Result<(), String> {
    fs::create_dir_all("src").map_err(|e| e.to_string())?;
    if !Path::new("mountain.toml").exists() {
        fs::write("mountain.toml", "[package]\nname = \"my-mountain-project\"\nversion = \"0.1.0\"\nmain = \"src/main.mtn\"\n").map_err(|e| e.to_string())?;
    }
    if !Path::new("src/main.mtn").exists() {
        fs::write("src/main.mtn", "print(\"Hello from Mountain!\");\n").map_err(|e| e.to_string())?;
    }
    println!("Created Mountain project files.");
    Ok(())
}

fn usage() {
    println!("Mountain 0.2.0 — Rust-powered programming language\n\nUSAGE:\n  mountain run <file.mtn>       Run a Mountain source file\n  mountain check <file.mtn>     Check syntax without running it\n  mountain compile <file.mtn>   Compile to native .mtbc bytecode\n  mountain exec <file.mtbc>     Run a packaged program\n  mountain repl                 Start the interactive REPL\n  mountain init                 Create a starter project\n  mountain help                 Show this help\n\nMountain uses Rhai's expression syntax. See README.md for examples.");
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let result: Result<(), String> = (|| {
        if args.len() < 2 { usage(); return Ok(()); }
        match args[1].as_str() {
            "help" | "--help" | "-h" => { usage(); Ok(()) }
            "repl" => run_repl(),
            "init" => init_project(),
            "run" | "check" | "compile" if args.len() == 3 => {
                let input = PathBuf::from(&args[2]);
                let source = fs::read_to_string(&input)
                    .map_err(|e| format!("{}: {e}", input.display()))?;
                let base = source_base(&input);
                let engine = make_engine(&base);
                let source = normalize_source(&source);
                let ast = engine.compile(&source)
                    .map_err(|e| format!("{}: {e}", input.display()))?;
                if args[1] == "check" {
                    println!("Syntax OK: {}", input.display());
                    return Ok(());
                }
                if args[1] == "compile" {
                    let output = input.with_extension("mtbc");
                    let program = Compiler::new().compile(&ast);
                    if program.residual_count() != 0 {
                        return Err(format!("{}: this program contains features that cannot be lowered to Mountain bytecode", input.display()));
                    }
                    let bytes = program.write().map_err(|e| format!("bytecode serialization failed: {e}"))?;
                    fs::write(&output, bytes)
                        .map_err(|e| format!("{}: {e}", output.display()))?;
                    println!("Compiled {} -> {}", input.display(), output.display());
                    return Ok(());
                }
                run_source(&source, &input.display().to_string(), &base)
            }
            "exec" if args.len() == 3 => {
                let input = PathBuf::from(&args[2]);
                let bytes = fs::read(&input)
                    .map_err(|e| format!("{}: {e}", input.display()))?;
                let program = Program::read(&bytes)
                    .map_err(|e| format!("{}: invalid or incompatible Mountain bytecode: {e}", input.display()))?;
                let engine = make_engine(&source_base(&input));
                let mut vm = Vm::new(&engine);
                vm.eval(&program)
                    .map(|_| ())
                    .map_err(|e| format!("{}: {e}", input.display()))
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
        let value = e.eval::<i64>("fn double(x) { x * 2 }; double(21)").unwrap();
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

    #[test]
    fn elif_keyword_is_normalized() {
        let e = engine();
        let source = normalize_source("let x = 2; if x == 1 { 10 } elif x == 2 { 20 } else { 30 }");
        assert_eq!(e.eval::<i64>(&source).unwrap(), 20);
    }

    #[test]
    fn standard_library_helpers_work() {
        let e = engine();
        assert_eq!(e.eval::<i64>("len(\"hello\")").unwrap(), 5);
        assert_eq!(e.eval::<i64>("len([1, 2, 3])").unwrap(), 3);
        assert_eq!(e.eval::<i64>("int(\"42\")").unwrap(), 42);
        assert_eq!(e.eval::<String>("type(true)").unwrap(), "bool");
        assert_eq!(e.eval::<f64>("sum([1, 2, 3, 4])").unwrap(), 10.0);
        assert_eq!(e.eval::<i64>("round(3.6)").unwrap(), 4);
        assert_eq!(e.eval::<i64>("len(range(5))").unwrap(), 5);
    }

    #[test]
    
    #[test]
    fn json_standard_library_round_trips_nested_values() {
        let e = engine();
        let parsed = e.eval::<String>(r#"json_stringify(json_parse("{\\"name\\":\\"Mountain\\",\\"items\\":[1,true,null]}"))"#).unwrap();
        assert_eq!(parsed, r#"{"name":"Mountain","items":[1,true,null]}"#);
        assert_eq!(e.eval::<i64>(r#"json_parse("{\\"count\\":7}").count"#).unwrap(), 7);
    }

    #[test]
    fn runtime_type_assertion_reports_mismatches() {
        let e = engine();
        assert_eq!(e.eval::<i64>(r#"assert_type(12, "int")"#).unwrap(), 12);
        assert!(e.eval::<i64>(r#"assert_type("twelve", "int")"#).is_err());
    }

fn grain_bytecode_round_trip_works() {
        let e = engine();
        let ast = e.compile("fn answer() { 42 }; answer()").unwrap();
        let program = Compiler::new().compile(&ast);
        assert_eq!(program.residual_count(), 0);
        let bytes = program.write().unwrap();
        let loaded = Program::read(&bytes).unwrap();
        let mut vm = Vm::new(&e);
        let value = vm.eval(&loaded).unwrap();
        assert_eq!(value.as_int().unwrap(), 42);
    }

    #[test]
    fn local_module_imports_work() {
        let dir = std::env::temp_dir().join(format!("mountain-module-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("utils.mtn"), "fn square(x) { x * x }").unwrap();
        let e = make_engine(&dir);
        let value = e.eval::<i64>("import \"utils\" as utils; utils::square(7)").unwrap();
        assert_eq!(value, 49);
        let _ = std::fs::remove_dir_all(dir);
    }
}
