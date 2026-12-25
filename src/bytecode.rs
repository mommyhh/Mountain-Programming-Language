//! Mountain-owned bytecode compiler and stack virtual machine.
//!
//! This first VM targets the side-effecting core (locals, expressions,
//! conditionals, while loops, and loop control). Unsupported AST nodes fail
//! compilation explicitly; they are never silently delegated to Rhai.
use crate::native::{Expr, Program, Stmt, TokenKind, Value};
use std::collections::HashMap;

#[derive(Clone, Debug)]
pub enum Op {
    Constant(Value), Load(String), Store(String), Pop, Print,
    Unary(TokenKind), Binary(TokenKind), MakeList(usize), MakeDict(Vec<String>), Index,
    Jump(usize), JumpIfFalse(usize), Halt,
}

#[derive(Clone, Debug)]
pub struct Chunk { pub code: Vec<Op> }

#[derive(Default)]
pub struct Compiler { code: Vec<Op>, loops: Vec<Vec<usize>> }

impl Compiler {
    pub fn compile(program: &Program) -> Result<Chunk, String> {
        let mut c = Self::default();
        for statement in &program.statements { c.statement(statement)?; }
        c.code.push(Op::Halt);
        Ok(Chunk { code: c.code })
    }

    fn emit(&mut self, op: Op) -> usize { let at = self.code.len(); self.code.push(op); at }
    fn patch(&mut self, at: usize, target: usize) {
        match &mut self.code[at] { Op::Jump(v) | Op::JumpIfFalse(v) => *v = target, _ => unreachable!() }
    }

    fn statement(&mut self, s: &Stmt) -> Result<(), String> {
        match s {
            Stmt::Let { name, value, .. } => { self.expression(value)?; self.emit(Op::Store(name.clone())); }
            Stmt::Assign { name, value } => { self.expression(value)?; self.emit(Op::Store(name.clone())); }
            Stmt::Print(e) => { self.expression(e)?; self.emit(Op::Print); }
            Stmt::Expr(e) => { self.expression(e)?; self.emit(Op::Pop); }
            Stmt::Block(body) => for item in body { self.statement(item)?; },
            Stmt::If { condition, then_branch, else_branch } => {
                self.expression(condition)?;
                let otherwise = self.emit(Op::JumpIfFalse(usize::MAX));
                self.statement(then_branch)?;
                if let Some(other) = else_branch {
                    let end = self.emit(Op::Jump(usize::MAX));
                    self.patch(otherwise, self.code.len());
                    self.statement(other)?;
                    self.patch(end, self.code.len());
                } else { self.patch(otherwise, self.code.len()); }
            }
            Stmt::While { condition, body } => {
                let start = self.code.len();
                self.expression(condition)?;
                let exit = self.emit(Op::JumpIfFalse(usize::MAX));
                self.loops.push(Vec::new());
                self.statement(body)?;
                self.emit(Op::Jump(start));
                let end = self.code.len();
                self.patch(exit, end);
                for jump in self.loops.pop().unwrap() { self.patch(jump, end); }
            }
            Stmt::Break => {
                if self.loops.is_empty() { return Err("break outside loop".into()); }
                let jump = self.emit(Op::Jump(usize::MAX));
                self.loops.last_mut().unwrap().push(jump);
            }
            Stmt::Continue => {
                if self.loops.is_empty() { return Err("continue outside loop".into()); }
                // Continue targets are represented by the active loop's
                // condition address, stored as the first sentinel jump.
                return Err("continue bytecode is not yet supported by this VM version".into());
            }
            Stmt::Function { .. } | Stmt::For { .. } | Stmt::Return(_) =>
                return Err("this construct is not yet supported by the native bytecode compiler".into()),
        }
        Ok(())
    }

    fn expression(&mut self, e: &Expr) -> Result<(), String> {
        match e {
            Expr::Number(n) => { self.emit(Op::Constant(Value::Number(*n))); }
            Expr::String(s) => { self.emit(Op::Constant(Value::String(s.clone()))); }
            Expr::Bool(v) => { self.emit(Op::Constant(Value::Bool(*v))); }
            Expr::Null => { self.emit(Op::Constant(Value::Null)); }
            Expr::Variable(name) => { self.emit(Op::Load(name.clone())); }
            Expr::Unary(op, value) => { self.expression(value)?; self.emit(Op::Unary(op.clone())); }
            Expr::Binary(left, op, right) => {
                self.expression(left)?; self.expression(right)?; self.emit(Op::Binary(op.clone()));
            }
            Expr::List(items) => {
                for item in items { self.expression(item)?; }
                self.emit(Op::MakeList(items.len()));
            }
            Expr::Dict(items) => {
                for (_, value) in items { self.expression(value)?; }
                self.emit(Op::MakeDict(items.iter().map(|(key, _)| key.clone()).collect()));
            }
            Expr::Index(target, index) => {
                self.expression(target)?; self.expression(index)?; self.emit(Op::Index);
            }
            Expr::Call(name, _) => return Err(format!("native bytecode function calls are not yet supported: {name}")),
        }
        Ok(())
    }
}

#[derive(Default)]
pub struct Vm { pub globals: HashMap<String, Value>, pub output: Vec<String> }

impl Vm {
    pub fn run(&mut self, chunk: &Chunk) -> Result<(), String> {
        let mut stack: Vec<Value> = Vec::new();
        let mut ip = 0usize;
        let mut steps = 0usize;
        while ip < chunk.code.len() {
            steps += 1;
            if steps > 10_000_000 { return Err("bytecode instruction limit exceeded".into()); }
            match &chunk.code[ip] {
                Op::Constant(v) => stack.push(v.clone()),
                Op::Load(name) => stack.push(self.globals.get(name).cloned().ok_or_else(|| format!("undefined variable '{name}'"))?),
                Op::Store(name) => { let value = pop(&mut stack)?; self.globals.insert(name.clone(), value); }
                Op::Pop => { pop(&mut stack)?; }
                Op::Print => self.output.push(pop(&mut stack)?.to_string()),
                Op::Unary(op) => {
                    let value = pop(&mut stack)?;
                    stack.push(match (op, value) {
                        (TokenKind::Minus, Value::Number(n)) => Value::Number(-n),
                        (TokenKind::Bang, v) => Value::Bool(!truthy(&v)),
                        _ => return Err("invalid unary operand in bytecode".into()),
                    });
                }
                Op::Binary(op) => {
                    let right = pop(&mut stack)?;
                    let left = pop(&mut stack)?;
                    stack.push(binary(op, left, right)?);
                }
                Op::MakeList(count) => {
                    if stack.len() < *count { return Err("bytecode stack underflow".into()); }
                    let values = stack.split_off(stack.len() - *count);
                    stack.push(Value::List(values));
                }
                Op::MakeDict(keys) => {
                    if stack.len() < keys.len() { return Err("bytecode stack underflow".into()); }
                    let values = stack.split_off(stack.len() - keys.len());
                    stack.push(Value::Dict(keys.iter().cloned().zip(values).collect()));
                }
                Op::Index => {
                    let index = pop(&mut stack)?;
                    let target = pop(&mut stack)?;
                    stack.push(match (target, index) {
                        (Value::List(v), Value::Number(n)) if n >= 0.0 && n.fract() == 0.0 && (n as usize) < v.len() => v[n as usize].clone(),
                        (Value::String(s), Value::Number(n)) if n >= 0.0 && n.fract() == 0.0 && (n as usize) < s.chars().count() => Value::String(s.chars().nth(n as usize).unwrap().to_string()),
                        (Value::Dict(m), Value::String(k)) => m.get(&k).cloned().ok_or_else(|| format!("missing dictionary key '{k}'"))?,
                        _ => return Err("invalid bytecode index operation".into()),
                    });
                }
                Op::Jump(target) => { ip = *target; continue; }
                Op::JumpIfFalse(target) => { if !truthy(&pop(&mut stack)?) { ip = *target; continue; } }
                Op::Halt => return Ok(()),
            }
            ip += 1;
        }
        Ok(())
    }
}

fn pop(stack: &mut Vec<Value>) -> Result<Value, String> {
    stack.pop().ok_or_else(|| "bytecode stack underflow".into())
}
fn truthy(v: &Value) -> bool {
    match v { Value::Bool(b) => *b, Value::Null => false, Value::Number(n) => *n != 0.0,
        Value::String(s) => !s.is_empty(), Value::List(v) => !v.is_empty(), Value::Dict(v) => !v.is_empty() }
}
fn binary(op: &TokenKind, a: Value, b: Value) -> Result<Value, String> {
    use TokenKind::*;
    let result = match (op, a, b) {
        (Plus, Value::Number(a), Value::Number(b)) => Value::Number(a+b),
        (Minus, Value::Number(a), Value::Number(b)) => Value::Number(a-b),
        (Star, Value::Number(a), Value::Number(b)) => Value::Number(a*b),
        (Slash, _, Value::Number(b)) if b == 0.0 => return Err("division by zero".into()),
        (Slash, Value::Number(a), Value::Number(b)) => Value::Number(a/b),
        (Percent, Value::Number(a), Value::Number(b)) if b != 0.0 => Value::Number(a%b),
        (Plus, Value::String(a), Value::String(b)) => Value::String(a + &b),
        (Plus, Value::List(mut a), Value::List(b)) => { a.extend(b); Value::List(a) },
        (EqualEqual, a, b) => Value::Bool(a == b),
        (BangEqual, a, b) => Value::Bool(a != b),
        (Less, Value::Number(a), Value::Number(b)) => Value::Bool(a < b),
        (LessEqual, Value::Number(a), Value::Number(b)) => Value::Bool(a <= b),
        (Greater, Value::Number(a), Value::Number(b)) => Value::Bool(a > b),
        (GreaterEqual, Value::Number(a), Value::Number(b)) => Value::Bool(a >= b),
        (AndAnd, a, b) => Value::Bool(truthy(&a) && truthy(&b)),
        (OrOr, a, b) => Value::Bool(truthy(&a) || truthy(&b)),
        _ => return Err("invalid operands in bytecode binary operation".into()),
    };
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native;
    fn execute(source: &str) -> Vm {
        let program = native::parse(source).unwrap();
        let chunk = Compiler::compile(&program).unwrap();
        let mut vm = Vm::default();
        vm.run(&chunk).unwrap();
        vm
    }
    #[test]
    fn compiles_and_runs_arithmetic_and_variables() {
        let vm = execute("let x = 20 + 22; print(x);");
        assert_eq!(vm.globals.get("x"), Some(&Value::Number(42.0)));
        assert_eq!(vm.output, vec!["42"]);
    }
    #[test]
    fn compiles_conditionals_and_while_loops() {
        let vm = execute("let n = 0; while n < 4 { n = n + 1; } if n == 4 { print(\"ok\"); }");
        assert_eq!(vm.globals.get("n"), Some(&Value::Number(4.0)));
        assert_eq!(vm.output, vec!["ok"]);
    }
    #[test]
    fn compiles_lists_and_dictionaries() {
        let vm = execute("let xs = [2, 3]; let d = #{name: \"Mountain\"}; print(xs[1]); print(d[\"name\"]);");
        assert_eq!(vm.output, vec!["3", "Mountain"]);
    }
    #[test]
    fn rejects_unsupported_features_instead_of_falling_back() {
        let program = native::parse("fn greet() { print(\"hi\"); }").unwrap();
        assert!(Compiler::compile(&program).unwrap_err().contains("not yet supported"));
    }
}
