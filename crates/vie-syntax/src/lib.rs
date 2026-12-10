//! Lexer, AST, parser, dan diagnostic sintaks Unicorn.
use std::fmt;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Span {
    pub mulai: usize,
    pub akhir: usize,
    pub baris: usize,
    pub kolom: usize,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Galat {
    pub pesan: String,
    pub span: Span,
}
impl fmt::Display for Galat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "baris {}, kolom {}: {}",
            self.span.baris, self.span.kolom, self.pesan
        )
    }
}
impl std::error::Error for Galat {}

#[derive(Clone, Debug, PartialEq)]
pub enum TokenKind {
    Identifier(String),
    Integer(i64),
    Float(f64),
    String(String),
    Character(char),
    Modul,
    Impor,
    Masukan,
    Fungsi,
    Buat,
    Ubah,
    Tetap,
    Hasil,
    Kembalikan,
    Jika,
    JikaTidak,
    Selama,
    Benar,
    Salah,
    Void,
    I32,
    I64,
    F64,
    Bool,
    Teks,
    Karakter,
    Hentikan,
    Lanjutkan,
    Akuisisi,
    Karyawan,
    Direktur,
    Resign,
    Selesai,
    LBrace,
    RBrace,
    LParen,
    RParen,
    Colon,
    Comma,
    Semicolon,
    Dot,
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    Assign,
    Eq,
    NotEq,
    Lt,
    Le,
    Gt,
    Ge,
    And,
    Or,
    Not,
    Eof,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Token {
    pub kind: TokenKind,
    pub span: Span,
}

pub fn lex(source: &str) -> Result<Vec<Token>, Galat> {
    let b = source.as_bytes();
    let (mut i, mut line, mut col) = (0, 1, 1);
    let mut out = Vec::new();
    while i < b.len() {
        let c = b[i];
        if c.is_ascii_whitespace() {
            if c == b'\n' {
                line += 1;
                col = 1
            } else {
                col += 1
            }
            i += 1;
            continue;
        }
        let start = i;
        let (sl, sc) = (line, col);
        if c == b'/' && b.get(i + 1) == Some(&b'/') {
            while i < b.len() && b[i] != b'\n' {
                i += 1;
                col += 1
            }
            continue;
        }
        let kind = if c.is_ascii_digit() {
            while i < b.len() && b[i].is_ascii_digit() {
                i += 1;
            }
            let mut floating = false;
            if b.get(i) == Some(&b'.') && b.get(i + 1).is_some_and(u8::is_ascii_digit) {
                floating = true;
                i += 1;
                while i < b.len() && b[i].is_ascii_digit() {
                    i += 1;
                }
            }
            if matches!(b.get(i), Some(b'e' | b'E')) {
                floating = true;
                i += 1;
                if matches!(b.get(i), Some(b'+' | b'-')) {
                    i += 1;
                }
                let exponent_start = i;
                while i < b.len() && b[i].is_ascii_digit() {
                    i += 1;
                }
                if exponent_start == i {
                    return Err(Galat {
                        pesan: "eksponen float memerlukan digit".into(),
                        span: Span {
                            mulai: start,
                            akhir: i,
                            baris: sl,
                            kolom: sc,
                        },
                    });
                }
            }
            col += i - start;
            if floating {
                let value = source[start..i].parse::<f64>().map_err(|_| Galat {
                    pesan: "literal f64 tidak valid".into(),
                    span: Span {
                        mulai: start,
                        akhir: i,
                        baris: sl,
                        kolom: sc,
                    },
                })?;
                if !value.is_finite() {
                    return Err(Galat {
                        pesan: "literal f64 harus bernilai finite".into(),
                        span: Span {
                            mulai: start,
                            akhir: i,
                            baris: sl,
                            kolom: sc,
                        },
                    });
                }
                TokenKind::Float(value)
            } else {
                let n = source[start..i].parse::<i64>().map_err(|_| Galat {
                    pesan: "bilangan di luar rentang i64".into(),
                    span: Span {
                        mulai: start,
                        akhir: i,
                        baris: sl,
                        kolom: sc,
                    },
                })?;
                TokenKind::Integer(n)
            }
        } else if c == b'\'' {
            i += 1;
            col += 1;
            let ch = if i >= b.len() || b[i] == b'\'' || matches!(b[i], b'\n' | b'\r') {
                return Err(Galat {
                    pesan: "literal karakter harus berisi satu Unicode scalar".into(),
                    span: Span {
                        mulai: start,
                        akhir: i,
                        baris: sl,
                        kolom: sc,
                    },
                });
            } else if b[i] == b'\\' {
                i += 1;
                col += 1;
                if i >= b.len() {
                    return Err(Galat {
                        pesan: "escape karakter belum lengkap".into(),
                        span: Span {
                            mulai: start,
                            akhir: i,
                            baris: sl,
                            kolom: sc,
                        },
                    });
                }
                let escaped = match b[i] {
                    b'n' => '\n',
                    b'r' => '\r',
                    b't' => '\t',
                    b'0' => '\0',
                    b'\'' => '\'',
                    b'"' => '"',
                    b'\\' => '\\',
                    _ => {
                        return Err(Galat {
                            pesan: "escape karakter tidak dikenal".into(),
                            span: Span {
                                mulai: start,
                                akhir: i + 1,
                                baris: sl,
                                kolom: sc,
                            },
                        });
                    }
                };
                i += 1;
                col += 1;
                escaped
            } else {
                let ch = source[i..].chars().next().expect("valid UTF-8 boundary");
                i += ch.len_utf8();
                col += 1;
                ch
            };
            if b.get(i) != Some(&b'\'') {
                return Err(Galat {
                    pesan: "literal karakter harus ditutup dengan apostrof".into(),
                    span: Span {
                        mulai: start,
                        akhir: i,
                        baris: sl,
                        kolom: sc,
                    },
                });
            }
            i += 1;
            col += 1;
            TokenKind::Character(ch)
        } else if c == b'"' {
            i += 1;
            col += 1;
            let mut s = String::new();
            let mut closed = false;
            while i < b.len() {
                let x = b[i];
                if x == b'"' {
                    i += 1;
                    col += 1;
                    closed = true;
                    break;
                }
                if x == b'\\' {
                    i += 1;
                    col += 1;
                    if i >= b.len() {
                        break;
                    }
                    let e = b[i];
                    s.push(match e {
                        b'n' => '\n',
                        b'r' => '\r',
                        b't' => '\t',
                        b'"' => '"',
                        b'\\' => '\\',
                        _ => {
                            return Err(Galat {
                                pesan: "escape string tidak dikenal".into(),
                                span: Span {
                                    mulai: i - 1,
                                    akhir: i + 1,
                                    baris: line,
                                    kolom: col - 1,
                                },
                            });
                        }
                    });
                    i += 1;
                    col += 1;
                } else {
                    let ch = source[i..].chars().next().unwrap();
                    s.push(ch);
                    i += ch.len_utf8();
                    if ch == '\n' {
                        line += 1;
                        col = 1
                    } else {
                        col += 1
                    }
                }
            }
            if !closed {
                return Err(Galat {
                    pesan: "string belum ditutup".into(),
                    span: Span {
                        mulai: start,
                        akhir: i,
                        baris: sl,
                        kolom: sc,
                    },
                });
            }
            TokenKind::String(s)
        } else if c.is_ascii_alphabetic() || c == b'_' {
            while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
                i += 1;
                col += 1
            }
            let word = &source[start..i];
            match word {
                "modul" => TokenKind::Modul,
                "impor" => TokenKind::Impor,
                "masukan" => TokenKind::Masukan,
                "fungsi" => TokenKind::Fungsi,
                "buat" => TokenKind::Buat,
                "ubah" => TokenKind::Ubah,
                "tetap" => TokenKind::Tetap,
                "hasil" => TokenKind::Hasil,
                "kembalikan" => TokenKind::Kembalikan,
                "jika" => TokenKind::Jika,
                "selama" => TokenKind::Selama,
                "benar" => TokenKind::Benar,
                "salah" => TokenKind::Salah,
                "void" => TokenKind::Void,
                "i32" => TokenKind::I32,
                "i64" => TokenKind::I64,
                "f64" => TokenKind::F64,
                "bool" => TokenKind::Bool,
                "teks" => TokenKind::Teks,
                "karakter" => TokenKind::Karakter,
                "hentikan" => TokenKind::Hentikan,
                "lanjutkan" => TokenKind::Lanjutkan,
                // Ejaan lama tetap diterima sebagai alias kompatibilitas.
                "vlih" | "akuisisi" => TokenKind::Akuisisi,
                "vpin" | "karyawan" => TokenKind::Karyawan,
                "vpinm" | "direktur" => TokenKind::Direktur,
                "vakh" | "resign" => TokenKind::Resign,
                "selesai" => TokenKind::Selesai,
                "dan" => TokenKind::And,
                "atau" => TokenKind::Or,
                "bukan" => TokenKind::Not,
                _ => TokenKind::Identifier(word.into()),
            }
        } else {
            let two = b.get(i..i + 2);
            let k = match two {
                Some(b"==") => Some((TokenKind::Eq, 2)),
                Some(b"!=") => Some((TokenKind::NotEq, 2)),
                Some(b"<=") => Some((TokenKind::Le, 2)),
                Some(b">=") => Some((TokenKind::Ge, 2)),
                _ => None,
            };
            if let Some((kind, n)) = k {
                i += n;
                col += n;
                kind
            } else {
                i += 1;
                col += 1;
                match c {
                    b'{' => TokenKind::LBrace,
                    b'}' => TokenKind::RBrace,
                    b'(' => TokenKind::LParen,
                    b')' => TokenKind::RParen,
                    b':' => TokenKind::Colon,
                    b',' => TokenKind::Comma,
                    b';' => TokenKind::Semicolon,
                    b'.' => TokenKind::Dot,
                    b'+' => TokenKind::Plus,
                    b'-' => TokenKind::Minus,
                    b'*' => TokenKind::Star,
                    b'/' => TokenKind::Slash,
                    b'%' => TokenKind::Percent,
                    b'=' => TokenKind::Assign,
                    b'<' => TokenKind::Lt,
                    b'>' => TokenKind::Gt,
                    b'!' => TokenKind::Not,
                    b'&' if b.get(i) == Some(&b'&') => {
                        i += 1;
                        col += 1;
                        TokenKind::And
                    }
                    b'|' if b.get(i) == Some(&b'|') => {
                        i += 1;
                        col += 1;
                        TokenKind::Or
                    }
                    _ => {
                        return Err(Galat {
                            pesan: format!("karakter tidak didukung: {}", c as char),
                            span: Span {
                                mulai: start,
                                akhir: i,
                                baris: sl,
                                kolom: sc,
                            },
                        });
                    }
                }
            }
        };
        out.push(Token {
            kind,
            span: Span {
                mulai: start,
                akhir: i,
                baris: sl,
                kolom: sc,
            },
        });
    }
    out.push(Token {
        kind: TokenKind::Eof,
        span: Span {
            mulai: i,
            akhir: i,
            baris: line,
            kolom: col,
        },
    });
    Ok(out)
}

#[derive(Clone, Debug, PartialEq)]
pub enum Type {
    Void,
    I32,
    I64,
    F64,
    Bool,
    Text,
    Char,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Program {
    pub modul: Option<String>,
    pub imports: Vec<String>,
    pub functions: Vec<Function>,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Function {
    pub name: String,
    pub params: Vec<Param>,
    pub result: Type,
    pub body: Vec<Stmt>,
    pub span: Span,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Param {
    pub name: String,
    pub ty: Type,
    pub span: Span,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Stmt {
    Let {
        name: String,
        mutable: bool,
        ty: Option<Type>,
        value: Expr,
        span: Span,
    },
    Assign {
        name: String,
        value: Expr,
        span: Span,
    },
    Return(Option<Expr>, Span),
    Print(Expr, Span),
    PrintErr(Expr, Span),
    If {
        cond: Expr,
        yes: Vec<Stmt>,
        no: Vec<Stmt>,
        span: Span,
    },
    While {
        cond: Expr,
        body: Vec<Stmt>,
        span: Span,
    },
    Break(Span),
    Continue(Span),
    EndBorrow {
        name: String,
        span: Span,
    },
    LibraryCall {
        module: String,
        operation: String,
        args: Vec<Expr>,
        span: Span,
    },
    Expr(Expr, Span),
}
#[derive(Clone, Debug, PartialEq)]
pub enum Expr {
    Int(i64, Span),
    Float(f64, Span),
    Text(String, Span),
    Character(char, Span),
    Bool(bool, Span),
    Name(String, Span),
    Call(String, Vec<Expr>, Span),
    Unary {
        op: UnaryOp,
        value: Box<Expr>,
        span: Span,
    },
    Move {
        value: Box<Expr>,
        span: Span,
    },
    Borrow {
        mutable: bool,
        value: Box<Expr>,
        span: Span,
    },
    Binary {
        op: BinaryOp,
        left: Box<Expr>,
        right: Box<Expr>,
        span: Span,
    },
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum UnaryOp {
    Neg,
    Not,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BinaryOp {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    And,
    Or,
}

pub fn parse(source: &str) -> Result<Program, Galat> {
    Parser {
        tokens: lex(source)?,
        i: 0,
    }
    .program()
}
struct Parser {
    tokens: Vec<Token>,
    i: usize,
}
impl Parser {
    fn t(&self) -> &Token {
        &self.tokens[self.i]
    }
    fn bump(&mut self) -> Token {
        let t = self.t().clone();
        self.i += 1;
        t
    }
    fn is(&self, k: &TokenKind) -> bool {
        std::mem::discriminant(&self.t().kind) == std::mem::discriminant(k)
    }
    fn eat(&mut self, k: &TokenKind) -> bool {
        if self.is(k) {
            self.bump();
            true
        } else {
            false
        }
    }
    fn need(&mut self, k: &TokenKind, n: &str) -> Result<Token, Galat> {
        if self.is(k) {
            Ok(self.bump())
        } else {
            Err(Galat {
                pesan: format!("diharapkan {n}"),
                span: self.t().span,
            })
        }
    }
    fn ident(&mut self) -> Result<(String, Span), Galat> {
        match self.bump() {
            Token {
                kind: TokenKind::Identifier(s),
                span,
            } => Ok((s, span)),
            t => Err(Galat {
                pesan: "diharapkan nama".into(),
                span: t.span,
            }),
        }
    }
    fn program(&mut self) -> Result<Program, Galat> {
        let modul = if self.eat(&TokenKind::Modul) {
            let (n, _) = self.ident()?;
            Some(n)
        } else {
            None
        };
        let mut imports = Vec::new();
        let mut functions = Vec::new();
        while !self.is(&TokenKind::Eof) {
            if self.eat(&TokenKind::Masukan) {
                self.need(&TokenKind::Lt, "'<'")?;
                let import = match self.bump() {
                    Token {
                        kind: TokenKind::String(path),
                        ..
                    } => path,
                    Token {
                        kind: TokenKind::Identifier(first),
                        ..
                    } => {
                        let mut path = first;
                        while self.eat(&TokenKind::Dot) {
                            path.push('.');
                            path.push_str(&self.ident()?.0);
                        }
                        path
                    }
                    t => {
                        return Err(Galat {
                            pesan: "diharapkan nama modul atau path source di dalam masukan".into(),
                            span: t.span,
                        });
                    }
                };
                self.need(&TokenKind::Gt, "'>'")?;
                self.eat(&TokenKind::Semicolon);
                imports.push(import);
                continue;
            }
            if self.is(&TokenKind::Impor) {
                return Err(Galat {
                    pesan:
                        "gunakan bentuk blueprint 'masukan <...>'; 'impor' bukan sintaks Unicorn"
                            .into(),
                    span: self.t().span,
                });
            }
            functions.push(self.function()?);
        }
        Ok(Program {
            modul,
            imports,
            functions,
        })
    }
    fn ty(&mut self) -> Result<Type, Galat> {
        let t = self.bump();
        match t.kind {
            TokenKind::Void => Ok(Type::Void),
            TokenKind::I32 => Ok(Type::I32),
            TokenKind::I64 => Ok(Type::I64),
            TokenKind::F64 => Ok(Type::F64),
            TokenKind::Bool => Ok(Type::Bool),
            TokenKind::Teks => Ok(Type::Text),
            TokenKind::Karakter => Ok(Type::Char),
            _ => Err(Galat {
                pesan: "tipe tidak dikenal".into(),
                span: t.span,
            }),
        }
    }
    fn function(&mut self) -> Result<Function, Galat> {
        let start = self.need(&TokenKind::Fungsi, "'fungsi'")?.span;
        let (name, _) = self.ident()?;
        self.need(&TokenKind::LParen, "'('")?;
        let mut params = Vec::new();
        while !self.is(&TokenKind::RParen) {
            let (n, s) = self.ident()?;
            self.need(&TokenKind::Colon, "':'")?;
            let ty = self.ty()?;
            params.push(Param {
                name: n,
                ty,
                span: s,
            });
            if !self.eat(&TokenKind::Comma) {
                break;
            }
        }
        self.need(&TokenKind::RParen, "')'")?;
        self.need(&TokenKind::Hasil, "'hasil'")?;
        let result = self.ty()?;
        let body = self.block()?;
        Ok(Function {
            name,
            params,
            result,
            body,
            span: start,
        })
    }
    fn block(&mut self) -> Result<Vec<Stmt>, Galat> {
        self.need(&TokenKind::LBrace, "'{'")?;
        let mut v = Vec::new();
        while !self.is(&TokenKind::RBrace) {
            if self.is(&TokenKind::Eof) {
                return Err(Galat {
                    pesan: "blok tidak ditutup".into(),
                    span: self.t().span,
                });
            }
            v.push(self.stmt()?)
        }
        self.bump();
        Ok(v)
    }
    fn stmt(&mut self) -> Result<Stmt, Galat> {
        let start = self.t().span;
        if self.eat(&TokenKind::Buat) || self.eat(&TokenKind::Ubah) {
            let mutable = matches!(self.tokens[self.i - 1].kind, TokenKind::Ubah);
            let (name, _) = self.ident()?;
            let ty = if self.eat(&TokenKind::Colon) {
                Some(self.ty()?)
            } else {
                None
            };
            self.need(&TokenKind::Assign, "'='")?;
            let value = self.expr(0)?;
            self.eat(&TokenKind::Semicolon);
            return Ok(Stmt::Let {
                name,
                mutable,
                ty,
                value,
                span: start,
            });
        }
        if self.eat(&TokenKind::Kembalikan) {
            let v = if self.is(&TokenKind::RBrace) {
                None
            } else {
                Some(self.expr(0)?)
            };
            self.eat(&TokenKind::Semicolon);
            return Ok(Stmt::Return(v, start));
        }
        if self.eat(&TokenKind::Jika) {
            let cond = self.expr(0)?;
            let yes = self.block()?;
            let no = if self.eat(&TokenKind::JikaTidak) {
                self.block()?
            } else if self.eat(&TokenKind::Jika) {
                if matches!(&self.t().kind,TokenKind::Identifier(n) if n=="tidak") {
                    self.bump();
                    self.block()?
                } else {
                    return Err(Galat {
                        pesan: "setelah jika diharapkan tidak".into(),
                        span: self.t().span,
                    });
                }
            } else {
                Vec::new()
            };
            return Ok(Stmt::If {
                cond,
                yes,
                no,
                span: start,
            });
        }
        if self.eat(&TokenKind::Selama) {
            let cond = self.expr(0)?;
            let body = self.block()?;
            return Ok(Stmt::While {
                cond,
                body,
                span: start,
            });
        }
        if self.eat(&TokenKind::Hentikan) {
            self.eat(&TokenKind::Semicolon);
            return Ok(Stmt::Break(start));
        }
        if self.eat(&TokenKind::Lanjutkan) {
            self.eat(&TokenKind::Semicolon);
            return Ok(Stmt::Continue(start));
        }
        if self.eat(&TokenKind::Resign) {
            let (name, _) = self.ident()?;
            self.eat(&TokenKind::Semicolon);
            return Ok(Stmt::EndBorrow { name, span: start });
        }
        if self.is(&TokenKind::Identifier(String::new()))
            && matches!(self.tokens[self.i + 1].kind, TokenKind::Assign)
        {
            let (n, _) = self.ident()?;
            self.bump();
            let value = self.expr(0)?;
            self.eat(&TokenKind::Semicolon);
            return Ok(Stmt::Assign {
                name: n,
                value,
                span: start,
            });
        }
        if matches!(&self.t().kind, TokenKind::Identifier(_))
            && matches!(self.tokens[self.i + 1].kind, TokenKind::Dot)
        {
            let (module, _) = self.ident()?;
            self.bump();
            let (operation, _) = self.ident()?;
            self.need(&TokenKind::LParen, "'('")?;
            let mut args = Vec::new();
            while !self.is(&TokenKind::RParen) {
                args.push(self.expr(0)?);
                if !self.eat(&TokenKind::Comma) {
                    break;
                }
            }
            self.need(&TokenKind::RParen, "')'")?;
            self.need(&TokenKind::Hasil, "'hasil'")?;
            let emit = self.ident()?.0;
            if emit != "vout" {
                return Err(Galat {
                    pesan: "bootstrap hanya mendukung hasil vout() pada operasi pustaka".into(),
                    span: start,
                });
            }
            self.need(&TokenKind::LParen, "'('")?;
            self.need(&TokenKind::RParen, "')'")?;
            self.need(&TokenKind::Selesai, "'selesai'")?;
            return Ok(Stmt::LibraryCall {
                module,
                operation,
                args,
                span: start,
            });
        }
        if self.tokens[self.i].kind == TokenKind::Identifier("verr".into()) {
            self.bump();
            self.need(&TokenKind::LParen, "'('")?;
            let e = self.expr(0)?;
            self.need(&TokenKind::RParen, "')'")?;
            self.eat(&TokenKind::Semicolon);
            return Ok(Stmt::PrintErr(e, start));
        }
        if self.tokens[self.i].kind == TokenKind::Identifier("vout".into()) {
            self.bump();
            self.need(&TokenKind::LParen, "'('")?;
            let e = self.expr(0)?;
            self.need(&TokenKind::RParen, "')'")?;
            self.eat(&TokenKind::Semicolon);
            return Ok(Stmt::Print(e, start));
        }
        let e = self.expr(0)?;
        self.eat(&TokenKind::Semicolon);
        Ok(Stmt::Expr(e, start))
    }
    fn expr(&mut self, min: u8) -> Result<Expr, Galat> {
        let t = self.bump();
        let mut left = match t.kind {
            TokenKind::Integer(n) => Expr::Int(n, t.span),
            TokenKind::Float(n) => Expr::Float(n, t.span),
            TokenKind::String(s) => Expr::Text(s, t.span),
            TokenKind::Character(c) => Expr::Character(c, t.span),
            TokenKind::Benar => Expr::Bool(true, t.span),
            TokenKind::Salah => Expr::Bool(false, t.span),
            TokenKind::Minus => {
                let v = self.expr(7)?;
                Expr::Unary {
                    op: UnaryOp::Neg,
                    value: Box::new(v),
                    span: t.span,
                }
            }
            TokenKind::Not => {
                let v = self.expr(7)?;
                Expr::Unary {
                    op: UnaryOp::Not,
                    value: Box::new(v),
                    span: t.span,
                }
            }
            TokenKind::Akuisisi => {
                let v = self.expr(7)?;
                Expr::Move {
                    value: Box::new(v),
                    span: t.span,
                }
            }
            TokenKind::Karyawan | TokenKind::Direktur => {
                let mutable = matches!(t.kind, TokenKind::Direktur);
                let v = self.expr(7)?;
                Expr::Borrow {
                    mutable,
                    value: Box::new(v),
                    span: t.span,
                }
            }
            TokenKind::LParen => {
                let e = self.expr(0)?;
                self.need(&TokenKind::RParen, "')'")?;
                e
            }
            TokenKind::Identifier(n) => {
                if self.eat(&TokenKind::LParen) {
                    let mut args = Vec::new();
                    while !self.is(&TokenKind::RParen) {
                        args.push(self.expr(0)?);
                        if !self.eat(&TokenKind::Comma) {
                            break;
                        }
                    }
                    self.need(&TokenKind::RParen, "')'")?;
                    Expr::Call(n, args, t.span)
                } else {
                    Expr::Name(n, t.span)
                }
            }
            _ => {
                return Err(Galat {
                    pesan: "diharapkan ekspresi".into(),
                    span: t.span,
                });
            }
        };
        loop {
            let (op, p) = match self.t().kind {
                TokenKind::Or => (BinaryOp::Or, 1),
                TokenKind::And => (BinaryOp::And, 2),
                TokenKind::Eq => (BinaryOp::Eq, 3),
                TokenKind::NotEq => (BinaryOp::Ne, 3),
                TokenKind::Lt => (BinaryOp::Lt, 4),
                TokenKind::Le => (BinaryOp::Le, 4),
                TokenKind::Gt => (BinaryOp::Gt, 4),
                TokenKind::Ge => (BinaryOp::Ge, 4),
                TokenKind::Plus => (BinaryOp::Add, 5),
                TokenKind::Minus => (BinaryOp::Sub, 5),
                TokenKind::Star => (BinaryOp::Mul, 6),
                TokenKind::Slash => (BinaryOp::Div, 6),
                TokenKind::Percent => (BinaryOp::Mod, 6),
                _ => (BinaryOp::Add, 0),
            };
            if p < min || p == 0 {
                break;
            }
            let s = self.bump().span;
            let right = self.expr(p + 1)?;
            left = Expr::Binary {
                op,
                left: Box::new(left),
                right: Box::new(right),
                span: s,
            }
        }
        Ok(left)
    }
}

/// Memformat subset AST secara deterministik tanpa mengubah semantik.
pub fn format_program(program: &Program) -> String {
    let mut out = String::new();
    if let Some(module) = &program.modul {
        out.push_str(&format!("modul {module}\n"));
    }
    for import in &program.imports {
        if import.contains('/') || import.ends_with(".un") {
            out.push_str(&format!("masukan <\"{}\">\n", import.replace('\"', "\\\"")));
        } else {
            out.push_str(&format!("masukan <{import}>\n"));
        }
    }
    if program.modul.is_some() || !program.imports.is_empty() {
        out.push('\n');
    }
    for (index, function) in program.functions.iter().enumerate() {
        out.push_str(&format!("fungsi {}(", function.name));
        for (i, parameter) in function.params.iter().enumerate() {
            if i > 0 {
                out.push_str(", ");
            }
            out.push_str(&format!(
                "{}: {}",
                parameter.name,
                format_type(&parameter.ty)
            ));
        }
        out.push_str(&format!(") hasil {} {{\n", format_type(&function.result)));
        format_block(&function.body, 1, &mut out);
        out.push_str("}\n");
        if index + 1 < program.functions.len() {
            out.push('\n');
        }
    }
    out
}
fn format_type(t: &Type) -> &'static str {
    match t {
        Type::Void => "void",
        Type::I32 => "i32",
        Type::I64 => "i64",
        Type::F64 => "f64",
        Type::Bool => "bool",
        Type::Text => "teks",
        Type::Char => "karakter",
    }
}
fn indent(level: usize, out: &mut String) {
    for _ in 0..level {
        out.push_str("    ");
    }
}
fn format_block(body: &[Stmt], level: usize, out: &mut String) {
    for statement in body {
        indent(level, out);
        match statement {
            Stmt::Let {
                name,
                mutable,
                ty,
                value,
                ..
            } => {
                out.push_str(if *mutable { "ubah " } else { "buat " });
                out.push_str(name);
                if let Some(t) = ty {
                    out.push_str(&format!(": {}", format_type(t)))
                }
                out.push_str(" = ");
                format_expr(value, 0, out);
                out.push('\n')
            }
            Stmt::Assign { name, value, .. } => {
                out.push_str(name);
                out.push_str(" = ");
                format_expr(value, 0, out);
                out.push('\n')
            }
            Stmt::Return(value, _) => {
                out.push_str("kembalikan");
                if let Some(v) = value {
                    out.push(' ');
                    format_expr(v, 0, out)
                }
                out.push('\n')
            }
            Stmt::Print(value, _) | Stmt::PrintErr(value, _) => {
                out.push_str(if matches!(statement, Stmt::PrintErr(..)) {
                    "verr("
                } else {
                    "vout("
                });
                format_expr(value, 0, out);
                out.push_str(")\n")
            }
            Stmt::Expr(value, _) => {
                format_expr(value, 0, out);
                out.push('\n')
            }
            Stmt::LibraryCall {
                module,
                operation,
                args,
                ..
            } => {
                out.push_str(module);
                out.push('.');
                out.push_str(operation);
                out.push('(');
                for (i, arg) in args.iter().enumerate() {
                    if i > 0 {
                        out.push_str(", ")
                    }
                    format_expr(arg, 0, out)
                }
                out.push_str(")\n");
                indent(level + 1, out);
                out.push_str("hasil vout()\n");
                indent(level, out);
                out.push_str("selesai\n")
            }
            Stmt::If { cond, yes, no, .. } => {
                out.push_str("jika ");
                format_expr(cond, 0, out);
                out.push_str(" {\n");
                format_block(yes, level + 1, out);
                indent(level, out);
                out.push('}');
                if !no.is_empty() {
                    out.push_str(" jika tidak {\n");
                    format_block(no, level + 1, out);
                    indent(level, out);
                    out.push('}')
                }
                out.push('\n')
            }
            Stmt::While { cond, body, .. } => {
                out.push_str("selama ");
                format_expr(cond, 0, out);
                out.push_str(" {\n");
                format_block(body, level + 1, out);
                indent(level, out);
                out.push_str("}\n")
            }
            Stmt::Break(_) => out.push_str("hentikan\n"),
            Stmt::Continue(_) => out.push_str("lanjutkan\n"),
            Stmt::EndBorrow { name, .. } => {
                out.push_str("vakh ");
                out.push_str(name);
                out.push('\n');
            }
        }
    }
}
fn format_expr(expr: &Expr, parent: u8, out: &mut String) {
    match expr {
        Expr::Int(n, _) => out.push_str(&n.to_string()),
        Expr::Float(n, _) => out.push_str(&format!("{n:?}")),
        Expr::Bool(v, _) => out.push_str(if *v { "benar" } else { "salah" }),
        Expr::Character(c, _) => {
            out.push('\'');
            match c {
                '\n' => out.push_str("\\n"),
                '\r' => out.push_str("\\r"),
                '\t' => out.push_str("\\t"),
                '\0' => out.push_str("\\0"),
                '\'' => out.push_str("\\'"),
                '\\' => out.push_str("\\\\"),
                c => out.push(*c),
            }
            out.push('\'');
        }
        Expr::Text(s, _) => {
            out.push('"');
            for c in s.chars() {
                match c {
                    '\\' => out.push_str("\\\\"),
                    '"' => out.push_str("\\\""),
                    '\n' => out.push_str("\\n"),
                    '\r' => out.push_str("\\r"),
                    '\t' => out.push_str("\\t"),
                    _ => out.push(c),
                }
            }
            out.push('"')
        }
        Expr::Name(n, _) => out.push_str(n),
        Expr::Call(n, args, _) => {
            out.push_str(n);
            out.push('(');
            for (i, a) in args.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ")
                }
                format_expr(a, 0, out)
            }
            out.push(')')
        }
        Expr::Move { value, .. } => {
            out.push_str("vlih ");
            format_expr(value, 7, out)
        }
        Expr::Borrow { mutable, value, .. } => {
            out.push_str(if *mutable { "vpinm " } else { "vpin " });
            format_expr(value, 7, out)
        }
        Expr::Unary { op, value, .. } => {
            out.push_str(match op {
                UnaryOp::Neg => "-",
                UnaryOp::Not => "!",
            });
            format_expr(value, 7, out)
        }
        Expr::Binary {
            op, left, right, ..
        } => {
            let (p, sym) = match op {
                BinaryOp::Or => (1, "atau"),
                BinaryOp::And => (2, "dan"),
                BinaryOp::Eq => (3, "=="),
                BinaryOp::Ne => (3, "!="),
                BinaryOp::Lt => (4, "<"),
                BinaryOp::Le => (4, "<="),
                BinaryOp::Gt => (4, ">"),
                BinaryOp::Ge => (4, ">="),
                BinaryOp::Add => (5, "+"),
                BinaryOp::Sub => (5, "-"),
                BinaryOp::Mul => (6, "*"),
                BinaryOp::Div => (6, "/"),
                BinaryOp::Mod => (6, "%"),
            };
            let paren = p < parent;
            if paren {
                out.push('(')
            }
            format_expr(left, p, out);
            out.push(' ');
            out.push_str(sym);
            out.push(' ');
            format_expr(right, p + 1, out);
            if paren {
                out.push(')')
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lexer_keyword_dan_lokasi() {
        let t = lex("fungsi utama() hasil void {}").unwrap();
        assert_eq!(t[0].kind, TokenKind::Fungsi);
        assert_eq!(t[0].span.baris, 1)
    }
    #[test]
    fn parse_halo() {
        let p = parse("fungsi utama() hasil void { vout(8 + 8) }").unwrap();
        assert_eq!(p.functions.len(), 1)
    }
    #[test]
    fn format_result_can_be_parsed_again() {
        let p = parse(
            "fungsi utama() hasil void { ubah x:i32=1; jika x<2 { vout(\"ok\") } jika tidak {} }",
        )
        .unwrap();
        let formatted = format_program(&p);
        assert!(parse(&formatted).is_ok());
        assert!(formatted.contains("ubah x: i32 = 1"));
    }
    #[test]
    fn f64_literals_and_type_roundtrip_through_formatter() {
        let p = parse("fungsi nilai(x: f64) hasil f64 { kembalikan x + 1.25e1 }").unwrap();
        assert_eq!(p.functions[0].params[0].ty, Type::F64);
        assert_eq!(p.functions[0].result, Type::F64);
        let formatted = format_program(&p);
        assert!(formatted.contains("12.5"));
        let reparsed = parse(&formatted).unwrap();
        assert_eq!(reparsed.functions[0].params[0].ty, Type::F64);
        let Stmt::Return(Some(Expr::Binary { right, .. }), _) = &reparsed.functions[0].body[0]
        else {
            panic!("formatted float expression was not preserved");
        };
        assert!(matches!(right.as_ref(), Expr::Float(value, _) if *value == 12.5));
    }

    #[test]
    fn character_literals_parse_unicode_and_escape_roundtrip() {
        let program = parse("fungsi identitas(x: karakter) hasil karakter { kembalikan x } fungsi utama() hasil void { vout(identitas('界')); vout('\\n'); vout('\\\'') }").unwrap();
        assert_eq!(program.functions[0].params[0].ty, Type::Char);
        let formatted = format_program(&program);
        assert!(formatted.contains("hasil karakter"));
        assert!(parse(&formatted).is_ok());
        let tokens = lex("'界' '\\n' '\\\''").unwrap();
        assert_eq!(tokens[0].kind, TokenKind::Character('界'));
        assert_eq!(tokens[1].kind, TokenKind::Character('\n'));
        assert_eq!(tokens[2].kind, TokenKind::Character('\''));
    }

    #[test]
    fn rejects_empty_multiscalar_and_unterminated_character_literals() {
        assert!(lex("''").is_err());
        assert!(lex("'ab'").is_err());
        assert!(lex("'a").is_err());
        assert!(lex("'\n'").is_err());
        assert!(lex("'\r'").is_err());
    }

    #[test]
    fn rejects_non_finite_float_literals() {
        assert!(lex("1e999").is_err());
        assert!(lex("1e+").is_err());
    }

    #[test]
    fn parse_galat() {
        assert!(parse("fungsi utama( hasil void {").is_err())
    }
    #[test]
    fn parse_operasi_modul_khusus() {
        let p =
            parse("fungsi utama() hasil void { mtk.tambah(1, 2) hasil vout() selesai }").unwrap();
        assert_eq!(p.functions.len(), 1);
    }
    #[test]
    fn parse_import_blueprint() {
        let program = parse("masukan <mtk> fungsi utama() hasil void {}").unwrap();
        assert_eq!(program.imports, vec!["mtk"]);
    }
    #[test]
    fn parse_jika_tidak_dua_token() {
        assert!(parse("fungsi utama() hasil void { jika benar {} jika tidak {} }").is_ok());
    }
    #[test]
    fn parse_borrow_and_release_syntax() {
        let p = parse("fungsi utama() hasil void { buat x = \"ok\"; buat r = karyawan x; ubah m = direktur x; vout(r); resign r; resign m } ").unwrap();
        let formatted = format_program(&p);
        assert!(formatted.contains("vpin x"));
        assert!(formatted.contains("vpinm x"));
        assert!(formatted.contains("vakh r"));
    }
    #[test]
    fn sintaks_perify_baru_diterima_dan_diformat_baku() {
        let p = parse("fungsi utama() hasil void { ubah x = \"ok\"; buat r = vpin x; ubah m = vpinm x; buat y = vlih x; vakh r; vakh m }").unwrap();
        let formatted = format_program(&p);
        assert!(formatted.contains("vpin x"));
        assert!(formatted.contains("vpinm x"));
        assert!(formatted.contains("vlih x"));
        assert!(formatted.contains("vakh r"));
    }

    #[test]
    fn sintaks_lama_tetap_diterima_sebagai_alias_kompatibilitas() {
        let p = parse("fungsi utama() hasil void { buat x = 1; buat y = akuisisi x; buat r = karyawan y; resign r }").unwrap();
        let formatted = format_program(&p);
        assert!(formatted.contains("vlih x"));
        assert!(formatted.contains("vpin y"));
        assert!(formatted.contains("vakh r"));
    }

    #[test]
    fn bounded_generated_source_never_panics_the_frontend() {
        let alphabet = [
            'a', 'Z', '_', '0', '9', ' ', '\n', '{', '}', '(', ')', '[', ']', '<', '>', ':', ';',
            ',', '.', '+', '-', '*', '/', '=', '!', '&', '|', '"', '\'', '\\', 'λ', '界', '🙂',
        ];
        let mut seed = 0x9e37_79b9_u64;
        for _ in 0..1024 {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            let length = (seed as usize) % 96;
            let mut source = String::new();
            for _ in 0..length {
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                source.push(alphabet[(seed as usize) % alphabet.len()]);
            }
            assert!(
                std::panic::catch_unwind(|| parse(&source)).is_ok(),
                "frontend panicked on {source:?}"
            );
        }
    }
}
