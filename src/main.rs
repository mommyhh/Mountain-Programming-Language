use std::{env, fs, process};

#[derive(Debug, Clone, PartialEq)]
enum Token {
    Number(f64), String(String), Ident(String),
    Plus, Minus, Star, Slash, Equal, LParen, RParen, Comma, Newline, Eof,
}

fn lex(src: &str) -> Result<Vec<Token>, String> {
    let chars: Vec<char> = src.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        match c {
            ' ' | '\t' | '\r' => i += 1,
            '\n' | ';' => { out.push(Token::Newline); i += 1; }
            '#' => { while i < chars.len() && chars[i] != '\n' { i += 1; } }
            '+' => { out.push(Token::Plus); i += 1; }
            '-' => { out.push(Token::Minus); i += 1; }
            '*' => { out.push(Token::Star); i += 1; }
            '/' => { out.push(Token::Slash); i += 1; }
            '=' => { out.push(Token::Equal); i += 1; }
            '(' => { out.push(Token::LParen); i += 1; }
            ')' => { out.push(Token::RParen); i += 1; }
            ',' => { out.push(Token::Comma); i += 1; }
            '"' | '\'' => {
                let quote = c; i += 1; let mut s = String::new();
                while i < chars.len() && chars[i] != quote {
                    if chars[i] == '\\' && i + 1 < chars.len() {
                        i += 1;
                        s.push(match chars[i] { 'n' => '\n', 't' => '\t', x => x });
                    } else { s.push(chars[i]); }
                    i += 1;
                }
                if i >= chars.len() { return Err("Unterminated string literal".into()); }
                i += 1; out.push(Token::String(s));
            }
            '0'..='9' => {
                let start = i;
                while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.') { i += 1; }
                let n: String = chars[start..i].iter().collect();
                out.push(Token::Number(n.parse().map_err(|_| format!("Invalid number: {n}"))?));
            }
            _ if c.is_ascii_alphabetic() || c == '_' => {
                let start = i;
                while i < chars.len() && (chars[i].is_ascii_alphanumeric() || chars[i] == '_') { i += 1; }
                out.push(Token::Ident(chars[start..i].iter().collect()));
            }
            _ => return Err(format!("Unexpected character: {c}")),
        }
    }
    out.push(Token::Newline);
    out.push(Token::Eof);
    Ok(out)
}

#[derive(Debug, Clone)]
enum Expr { Num(f64), Str(String), Var(String), Unary(char, Box<Expr>), Binary(Box<Expr>, char, Box<Expr>) }
#[derive(Debug, Clone)]
enum Stmt { Let(String, Expr), Print(Expr), Expr(Expr) }

struct Parser { t: Vec<Token>, p: usize }
impl Parser {
    fn new(t: Vec<Token>) -> Self { Self { t, p: 0 } }
    fn peek(&self) -> &Token { &self.t[self.p] }
    fn take(&mut self) -> Token { let x = self.t[self.p].clone(); self.p += 1; x }
    fn line_end(&mut self) { while *self.peek() == Token::Newline { self.take(); } }
    fn expect(&mut self, wanted: Token) -> Result<(), String> {
        if *self.peek() == wanted { self.take(); Ok(()) } else { Err(format!("Expected {:?}, got {:?}", wanted, self.peek())) }
    }
    fn parse(&mut self) -> Result<Vec<Stmt>, String> {
        let mut s = Vec::new();
        self.line_end();
        while *self.peek() != Token::Eof {
            s.push(self.statement()?);
            if *self.peek() != Token::Newline && *self.peek() != Token::Eof {
                return Err(format!("Expected end of line, got {:?}", self.peek()));
            }
            self.line_end();
        }
        Ok(s)
    }
    fn statement(&mut self) -> Result<Stmt, String> {
        if let Token::Ident(word) = self.peek().clone() {
            if word == "let" {
                self.take();
                let name = match self.take() { Token::Ident(n) => n, x => return Err(format!("Expected variable name, got {x:?}")) };
                self.expect(Token::Equal)?;
                return Ok(Stmt::Let(name, self.expression(0)?));
            }
            if word == "print" {
                self.take(); self.expect(Token::LParen)?;
                let e = self.expression(0)?;
                self.expect(Token::RParen)?;
                return Ok(Stmt::Print(e));
            }
        }
        Ok(Stmt::Expr(self.expression(0)?))
    }
    fn expression(&mut self, min: u8) -> Result<Expr, String> {
        let mut left = match self.take() {
            Token::Number(n) => Expr::Num(n),
            Token::String(s) => Expr::Str(s),
            Token::Ident(n) => Expr::Var(n),
            Token::Minus => Expr::Unary('-', Box::new(self.expression(3)?)),
            Token::LParen => { let e = self.expression(0)?; self.expect(Token::RParen)?; e }
            x => return Err(format!("Expected an expression, got {x:?}")),
        };
        loop {
            let (op, prec) = match self.peek() {
                Token::Plus => ('+', 1), Token::Minus => ('-', 1),
                Token::Star => ('*', 2), Token::Slash => ('/', 2),
                _ => break,
            };
            if prec < min { break; }
            self.take();
            let right = self.expression(prec + 1)?;
            left = Expr::Binary(Box::new(left), op, Box::new(right));
        }
        Ok(left)
    }
}

#[derive(Debug, Clone)]
enum Value { Number(f64), String(String) }
impl Value {
    fn show(&self) -> String { match self { Value::Number(n) => {
        if n.fract() == 0.0 { format!("{n:.0}") } else { n.to_string() }
    }, Value::String(s) => s.clone() } }
}
fn eval(e: &Expr, vars: &std::collections::HashMap<String, Value>) -> Result<Value, String> {
    match e {
        Expr::Num(n) => Ok(Value::Number(*n)),
        Expr::Str(s) => Ok(Value::String(s.clone())),
        Expr::Var(n) => vars.get(n).cloned().ok_or_else(|| format!("Undefined variable '{n}'")),
        Expr::Unary('-', x) => match eval(x, vars)? {
            Value::Number(n) => Ok(Value::Number(-n)), _ => Err("Unary minus needs a number".into())
        },
        Expr::Binary(a, op, b) => {
            let l = eval(a, vars)?; let r = eval(b, vars)?;
            match (l, r) {
                (Value::Number(x), Value::Number(y)) => match op {
                    '+' => Ok(Value::Number(x+y)), '-' => Ok(Value::Number(x-y)),
                    '*' => Ok(Value::Number(x*y)), '/' => if y == 0.0 { Err("Division by zero".into()) } else { Ok(Value::Number(x/y)) },
                    _ => unreachable!()
                },
                (Value::String(x), Value::String(y)) if *op == '+' => Ok(Value::String(x + &y)),
                _ => Err("Operator types do not match (use numbers, or + for two strings)".into())
            }
        }
    }
}

#[derive(Debug, Clone)]
enum Op { PushNum(f64), PushStr(String), Load(String), Store(String), Add, Sub, Mul, Div, Neg, Print, Pop }
fn compile_expr(e: &Expr, code: &mut Vec<Op>) {
    match e {
        Expr::Num(n) => code.push(Op::PushNum(*n)),
        Expr::Str(s) => code.push(Op::PushStr(s.clone())),
        Expr::Var(n) => code.push(Op::Load(n.clone())),
        Expr::Unary(_, x) => { compile_expr(x, code); code.push(Op::Neg); }
        Expr::Binary(a, op, b) => {
            compile_expr(a, code); compile_expr(b, code);
            code.push(match op { '+' => Op::Add, '-' => Op::Sub, '*' => Op::Mul, '/' => Op::Div, _ => unreachable!() });
        }
    }
}
fn compile(stmts: &[Stmt]) -> Vec<Op> {
    let mut c = Vec::new();
    for s in stmts {
        match s {
            Stmt::Let(n, e) => { compile_expr(e, &mut c); c.push(Op::Store(n.clone())); }
            Stmt::Print(e) => { compile_expr(e, &mut c); c.push(Op::Print); }
            Stmt::Expr(e) => { compile_expr(e, &mut c); c.push(Op::Pop); }
        }
    }
    c
}
fn encode(code: &[Op]) -> String {
    let mut s = String::from("MOUNTAIN_BYTECODE_1\n");
    for op in code {
        let line = match op {
            Op::PushNum(n) => format!("NUM {n}"),
            Op::PushStr(x) => format!("STR {}", hex(x.as_bytes())),
            Op::Load(x) => format!("LOAD {}", hex(x.as_bytes())),
            Op::Store(x) => format!("STORE {}", hex(x.as_bytes())),
            Op::Add => "ADD".into(), Op::Sub => "SUB".into(), Op::Mul => "MUL".into(),
            Op::Div => "DIV".into(), Op::Neg => "NEG".into(), Op::Print => "PRINT".into(), Op::Pop => "POP".into(),
        };
        s.push_str(&line); s.push('\n');
    }
    s
}
fn hex(b: &[u8]) -> String { b.iter().map(|x| format!("{x:02x}")).collect() }
fn unhex(s: &str) -> Result<String, String> {
    if s.len() % 2 != 0 { return Err("Invalid bytecode string".into()); }
    let mut b = Vec::new();
    for i in (0..s.len()).step_by(2) { b.push(u8::from_str_radix(&s[i..i+2], 16).map_err(|_| "Invalid bytecode string")?); }
    String::from_utf8(b).map_err(|_| "Invalid UTF-8 in bytecode".into())
}
fn decode(src: &str) -> Result<Vec<Op>, String> {
    let mut lines = src.lines();
    if lines.next() != Some("MOUNTAIN_BYTECODE_1") { return Err("Not a Mountain bytecode file".into()); }
    let mut out = Vec::new();
    for l in lines {
        let mut p = l.splitn(2, ' ');
        let op = p.next().unwrap_or("");
        let arg = p.next().unwrap_or("");
        out.push(match op {
            "NUM" => Op::PushNum(arg.parse().map_err(|_| "Bad numeric bytecode")?),
            "STR" => Op::PushStr(unhex(arg)?), "LOAD" => Op::Load(unhex(arg)?), "STORE" => Op::Store(unhex(arg)?),
            "ADD" => Op::Add, "SUB" => Op::Sub, "MUL" => Op::Mul, "DIV" => Op::Div,
            "NEG" => Op::Neg, "PRINT" => Op::Print, "POP" => Op::Pop,
            _ => return Err(format!("Unknown bytecode instruction '{op}'")),
        });
    }
    Ok(out)
}
fn vm(code: &[Op]) -> Result<(), String> {
    use std::collections::HashMap;
    let mut stack: Vec<Value> = Vec::new(); let mut vars: HashMap<String, Value> = HashMap::new();
    for op in code {
        match op {
            Op::PushNum(n) => stack.push(Value::Number(*n)),
            Op::PushStr(s) => stack.push(Value::String(s.clone())),
            Op::Load(n) => stack.push(vars.get(n).cloned().ok_or_else(|| format!("Undefined variable '{n}'"))?),
            Op::Store(n) => { let v = stack.pop().ok_or("Stack underflow")?; vars.insert(n.clone(), v); }
            Op::Print => println!("{}", stack.pop().ok_or("Stack underflow")?.show()),
            Op::Pop => { stack.pop().ok_or("Stack underflow")?; },
            Op::Neg => { let v = stack.pop().ok_or("Stack underflow")?; match v {
                Value::Number(n) => stack.push(Value::Number(-n)), _ => return Err("Unary minus needs a number".into())
            }},
            Op::Add | Op::Sub | Op::Mul | Op::Div => {
                let b = stack.pop().ok_or("Stack underflow")?; let a = stack.pop().ok_or("Stack underflow")?;
                let opch = match op { Op::Add => '+', Op::Sub => '-', Op::Mul => '*', _ => '/' };
                let result = match (a, b) {
                    (Value::Number(x), Value::Number(y)) => match opch {
                        '+' => Value::Number(x+y), '-' => Value::Number(x-y), '*' => Value::Number(x*y),
                        '/' if y != 0.0 => Value::Number(x/y), '/' => return Err("Division by zero".into()), _ => unreachable!()
                    },
                    (Value::String(x), Value::String(y)) if opch == '+' => Value::String(x+y.as_str()),
                    _ => return Err("Operator types do not match".into())
                };
                stack.push(result);
            }
        }
    }
    Ok(())
}
fn run_source(src: &str, compiled: bool) -> Result<(), String> {
    let tokens = lex(src)?; let mut parser = Parser::new(tokens); let ast = parser.parse()?;
    if compiled { vm(&compile(&ast)) } else {
        let mut vars = std::collections::HashMap::new();
        for s in ast {
            match s {
                Stmt::Let(n, e) => { vars.insert(n, eval(&e, &vars)?); }
                Stmt::Print(e) => println!("{}", eval(&e, &vars)?.show()),
                Stmt::Expr(e) => { eval(&e, &vars)?; }
            }
        }
        Ok(())
    }
}
fn usage() {
    eprintln!("Mountain programming language\n\nUsage:\n  mountain run <file.mtn>       Interpret a source file\n  mountain compile <file.mtn>   Compile to <file.mtbc>\n  mountain exec <file.mtbc>      Run compiled bytecode\n  mountain help                  Show this help");
}
fn main() {
    let args: Vec<String> = env::args().collect();
    let result = (|| -> Result<(), String> {
        if args.len() < 2 { usage(); return Ok(()); }
        match args[1].as_str() {
            "help" | "--help" | "-h" => { usage(); Ok(()) }
            "run" if args.len() == 3 => run_source(&fs::read_to_string(&args[2]).map_err(|e| e.to_string())?, false),
            "compile" if args.len() == 3 => {
                let path = &args[2];
                let src = fs::read_to_string(path).map_err(|e| e.to_string())?;
                let mut parser = Parser::new(lex(&src)?);
                let code = compile(&parser.parse()?);
                let out = format!("{}.mtbc", path.trim_end_matches(".mtn"));
                fs::write(&out, encode(&code)).map_err(|e| e.to_string())?;
                println!("Compiled {path} -> {out}"); Ok(())
            }
            "exec" if args.len() == 3 => {
                let data = fs::read_to_string(&args[2]).map_err(|e| e.to_string())?;
                vm(&decode(&data)?)
            }
            _ => { usage(); Err("Invalid command or arguments".into()) }
        }
    })();
    if let Err(e) = result { eprintln!("Mountain error: {e}"); process::exit(1); }
}
