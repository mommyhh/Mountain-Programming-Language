//! Native Mountain lexer, parser, AST, values, and tree-walking interpreter.
use std::{collections::{HashMap, HashSet}, fs, path::{Path, PathBuf}};

#[derive(Clone, Debug, PartialEq)]
pub struct Span { pub start: usize, pub end: usize, pub line: usize, pub column: usize }
#[derive(Clone, Debug, PartialEq)]
pub enum TokenKind {
    Ident(String), Number(f64), String(String),
    Let, Const, True, False, Null, If, Elif, Else, While, Print, Fn, Return,
    For, Import, Break, Continue, In,
    Plus, Minus, Star, Slash, Percent, Equal, EqualEqual, Bang, BangEqual,
    Less, LessEqual, Greater, GreaterEqual, AndAnd, OrOr,
    LeftParen, RightParen, LeftBrace, RightBrace, HashLeftBrace,
    LeftBracket, RightBracket, Comma, Colon, Semicolon, Eof,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Token { pub kind: TokenKind, pub span: Span }
#[derive(Clone, Debug, PartialEq)]
pub struct LexError { pub message: String, pub span: Span }

pub struct Lexer { chars: Vec<char>, index: usize, line: usize, column: usize }
impl Lexer {
    pub fn new(source: &str) -> Self { Self { chars: source.chars().collect(), index: 0, line: 1, column: 1 } }
    fn peek(&self) -> char { self.chars.get(self.index).copied().unwrap_or('\0') }
    fn next(&self) -> char { self.chars.get(self.index + 1).copied().unwrap_or('\0') }
    fn advance(&mut self) -> char {
        let c=self.peek();
        if c!='\0' { self.index+=1; if c=='\n' {self.line+=1;self.column=1;} else {self.column+=1;} }
        c
    }
    fn span(&self,start:usize,line:usize,column:usize)->Span { Span{start,end:self.index,line,column} }
    pub fn tokenize(mut self)->Result<Vec<Token>,LexError>{
        let mut out=Vec::new();
        while self.peek()!='\0' {
            let c=self.peek();
            if c.is_whitespace(){self.advance();continue;}
            if c=='#' && self.next()!='{' {while self.peek()!='\n'&&self.peek()!='\0'{self.advance();}continue;}
            if c=='/'&&self.next()=='/' {while self.peek()!='\n'&&self.peek()!='\0'{self.advance();}continue;}
            let (start,line,column)=(self.index,self.line,self.column);
            let kind=if c.is_ascii_alphabetic()||c=='_' {
                let mut w=String::new();while self.peek().is_ascii_alphanumeric()||self.peek()=='_'{w.push(self.advance());}
                match w.as_str(){"let"=>TokenKind::Let,"const"=>TokenKind::Const,"true"=>TokenKind::True,"false"=>TokenKind::False,"null"=>TokenKind::Null,"if"=>TokenKind::If,"else"=>TokenKind::Else,"elif"=>TokenKind::Elif,"and"=>TokenKind::AndAnd,"or"=>TokenKind::OrOr,"not"=>TokenKind::Bang,"while"=>TokenKind::While,"print"=>TokenKind::Print,"fn"=>TokenKind::Fn,"return"=>TokenKind::Return,"for"=>TokenKind::For,"import"=>TokenKind::Import,"break"=>TokenKind::Break,"continue"=>TokenKind::Continue,"in"=>TokenKind::In,_=>TokenKind::Ident(w)}
            }else if c.is_ascii_digit(){
                let mut n=String::new();while self.peek().is_ascii_digit(){n.push(self.advance());}
                if self.peek()=='.'&&self.next().is_ascii_digit(){n.push(self.advance());while self.peek().is_ascii_digit(){n.push(self.advance());}}
                TokenKind::Number(n.parse().unwrap_or(0.0))
            }else if c=='"'||c=='\''{
                let q=self.advance();let mut v=String::new();
                while self.peek()!=q&&self.peek()!='\0'{let ch=self.advance();if ch=='\\'{let e=self.advance();v.push(match e{'n'=>'\n','r'=>'\r','t'=>'\t','\\'=>'\\','"'=>'"','\''=>'\'',x=>x});}else{v.push(ch);}}
                if self.peek()=='\0'{return Err(LexError{message:"unterminated string literal".into(),span:self.span(start,line,column)});}
                self.advance();TokenKind::String(v)
            }else{
                self.advance();
                match c {
                    '+'=>TokenKind::Plus,'-'=>TokenKind::Minus,'*'=>TokenKind::Star,'/'=>TokenKind::Slash,'%'=>TokenKind::Percent,
                    '('=>TokenKind::LeftParen,')'=>TokenKind::RightParen,'{'=>TokenKind::LeftBrace,'}'=>TokenKind::RightBrace,
                    '['=>TokenKind::LeftBracket,']'=>TokenKind::RightBracket,','=>TokenKind::Comma,':'=>TokenKind::Colon,';'=>TokenKind::Semicolon,
                    '#'=>{if self.peek()=='{'{self.advance();TokenKind::HashLeftBrace}else{return Err(LexError{message:"unexpected '#'".into(),span:self.span(start,line,column)});}},
                    '='=>if self.peek()=='='{self.advance();TokenKind::EqualEqual}else{TokenKind::Equal},
                    '!'=>if self.peek()=='='{self.advance();TokenKind::BangEqual}else{TokenKind::Bang},
                    '<'=>if self.peek()=='='{self.advance();TokenKind::LessEqual}else{TokenKind::Less},
                    '>'=>if self.peek()=='='{self.advance();TokenKind::GreaterEqual}else{TokenKind::Greater},
                    '&' if self.peek()=='&'=>{self.advance();TokenKind::AndAnd},
                    '|' if self.peek()=='|'=>{self.advance();TokenKind::OrOr},
                    _=>return Err(LexError{message:format!("unexpected character '{c}'"),span:self.span(start,line,column)})
                }
            };
            out.push(Token{kind,span:self.span(start,line,column)});
        }
        out.push(Token{kind:TokenKind::Eof,span:Span{start:self.index,end:self.index,line:self.line,column:self.column}});
        Ok(out)
    }
}

#[derive(Clone,Debug)]
pub enum Expr {
    Number(f64), String(String), Bool(bool), Null, Variable(String),
    Unary(TokenKind,Box<Expr>), Binary(Box<Expr>,TokenKind,Box<Expr>),
    Call(String,Vec<Expr>), List(Vec<Expr>), Dict(Vec<(String,Expr)>), Index(Box<Expr>,Box<Expr>),
}
#[derive(Clone,Debug)]
pub enum Stmt {
    Let{name:String,value:Expr,constant:bool}, Assign{name:String,value:Expr},
    Print(Expr), Expr(Expr), Block(Vec<Stmt>),
    If{condition:Expr,then_branch:Box<Stmt>,else_branch:Option<Box<Stmt>>},
    While{condition:Expr,body:Box<Stmt>},
    Function{name:String,params:Vec<Parameter>,body:Vec<Stmt>}, For{name:String,iterable:Expr,body:Box<Stmt>}, Import(String), Break, Continue, Return(Option<Expr>),
}
#[derive(Clone,Debug)]
pub struct Parameter { pub name:String, pub default:Option<Expr> }
#[derive(Clone,Debug)]
pub struct Program { pub statements:Vec<Stmt> }

pub struct Parser { tokens:Vec<Token>, current:usize }
impl Parser {
    pub fn new(tokens:Vec<Token>)->Self{Self{tokens,current:0}}
    fn peek(&self)->&TokenKind{&self.tokens[self.current].kind}
    fn prev(&self)->&Token{&self.tokens[self.current.saturating_sub(1)]}
    fn advance(&mut self)->Token{let t=self.tokens[self.current].clone();if !matches!(t.kind,TokenKind::Eof){self.current+=1;}t}
    fn check(&self,k:&TokenKind)->bool{std::mem::discriminant(self.peek())==std::mem::discriminant(k)}
    fn take(&mut self,k:&TokenKind)->bool{if self.check(k){self.advance();true}else{false}}
    fn error(&self,msg:&str)->String{let s=&self.tokens[self.current].span;format!("{msg} at line {}, column {}",s.line,s.column)}
    pub fn parse(mut self)->Result<Program,String>{let mut statements=Vec::new();while !self.check(&TokenKind::Eof){statements.push(self.statement()?);}Ok(Program{statements})}
    fn block_body(&mut self)->Result<Vec<Stmt>,String>{let mut body=Vec::new();while !self.check(&TokenKind::RightBrace)&&!self.check(&TokenKind::Eof){body.push(self.statement()?);}if !self.take(&TokenKind::RightBrace){return Err(self.error("expected '}'"));}Ok(body)}
    fn statement(&mut self)->Result<Stmt,String>{
        if self.take(&TokenKind::Let)||self.take(&TokenKind::Const){let constant=matches!(self.prev().kind,TokenKind::Const);let name=match self.advance().kind{TokenKind::Ident(n)=>n,_=>return Err(self.error("expected variable name"))};if !self.take(&TokenKind::Equal){return Err(self.error("expected '=' after variable name"));}let value=self.expression()?;self.take(&TokenKind::Semicolon);return Ok(Stmt::Let{name,value,constant});}
        if self.take(&TokenKind::Fn){let name=match self.advance().kind{TokenKind::Ident(n)=>n,_=>return Err(self.error("expected function name"))};if !self.take(&TokenKind::LeftParen){return Err(self.error("expected '(' after function name"));}let mut params=Vec::new();let mut saw_default=false;if !self.check(&TokenKind::RightParen){loop{let pname=match self.advance().kind{TokenKind::Ident(n)=>n,_=>return Err(self.error("expected parameter name"))};let default=if self.take(&TokenKind::Equal){saw_default=true;Some(self.expression()?)}else{if saw_default{return Err(self.error("parameters without defaults cannot follow default parameters"));}None};params.push(Parameter{name:pname,default});if !self.take(&TokenKind::Comma){break;}}}if !self.take(&TokenKind::RightParen){return Err(self.error("expected ')' after parameters"));}if !self.take(&TokenKind::LeftBrace){return Err(self.error("expected function body"));}let body=self.block_body()?;self.take(&TokenKind::Semicolon);return Ok(Stmt::Function{name,params,body});}
        if self.take(&TokenKind::Import){let path=match self.advance().kind{TokenKind::String(path)=>path,_=>return Err(self.error("import expects a quoted module path"))};self.take(&TokenKind::Semicolon);return Ok(Stmt::Import(path));}
        if self.take(&TokenKind::Return){let value=if self.check(&TokenKind::Semicolon)||self.check(&TokenKind::RightBrace){None}else{Some(self.expression()?)};self.take(&TokenKind::Semicolon);return Ok(Stmt::Return(value));}
        if self.take(&TokenKind::Print){self.take(&TokenKind::LeftParen);let e=self.expression()?;self.take(&TokenKind::RightParen);self.take(&TokenKind::Semicolon);return Ok(Stmt::Print(e));}
        if self.take(&TokenKind::If){return self.conditional_after_keyword();}
        if self.take(&TokenKind::While){let condition=self.condition()?;let body=Box::new(self.statement()?);self.take(&TokenKind::Semicolon);return Ok(Stmt::While{condition,body});}
        if self.take(&TokenKind::For){let name=match self.advance().kind{TokenKind::Ident(n)=>n,_=>return Err(self.error("expected loop variable after for"))};if !self.take(&TokenKind::In){return Err(self.error("expected 'in' after loop variable"));}let iterable=self.expression()?;let body=Box::new(self.statement()?);self.take(&TokenKind::Semicolon);return Ok(Stmt::For{name,iterable,body});}
        if self.take(&TokenKind::Break){self.take(&TokenKind::Semicolon);return Ok(Stmt::Break);}
        if self.take(&TokenKind::Continue){self.take(&TokenKind::Semicolon);return Ok(Stmt::Continue);}
        if self.take(&TokenKind::LeftBrace){return Ok(Stmt::Block(self.block_body()?));}
        if let TokenKind::Ident(name)=self.peek().clone(){if matches!(self.tokens.get(self.current+1).map(|t|&t.kind),Some(TokenKind::Equal)){self.advance();self.advance();let value=self.expression()?;self.take(&TokenKind::Semicolon);return Ok(Stmt::Assign{name,value});}}
        let e=self.expression()?;self.take(&TokenKind::Semicolon);Ok(Stmt::Expr(e))
    }
    fn conditional_after_keyword(&mut self)->Result<Stmt,String>{
        let condition=self.condition()?;
        let then_branch=Box::new(self.statement()?);
        self.take(&TokenKind::Semicolon);
        let else_branch=if self.take(&TokenKind::Elif){
            Some(Box::new(self.conditional_after_keyword()?))
        }else if self.take(&TokenKind::Else){
            let branch=Box::new(self.statement()?);
            self.take(&TokenKind::Semicolon);
            Some(branch)
        }else{None};
        Ok(Stmt::If{condition,then_branch,else_branch})
    }
    fn condition(&mut self)->Result<Expr,String>{if self.take(&TokenKind::LeftParen){let e=self.expression()?;if !self.take(&TokenKind::RightParen){return Err(self.error("expected ')'"));}Ok(e)}else{self.expression()}}
    fn expression(&mut self)->Result<Expr,String>{self.or()}
    fn or(&mut self)->Result<Expr,String>{let mut e=self.and()?;while self.take(&TokenKind::OrOr){let op=self.prev().kind.clone();e=Expr::Binary(Box::new(e),op,Box::new(self.and()?));}Ok(e)}
    fn and(&mut self)->Result<Expr,String>{let mut e=self.equality()?;while self.take(&TokenKind::AndAnd){let op=self.prev().kind.clone();e=Expr::Binary(Box::new(e),op,Box::new(self.equality()?));}Ok(e)}
    fn equality(&mut self)->Result<Expr,String>{let mut e=self.compare()?;while self.take(&TokenKind::EqualEqual)||self.take(&TokenKind::BangEqual){let op=self.prev().kind.clone();e=Expr::Binary(Box::new(e),op,Box::new(self.compare()?));}Ok(e)}
    fn compare(&mut self)->Result<Expr,String>{let mut e=self.term()?;while self.take(&TokenKind::Less)||self.take(&TokenKind::LessEqual)||self.take(&TokenKind::Greater)||self.take(&TokenKind::GreaterEqual){let op=self.prev().kind.clone();e=Expr::Binary(Box::new(e),op,Box::new(self.term()?));}Ok(e)}
    fn term(&mut self)->Result<Expr,String>{let mut e=self.factor()?;while self.take(&TokenKind::Plus)||self.take(&TokenKind::Minus){let op=self.prev().kind.clone();e=Expr::Binary(Box::new(e),op,Box::new(self.factor()?));}Ok(e)}
    fn factor(&mut self)->Result<Expr,String>{let mut e=self.unary()?;while self.take(&TokenKind::Star)||self.take(&TokenKind::Slash)||self.take(&TokenKind::Percent){let op=self.prev().kind.clone();e=Expr::Binary(Box::new(e),op,Box::new(self.unary()?));}Ok(e)}
    fn unary(&mut self)->Result<Expr,String>{if self.take(&TokenKind::Bang)||self.take(&TokenKind::Minus){let op=self.prev().kind.clone();return Ok(Expr::Unary(op,Box::new(self.unary()?)));}self.postfix()}
    fn postfix(&mut self)->Result<Expr,String>{
        let mut e=self.primary()?;
        loop {if self.take(&TokenKind::LeftBracket){let index=self.expression()?;if !self.take(&TokenKind::RightBracket){return Err(self.error("expected ']'"));}e=Expr::Index(Box::new(e),Box::new(index));}else{break;}}
        Ok(e)
    }
    fn primary(&mut self)->Result<Expr,String>{
        let t=self.advance();
        match t.kind{
            TokenKind::Number(n)=>Ok(Expr::Number(n)),TokenKind::String(s)=>Ok(Expr::String(s)),TokenKind::True=>Ok(Expr::Bool(true)),TokenKind::False=>Ok(Expr::Bool(false)),TokenKind::Null=>Ok(Expr::Null),
            TokenKind::Ident(name)=>if self.take(&TokenKind::LeftParen){let mut args=Vec::new();if !self.check(&TokenKind::RightParen){loop{args.push(self.expression()?);if !self.take(&TokenKind::Comma){break;}}}if !self.take(&TokenKind::RightParen){return Err(self.error("expected ')' after arguments"));}Ok(Expr::Call(name,args))}else{Ok(Expr::Variable(name))},
            TokenKind::LeftParen=>{let e=self.expression()?;if !self.take(&TokenKind::RightParen){return Err(self.error("expected ')'"));}Ok(e)},
            TokenKind::LeftBracket=>{let mut items=Vec::new();if !self.check(&TokenKind::RightBracket){loop{items.push(self.expression()?);if !self.take(&TokenKind::Comma){break;}}}if !self.take(&TokenKind::RightBracket){return Err(self.error("expected ']' after list"));}Ok(Expr::List(items))},
            TokenKind::HashLeftBrace=>{let mut pairs=Vec::new();if !self.check(&TokenKind::RightBrace){loop{let key=match self.advance().kind{TokenKind::Ident(k)|TokenKind::String(k)=>k,_=>return Err(self.error("dictionary keys must be names or strings"))};if !self.take(&TokenKind::Colon){return Err(self.error("expected ':' after dictionary key"));}pairs.push((key,self.expression()?));if !self.take(&TokenKind::Comma){break;}}}if !self.take(&TokenKind::RightBrace){return Err(self.error("expected '}' after dictionary"));}Ok(Expr::Dict(pairs))},
            _=>Err(format!("expected expression at line {}, column {}",t.span.line,t.span.column))
        }
    }
}

#[derive(Clone,Debug,PartialEq)]
pub enum Value { Number(f64), String(String), Bool(bool), Null, List(Vec<Value>), Dict(HashMap<String,Value>) }
impl std::fmt::Display for Value {fn fmt(&self,f:&mut std::fmt::Formatter<'_>)->std::fmt::Result{match self{Value::Number(n)=>write!(f,"{n}"),Value::String(s)=>write!(f,"{s}"),Value::Bool(b)=>write!(f,"{b}"),Value::Null=>write!(f,"null"),Value::List(v)=>write!(f,"[{}]",v.iter().map(ToString::to_string).collect::<Vec<_>>().join(", ")),Value::Dict(v)=>write!(f,"#{{{} }}",v.iter().map(|(k,x)|format!("{k}: {x}")).collect::<Vec<_>>().join(", "))}}}
#[derive(Clone)]
struct UserFunction { params:Vec<Parameter>, body:Vec<Stmt> }
enum Flow { Next, Return(Value), Break, Continue }
pub struct Interpreter { scopes:Vec<HashMap<String,Value>>, constants:Vec<HashMap<String,bool>>, functions:HashMap<String,UserFunction>, call_depth:usize, loop_depth:usize, loaded_modules:HashSet<PathBuf>, module_stack:Vec<PathBuf> }
impl Default for Interpreter {fn default()->Self{Self{scopes:vec![HashMap::new()],constants:vec![HashMap::new()],functions:HashMap::new(),call_depth:0,loop_depth:0,loaded_modules:HashSet::new(),module_stack:Vec::new()}}}
impl Interpreter {
    pub fn new()->Self{Self::default()}
    pub fn get(&self,name:&str)->Option<Value>{self.lookup(name)}
    pub fn execute(&mut self,p:&Program)->Result<(),String>{self.execute_from(p,&std::env::current_dir().map_err(|e|e.to_string())?)}
    fn execute_from(&mut self,p:&Program,base:&Path)->Result<(),String>{for s in &p.statements{if let Stmt::Import(path)=s{self.load_module(path,base)?;continue;}match self.statement(s)?{Flow::Next=>{},Flow::Return(_)=>return Err("return used outside a function".into()),Flow::Break=>return Err("break used outside a loop".into()),Flow::Continue=>return Err("continue used outside a loop".into())}}Ok(())}
    fn load_module(&mut self,path:&str,base:&Path)->Result<(),String>{let mut candidate=base.join(path);if candidate.extension().is_none(){candidate.set_extension("mtn");}let canonical=candidate.canonicalize().map_err(|e|format!("cannot import '{}': {e}",candidate.display()))?;if self.loaded_modules.contains(&canonical){return Ok(());}if self.module_stack.contains(&canonical){return Err(format!("circular import detected: {}",canonical.display()));}let source=fs::read_to_string(&canonical).map_err(|e|format!("cannot read module '{}': {e}",canonical.display()))?;let program=parse(&source)?;self.module_stack.push(canonical.clone());let result=self.execute_from(&program,canonical.parent().unwrap_or(base));self.module_stack.pop();if result.is_ok(){self.loaded_modules.insert(canonical);}result}
    fn declare(&mut self,n:&str,v:Value,c:bool)->Result<(),String>{let i=self.scopes.len()-1;if self.scopes[i].contains_key(n)||self.functions.contains_key(n){return Err(format!("'{n}' is already declared in this scope"));}self.scopes[i].insert(n.into(),v);self.constants[i].insert(n.into(),c);Ok(())}
    fn lookup(&self,n:&str)->Option<Value>{self.scopes.iter().rev().find_map(|s|s.get(n).cloned())}
    fn assign(&mut self,n:&str,v:Value)->Result<(),String>{for i in (0..self.scopes.len()).rev(){if self.scopes[i].contains_key(n){if self.constants[i].get(n)==Some(&true){return Err(format!("cannot assign to constant '{n}'"));}self.scopes[i].insert(n.into(),v);return Ok(());}}Err(format!("undefined variable '{n}'"))}
    fn truthy(v:&Value)->bool{match v{Value::Bool(b)=>*b,Value::Null=>false,Value::Number(n)=>*n!=0.0,Value::String(s)=>!s.is_empty(),Value::List(x)=>!x.is_empty(),Value::Dict(x)=>!x.is_empty()}}
    fn statement(&mut self,s:&Stmt)->Result<Flow,String>{match s{
        Stmt::Let{name,value,constant}=>{let v=self.eval(value)?;self.declare(name,v,*constant)?;},
        Stmt::Assign{name,value}=>{let v=self.eval(value)?;self.assign(name,v)?;},
        Stmt::Print(e)=>println!("{}",self.eval(e)?),Stmt::Expr(e)=>{self.eval(e)?;},
        Stmt::Block(stmts)=>{self.scopes.push(HashMap::new());self.constants.push(HashMap::new());let result=(||{for st in stmts{if let flow@ (Flow::Return(_) | Flow::Break | Flow::Continue)=self.statement(st)?{return Ok(flow);}}Ok(Flow::Next)})();self.scopes.pop();self.constants.pop();return result;},
        Stmt::If{condition,then_branch,else_branch}=>{if Self::truthy(&self.eval(condition)?){return self.statement(then_branch);}else if let Some(other)=else_branch{return self.statement(other);}},
        Stmt::While{condition,body}=>{let mut count=0;self.loop_depth+=1;let result=(||{while Self::truthy(&self.eval(condition)?){match self.statement(body)?{Flow::Next|Flow::Continue=>{},Flow::Break=>break,flow@Flow::Return(_)=>return Ok(flow)}count+=1;if count>1_000_000{return Err("loop iteration limit exceeded".into());}}Ok(Flow::Next)})();self.loop_depth-=1;return result;},
        Stmt::For{name,iterable,body}=>{let values=match self.eval(iterable)?{Value::List(v)=>v,Value::String(v)=>v.chars().map(|c|Value::String(c.to_string())).collect(),Value::Dict(v)=>v.keys().cloned().map(Value::String).collect(),_=>return Err("for loop expects a list, string, or dictionary".into())};let mut count=0;self.loop_depth+=1;let result=(||{for value in values{self.scopes.push(HashMap::new());self.constants.push(HashMap::new());let iteration=(||{self.declare(name,value,false)?;self.statement(body)})();self.scopes.pop();self.constants.pop();match iteration?{Flow::Next|Flow::Continue=>{},Flow::Break=>break,flow@Flow::Return(_)=>return Ok(flow)}count+=1;if count>1_000_000{return Err("loop iteration limit exceeded".into());}}Ok(Flow::Next)})();self.loop_depth-=1;return result;},
        Stmt::Break=>{if self.loop_depth==0{return Err("break used outside a loop".into());}return Ok(Flow::Break);},
        Stmt::Continue=>{if self.loop_depth==0{return Err("continue used outside a loop".into());}return Ok(Flow::Continue);},
        Stmt::Import(_)=>{},
        Stmt::Function{name,params,body}=>{if self.functions.contains_key(name)||self.lookup(name).is_some(){return Err(format!("'{name}' is already declared"));}self.functions.insert(name.clone(),UserFunction{params:params.clone(),body:body.clone()});},
        Stmt::Return(value)=>{if self.call_depth==0{return Err("return used outside a function".into());}return Ok(Flow::Return(if let Some(e)=value{self.eval(e)?}else{Value::Null}));}
    }Ok(Flow::Next)}
    fn call(&mut self,name:&str,args:Vec<Value>)->Result<Value,String>{
        match name{
            "len" if args.len()==1=>return match &args[0]{Value::String(s)=>Ok(Value::Number(s.chars().count() as f64)),Value::List(v)=>Ok(Value::Number(v.len() as f64)),Value::Dict(v)=>Ok(Value::Number(v.len() as f64)),_=>Err("len expects a string, list, or dictionary".into())},
            "str" if args.len()==1=>return Ok(Value::String(args[0].to_string())),
            "push" if args.len()==2=>return match &args[0]{Value::List(v)=>{let mut out=v.clone();out.push(args[1].clone());Ok(Value::List(out))},_=>Err("push expects a list as its first argument".into())},
            "keys" if args.len()==1=>return match &args[0]{Value::Dict(v)=>Ok(Value::List(v.keys().cloned().map(Value::String).collect())),_=>Err("keys expects a dictionary".into())},
            _=>{}
        }
        let f=self.functions.get(name).cloned().ok_or_else(||format!("unknown function '{name}'"))?;
        let required=f.params.iter().filter(|p|p.default.is_none()).count();if args.len()<required||args.len()>f.params.len(){return Err(format!("function '{name}' expects {}..{} arguments, received {}",required,f.params.len(),args.len()));}
        if self.call_depth>=256{return Err("maximum function call depth exceeded".into());}
        self.call_depth+=1;self.scopes.push(HashMap::new());self.constants.push(HashMap::new());
        let result=(||{for (index,p) in f.params.iter().enumerate(){let value=if let Some(v)=args.get(index){v.clone()}else if let Some(default)=&p.default{self.eval(default)?}else{return Err(format!("missing argument '{}' for function '{name}'",p.name));};let idx=self.scopes.len()-1;self.scopes[idx].insert(p.name.clone(),value);self.constants[idx].insert(p.name.clone(),false);}for (index,st) in f.body.iter().enumerate(){if index+1==f.body.len(){if let Stmt::Expr(expression)=st{return self.eval(expression);}}match self.statement(st)?{Flow::Return(v)=>return Ok(v),Flow::Break|Flow::Continue=>return Err("loop control cannot cross a function boundary".into()),Flow::Next=>{}}}Ok(Value::Null)})();
        self.scopes.pop();self.constants.pop();self.call_depth-=1;result
    }
    fn eval(&mut self,e:&Expr)->Result<Value,String>{match e{
        Expr::Number(n)=>Ok(Value::Number(*n)),Expr::String(s)=>Ok(Value::String(s.clone())),Expr::Bool(b)=>Ok(Value::Bool(*b)),Expr::Null=>Ok(Value::Null),
        Expr::Variable(n)=>self.lookup(n).ok_or_else(||format!("undefined variable '{n}'")),
        Expr::List(items)=>Ok(Value::List(items.iter().map(|x|self.eval(x)).collect::<Result<Vec<_>,_>>()?)),
        Expr::Dict(pairs)=>{let mut m=HashMap::new();for(k,v)in pairs{m.insert(k.clone(),self.eval(v)?);}Ok(Value::Dict(m))},
        Expr::Index(target,index)=>{let v=self.eval(target)?;let i=self.eval(index)?;match(v,i){(Value::List(items),Value::Number(n)) if n>=0.0&&(n as usize)<items.len()=>Ok(items[n as usize].clone()),(Value::String(s),Value::Number(n)) if n>=0.0&&(n as usize)<s.chars().count()=>Ok(Value::String(s.chars().nth(n as usize).unwrap().to_string())),(Value::Dict(m),Value::String(k))=>m.get(&k).cloned().ok_or_else(||format!("missing dictionary key '{k}'")),_=>Err("invalid index operation".into())}},
        Expr::Call(n,args)=>{let vals=args.iter().map(|a|self.eval(a)).collect::<Result<Vec<_>,_>>()?;self.call(n,vals)},
        Expr::Unary(op,x)=>{let v=self.eval(x)?;match(op,v){(TokenKind::Minus,Value::Number(n))=>Ok(Value::Number(-n)),(TokenKind::Bang,v)=>Ok(Value::Bool(!Self::truthy(&v))),_=>Err("invalid unary operand".into())}},
        Expr::Binary(l,op,r)=>{let a=self.eval(l)?;if matches!(op,TokenKind::AndAnd)&&!Self::truthy(&a){return Ok(Value::Bool(false));}if matches!(op,TokenKind::OrOr)&&Self::truthy(&a){return Ok(Value::Bool(true));}let b=self.eval(r)?;match(op,a,b){
            (TokenKind::Plus,Value::Number(a),Value::Number(b))=>Ok(Value::Number(a+b)),(TokenKind::Minus,Value::Number(a),Value::Number(b))=>Ok(Value::Number(a-b)),(TokenKind::Star,Value::Number(a),Value::Number(b))=>Ok(Value::Number(a*b)),(TokenKind::Slash,Value::Number(_),Value::Number(b))if b==0.0=>Err("division by zero".into()),(TokenKind::Slash,Value::Number(a),Value::Number(b))=>Ok(Value::Number(a/b)),(TokenKind::Percent,Value::Number(a),Value::Number(b))if b!=0.0=>Ok(Value::Number(a%b)),
            (TokenKind::Plus,Value::String(a),Value::String(b))=>Ok(Value::String(format!("{a}{b}"))),(TokenKind::Plus,Value::List(mut a),Value::List(b))=>{a.extend(b);Ok(Value::List(a))},
            (TokenKind::EqualEqual,a,b)=>Ok(Value::Bool(a==b)),(TokenKind::BangEqual,a,b)=>Ok(Value::Bool(a!=b)),
            (TokenKind::Less,Value::Number(a),Value::Number(b))=>Ok(Value::Bool(a<b)),(TokenKind::LessEqual,Value::Number(a),Value::Number(b))=>Ok(Value::Bool(a<=b)),(TokenKind::Greater,Value::Number(a),Value::Number(b))=>Ok(Value::Bool(a>b)),(TokenKind::GreaterEqual,Value::Number(a),Value::Number(b))=>Ok(Value::Bool(a>=b)),
            (TokenKind::AndAnd,a,b)=>Ok(Value::Bool(Self::truthy(&a)&&Self::truthy(&b))),(TokenKind::OrOr,a,b)=>Ok(Value::Bool(Self::truthy(&a)||Self::truthy(&b))),_=>Err("invalid operands for operator".into())
        }}
    }}
}
pub fn parse(source:&str)->Result<Program,String>{let tokens=Lexer::new(source).tokenize().map_err(|e|format!("{} at line {}, column {}",e.message,e.span.line,e.span.column))?;Parser::new(tokens).parse()}
pub fn run(source:&str)->Result<bool,String>{run_from(source,&std::env::current_dir().map_err(|e|e.to_string())?)}
pub fn run_from(source:&str,base:&Path)->Result<bool,String>{
    let program=match parse(source){Ok(p)=>p,Err(e) if e.contains("unexpected character")||e.contains("expected expression")||e.contains("expected variable name")||e.contains("expected '='")||e.contains("expected function name")||e.contains("expected import")=>return Ok(false),Err(e)=>return Err(e)};
    let mut i=Interpreter::new();i.execute_from(&program,base)?;Ok(true)
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn lexer_tracks_positions(){let t=Lexer::new("let x = 2;").tokenize().unwrap();assert!(matches!(t[0].kind,TokenKind::Let));assert_eq!(t[0].span.column,1);}
    #[test]fn parser_builds_native_ast(){assert_eq!(parse("let x = [1, 2]; fn f(a) { return a; }").unwrap().statements.len(),2);}
    #[test]fn native_functions_and_returns_work(){let p=parse("fn twice(x) { x * 2 }; let answer = twice(21);").unwrap();let mut i=Interpreter::new();i.execute(&p).unwrap();assert_eq!(i.lookup("answer"),Some(Value::Number(42.0)));}
    #[test]fn recursion_works(){let p=parse("fn fact(n) { if n <= 1 { return 1; } return n * fact(n - 1); } let answer = fact(5);").unwrap();let mut i=Interpreter::new();i.execute(&p).unwrap();assert_eq!(i.lookup("answer"),Some(Value::Number(120.0)));}
    #[test]fn lexical_scopes_isolate_block_variables(){let p=parse("{ let hidden = 9; }").unwrap();let mut i=Interpreter::new();i.execute(&p).unwrap();assert!(i.lookup("hidden").is_none());}
    #[test]fn nested_scope_can_update_outer_variable(){let p=parse("let x = 1; { x = 7; }").unwrap();let mut i=Interpreter::new();i.execute(&p).unwrap();assert_eq!(i.lookup("x"),Some(Value::Number(7.0)));}
    #[test]fn lists_and_indexing_work(){let p=parse("let xs = [10, 20, 30]; let second = xs[1]; let longer = push(xs, 40);").unwrap();let mut i=Interpreter::new();i.execute(&p).unwrap();assert_eq!(i.lookup("second"),Some(Value::Number(20.0)));assert_eq!(i.lookup("longer"),Some(Value::List(vec![Value::Number(10.0),Value::Number(20.0),Value::Number(30.0),Value::Number(40.0)])));}
    #[test]fn dictionaries_and_lookup_work(){let p=parse("let user = #{name: \"Mountain\", level: 2}; let name = user[\"name\"];").unwrap();let mut i=Interpreter::new();i.execute(&p).unwrap();assert_eq!(i.lookup("name"),Some(Value::String("Mountain".into())));}
    #[test]fn function_locals_do_not_leak(){let p=parse("fn f(x) { let local = x + 1; return local; } let result = f(4);").unwrap();let mut i=Interpreter::new();i.execute(&p).unwrap();assert!(i.lookup("local").is_none());assert_eq!(i.lookup("result"),Some(Value::Number(5.0)));}
    #[test]fn imports_local_modules_once(){let root=std::env::temp_dir().join(format!("mountain-import-test-{}",std::process::id()));std::fs::create_dir_all(&root).unwrap();std::fs::write(root.join("helper.mtn"),"fn imported_value() { 42 }").unwrap();let program=parse("import \"helper\"; import \"helper.mtn\"; let answer = imported_value();").unwrap();let mut interpreter=Interpreter::new();interpreter.execute_from(&program,&root).unwrap();assert_eq!(interpreter.lookup("answer"),Some(Value::Number(42.0)));std::fs::remove_dir_all(root).unwrap();}
    #[test]fn return_outside_function_is_rejected(){let p=parse("return 3;").unwrap();let mut i=Interpreter::new();assert!(i.execute(&p).is_err());}

    #[test]fn native_for_loops_iterate_lists(){let p=parse("let total = 0; for n in [1, 2, 3] { total = total + n; }").unwrap();let mut i=Interpreter::new();i.execute(&p).unwrap();assert_eq!(i.lookup("total"),Some(Value::Number(6.0)));}
    #[test]fn native_for_loops_iterate_strings(){let p=parse("let out = \"\"; for c in \"ab\" { out = out + c; }").unwrap();let mut i=Interpreter::new();i.execute(&p).unwrap();assert_eq!(i.lookup("out"),Some(Value::String("ab".into())));}
    #[test]fn break_and_continue_work_in_nested_control_flow(){let p=parse("let total = 0; for n in [1,2,3,4,5] { if n == 2 { continue; } if n == 5 { break; } total = total + n; }").unwrap();let mut i=Interpreter::new();i.execute(&p).unwrap();assert_eq!(i.lookup("total"),Some(Value::Number(8.0)));}
    #[test]fn while_break_and_continue_work(){let p=parse("let n = 0; let total = 0; while n < 8 { n = n + 1; if n == 2 { continue; } if n == 5 { break; } total = total + n; }").unwrap();let mut i=Interpreter::new();i.execute(&p).unwrap();assert_eq!(i.lookup("total"),Some(Value::Number(8.0)));}
    #[test]fn default_parameters_work_natively(){let p=parse("fn greet(name, suffix = \"!\") { name + suffix } let a = greet(\"Mountain\"); let b = greet(\"Mountain\", \"?\");").unwrap();let mut i=Interpreter::new();i.execute(&p).unwrap();assert_eq!(i.lookup("a"),Some(Value::String("Mountain!".into())));assert_eq!(i.lookup("b"),Some(Value::String("Mountain?".into())));}
    #[test]fn required_parameters_cannot_follow_defaults(){assert!(parse("fn bad(a = 1, b) { b }").is_err());}
}
