//! Mountain's first native frontend.
//!
//! This module deliberately owns its tokens, syntax tree, parser, values and
//! evaluator. It currently handles a useful core subset; unsupported syntax is
//! left to the legacy compatibility runtime during the migration.
use std::collections::HashMap;

#[derive(Clone, Debug, PartialEq)]
pub struct Span { pub start: usize, pub end: usize, pub line: usize, pub column: usize }

#[derive(Clone, Debug, PartialEq)]
pub enum TokenKind {
    Ident(String), Number(f64), String(String),
    Let, Const, True, False, Null, If, Else, While, Print, Fn, For, Import, Return, Break, Continue, In,
    Plus, Minus, Star, Slash, Percent,
    Equal, EqualEqual, Bang, BangEqual, Less, LessEqual, Greater, GreaterEqual,
    AndAnd, OrOr, LeftParen, RightParen, LeftBrace, RightBrace,
    Comma, Semicolon, Eof,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Token { pub kind: TokenKind, pub span: Span }

#[derive(Clone, Debug, PartialEq)]
pub struct LexError { pub message: String, pub span: Span }

pub struct Lexer<'a> { source: &'a str, chars: Vec<char>, index: usize, line: usize, column: usize }
impl<'a> Lexer<'a> {
    pub fn new(source: &'a str) -> Self { Self { source, chars: source.chars().collect(), index: 0, line: 1, column: 1 } }
    fn peek(&self) -> char { self.chars.get(self.index).copied().unwrap_or('\0') }
    fn peek_next(&self) -> char { self.chars.get(self.index+1).copied().unwrap_or('\0') }
    fn advance(&mut self) -> char { let c=self.peek(); if c!='\0' { self.index+=1; if c=='\n' { self.line+=1; self.column=1; } else { self.column+=1; } } c }
    fn span(&self,start:usize,line:usize,column:usize)->Span { Span{start,end:self.index,line,column} }
    fn token(&self,kind:TokenKind,start:usize,line:usize,column:usize)->Token { Token{kind,span:self.span(start,line,column)} }
    pub fn tokenize(mut self)->Result<Vec<Token>,LexError> {
        let mut out=Vec::new();
        while self.peek()!='\0' {
            let c=self.peek();
            if c.is_whitespace(){self.advance();continue;}
            if c=='#' || (c=='/' && self.peek_next()=='/') { while self.peek()!='\n' && self.peek()!='\0' {self.advance();} continue; }
            let (start,line,column)=(self.index,self.line,self.column);
            let kind=if c.is_ascii_alphabetic() || c=='_' {
                let mut word=String::new(); while self.peek().is_ascii_alphanumeric() || self.peek()=='_' {word.push(self.advance());}
                match word.as_str() {"let"=>TokenKind::Let,"const"=>TokenKind::Const,"true"=>TokenKind::True,"false"=>TokenKind::False,"null"=>TokenKind::Null,"if"=>TokenKind::If,"else"=>TokenKind::Else,"while"=>TokenKind::While,"print"=>TokenKind::Print,"fn"=>TokenKind::Fn,"for"=>TokenKind::For,"import"=>TokenKind::Import,"return"=>TokenKind::Return,"break"=>TokenKind::Break,"continue"=>TokenKind::Continue,"in"=>TokenKind::In,_=>TokenKind::Ident(word)}
            } else if c.is_ascii_digit() {
                let mut n=String::new(); while self.peek().is_ascii_digit(){n.push(self.advance());}
                if self.peek()=='.' && self.peek_next().is_ascii_digit(){n.push(self.advance());while self.peek().is_ascii_digit(){n.push(self.advance());}}
                TokenKind::Number(n.parse().unwrap_or(0.0))
            } else if c=='"' || c=='\'' {
                let quote=self.advance(); let mut value=String::new();
                while self.peek()!=quote && self.peek()!='\0' {
                    let ch=self.advance();
                    if ch=='\\' { let escaped=self.advance(); value.push(match escaped {'n'=>'\n','r'=>'\r','t'=>'\t','\\'=>'\\','"'=>'"','\''=>'\'',other=>other}); }
                    else {value.push(ch);}
                }
                if self.peek()=='\0' {return Err(LexError{message:"unterminated string literal".into(),span:self.span(start,line,column)});}
                self.advance(); TokenKind::String(value)
            } else {
                self.advance();
                match c {
                    '+'=>TokenKind::Plus,'-'=>TokenKind::Minus,'*'=>TokenKind::Star,'/'=>TokenKind::Slash,'%'=>TokenKind::Percent,
                    '('=>TokenKind::LeftParen,')'=>TokenKind::RightParen,'{'=>TokenKind::LeftBrace,'}'=>TokenKind::RightBrace,
                    ','=>TokenKind::Comma,';'=>TokenKind::Semicolon,
                    '='=>if self.peek()=='='{self.advance();TokenKind::EqualEqual}else{TokenKind::Equal},
                    '!'=>if self.peek()=='='{self.advance();TokenKind::BangEqual}else{TokenKind::Bang},
                    '<'=>if self.peek()=='='{self.advance();TokenKind::LessEqual}else{TokenKind::Less},
                    '>'=>if self.peek()=='='{self.advance();TokenKind::GreaterEqual}else{TokenKind::Greater},
                    '&' if self.peek()=='&'=>{self.advance();TokenKind::AndAnd},
                    '|' if self.peek()=='|'=>{self.advance();TokenKind::OrOr},
                    _=>return Err(LexError{message:format!("unexpected character '{c}'"),span:self.span(start,line,column)}),
                }
            };
            out.push(self.token(kind,start,line,column));
        }
        let _=self.source;
        out.push(Token{kind:TokenKind::Eof,span:Span{start:self.index,end:self.index,line:self.line,column:self.column}});
        Ok(out)
    }
}

#[derive(Clone,Debug)]
pub enum Expr { Number(f64), String(String), Bool(bool), Null, Variable(String), Unary(TokenKind,Box<Expr>), Binary(Box<Expr>,TokenKind,Box<Expr>), Call(String,Vec<Expr>) }
#[derive(Clone,Debug)]
pub enum Stmt { Let{name:String,value:Expr,constant:bool}, Assign{name:String,value:Expr}, Print(Expr), Expr(Expr), Block(Vec<Stmt>), If{condition:Expr,then_branch:Box<Stmt>,else_branch:Option<Box<Stmt>>}, While{condition:Expr,body:Box<Stmt>} }
#[derive(Clone,Debug)]
pub struct Program { pub statements:Vec<Stmt> }

pub struct Parser { tokens:Vec<Token>, current:usize }
impl Parser {
    pub fn new(tokens:Vec<Token>)->Self{Self{tokens,current:0}}
    fn peek(&self)->&TokenKind{&self.tokens[self.current].kind}
    fn previous(&self)->&Token{&self.tokens[self.current.saturating_sub(1)]}
    fn advance(&mut self)->Token{let t=self.tokens[self.current].clone();if !matches!(t.kind,TokenKind::Eof){self.current+=1;}t}
    fn check(&self,k:&TokenKind)->bool{std::mem::discriminant(self.peek())==std::mem::discriminant(k)}
    fn take(&mut self,k:&TokenKind)->bool{if self.check(k){self.advance();true}else{false}}
    fn error(&self,msg:&str)->String{let s=&self.tokens[self.current].span;format!("{msg} at line {}, column {}",s.line,s.column)}
    pub fn parse(mut self)->Result<Program,String>{let mut statements=Vec::new();while !self.check(&TokenKind::Eof){statements.push(self.statement()?);}Ok(Program{statements})}
    fn statement(&mut self)->Result<Stmt,String>{
        if self.take(&TokenKind::Let)||self.take(&TokenKind::Const){let constant=matches!(self.previous().kind,TokenKind::Const);let name=match self.advance().kind{TokenKind::Ident(n)=>n,_=>return Err(self.error("expected variable name"))};if !self.take(&TokenKind::Equal){return Err(self.error("expected '=' after variable name"));}let value=self.expression()?;self.take(&TokenKind::Semicolon);return Ok(Stmt::Let{name,value,constant});}
        if self.take(&TokenKind::Print){self.take(&TokenKind::LeftParen);let value=self.expression()?;self.take(&TokenKind::RightParen);self.take(&TokenKind::Semicolon);return Ok(Stmt::Print(value));}
        if self.take(&TokenKind::If){let condition=self.condition()?;let then_branch=Box::new(self.statement()?);let else_branch=if self.take(&TokenKind::Else){Some(Box::new(self.statement()?))}else{None};return Ok(Stmt::If{condition,then_branch,else_branch});}
        if self.take(&TokenKind::While){let condition=self.condition()?;let body=Box::new(self.statement()?);return Ok(Stmt::While{condition,body});}
        if self.take(&TokenKind::LeftBrace){let mut body=Vec::new();while !self.check(&TokenKind::RightBrace)&&!self.check(&TokenKind::Eof){body.push(self.statement()?);}if !self.take(&TokenKind::RightBrace){return Err(self.error("expected '}'"));}return Ok(Stmt::Block(body));}
        if let TokenKind::Ident(name)=self.peek().clone(){if matches!(self.tokens.get(self.current+1).map(|t|&t.kind),Some(TokenKind::Equal)){self.advance();self.advance();let value=self.expression()?;self.take(&TokenKind::Semicolon);return Ok(Stmt::Assign{name,value});}}
        let expr=self.expression()?;self.take(&TokenKind::Semicolon);Ok(Stmt::Expr(expr))
    }
    fn condition(&mut self)->Result<Expr,String>{if self.take(&TokenKind::LeftParen){let e=self.expression()?;if !self.take(&TokenKind::RightParen){return Err(self.error("expected ')'"));}Ok(e)}else{self.expression()}}
    fn expression(&mut self)->Result<Expr,String>{self.or()}
    fn or(&mut self)->Result<Expr,String>{let mut e=self.and()?;while self.take(&TokenKind::OrOr){let op=self.previous().kind.clone();e=Expr::Binary(Box::new(e),op,Box::new(self.and()?));}Ok(e)}
    fn and(&mut self)->Result<Expr,String>{let mut e=self.equality()?;while self.take(&TokenKind::AndAnd){let op=self.previous().kind.clone();e=Expr::Binary(Box::new(e),op,Box::new(self.equality()?));}Ok(e)}
    fn equality(&mut self)->Result<Expr,String>{let mut e=self.compare()?;while self.take(&TokenKind::EqualEqual)||self.take(&TokenKind::BangEqual){let op=self.previous().kind.clone();e=Expr::Binary(Box::new(e),op,Box::new(self.compare()?));}Ok(e)}
    fn compare(&mut self)->Result<Expr,String>{let mut e=self.term()?;while self.take(&TokenKind::Less)||self.take(&TokenKind::LessEqual)||self.take(&TokenKind::Greater)||self.take(&TokenKind::GreaterEqual){let op=self.previous().kind.clone();e=Expr::Binary(Box::new(e),op,Box::new(self.term()?));}Ok(e)}
    fn term(&mut self)->Result<Expr,String>{let mut e=self.factor()?;while self.take(&TokenKind::Plus)||self.take(&TokenKind::Minus){let op=self.previous().kind.clone();e=Expr::Binary(Box::new(e),op,Box::new(self.factor()?));}Ok(e)}
    fn factor(&mut self)->Result<Expr,String>{let mut e=self.unary()?;while self.take(&TokenKind::Star)||self.take(&TokenKind::Slash)||self.take(&TokenKind::Percent){let op=self.previous().kind.clone();e=Expr::Binary(Box::new(e),op,Box::new(self.unary()?));}Ok(e)}
    fn unary(&mut self)->Result<Expr,String>{if self.take(&TokenKind::Bang)||self.take(&TokenKind::Minus){let op=self.previous().kind.clone();return Ok(Expr::Unary(op,Box::new(self.unary()?)));}self.primary()}
    fn primary(&mut self)->Result<Expr,String>{
        let token=self.advance();
        match token.kind {
            TokenKind::Number(n)=>Ok(Expr::Number(n)),TokenKind::String(s)=>Ok(Expr::String(s)),TokenKind::True=>Ok(Expr::Bool(true)),TokenKind::False=>Ok(Expr::Bool(false)),TokenKind::Null=>Ok(Expr::Null),
            TokenKind::Ident(name)=>{if self.take(&TokenKind::LeftParen){let mut args=Vec::new();if !self.check(&TokenKind::RightParen){loop{args.push(self.expression()?);if !self.take(&TokenKind::Comma){break;}}}if !self.take(&TokenKind::RightParen){return Err(self.error("expected ')' after arguments"));}Ok(Expr::Call(name,args))}else{Ok(Expr::Variable(name))}},
            TokenKind::LeftParen=>{let e=self.expression()?;if !self.take(&TokenKind::RightParen){return Err(self.error("expected ')'"));}Ok(e)},
            _=>Err(format!("expected expression at line {}, column {}",token.span.line,token.span.column)),
        }
    }
}

#[derive(Clone,Debug,PartialEq)]
pub enum Value { Number(f64), String(String), Bool(bool), Null }
impl std::fmt::Display for Value {fn fmt(&self,f:&mut std::fmt::Formatter<'_>)->std::fmt::Result{match self{Value::Number(n)=>write!(f,"{n}"),Value::String(s)=>write!(f,"{s}"),Value::Bool(b)=>write!(f,"{b}"),Value::Null=>write!(f,"null")}}}
#[derive(Default)]
pub struct Interpreter { values:HashMap<String,Value>, constants:HashMap<String,bool> }
impl Interpreter {
    pub fn new()->Self{Self::default()}
    pub fn execute(&mut self,program:&Program)->Result<(),String>{for stmt in &program.statements{self.statement(stmt)?;}Ok(())}
    fn statement(&mut self,s:&Stmt)->Result<(),String>{match s{
        Stmt::Let{name,value,constant}=>{if self.values.contains_key(name){return Err(format!("'{name}' is already declared"));}let v=self.eval(value)?;self.values.insert(name.clone(),v);self.constants.insert(name.clone(),*constant);},
        Stmt::Assign{name,value}=>{if self.constants.get(name)==Some(&true){return Err(format!("cannot assign to constant '{name}'"));}if !self.values.contains_key(name){return Err(format!("undefined variable '{name}'"));}let v=self.eval(value)?;self.values.insert(name.clone(),v);},
        Stmt::Print(e)=>println!("{}",self.eval(e)?),Stmt::Expr(e)=>{self.eval(e)?;},
        Stmt::Block(stmts)=>for st in stmts{self.statement(st)?;},
        Stmt::If{condition,then_branch,else_branch}=>{let test=self.eval(condition)?;if self.truthy(&test){self.statement(then_branch)?;}else if let Some(other)=else_branch{self.statement(other)?;}},
        Stmt::While{condition,body}=>{let mut iterations=0usize;loop{let test=self.eval(condition)?;if !self.truthy(&test){break;}self.statement(body)?;iterations+=1;if iterations>1_000_000{return Err("loop iteration limit exceeded".into());}}},
    }Ok(())}
    fn truthy(&self,v:&Value)->bool{match v{Value::Bool(b)=>*b,Value::Null=>false,Value::Number(n)=>*n!=0.0,Value::String(s)=>!s.is_empty()}}
    fn eval(&mut self,e:&Expr)->Result<Value,String>{match e{
        Expr::Number(n)=>Ok(Value::Number(*n)),Expr::String(s)=>Ok(Value::String(s.clone())),Expr::Bool(b)=>Ok(Value::Bool(*b)),Expr::Null=>Ok(Value::Null),
        Expr::Variable(n)=>self.values.get(n).cloned().ok_or_else(||format!("undefined variable '{n}'")),
        Expr::Unary(op,x)=>{let v=self.eval(x)?;match(op,v){(TokenKind::Minus,Value::Number(n))=>Ok(Value::Number(-n)),(TokenKind::Bang,v)=>Ok(Value::Bool(!self.truthy(&v))),_=>Err("invalid unary operand".into())}},
        Expr::Call(name,args)=>{let values=args.iter().map(|a|self.eval(a)).collect::<Result<Vec<_>,_>>()?;match(name.as_str(),values.as_slice()){("len",[Value::String(s)])=>Ok(Value::Number(s.chars().count() as f64)),("str",[v])=>Ok(Value::String(v.to_string())),_=>Err(format!("unknown native function '{name}'"))}},
        Expr::Binary(left,op,right)=>{let a=self.eval(left)?;if matches!(op,TokenKind::AndAnd)&&!self.truthy(&a){return Ok(Value::Bool(false));}if matches!(op,TokenKind::OrOr)&&self.truthy(&a){return Ok(Value::Bool(true));}let b=self.eval(right)?;match(op,a,b){
            (TokenKind::Plus,Value::Number(a),Value::Number(b))=>Ok(Value::Number(a+b)),(TokenKind::Minus,Value::Number(a),Value::Number(b))=>Ok(Value::Number(a-b)),(TokenKind::Star,Value::Number(a),Value::Number(b))=>Ok(Value::Number(a*b)),(TokenKind::Slash,Value::Number(_),Value::Number(b)) if b==0.0=>Err("division by zero".into()),(TokenKind::Slash,Value::Number(a),Value::Number(b))=>Ok(Value::Number(a/b)),(TokenKind::Percent,Value::Number(a),Value::Number(b)) if b!=0.0=>Ok(Value::Number(a%b)),
            (TokenKind::Plus,Value::String(a),Value::String(b))=>Ok(Value::String(format!("{a}{b}"))),
            (TokenKind::EqualEqual,a,b)=>Ok(Value::Bool(a==b)),(TokenKind::BangEqual,a,b)=>Ok(Value::Bool(a!=b)),
            (TokenKind::Less,Value::Number(a),Value::Number(b))=>Ok(Value::Bool(a<b)),(TokenKind::LessEqual,Value::Number(a),Value::Number(b))=>Ok(Value::Bool(a<=b)),(TokenKind::Greater,Value::Number(a),Value::Number(b))=>Ok(Value::Bool(a>b)),(TokenKind::GreaterEqual,Value::Number(a),Value::Number(b))=>Ok(Value::Bool(a>=b)),
            (TokenKind::AndAnd,a,b)=>Ok(Value::Bool(self.truthy(&a)&&self.truthy(&b))),(TokenKind::OrOr,a,b)=>Ok(Value::Bool(self.truthy(&a)||self.truthy(&b))),_=>Err("invalid operands for operator".into())
        }}
    }}
}

pub fn parse(source:&str)->Result<Program,String>{let tokens=Lexer::new(source).tokenize().map_err(|e|format!("{} at line {}, column {}",e.message,e.span.line,e.span.column))?;Parser::new(tokens).parse()}
pub fn run(source:&str)->Result<bool,String>{
    let program=match parse(source){
        Ok(p)=>p,
        Err(e) if e.contains("unexpected character")||e.contains("expected expression")||e.contains("expected variable name")||e.contains("expected '='")=>return Ok(false),
        Err(e)=>return Err(e)
    };
    let mut interpreter=Interpreter::new();interpreter.execute(&program)?;Ok(true)
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn lexer_tracks_positions_and_keywords(){let t=Lexer::new("let answer = 42;").tokenize().unwrap();assert!(matches!(t[0].kind,TokenKind::Let));assert_eq!(t[0].span.line,1);assert_eq!(t[0].span.column,1);}
    #[test]fn parser_builds_native_ast(){let p=parse("let n = 2 + 3 * 4; if n > 10 { print(n); }").unwrap();assert_eq!(p.statements.len(),2);}
    #[test]fn interpreter_evaluates_native_program(){let p=parse("let n = 2 + 3 * 4; n = n - 2; if n == 12 { print(\"native-ok\"); }").unwrap();let mut i=Interpreter::new();assert!(i.execute(&p).is_ok());assert_eq!(i.values.get("n"),Some(&Value::Number(12.0)));}
    #[test]fn constants_cannot_be_reassigned(){let p=parse("const n = 3; n = 4;").unwrap();let mut i=Interpreter::new();assert!(i.execute(&p).is_err());}
}
