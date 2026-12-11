//! `=SQL(consulta; [dados1]; [dados2]…)` (#183): consulta em SQL sobre um intervalo com cabeçalho,
//! que derrama o resultado. Sem dependência: um subconjunto do SQL lido aqui e executado sobre as
//! linhas, como o FeatherQuery faz com as etapas.
//!
//! - `SELECT [DISTINCT] itens FROM fonte [WHERE cond] [GROUP BY cols] [ORDER BY cols [ASC|DESC]] [LIMIT n]`
//! - fonte: `A1:D100`, `Dados!A:D`, `'Aba 2'!A:D`, um nome ou tabela (`Tabela1`), ou `t1`, `t2`… (`?` = `t1`),
//!   os intervalos passados depois da consulta (esses o recálculo acompanha). Sem FROM, vale o `t1`.
//! - colunas pelo título do cabeçalho (sem diferenciar maiúsculas nem acentos; com espaço, entre
//!   aspas duplas ou colchetes) ou pela posição, `#3`.
//! - itens: `*`, coluna, conta (`+ - * /`), `SUM/SOMA`, `COUNT/CONT`, `AVG/MEDIA`, `MIN`, `MAX`, `AS apelido`.
//! - condição: `= <> != < > <= >=`, `LIKE` (`%` e `_`), `IS [NOT] NULL`, `IN (…)`, `AND`, `OR`, `NOT`.
//!   Texto entre aspas simples; número com ponto.
//!
//! A forma curta (sem SELECT), a da ideia do fadi123go: `sum valor where categoria = 'Pregos'` devolve só o
//! número; `preco where codigo = 7` devolve o primeiro que casa (como o PROCV exato).
//!
//! O Excel não tem SQL: a função está em [`super::FORA_DO_EXCEL`] e o .xlsx avisa.
//! shortcut: volátil (o FROM em texto não entra no grafo) e lê a fonte inteira a cada recálculo; para
//! milhões de linhas, usar o FeatherQuery.

use crate::celulas::refs::Rect;
use crate::celulas::values::{to_number, to_text, CellError, Computed, ErrorCode, Matrix, Value};
use crate::formula::ast::Node;
use crate::formula::evaluator::Evaluator;
use crate::funcoes::fn_helpers::{arg_texto, node_rect};
use std::cmp::Ordering;

pub fn fn_sql(args: &[Node], ev: &Evaluator<'_>) -> Computed {
    match sql(args, ev) {
        Ok(c) => c,
        Err(e) => Computed::Scalar(Value::Error(e)),
    }
}

fn falha(motivo: String) -> CellError {
    CellError::com_motivo(ErrorCode::Value, &motivo)
}

fn sql(args: &[Node], ev: &Evaluator<'_>) -> Result<Computed, CellError> {
    if args.is_empty() {
        return Err(CellError::new(ErrorCode::Value));
    }
    let texto = arg_texto(args, ev, 0)?;
    let (consulta, curta) = forma_longa(&texto);
    let (resto, fonte) = separar_from(&consulta);
    let tabela = ler_fonte(fonte.as_deref(), &args[1..], ev)?;
    let q = Leitor::novo(&resto).map_err(falha)?.consulta().map_err(falha)?;
    let mut linhas = executar(&q, &tabela).map_err(falha)?;
    if curta {
        // Forma curta: o primeiro valor, sem cabeçalho.
        return Ok(Computed::Scalar(linhas.get(1).and_then(|l| l.first()).cloned()
            .unwrap_or_else(|| Value::erro(ErrorCode::Na))));
    }
    if linhas.len() == 1 && linhas[0].is_empty() {
        linhas[0].push(Value::Empty);
    }
    Ok(Computed::Matrix(Matrix::new(linhas)))
}

// ------------------------------------------------------------------ forma curta e FROM

/// A forma curta vira SELECT: `sum x where …` → `SELECT SUM(x) WHERE …`; `x where …` → `SELECT x WHERE … LIMIT 1`.
fn forma_longa(texto: &str) -> (String, bool) {
    let t = texto.trim();
    let primeira = t.split_whitespace().next().unwrap_or("").to_lowercase();
    if primeira == "select" {
        return (t.to_string(), false);
    }
    let (antes, depois) = match achar_palavra(t, &["where", "from"]) {
        Some(i) => (&t[..i], &t[i..]),
        None => (t, ""),
    };
    let mut palavras = antes.split_whitespace();
    let agregada = palavras.next().map(str::to_lowercase).filter(|p| agregacao(p).is_some());
    match agregada {
        Some(f) => (format!("SELECT {f}({}) {depois}", palavras.collect::<Vec<_>>().join(" ")), true),
        None => (format!("SELECT {antes} {depois} LIMIT 1"), true),
    }
}

/// Posição (em bytes) da primeira das palavras-chave, fora de aspas e colchetes.
fn achar_palavra(t: &str, palavras: &[&str]) -> Option<usize> {
    // ASCII: o tamanho em bytes não muda (`İ`/`ẞ` em minúscula mudam e a posição saía errada).
    let minusc = t.to_ascii_lowercase();
    let b = minusc.as_bytes();
    let mut aspa: Option<u8> = None;
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        match aspa {
            Some(a) => if c == a { aspa = None },
            None => match c {
                b'\'' | b'"' => aspa = Some(c),
                b'[' => aspa = Some(b']'),
                _ => {
                    let inicio = i == 0 || !(b[i - 1].is_ascii_alphanumeric() || b[i - 1] == b'_');
                    if inicio {
                        for p in palavras {
                            let fim = i + p.len();
                            if b[i..].starts_with(p.as_bytes()) && (fim == b.len() || !(b[fim].is_ascii_alphanumeric() || b[fim] == b'_')) {
                                return Some(i);
                            }
                        }
                    }
                }
            },
        }
        i += 1;
    }
    None
}

/// Tira o `FROM fonte` da consulta (a fonte é uma referência de planilha, que o leitor de SQL não entende).
fn separar_from(q: &str) -> (String, Option<String>) {
    let Some(i) = achar_palavra(q, &["from"]) else { return (q.to_string(), None) };
    let depois = &q[i + 4..];
    let fim = achar_palavra(depois, &["where", "group", "order", "limit"]).unwrap_or(depois.len());
    (format!("{} {}", &q[..i], &depois[fim..]), Some(depois[..fim].trim().to_string()))
}

// ------------------------------------------------------------------ a fonte

struct Tabela {
    titulos: Vec<String>,
    linhas: Vec<Vec<Value>>,
    /// Por coluna, os nomes que a qualificam (`v` em `v.preco`, `vendas` em `vendas.preco`), já dobrados.
    prefixos: Vec<Vec<String>>,
}

/// O FROM inteiro: uma fonte, ou várias com `[INNER|LEFT [OUTER]] JOIN fonte [apelido] ON condição`.
fn ler_fonte(fonte: Option<&str>, dados: &[Node], ev: &Evaluator<'_>) -> Result<Tabela, CellError> {
    let Some(texto) = fonte.map(str::trim).filter(|f| !f.is_empty()) else { return ler_uma(None, dados, ev) };
    let mut pedacos = partes_do_from(texto).into_iter();
    let (_, primeiro) = pedacos.next().unwrap_or_default();
    let mut tabela = ler_uma(Some(&primeiro), dados, ev)?;
    for (esquerda, resto) in pedacos {
        let i = achar_palavra(&resto, &["on"]).ok_or_else(|| falha(crate::tr!("SQL: JOIN pede ON com a condição").into()))?;
        let direita = ler_uma(Some(&resto[..i]), dados, ev)?;
        let mut leitor = Leitor::novo(&resto[i + 2..]).map_err(falha)?;
        let mut cond = leitor.expr().map_err(falha)?;
        if let Some(sobra) = leitor.fonte.get(leitor.i) {
            return Err(falha(crate::trf!("SQL: não entendi \"{sobra}\"")));
        }
        tabela = juntar(tabela, direita, &mut cond, esquerda).map_err(falha)?;
    }
    Ok(tabela)
}

/// `Vendas v LEFT JOIN Clientes c ON …` → `[(false, "Vendas v"), (true, "Clientes c ON …")]` (o `true` é LEFT).
fn partes_do_from(texto: &str) -> Vec<(bool, String)> {
    let mut saida = Vec::new();
    let mut resto = texto;
    let mut esquerda = false;
    while let Some(i) = achar_palavra(resto, &["join"]) {
        let antes = resto[..i].trim_end();
        let (antes, proximo_e_left) = tirar_tipo_de_join(antes);
        saida.push((esquerda, antes.to_string()));
        esquerda = proximo_e_left;
        resto = &resto[i + 4..];
    }
    saida.push((esquerda, resto.trim().to_string()));
    saida
}

/// Tira `INNER`, `LEFT` ou `LEFT OUTER` do fim do pedaço antes de um JOIN; diz se era LEFT.
fn ultima_palavra(t: &str) -> (&str, &str) {
    t.rsplit_once(char::is_whitespace).map_or(("", t), |(a, b)| (a.trim_end(), b))
}

fn tirar_tipo_de_join(antes: &str) -> (&str, bool) {
    let ultima = ultima_palavra;
    let (a, p) = ultima(antes);
    if p.eq_ignore_ascii_case("inner") { return (a, false); }
    if p.eq_ignore_ascii_case("left") { return (a, true); }
    if p.eq_ignore_ascii_case("outer") {
        let (a2, p2) = ultima(a);
        if p2.eq_ignore_ascii_case("left") { return (a2, true); }
    }
    (antes, false)
}

/// `Vendas v`, `Vendas AS v`, `'Aba 2'!A:D d` → (fonte, apelido). O apelido é a última palavra fora de aspas.
fn fonte_e_apelido(texto: &str) -> (&str, Option<&str>) {
    let t = texto.trim();
    let mut aspas = false;
    let mut corte = None;
    for (i, c) in t.char_indices() {
        if c == '\'' { aspas = !aspas; }
        if c.is_whitespace() && !aspas { corte = Some(i); }
    }
    let Some(i) = corte else { return (t, None) };
    let apelido = t[i..].trim();
    let fonte = t[..i].trim_end();
    let fonte = fonte.strip_suffix(" as").or_else(|| fonte.strip_suffix(" AS")).or_else(|| fonte.strip_suffix(" As")).unwrap_or(fonte).trim_end();
    if apelido.chars().all(|c| c.is_alphanumeric() || c == '_') { (fonte, Some(apelido)) } else { (t, None) }
}

/// Uma fonte com apelido opcional; os nomes que qualificam as colunas dela.
fn ler_uma(texto: Option<&str>, dados: &[Node], ev: &Evaluator<'_>) -> Result<Tabela, CellError> {
    let (fonte, apelido) = texto.map_or((None, None), |t| { let (f, a) = fonte_e_apelido(t); (Some(f), a) });
    let mut tabela = ler_fonte_simples(fonte, dados, ev)?;
    let mut nomes: Vec<String> = apelido.map(dobrar).into_iter().collect();
    // Nome de tabela ou de aba (`Vendas`, `Dados!A:D` → `dados`) também qualifica.
    if let Some(f) = fonte {
        let base = f.rsplit_once('!').map_or(f, |(aba, _)| aba).trim_matches('\'');
        if base.chars().all(|c| c.is_alphanumeric() || c == '_' || c == ' ') { nomes.push(dobrar(base)); }
    }
    tabela.prefixos = vec![nomes; tabela.titulos.len()];
    Ok(tabela)
}

/// `esquerda JOIN direita ON cond`. Igualdade entre uma coluna de cada lado vai por tabela de espalhamento
/// (sem isso, 10 mil × 10 mil linhas seriam 100 milhões de comparações); outra condição, linha a linha.
fn juntar(esq: Tabela, dir: Tabela, cond: &mut Expr, left: bool) -> Result<Tabela, String> {
    let largura_esq = esq.titulos.len();
    let largura_dir = dir.titulos.len();
    let mut juntos = Tabela {
        titulos: esq.titulos.iter().chain(&dir.titulos).cloned().collect(),
        linhas: Vec::new(),
        prefixos: esq.prefixos.iter().chain(&dir.prefixos).cloned().collect(),
    };
    resolver(cond, &juntos)?;
    let chave = |v: &Value| -> Option<String> {
        match v {
            Value::Number(n) => Some(format!("n{n}")),
            Value::Text(t) => Some(format!("t{}", dobrar(t))),
            // Na comparação do =SQL o lógico vale 1/0.
            Value::Bool(b) => Some(format!("n{}", u8::from(*b))),
            _ => None,
        }
    };
    let igualdade = match cond {
        Expr::Bin(op, a, b) if op == "=" => match (a.as_ref(), b.as_ref()) {
            (Expr::Indice(x), Expr::Indice(y)) if *x < largura_esq && *y >= largura_esq => Some((*x, *y - largura_esq)),
            (Expr::Indice(x), Expr::Indice(y)) if *y < largura_esq && *x >= largura_esq => Some((*y, *x - largura_esq)),
            _ => None,
        },
        _ => None,
    };
    let mut indice: std::collections::HashMap<String, Vec<usize>> = std::collections::HashMap::new();
    if let Some((_, d)) = igualdade {
        for (k, l) in dir.linhas.iter().enumerate() {
            if let Some(c) = l.get(d).and_then(chave) { indice.entry(c).or_default().push(k); }
        }
    }
    let todas: Vec<usize> = (0..dir.linhas.len()).collect();
    let mut linhas = Vec::new();
    for l in &esq.linhas {
        let candidatas: &[usize] = match igualdade {
            Some((e, _)) => l.get(e).and_then(chave).and_then(|c| indice.get(&c)).map_or(&[], Vec::as_slice),
            None => &todas,
        };
        let mut achou = false;
        for &k in candidatas {
            let mut linha = l.clone();
            linha.resize(largura_esq, Value::Empty);
            linha.extend(dir.linhas[k].iter().cloned());
            linha.resize(largura_esq + largura_dir, Value::Empty);
            if igualdade.is_some() || verdade(&avaliar(cond, &juntos, &linha, &[])?) {
                achou = true;
                linhas.push(linha);
            }
        }
        if left && !achou {
            let mut linha = l.clone();
            linha.resize(largura_esq + largura_dir, Value::Empty);
            linhas.push(linha);
        }
    }
    juntos.linhas = linhas;
    Ok(juntos)
}

fn ler_fonte_simples(fonte: Option<&str>, dados: &[Node], ev: &Evaluator<'_>) -> Result<Tabela, CellError> {
    let argumento = |i: usize| -> Result<Vec<Vec<Value>>, CellError> {
        let no = dados.get(i).ok_or_else(|| falha(crate::trf!("SQL: falta o intervalo t{}", i + 1)))?;
        Ok(match node_rect(no, ev) {
            Some(r) => ler_retangulo(&r, ev),
            None => match ev.eval_array(no) {
                Computed::Matrix(m) => m.rows().to_vec(),
                c => vec![vec![c.scalar()]],
            },
        })
    };
    let matriz = match fonte.map(str::trim).filter(|f| !f.is_empty()) {
        None => argumento(0)?,
        Some(f) if f == "?" => argumento(0)?,
        // `starts_with` e não `f[..1]`: fonte que começa com acento (`ção`) partia o caractere e derrubava o app.
        Some(f) if f.starts_with(['t', 'T']) && f[1..].parse::<usize>().is_ok_and(|n| n >= 1) =>
            argumento(f[1..].parse::<usize>().unwrap_or(1) - 1)?,
        Some(f) => {
            let invalida = || falha(crate::trf!("SQL: \"{f}\" não é um intervalo nem uma tabela"));
            let no = crate::formula::parser::parse_formula(f).map_err(|_| invalida())?;
            let r = node_rect(&no, ev).ok_or_else(invalida)?;
            ler_retangulo(&r, ev)
        }
    };
    let mut linhas = matriz.into_iter();
    let titulos = linhas.next().unwrap_or_default().iter().map(to_text).collect();
    // Linha toda vazia não é registro (o fim de uma coluna inteira, A:D).
    let linhas = linhas.filter(|l| l.iter().any(|v| !matches!(v, Value::Empty))).collect();
    Ok(Tabela { titulos, linhas, prefixos: Vec::new() })
}

/// Os valores do retângulo, parando na última linha usada da aba (coluna inteira não lê 1 milhão de vazias).
fn ler_retangulo(r: &Rect, ev: &Evaluator<'_>) -> Vec<Vec<Value>> {
    let r1 = ev.ctx.ultima_linha_usada(r.sheet.as_deref()).map_or(r.r1, |u| r.r1.min(u.max(r.r0)));
    (r.r0..=r1).map(|l| (r.c0..=r.c1).map(|c| ev.ctx.get_value(l, c, r.sheet.as_deref())).collect()).collect()
}

// ------------------------------------------------------------------ leitura do SQL

#[derive(Debug, Clone, PartialEq)]
enum Tok { Palavra(String), Coluna(String), Texto(String), Num(f64), Simb(String) }

#[derive(Debug, Clone)]
enum Expr {
    Valor(Value),
    Coluna(String),
    /// A coluna já achada no cabeçalho (ver [`resolver`]).
    Indice(usize),
    Agregada(Agg, Option<Box<Expr>>),
    Bin(String, Box<Expr>, Box<Expr>),
    Nao(Box<Expr>),
    Neg(Box<Expr>),
    Nulo(Box<Expr>, bool),
    Em(Box<Expr>, Vec<Expr>),
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Agg { Soma, Conta, Media, Min, Max }

fn agregacao(nome: &str) -> Option<Agg> {
    Some(match nome.to_lowercase().as_str() {
        "sum" | "soma" => Agg::Soma,
        "count" | "cont" | "contar" => Agg::Conta,
        "avg" | "media" | "média" => Agg::Media,
        "min" => Agg::Min,
        "max" => Agg::Max,
        _ => return None,
    })
}

struct Item { expr: Expr, nome: String }

struct Consulta {
    distinto: bool,
    itens: Option<Vec<Item>>,
    onde: Option<Expr>,
    grupo: Vec<Expr>,
    ordem: Vec<(Tok, bool)>,
    limite: Option<usize>,
}

struct Leitor { toks: Vec<Tok>, i: usize, fonte: Vec<String> }

impl Leitor {
    fn novo(q: &str) -> Result<Self, String> {
        let mut toks = Vec::new();
        let mut fonte = Vec::new();
        let c: Vec<char> = q.chars().collect();
        let mut i = 0;
        while i < c.len() {
            let ch = c[i];
            let inicio = i;
            if ch.is_whitespace() { i += 1; continue; }
            let tok = if ch == '\'' || ch == '"' || ch == '[' {
                let fecha = if ch == '[' { ']' } else { ch };
                let mut s = String::new();
                i += 1;
                loop {
                    match c.get(i) {
                        None => return Err(crate::tr!("SQL: aspas sem fechar").into()),
                        Some(&x) if x == fecha && c.get(i + 1) == Some(&fecha) && fecha == '\'' => { s.push(x); i += 2; }
                        Some(&x) if x == fecha => { i += 1; break; }
                        Some(&x) => { s.push(x); i += 1; }
                    }
                }
                if ch == '\'' { Tok::Texto(s) } else { Tok::Coluna(s) }
            } else if ch.is_ascii_digit() || (ch == '.' && c.get(i + 1).is_some_and(char::is_ascii_digit)) {
                while i < c.len() && (c[i].is_ascii_digit() || c[i] == '.') { i += 1; }
                let s: String = c[inicio..i].iter().collect();
                Tok::Num(s.parse().map_err(|_| crate::trf!("SQL: número inválido: {s}"))?)
            } else if ch == '#' {
                i += 1;
                while i < c.len() && c[i].is_ascii_digit() { i += 1; }
                Tok::Coluna(c[inicio..i].iter().collect())
            } else if ch.is_alphanumeric() || ch == '_' {
                while i < c.len() && (c[i].is_alphanumeric() || c[i] == '_' || c[i] == '.') { i += 1; }
                Tok::Palavra(c[inicio..i].iter().collect())
            } else {
                let dois: String = c[i..(i + 2).min(c.len())].iter().collect();
                if ["<>", "!=", "<=", ">="].contains(&dois.as_str()) { i += 2; Tok::Simb(dois) } else {
                    if !"=<>(),*+-/".contains(ch) { return Err(crate::trf!("SQL: caractere inesperado: {ch}")); }
                    i += 1;
                    Tok::Simb(ch.to_string())
                }
            };
            fonte.push(c[inicio..i].iter().collect::<String>());
            toks.push(tok);
        }
        Ok(Leitor { toks, i: 0, fonte })
    }

    fn olhar(&self) -> Option<&Tok> { self.toks.get(self.i) }
    fn e_palavra(&self, p: &str) -> bool { matches!(self.olhar(), Some(Tok::Palavra(w)) if w.eq_ignore_ascii_case(p)) }
    fn e_simb(&self, s: &str) -> bool { matches!(self.olhar(), Some(Tok::Simb(x)) if x == s) }
    fn comer_palavra(&mut self, p: &str) -> bool { let sim = self.e_palavra(p); if sim { self.i += 1; } sim }
    fn comer_simb(&mut self, s: &str) -> bool { let sim = self.e_simb(s); if sim { self.i += 1; } sim }
    fn esperar_palavra(&mut self, p: &str) -> Result<(), String> {
        if self.comer_palavra(p) { Ok(()) } else { Err(crate::trf!("SQL: esperava {p}")) }
    }
    fn esperar_simb(&mut self, s: &str) -> Result<(), String> {
        if self.comer_simb(s) { Ok(()) } else { Err(crate::trf!("SQL: esperava {s}")) }
    }

    fn consulta(mut self) -> Result<Consulta, String> {
        self.esperar_palavra("select")?;
        let distinto = self.comer_palavra("distinct");
        let itens = if self.comer_simb("*") { None } else {
            let mut v = Vec::new();
            loop {
                let ini = self.i;
                let expr = self.expr()?;
                let nome = if self.comer_palavra("as") {
                    match self.toks.get(self.i).cloned() {
                        Some(Tok::Palavra(n) | Tok::Coluna(n) | Tok::Texto(n)) => { self.i += 1; n }
                        _ => return Err(crate::tr!("SQL: falta o nome depois de AS").into()),
                    }
                } else {
                    let texto = self.fonte[ini..self.i].join("");
                    // `v.preco` sozinho vira a coluna `preco` (como nos bancos de dados).
                    match &expr { Expr::Coluna(_) => texto.rsplit_once('.').filter(|(_, c)| !c.is_empty()).map_or(texto.clone(), |(_, c)| c.to_string()), _ => texto }
                };
                v.push(Item { expr, nome });
                if !self.comer_simb(",") { break; }
            }
            Some(v)
        };
        let onde = if self.comer_palavra("where") { Some(self.expr()?) } else { None };
        let mut grupo = Vec::new();
        if self.comer_palavra("group") {
            self.esperar_palavra("by")?;
            loop { grupo.push(self.primario()?); if !self.comer_simb(",") { break; } }
        }
        let mut ordem = Vec::new();
        if self.comer_palavra("order") {
            self.esperar_palavra("by")?;
            loop {
                let t = self.toks.get(self.i).cloned().ok_or_else(|| crate::tr!("SQL: falta a coluna do ORDER BY").to_string())?;
                self.i += 1;
                let desc = if self.comer_palavra("desc") { true } else { self.comer_palavra("asc"); false };
                ordem.push((t, desc));
                if !self.comer_simb(",") { break; }
            }
        }
        let limite = if self.comer_palavra("limit") {
            match self.toks.get(self.i).cloned() {
                Some(Tok::Num(n)) if n >= 0.0 => { self.i += 1; Some(n as usize) }
                _ => return Err(crate::tr!("SQL: LIMIT pede um número").into()),
            }
        } else { None };
        if let Some(sobra) = self.fonte.get(self.i) {
            return Err(crate::trf!("SQL: não entendi \"{sobra}\""));
        }
        Ok(Consulta { distinto, itens, onde, grupo, ordem, limite })
    }

    fn expr(&mut self) -> Result<Expr, String> {
        let mut e = self.e_()?;
        while self.comer_palavra("or") { e = Expr::Bin("or".into(), Box::new(e), Box::new(self.e_()?)); }
        Ok(e)
    }
    fn e_(&mut self) -> Result<Expr, String> {
        let mut e = self.nao()?;
        while self.comer_palavra("and") { e = Expr::Bin("and".into(), Box::new(e), Box::new(self.nao()?)); }
        Ok(e)
    }
    fn nao(&mut self) -> Result<Expr, String> {
        if self.comer_palavra("not") { return Ok(Expr::Nao(Box::new(self.nao()?))); }
        self.comparacao()
    }
    fn comparacao(&mut self) -> Result<Expr, String> {
        let a = self.soma()?;
        for op in ["=", "<>", "!=", "<=", ">=", "<", ">"] {
            if self.comer_simb(op) {
                let op = if op == "!=" { "<>" } else { op };
                return Ok(Expr::Bin(op.into(), Box::new(a), Box::new(self.soma()?)));
            }
        }
        if self.comer_palavra("like") { return Ok(Expr::Bin("like".into(), Box::new(a), Box::new(self.soma()?))); }
        if self.comer_palavra("is") {
            let nao = self.comer_palavra("not");
            self.esperar_palavra("null")?;
            return Ok(Expr::Nulo(Box::new(a), nao));
        }
        let negado = self.e_palavra("not") && matches!(self.toks.get(self.i + 1), Some(Tok::Palavra(w)) if w.eq_ignore_ascii_case("in"));
        if negado { self.i += 1; }
        if self.comer_palavra("in") {
            self.esperar_simb("(")?;
            let mut lista = Vec::new();
            loop { lista.push(self.soma()?); if !self.comer_simb(",") { break; } }
            self.esperar_simb(")")?;
            let em = Expr::Em(Box::new(a), lista);
            return Ok(if negado { Expr::Nao(Box::new(em)) } else { em });
        }
        Ok(a)
    }
    fn soma(&mut self) -> Result<Expr, String> {
        let mut e = self.produto()?;
        loop {
            let op = if self.comer_simb("+") { "+" } else if self.comer_simb("-") { "-" } else { break };
            e = Expr::Bin(op.into(), Box::new(e), Box::new(self.produto()?));
        }
        Ok(e)
    }
    fn produto(&mut self) -> Result<Expr, String> {
        let mut e = self.unario()?;
        loop {
            let op = if self.comer_simb("*") { "*" } else if self.comer_simb("/") { "/" } else { break };
            e = Expr::Bin(op.into(), Box::new(e), Box::new(self.unario()?));
        }
        Ok(e)
    }
    fn unario(&mut self) -> Result<Expr, String> {
        if self.comer_simb("-") { return Ok(Expr::Neg(Box::new(self.unario()?))); }
        self.primario()
    }
    fn primario(&mut self) -> Result<Expr, String> {
        let t = self.toks.get(self.i).cloned().ok_or_else(|| crate::tr!("SQL: a consulta acabou no meio").to_string())?;
        self.i += 1;
        Ok(match t {
            Tok::Num(n) => Expr::Valor(Value::Number(n)),
            Tok::Texto(s) => Expr::Valor(Value::Text(s)),
            Tok::Coluna(c) => Expr::Coluna(c),
            Tok::Simb(s) if s == "(" => { let e = self.expr()?; self.esperar_simb(")")?; e }
            Tok::Palavra(w) => {
                if let Some(f) = agregacao(&w).filter(|_| self.e_simb("(")) {
                    self.i += 1;
                    let arg = if self.comer_simb("*") { None } else { Some(Box::new(self.expr()?)) };
                    self.esperar_simb(")")?;
                    Expr::Agregada(f, arg)
                } else {
                    match w.to_lowercase().as_str() {
                        "true" | "verdadeiro" => Expr::Valor(Value::Bool(true)),
                        "false" | "falso" => Expr::Valor(Value::Bool(false)),
                        "null" => Expr::Valor(Value::Empty),
                        _ => Expr::Coluna(w),
                    }
                }
            }
            Tok::Simb(s) => return Err(crate::trf!("SQL: não entendi \"{s}\"")),
        })
    }
}

// ------------------------------------------------------------------ execução

fn dobrar(t: &str) -> String {
    t.trim().chars().flat_map(char::to_lowercase).map(crate::formula::assistente::sem_acento).collect()
}

fn coluna(tabela: &Tabela, nome: &str) -> Result<usize, String> {
    if let Some(n) = nome.strip_prefix('#').and_then(|n| n.parse::<usize>().ok()) {
        if (1..=tabela.titulos.len()).contains(&n) { return Ok(n - 1); }
    }
    // `v.preco`: só as colunas da fonte `v`. Título com ponto (`Nº.`) sem fonte com esse nome vale inteiro.
    let qualificada = nome.rsplit_once('.').map(|(p, c)| (dobrar(p), c))
        .filter(|(p, c)| !c.is_empty() && tabela.prefixos.iter().any(|ps| ps.contains(p)));
    let (prefixo, nome_col) = match &qualificada { Some((p, c)) => (Some(p), *c), None => (None, nome) };
    let alvo = dobrar(nome_col);
    let achadas: Vec<usize> = tabela.titulos.iter().enumerate()
        .filter(|(i, t)| dobrar(t) == alvo && prefixo.is_none_or(|p| tabela.prefixos.get(*i).is_some_and(|ps| ps.contains(p))))
        .map(|(i, _)| i).collect();
    match achadas.as_slice() {
        [i] => Ok(*i),
        [] => Err(crate::trf!("SQL: coluna \"{nome}\" não existe no cabeçalho")),
        // Numa fonte só, títulos repetidos: o primeiro, como antes.
        [i, ..] if tabela.prefixos.iter().all(|p| p == &tabela.prefixos[0]) => Ok(*i),
        _ => Err(crate::trf!("SQL: a coluna \"{nome}\" existe em mais de uma tabela; escreva tabela.{nome}")),
    }
}

fn comparar(a: &Value, b: &Value) -> Option<Ordering> {
    match (a, b) {
        (Value::Empty, _) | (_, Value::Empty) | (Value::Error(_), _) | (_, Value::Error(_)) => None,
        (Value::Text(x), Value::Text(y)) => Some(dobrar(x).cmp(&dobrar(y))),
        (Value::Text(_), _) | (_, Value::Text(_)) => None,
        _ => to_number(a).ok()?.partial_cmp(&to_number(b).ok()?),
    }
}

fn verdade(v: &Value) -> bool {
    match v { Value::Bool(b) => *b, Value::Number(n) => *n != 0.0, _ => false }
}

/// `LIKE`: `%` e `_` viram o `*` e o `?` do casador de curingas (dois ponteiros, sem explodir com muitos `%`).
fn parecido(texto: &str, padrao: &str) -> bool {
    let curinga: String = dobrar(padrao).chars().map(|c| match c {
        '%' => "*".to_owned(),
        '_' => "?".to_owned(),
        '*' | '?' => format!("~{c}"),
        c => c.to_string(),
    }).collect();
    let t: Vec<char> = dobrar(texto).chars().collect();
    crate::funcoes::fn_helpers::combina_chars(&crate::funcoes::fn_helpers::compilar_curinga(&curinga), &t, true)
}

/// Valor da expressão numa linha (`grupo`: as linhas do grupo, para as agregadas).
fn avaliar(e: &Expr, t: &Tabela, linha: &[Value], grupo: &[&Vec<Value>]) -> Result<Value, String> {
    Ok(match e {
        Expr::Valor(v) => v.clone(),
        Expr::Coluna(c) => linha.get(coluna(t, c)?).cloned().unwrap_or(Value::Empty),
        Expr::Indice(i) => linha.get(*i).cloned().unwrap_or(Value::Empty),
        Expr::Neg(a) => match to_number(&avaliar(a, t, linha, grupo)?) { Ok(n) => Value::Number(-n), Err(_) => Value::Empty },
        Expr::Nao(a) => Value::Bool(!verdade(&avaliar(a, t, linha, grupo)?)),
        Expr::Nulo(a, nao) => Value::Bool(matches!(avaliar(a, t, linha, grupo)?, Value::Empty) != *nao),
        Expr::Em(a, lista) => {
            let v = avaliar(a, t, linha, grupo)?;
            let mut achou = false;
            for x in lista { achou |= comparar(&v, &avaliar(x, t, linha, grupo)?) == Some(Ordering::Equal); }
            Value::Bool(achou)
        }
        Expr::Agregada(f, arg) => {
            let valores: Vec<Value> = match arg {
                None => grupo.iter().map(|_| Value::Number(1.0)).collect(),
                Some(a) => grupo.iter().map(|l| avaliar(a, t, l, grupo)).collect::<Result<_, _>>()?,
            };
            let nums: Vec<f64> = valores.iter().filter_map(|v| match v { Value::Number(n) => Some(*n), _ => None }).collect();
            match f {
                Agg::Conta => Value::Number(valores.iter().filter(|v| !matches!(v, Value::Empty)).count() as f64),
                Agg::Soma => Value::Number(nums.iter().sum()),
                Agg::Media if nums.is_empty() => Value::erro(ErrorCode::Div0),
                Agg::Media => Value::Number(nums.iter().sum::<f64>() / nums.len() as f64),
                Agg::Min => nums.iter().copied().reduce(f64::min).map_or(Value::Empty, Value::Number),
                Agg::Max => nums.iter().copied().reduce(f64::max).map_or(Value::Empty, Value::Number),
            }
        }
        Expr::Bin(op, a, b) => {
            let (x, y) = (avaliar(a, t, linha, grupo)?, avaliar(b, t, linha, grupo)?);
            match op.as_str() {
                "and" => Value::Bool(verdade(&x) && verdade(&y)),
                "or" => Value::Bool(verdade(&x) || verdade(&y)),
                "like" => Value::Bool(matches!((&x, &y), (Value::Text(_) | Value::Number(_), Value::Text(p)) if parecido(&to_text(&x), p))),
                "+" | "-" | "*" | "/" => match (to_number(&x), to_number(&y)) {
                    (Ok(m), Ok(n)) => match op.as_str() {
                        "+" => Value::Number(m + n),
                        "-" => Value::Number(m - n),
                        "*" => Value::Number(m * n),
                        _ if n == 0.0 => Value::erro(ErrorCode::Div0),
                        _ => Value::Number(m / n),
                    },
                    _ => Value::erro(ErrorCode::Value),
                },
                _ => {
                    let o = comparar(&x, &y);
                    Value::Bool(match op.as_str() {
                        "=" => o == Some(Ordering::Equal),
                        "<>" => o.is_some_and(|o| o != Ordering::Equal),
                        "<" => o == Some(Ordering::Less),
                        ">" => o == Some(Ordering::Greater),
                        "<=" => matches!(o, Some(Ordering::Less | Ordering::Equal)),
                        _ => matches!(o, Some(Ordering::Greater | Ordering::Equal)),
                    })
                }
            }
        }
    })
}

/// Troca cada coluna pelo número dela no cabeçalho, uma vez por consulta (procurar o título em cada
/// linha passava os títulos para minúscula milhões de vezes).
fn resolver(e: &mut Expr, t: &Tabela) -> Result<(), String> {
    match e {
        Expr::Coluna(c) => *e = Expr::Indice(coluna(t, c)?),
        Expr::Agregada(_, Some(a)) | Expr::Nao(a) | Expr::Neg(a) | Expr::Nulo(a, _) => resolver(a, t)?,
        Expr::Bin(_, a, b) => { resolver(a, t)?; resolver(b, t)?; }
        Expr::Em(a, l) => { resolver(a, t)?; for x in l { resolver(x, t)?; } }
        _ => {}
    }
    Ok(())
}

fn tem_agregada(e: &Expr) -> bool {
    match e {
        Expr::Agregada(..) => true,
        Expr::Bin(_, a, b) => tem_agregada(a) || tem_agregada(b),
        Expr::Nao(a) | Expr::Neg(a) | Expr::Nulo(a, _) => tem_agregada(a),
        Expr::Em(a, l) => tem_agregada(a) || l.iter().any(tem_agregada),
        _ => false,
    }
}

/// O resultado com o cabeçalho na primeira linha.
fn executar(q: &Consulta, t: &Tabela) -> Result<Vec<Vec<Value>>, String> {
    let mut onde = q.onde.clone();
    if let Some(c) = &mut onde { resolver(c, t)?; }
    let mut passam: Vec<&Vec<Value>> = Vec::new();
    for l in &t.linhas {
        if match &onde { Some(c) => verdade(&avaliar(c, t, l, &[])?), None => true } { passam.push(l); }
    }
    let mut itens: Vec<Item> = match &q.itens {
        Some(v) => v.iter().map(|i| Item { expr: i.expr.clone(), nome: i.nome.clone() }).collect(),
        None => (0..t.titulos.len()).map(|i| Item { expr: Expr::Indice(i), nome: t.titulos[i].clone() }).collect(),
    };
    for i in &mut itens { resolver(&mut i.expr, t)?; }
    let mut grupo = q.grupo.clone();
    for g in &mut grupo { resolver(g, t)?; }
    let agrupa = !grupo.is_empty() || itens.iter().any(|i| tem_agregada(&i.expr));
    let mut saida: Vec<Vec<Value>> = Vec::new();
    if agrupa {
        // Grupos na ordem em que aparecem (como o GROUPBY sem classificar).
        let mut chaves: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
        let mut grupos: Vec<Vec<&Vec<Value>>> = Vec::new();
        for l in passam {
            let chave = grupo.iter().map(|g| avaliar(g, t, l, &[]).map(|v| dobrar(&to_text(&v))))
                .collect::<Result<Vec<_>, _>>()?.join("\u{0}");
            let i = *chaves.entry(chave).or_insert_with(|| { grupos.push(Vec::new()); grupos.len() - 1 });
            grupos[i].push(l);
        }
        if grupos.is_empty() && grupo.is_empty() { grupos.push(Vec::new()); }
        for g in &grupos {
            let primeira = g.first().map(|l| l.as_slice()).unwrap_or(&[]);
            saida.push(itens.iter().map(|i| avaliar(&i.expr, t, primeira, g)).collect::<Result<_, _>>()?);
        }
    } else {
        for l in passam {
            saida.push(itens.iter().map(|i| avaliar(&i.expr, t, l, &[])).collect::<Result<_, _>>()?);
        }
    }
    if q.distinto {
        let mut vistas = std::collections::HashSet::new();
        saida.retain(|l| vistas.insert(l.iter().map(|v| dobrar(&to_text(v))).collect::<Vec<_>>().join("\u{0}")));
    }
    if !q.ordem.is_empty() {
        let nomes: Vec<String> = itens.iter().map(|i| dobrar(&i.nome)).collect();
        let mut chaves = Vec::new();
        for (tok, desc) in &q.ordem {
            let i = match tok {
                Tok::Num(n) if *n >= 1.0 && (*n as usize) <= itens.len() => *n as usize - 1,
                Tok::Palavra(n) | Tok::Coluna(n) => nomes.iter().position(|x| *x == dobrar(n))
                    .or_else(|| coluna(t, n).ok().and_then(|c| itens.iter().position(|i| matches!(&i.expr, Expr::Indice(x) if *x == c))))
                    .ok_or_else(|| crate::trf!("SQL: ORDER BY {n}: a coluna precisa estar no SELECT"))?,
                _ => return Err(crate::tr!("SQL: ORDER BY pede uma coluna do SELECT").into()),
            };
            chaves.push((i, *desc));
        }
        let tipo = |v: &Value| match v { Value::Number(_) | Value::Bool(_) => 0, Value::Text(_) => 1, _ => 2 };
        saida.sort_by(|a, b| {
            for &(i, desc) in &chaves {
                // Vazio por último, como no Excel.
                let o = match (&a[i], &b[i]) {
                    (Value::Empty, Value::Empty) => Ordering::Equal,
                    (Value::Empty, _) => return Ordering::Greater,
                    (_, Value::Empty) => return Ordering::Less,
                    // Sem comparação direta (número × texto, erro), o tipo decide antes do texto: só o texto
                    // não é transitivo (10 < "5" < 9 < 10) e o `sort_by` entra em pânico.
                    (x, y) => comparar(x, y).unwrap_or_else(|| tipo(x).cmp(&tipo(y)).then_with(|| to_text(x).cmp(&to_text(y)))),
                };
                if o != Ordering::Equal { return if desc { o.reverse() } else { o }; }
            }
            Ordering::Equal
        });
    }
    if let Some(n) = q.limite { saida.truncate(n); }
    let mut tudo = vec![itens.iter().map(|i| Value::Text(i.nome.clone())).collect::<Vec<_>>()];
    tudo.extend(saida);
    Ok(tudo)
}

#[cfg(test)]
mod testes {
    #[test]
    fn from_com_aba_entre_aspas_simples_le_a_outra_aba() {
        let mut w = crate::planilha::workbook::Workbook::new();
        let d = w.criar_aba("Dados");
        for (r, (a, b)) in [("Produto", "Preço"), ("Prego", "2"), ("Martelo", "40")].iter().enumerate() {
            w.escrever_celula(d, r as u32, 0, (*a).into());
            w.escrever_celula(d, r as u32, 1, (*b).into());
        }
        for f in ["=SQL(\"SELECT * FROM 'Dados'!A1:B3 WHERE Preço > 10\")", "=SQL(\"SELECT * FROM Dados!A1:B3 WHERE Preço > 10\")"] {
            w.escrever_celula(0, 0, 0, f.into());
            assert_eq!(w.valor(0, 1, 0), Value::Text("Martelo".into()), "{f}: {:?}", w.valor(0, 0, 0));
        }
        // Outra edição na mesma aba recalcula a SQL (volátil): continua lendo a outra aba.
        w.escrever_celula(0, 9, 9, "1".into());
        assert_eq!(w.valor(0, 1, 0), Value::Text("Martelo".into()));
        w.escrever_celula(0, 9, 9, "=SQL(\"SELECT * FROM 'Dados'!A1:B3 WHERE Preço > 10\")".into());
        assert_eq!(w.valor(0, 10, 9), Value::Text("Martelo".into()), "a segunda: {:?}", w.valor(0, 9, 9));
        // Lida sem a pasta (a barra fx fazia assim), a âncora não guarda o #REF! da outra aba.
        w.escrever_celula(0, 0, 0, "=SQL(\"SELECT * FROM 'Dados'!A1:B3 WHERE Preço > 10\")".into());
        let _ = w.aba(0).unwrap().sheet.get_value(0, 0);
        assert_eq!(w.valor(0, 1, 0), Value::Text("Martelo".into()), "lida sem a pasta: {:?}", w.valor(0, 0, 0));
        w.calcular_em_paralelo();
        assert_eq!(w.valor(0, 1, 0), Value::Text("Martelo".into()), "paralelo: {:?}", w.valor(0, 0, 0));
        assert_eq!(w.valor(0, 1, 0), Value::Text("Martelo".into()), "depois de outra edição: {:?}", w.valor(0, 0, 0));
    }

    use crate::planilha::sheet::Sheet;
    use crate::celulas::values::Value;

    fn folha() -> Sheet {
        let mut s = Sheet::new("Dados");
        let dados = [["Produto", "Categoria", "Valor"], ["Prego 2cm", "Pregos", "10"], ["Parafuso", "Parafusos", "4"],
            ["Prego 5cm", "Pregos", "6"], ["Martelo", "Ferramentas", "30"], ["Bucha", "Parafusos", "2"]];
        for (r, l) in dados.iter().enumerate() {
            for (c, v) in l.iter().enumerate() { s.set_cell(r as u32, c as u32, v); }
        }
        s
    }
    fn coluna_f(s: &Sheet, c: u32, n: u32) -> Vec<String> {
        (0..n).map(|r| crate::celulas::values::to_text(&s.get_value(r, c))).collect()
    }

    #[test]
    fn agrupa_soma_e_ordena() {
        let mut s = folha();
        s.set_cell(0, 5, "=SQL(\"SELECT Categoria, SUM(Valor) AS Total FROM A1:C6 GROUP BY Categoria ORDER BY Total DESC\")");
        assert_eq!(coluna_f(&s, 5, 5), ["Categoria", "Ferramentas", "Pregos", "Parafusos", ""]);
        assert_eq!(coluna_f(&s, 6, 4), ["Total", "30", "16", "6"]);
    }

    #[test]
    fn like_com_muitos_curingas_ordem_por_coluna_e_letra_que_muda_de_tamanho() {
        let mut s = folha();
        s.set_cell(7, 0, &"a".repeat(80));
        s.set_cell(7, 2, "1");
        // Recursivo, isto não terminava: cada `%` multiplicava as tentativas.
        let inicio = std::time::Instant::now();
        s.set_cell(0, 5, "=SQL(\"SELECT Produto FROM A1:C8 WHERE Produto LIKE '%a%a%a%a%a%a%a%a%a%b'\")");
        assert!(inicio.elapsed().as_secs() < 2);
        assert_eq!(coluna_f(&s, 5, 2), ["Produto", ""]);
        s.set_cell(0, 5, "=SQL(\"SELECT Produto FROM A1:C6 WHERE Produto LIKE 'p_ego%' ORDER BY Produto DESC\")");
        assert_eq!(coluna_f(&s, 5, 3), ["Produto", "Prego 5cm", "Prego 2cm"]);
        // `ẞ` vira `ß` (um byte a menos): o FROM saía cortado no lugar errado.
        s.set_cell(0, 5, "=SQL(\"SELECT Valor AS 'ẞ' FROM A1:C2\")");
        assert_eq!(coluna_f(&s, 5, 2), ["ẞ", "10"]);
    }

    /// SQL de verdade para ligar tabelas (a "chave estrangeira" do fadi123go): nome qualificado, apelido,
    /// INNER e LEFT JOIN, condição que não é igualdade, e o erro da coluna que existe nos dois lados.
    #[test]
    fn join_nomes_qualificados_e_apelidos() {
        let mut s = folha();
        // Categorias em E1:F4: nome e prazo.
        for (r, (a, b)) in [("Categoria", "Prazo"), ("Pregos", "2"), ("Parafusos", "5"), ("Serras", "9")].iter().enumerate() {
            s.set_cell(r as u32, 4, a);
            s.set_cell(r as u32, 5, b);
        }
        s.set_cell(0, 8, "=SQL(\"SELECT p.Produto, c.Prazo FROM A1:C6 p JOIN E1:F4 c ON p.Categoria = c.Categoria ORDER BY p.Produto\")");
        assert_eq!(coluna_f(&s, 8, 6), ["Produto", "Bucha", "Parafuso", "Prego 2cm", "Prego 5cm", ""]);
        assert_eq!(coluna_f(&s, 9, 5), ["Prazo", "5", "5", "2", "2"]);
        // LEFT JOIN: o Martelo (Ferramentas) não tem prazo e fica com vazio.
        s.set_cell(0, 8, "=SQL(\"SELECT p.Produto, c.Prazo FROM A1:C6 AS p LEFT OUTER JOIN E1:F4 AS c ON p.Categoria = c.Categoria WHERE c.Prazo IS NULL\")");
        assert_eq!(coluna_f(&s, 8, 3), ["Produto", "Martelo", ""]);
        // Condição que não é igualdade vai linha a linha.
        s.set_cell(0, 8, "=SQL(\"SELECT COUNT(*) FROM A1:C6 p JOIN E1:F4 c ON p.Valor > c.Prazo * 3\")");
        assert_eq!(coluna_f(&s, 8, 2), ["COUNT(*)", "4"]);
        // Categoria existe nos dois lados: sem qualificar, o erro diz o que fazer.
        s.set_cell(0, 8, "=SQL(\"SELECT Categoria FROM A1:C6 p JOIN E1:F4 c ON p.Categoria = c.Categoria\")");
        assert!(matches!(s.get_value(0, 8), Value::Error(_)));
        // Uma fonte só, qualificada pelo apelido.
        s.set_cell(0, 8, "=SQL(\"SELECT d.Produto FROM A1:C6 d WHERE d.Valor >= 10\")");
        assert_eq!(coluna_f(&s, 8, 4), ["Produto", "Prego 2cm", "Martelo", ""]);
    }

    #[test]
    fn where_like_in_e_coluna_por_posicao() {
        let mut s = folha();
        s.set_cell(0, 5, "=SQL(\"select produto from ? where produto like 'prego%' and #3 >= 6\"; A1:C6)");
        assert_eq!(coluna_f(&s, 5, 4), ["produto", "Prego 2cm", "Prego 5cm", ""]);
        s.set_cell(0, 7, "=SQL(\"SELECT COUNT(*) FROM A:C WHERE categoria IN ('Pregos','Parafusos')\")");
        assert_eq!(coluna_f(&s, 7, 2), ["COUNT(*)", "4"]);
    }

    #[test]
    fn forma_curta_devolve_o_valor() {
        let mut s = folha();
        s.set_cell(0, 5, "=SQL(\"sum valor where categoria = 'Pregos'\"; A1:C6)");
        assert_eq!(s.get_value(0, 5), Value::Number(16.0));
        s.set_cell(1, 5, "=SQL(\"valor where produto = 'Martelo'\"; A1:C6)");
        assert_eq!(s.get_value(1, 5), Value::Number(30.0));
        s.set_cell(2, 5, "=SQL(\"valor where produto = 'Serrote'\"; A1:C6)");
        assert!(matches!(s.get_value(2, 5), Value::Error(_)), "nada casa: #N/D");
    }

    #[test]
    fn erros_explicam_o_que_falta() {
        let mut s = folha();
        s.set_cell(0, 5, "=SQL(\"SELECT Preco FROM A1:C6\")");
        assert!(matches!(s.get_value(0, 5), Value::Error(_)));
        s.set_cell(1, 5, "=SQL(\"SELECT * FROM A1:C6 WHERE\")");
        assert!(matches!(s.get_value(1, 5), Value::Error(_)));
    }

    #[test]
    fn select_estrela_recalcula_quando_a_fonte_muda() {
        let mut s = folha();
        s.set_cell(0, 5, "=SQL(\"SELECT * FROM A1:C6 WHERE Valor > 20\")");
        assert_eq!(coluna_f(&s, 5, 3), ["Produto", "Martelo", ""]);
        s.set_cell(2, 2, "50");
        assert_eq!(coluna_f(&s, 5, 3), ["Produto", "Parafuso", "Martelo"], "volátil: acompanha a fonte");
    }
}
