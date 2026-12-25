mod native;
mod bytecode;
mod bot;
mod web;
mod adapters;
mod network;
mod database;

use rhai::{grain::{Compiler, Program, Vm}, module_resolvers::FileModuleResolver, Dynamic, Engine, EvalAltResult, Scope};
use std::{env, fs, io, path::{Path, PathBuf}, process};

#[derive(Clone, Debug)]
struct MountainTuple(Vec<Dynamic>);

fn split_top_level(source: &str, delimiter: char) -> Vec<&str> {
    let mut parts = Vec::new();
    let (mut start, mut parens, mut brackets, mut braces) = (0usize, 0i32, 0i32, 0i32);
    let (mut quote, mut escaped) = (None, false);
    for (i, ch) in source.char_indices() {
        if let Some(q) = quote {
            if escaped { escaped = false; }
            else if ch == '\\' { escaped = true; }
            else if ch == q { quote = None; }
            continue;
        }
        if ch == '"' || ch == '\'' { quote = Some(ch); continue; }
        match ch { '(' => parens += 1, ')' => parens -= 1, '[' => brackets += 1, ']' => brackets -= 1, '{' => braces += 1, '}' => braces -= 1, _ => {} }
        if ch == delimiter && parens == 0 && brackets == 0 && braces == 0 {
            parts.push(&source[start..i]);
            start = i + ch.len_utf8();
        }
    }
    if start < source.len() { parts.push(&source[start..]); }
    parts
}

fn find_matching_paren(source: &str, open: usize) -> Option<usize> {
    let bytes = source.as_bytes();
    let (mut depth, mut quote, mut escaped) = (0usize, None, false);
    for i in open..bytes.len() {
        let b = bytes[i];
        if let Some(q) = quote {
            if escaped { escaped = false; }
            else if b == b'\\' { escaped = true; }
            else if b == q { quote = None; }
        } else if b == b'"' || b == b'\'' { quote = Some(b); }
        else if b == b'(' { depth += 1; }
        else if b == b')' { depth -= 1; if depth == 0 { return Some(i); } }
    }
    None
}

fn expand_default_parameters(source: &str) -> Result<String, String> {
    let mut output = String::with_capacity(source.len() + 128);
    let mut cursor = 0usize;
    while let Some(relative) = source[cursor..].find("fn ") {
        let start = cursor + relative;
        let name_start = start + 3;
        let mut open = name_start;
        while open < source.len() {
            let ch = source[open..].chars().next().unwrap();
            if ch.is_ascii_alphanumeric() || ch == '_' { open += ch.len_utf8(); } else { break; }
        }
        while open < source.len() && source.as_bytes()[open].is_ascii_whitespace() { open += 1; }
        if open >= source.len() || source.as_bytes()[open] != b'(' { cursor = name_start; continue; }
        let close = match find_matching_paren(source, open) { Some(v) => v, None => { cursor = name_start; continue; } };
        let params = split_top_level(&source[open + 1..close], ',');
        let params: Vec<&str> = params.into_iter().map(str::trim).filter(|p| !p.is_empty()).collect();
        let mut names = Vec::new();
        let mut defaults = Vec::new();
        let mut saw_default = false;
        for param in &params {
            let pieces = split_top_level(param, '=');
            if pieces.len() > 1 {
                saw_default = true;
                names.push(pieces[0].trim().to_string());
                defaults.push(pieces[1..].join("=").trim().to_string());
            } else {
                if saw_default { return Err("parameters with defaults must be trailing parameters".into()); }
                names.push(param.to_string());
                defaults.push(String::new());
            }
        }
        output.push_str(&source[cursor..start]);
        if saw_default {
            let required = defaults.iter().filter(|d| d.is_empty()).count();
            let name = source[name_start..open].trim();
            for supplied in required..params.len() {
                let signature = names.iter().take(supplied).cloned().collect::<Vec<_>>().join(", ");
                let mut args = names.iter().take(supplied).cloned().collect::<Vec<_>>();
                args.extend(defaults.iter().skip(supplied).cloned());
                output.push_str(&format!("fn {name}({signature}) {{ {name}({}) }}\n", args.join(", ")));
            }
        }
        let function_name = source[name_start..open].trim();
        output.push_str(&format!("fn {function_name}({})", names.join(", ")));
        cursor = close + 1;
    }
    output.push_str(&source[cursor..]);
    Ok(output)
}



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
        if c == '#' && i + 1 < chars.len() && chars[i + 1] == '{' {
            out.push('#'); out.push('{'); i += 2; continue;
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

    engine.register_type_with_name::<MountainTuple>("Tuple");
    engine.register_fn("tuple", |values: rhai::Array| MountainTuple(values));
    engine.register_fn("tuple_len", |value: &mut MountainTuple| value.0.len() as i64);
    engine.register_fn("tuple_get", |value: &mut MountainTuple, index: i64| -> Result<Dynamic, Box<EvalAltResult>> {
        if index < 0 { return Err("tuple index cannot be negative".into()); }
        value.0.get(index as usize).cloned().ok_or_else(|| "tuple index out of range".into())
    });
    engine.register_fn("tuple_to_list", |value: &mut MountainTuple| value.0.clone());

    engine.register_fn("len", |v: Dynamic| -> Result<i64, Box<EvalAltResult>> {
        if let Some(x) = v.clone().try_cast::<String>() { Ok(x.chars().count() as i64) }
        else if let Some(x) = v.clone().try_cast::<rhai::Array>() { Ok(x.len() as i64) }
        else if let Some(x) = v.clone().try_cast::<MountainTuple>() { Ok(x.0.len() as i64) }
        else if let Some(x) = v.try_cast::<rhai::Map>() { Ok(x.len() as i64) }
        else { Err("len expects a string, list, or dictionary".into()) }
    });
    engine.register_fn("type", |v: Dynamic| -> String {
        if v.is_unit() { "null" } else if v.is_bool() { "bool" }
        else if v.is_int() { "int" } else if v.is_float() { "float" }
        else if v.is_string() { "string" } else if v.is_array() { "list" }
        else if v.is_map() { "dictionary" } else if v.clone().try_cast::<MountainTuple>().is_some() { "tuple" } else { v.type_name() }.to_string()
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
            else if value.is_map() { "dictionary" } else if value.clone().try_cast::<MountainTuple>().is_some() { "tuple" } else { value.type_name() };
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
    // This path is the Rhai compatibility runtime. Native execution is tried
    // against the unexpanded source before compatibility transforms are applied.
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
        let typed = strip_type_annotations(line).unwrap_or_else(|error| { eprintln!("error: {error}"); line.to_string() });
        let expanded = expand_default_parameters(&typed).unwrap_or_else(|error| { eprintln!("error: {error}"); line.to_string() });
        match engine.eval_with_scope::<Dynamic>(&mut scope, &expanded) {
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




fn literal_type(expression: &str) -> Option<&'static str> {
    let value = expression.trim().trim_end_matches(';').trim();
    if value.starts_with('"') || value.starts_with('\'') { Some("string") }
    else if value == "true" || value == "false" { Some("bool") }
    else if value == "null" { Some("null") }
    else if value.starts_with("tuple(") { Some("tuple") }
    else if value.starts_with('[') { Some("list") }
    else if value.starts_with("#{") { Some("dictionary") }
    else if value.parse::<i64>().is_ok() { Some("int") }
    else if value.parse::<f64>().is_ok() { Some("float") }
    else { None }
}

/// Validate literal initializers and erase variable annotations before handing
/// the remaining syntax to the embedded runtime.
fn strip_type_annotations(source: &str) -> Result<String, String> {
    let mut output = String::new();
    for (index, line) in source.lines().enumerate() {
        let trimmed = line.trim_start();
        if !(trimmed.starts_with("let ") || trimmed.starts_with("const ")) {
            output.push_str(line); output.push('\n'); continue;
        }
        let Some(equal) = line.find('=') else { output.push_str(line); output.push('\n'); continue; };
        let Some(colon) = line[..equal].find(':') else { output.push_str(line); output.push('\n'); continue; };
        let annotation = line[colon + 1..equal].trim();
        let expression = line[equal + 1..].trim();
        let inferred = literal_type(expression);
        let compatible = match (annotation, inferred) {
            ("number", Some("int" | "float")) => true,
            ("any", _) => true,
            (expected, Some(actual)) => expected == actual,
            (_, None) => true,
        };
        if !compatible {
            return Err(format!("static type error at line {}: expected {}, got {}", index + 1, annotation, inferred.unwrap()));
        }
        output.push_str(&line[..colon]);
        output.push_str(&line[equal..]);
        output.push('\n');
    }
    Ok(output)
}

fn format_source(source: &str) -> String {
    let mut output = String::new();
    let mut blank_lines = 0usize;
    for line in source.lines() {
        let line = line.trim_end();
        if line.trim().is_empty() {
            blank_lines += 1;
            if blank_lines <= 1 { output.push('\n'); }
        } else {
            blank_lines = 0;
            output.push_str(line);
            output.push('\n');
        }
    }
    if !output.ends_with('\n') { output.push('\n'); }
    output
}

fn lint_source(source: &str, filename: &str, base: &Path) -> Result<Vec<String>, String> {
    let normalized = normalize_source(source);
    let normalized = strip_type_annotations(&normalized)?;
    let expanded = expand_default_parameters(&normalized)?;
    make_engine(base).compile(&expanded)
        .map_err(|error| format!("{filename}: {error}"))?;
    let mut warnings = Vec::new();
    for (index, line) in source.lines().enumerate() {
        let number = index + 1;
        if line.ends_with(' ') || line.ends_with('\t') {
            warnings.push(format!("{filename}:{number}: trailing whitespace"));
        }
        if line.contains('\t') {
            warnings.push(format!("{filename}:{number}: tab character; use spaces"));
        }
        if line.chars().count() > 120 {
            warnings.push(format!("{filename}:{number}: line exceeds 120 characters"));
        }
    }
    Ok(warnings)
}


fn local_registry_root() -> Result<PathBuf, String> {
    let home = env::var_os("HOME").or_else(|| env::var_os("USERPROFILE"))
        .ok_or_else(|| "cannot locate the user home directory".to_string())?;
    Ok(PathBuf::from(home).join(".mountain").join("registry"))
}
fn valid_package_part(value: &str) -> bool {
    !value.is_empty() && value.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

fn package_command(args: &[String]) -> Result<(), String> {
    match args.get(0).map(String::as_str) {
        Some("add") if args.len() == 3 => {
            let name = &args[1];
            if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
                return Err("package names may contain only letters, numbers, '_' and '-'".into());
            }
            let source = PathBuf::from(&args[2]);
            if source.extension().and_then(|x| x.to_str()) != Some("mtn") {
                return Err("local packages must be Mountain .mtn files".into());
            }
            let destination = PathBuf::from(format!("{name}.mtn"));
            fs::copy(&source, &destination).map_err(|e| format!("cannot add package {}: {e}", source.display()))?;
            let manifest = Path::new("mountain.toml");
            if !manifest.exists() { init_project()?; }
            let mut text = fs::read_to_string(manifest).map_err(|e| e.to_string())?;
            if !text.contains("[dependencies]") { text.push_str("\n[dependencies]\n"); }
            let entry = format!("{name} = \"file:{}\"\n", source.display());
            if !text.lines().any(|line| line.starts_with(&format!("{name} ="))) { text.push_str(&entry); }
            fs::write(manifest, text).map_err(|e| e.to_string())?;
            println!("Added local package '{name}' as {name}.mtn");
            Ok(())
        }
        Some("remove") if args.len() == 2 => {
            let name = &args[1];
            let module = PathBuf::from(format!("{name}.mtn"));
            if module.exists() { fs::remove_file(&module).map_err(|e| e.to_string())?; }
            let manifest = Path::new("mountain.toml");
            if manifest.exists() {
                let text = fs::read_to_string(manifest).map_err(|e| e.to_string())?;
                let filtered = text.lines().filter(|line| !line.starts_with(&format!("{name} ="))).collect::<Vec<_>>().join("\n") + "\n";
                fs::write(manifest, filtered).map_err(|e| e.to_string())?;
            }
            println!("Removed local package '{name}'");
            Ok(())
        }
        Some("publish") if args.len() == 4 => {
            let (name, version, source) = (&args[1], &args[2], PathBuf::from(&args[3]));
            if !valid_package_part(name) || !valid_package_part(version) { return Err("invalid package name or version".into()); }
            if source.extension().and_then(|x| x.to_str()) != Some("mtn") { return Err("only .mtn source files can be published".into()); }
            let destination = local_registry_root()?.join(name).join(format!("{version}.mtn"));
            if let Some(parent) = destination.parent() { fs::create_dir_all(parent).map_err(|e| e.to_string())?; }
            fs::copy(&source, &destination).map_err(|e| format!("cannot publish package: {e}"))?;
            println!("Published {name}@{version} to the local registry at {}", destination.display());
            Ok(())
        }
        Some("install") if args.len() == 3 => {
            let (name, version) = (&args[1], &args[2]);
            if !valid_package_part(name) || !valid_package_part(version) { return Err("invalid package name or version".into()); }
            let source = local_registry_root()?.join(name).join(format!("{version}.mtn"));
            if !source.is_file() { return Err(format!("package {name}@{version} is not in the local registry")); }
            fs::copy(&source, format!("{name}.mtn")).map_err(|e| e.to_string())?;
            let manifest = Path::new("mountain.toml");
            if !manifest.exists() { init_project()?; }
            let mut text = fs::read_to_string(manifest).map_err(|e| e.to_string())?;
            if !text.contains("[dependencies]") { text.push_str("\n[dependencies]\n"); }
            if !text.lines().any(|line| line.starts_with(&format!("{name} ="))) { text.push_str(&format!("{name} = \"{version}\"\n")); }
            fs::write(manifest, text).map_err(|e| e.to_string())?;
            println!("Installed {name}@{version} from the local registry");
            Ok(())
        }
        Some("search") => {
            let query = args.get(1).map(String::as_str).unwrap_or("");
            let root = local_registry_root()?;
            if !root.exists() { println!("The local package registry is empty."); return Ok(()); }
            let mut found = false;
            for entry in fs::read_dir(&root).map_err(|e| e.to_string())?.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                if !name.contains(query) || !entry.path().is_dir() { continue; }
                for version in fs::read_dir(entry.path()).map_err(|e| e.to_string())?.flatten() {
                    if version.path().extension().and_then(|x| x.to_str()) == Some("mtn") {
                        let version_name = version.file_name().to_string_lossy().trim_end_matches(".mtn").to_string();
                        println!("{name}@{version_name}");
                        found = true;
                    }
                }
            }
            if !found { println!("No matching local packages."); }
            Ok(())
        }
        Some("list") => {
            let manifest = Path::new("mountain.toml");
            if !manifest.exists() { println!("No mountain.toml manifest found."); return Ok(()); }
            let text = fs::read_to_string(manifest).map_err(|e| e.to_string())?;
            let mut in_dependencies = false;
            let mut found = false;
            for line in text.lines() {
                if line.trim() == "[dependencies]" { in_dependencies = true; continue; }
                if line.trim().starts_with('[') { in_dependencies = false; }
                if in_dependencies && line.contains('=') { println!("{}", line.trim()); found = true; }
            }
            if !found { println!("No local dependencies declared."); }
            Ok(())
        }
        _ => Err("usage: mountain pkg add <name> <file.mtn> | pkg remove <name> | pkg list | pkg publish <name> <version> <file.mtn> | pkg install <name> <version> | pkg search [query]".into())
    }
}

fn usage() {
    println!("Mountain 0.2.0 — Rust-powered programming language\n\nUSAGE:\n  mountain run <file.mtn>       Run a Mountain source file\n  mountain check <file.mtn>     Check syntax without running it\n  mountain compile <file.mtn>   Compile to native .mtbc bytecode\n  mountain exec <file.mtbc>     Run a packaged program\n  mountain repl                 Start the interactive REPL\n  mountain init                 Create a starter project\n  mountain fmt <file.mtn>       Format whitespace in a source file\n  mountain lint <file.mtn>      Check syntax and style warnings\n  mountain pkg list             List project package dependencies\n  mountain pkg publish <name> <version> <file.mtn>  Publish to local registry\n  mountain pkg install <name> <version>  Install from local registry\n  mountain pkg search [query]   Search local registry\n  mountain pkg add <name> <file.mtn>  Add a local module package\n  mountain pkg remove <name>    Remove a local module package\n  mountain help                 Show this help\n\nMountain uses Rhai's expression syntax. See README.md for examples.");
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let result: Result<(), String> = (|| {
        if args.len() < 2 { usage(); return Ok(()); }
        match args[1].as_str() {
            "help" | "--help" | "-h" => { usage(); Ok(()) }
            "repl" => run_repl(),
            "init" => init_project(),
            "fmt" if args.len() == 3 => {
                let path = PathBuf::from(&args[2]);
                let source = fs::read_to_string(&path).map_err(|e| e.to_string())?;
                fs::write(&path, format_source(&source)).map_err(|e| e.to_string())?;
                println!("Formatted {}", path.display());
                Ok(())
            }
            "lint" if args.len() == 3 => {
                let path = PathBuf::from(&args[2]);
                let source = fs::read_to_string(&path).map_err(|e| e.to_string())?;
                let warnings = lint_source(&source, &path.display().to_string(), &source_base(&path))?;
                if warnings.is_empty() { println!("No lint warnings."); }
                else { for warning in warnings { println!("warning: {warning}"); } }
                Ok(())
            }
            "pkg" => package_command(&args[2..]),
            "debug-bytecode" if args.len() == 3 => {
                let input = PathBuf::from(&args[2]);
                let source = fs::read_to_string(&input).map_err(|e| format!("{}: {e}", input.display()))?;
                let source = normalize_source(&source);
                let program = native::parse(&source).map_err(|e| format!("{}: {e}", input.display()))?;
                let chunk = bytecode::Compiler::compile(&program).map_err(|e| format!("{}: {e}", input.display()))?;
                let mut vm = bytecode::Vm { trace_enabled: true, ..bytecode::Vm::default() };
                vm.run(&chunk).map_err(|e| format!("{}: {e}", input.display()))?;
                println!("Output:");
                for line in vm.output { println!("{line}"); }
                println!("\nInstruction trace:");
                for line in vm.trace { println!("{line}"); }
                Ok(())
            }
            "run" | "check" | "compile" if args.len() == 3 => {
                let input = PathBuf::from(&args[2]);
                let source = fs::read_to_string(&input)
                    .map_err(|e| format!("{}: {e}", input.display()))?;
                let base = source_base(&input);
                let source = normalize_source(&source);
                if args[1] == "run" {
                    match native::run_from(&source, &base).map_err(|e| format!("{}: {e}", input.display()))? {
                        true => return Ok(()),
                        false => {}
                    }
                }
                let engine = make_engine(&base);
                let source = strip_type_annotations(&source)?;
                let source = expand_default_parameters(&source)?;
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

    fn native_value(source: &str, name: &str) -> native::Value {
        let program = native::parse(source).expect("native source should parse");
        let mut interpreter = native::Interpreter::new();
        interpreter.execute(&program).expect("native program should execute");
        interpreter.get(name).expect("expected variable should exist")
    }

    #[test]
    fn booleans_comparisons_and_logic_work_natively() {
        assert_eq!(native_value("let answer = true and (4 > 2) and not (3 == 9);", "answer"), native::Value::Bool(true));
        assert_eq!(native_value("let answer = false or (2 > 5);", "answer"), native::Value::Bool(false));
    }

    #[test]
    fn functions_and_return_values_work_natively() {
        assert_eq!(native_value("fn double(x) { return x * 2; } let answer = double(21);", "answer"), native::Value::Number(42.0));
    }

    #[test]
    fn recursive_functions_work_natively() {
        assert_eq!(native_value("fn fact(n) { if n <= 1 { return 1; } return n * fact(n - 1); } let answer = fact(5);", "answer"), native::Value::Number(120.0));
    }

    #[test]
    fn lexical_scopes_work_natively() {
        let p = native::parse("let visible = 1; { let hidden = 2; visible = 3; }").unwrap();
        let mut i = native::Interpreter::new();
        i.execute(&p).unwrap();
        assert_eq!(i.get("visible"), Some(native::Value::Number(3.0)));
        assert_eq!(i.get("hidden"), None);
    }

    #[test]
    fn lists_and_indexing_work_natively() {
        assert_eq!(native_value("let items = [10, 20, 30]; let second = items[1];", "second"), native::Value::Number(20.0));
    }

    #[test]
    fn dictionaries_and_indexing_work_natively() {
        assert_eq!(native_value(r#"let person = #{name: "Mountain"}; let name = person["name"];"#, "name"), native::Value::String("Mountain".into()));
    }

    #[test]
    fn while_loops_and_elif_work_natively() {
        assert_eq!(native_value("let n = 0; while n < 4 { n = n + 1; } let result = 0; if n == 3 { result = 1; } elif n == 4 { result = 2; } else { result = 3; }", "result"), native::Value::Number(2.0));
    }

    #[test]
    fn for_loops_break_and_continue_work_natively() {
        assert_eq!(native_value("let total = 0; for n in [1, 2, 3, 4, 5] { if n == 2 { continue; } if n == 5 { break; } total = total + n; }", "total"), native::Value::Number(8.0));
    }

    #[test]
    fn native_default_parameters_work() {
        assert_eq!(native_value("fn greet(name, suffix = \"!\") { name + suffix } let result = greet(\"Mountain\");", "result"), native::Value::String("Mountain!".into()));
    }

    #[test]
    fn native_collection_helpers_work() {
        assert_eq!(native_value("let xs = push([1, 2], 3); let count = len(xs);", "count"), native::Value::Number(3.0));
        assert_eq!(native_value(r#"let data = #{first: 1, second: 2}; let names = keys(data); let count = len(names);"#, "count"), native::Value::Number(2.0));
    }

    // The following tests intentionally exercise features that have not yet
    // been migrated to the native interpreter and remain on the Rhai bridge.
    fn engine() -> Engine { make_engine(Path::new(".")) }

    #[test]
    fn legacy_tuple_helpers_work() {
        let e = engine();
        assert_eq!(e.eval::<i64>("tuple_get(tuple([10, 20, 30]), 1)").unwrap(), 20);
        assert_eq!(e.eval::<i64>("tuple_len(tuple([1, 2, 3]))").unwrap(), 3);
        assert_eq!(e.eval::<String>("type(tuple([1, 2]))").unwrap(), "tuple");
    }

    #[test]
    fn formatter_and_linter_work() {
        let formatted = format_source("let x = 1;   \n\n\nprint(x);");
        assert_eq!(formatted, "let x = 1;\n\nprint(x);\n");
        let warnings = lint_source("let x = 1;  \n", "test.mtn", Path::new(".")).unwrap();
        assert!(warnings.iter().any(|warning| warning.contains("trailing whitespace")));
    }

    #[test]
    fn basic_static_type_annotations_work() {
        assert!(strip_type_annotations("let age: int = 14;").is_ok());
        assert!(strip_type_annotations("let age: string = 14;").is_err());
        assert!(strip_type_annotations("let score: number = 4.5;").is_ok());
    }

    #[test]
    fn legacy_standard_library_helpers_work() {
        let e = engine();
        assert_eq!(e.eval::<i64>("int(\"42\")").unwrap(), 42);
        assert_eq!(e.eval::<String>("type(true)").unwrap(), "bool");
        assert_eq!(e.eval::<f64>("sum([1, 2, 3, 4])").unwrap(), 10.0);
        assert_eq!(e.eval::<i64>("round(3.6)").unwrap(), 4);
        assert_eq!(e.eval::<i64>("len(range(5))").unwrap(), 5);
    }

    #[test]
    fn json_standard_library_round_trips_nested_values() {
        let e = engine();
        let parsed = e.eval::<String>(r#"json_stringify(json_parse("{\"name\":\"Mountain\",\"items\":[1,true,null]}"))"#).unwrap();
        assert_eq!(parsed, r#"{"items":[1,true,null],"name":"Mountain"}"#);
        assert_eq!(e.eval::<i64>(r#"json_parse("{\"count\":7}").count"#).unwrap(), 7);
    }

    #[test]
    fn runtime_type_assertion_reports_mismatches() {
        let e = engine();
        assert_eq!(e.eval::<i64>(r#"assert_type(12, "int")"#).unwrap(), 12);
        assert!(e.eval::<i64>(r#"assert_type("twelve", "int")"#).is_err());
    }

    #[test]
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
    fn local_module_imports_work_through_compatibility_runtime() {
        let dir = std::env::temp_dir().join(format!("mountain-module-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("utils.mtn"), "fn square(x) { x * x }").unwrap();
        let e = make_engine(&dir);
        let value = e.eval::<i64>("import \"utils\" as utils; utils::square(7)").unwrap();
        assert_eq!(value, 49);
        let _ = std::fs::remove_dir_all(dir);
    }
}
