//! Expressões: literais, nomes, chamadas e operadores. Com tipo conhecido sai o operador do
//! JavaScript (`a + b`, `a === b`); com Variant, a função `vba.*` que faz como o VBA.

use super::contexto::{Gerador, RefProc};
use crate::ovba::TipoDeModulo;
use super::funcoes::{constante, num, texto};
use super::tipos::{Motivo, Obj, Tipo, R, T, V};
use crate::sintaxe::{Arg, Expr, Op, TipoProc};

impl Gerador<'_> {
    /// Uma expressão como valor JS.
    pub fn valor(&mut self, e: &Expr) -> R<V> {
        match e {
            Expr::Num(n) => Ok(V::novo(num(*n), T::Num)),
            Expr::Texto(s) => Ok(V::novo(texto(s), T::Texto)),
            Expr::Data(d) => Ok(V::novo(format!("vba.{}({})", self.ajuda("cdate"), texto(&literal_de_data(d))), T::Num)),
            Expr::Bool(b) => Ok(V::novo(b.to_string(), T::Bool)),
            Expr::Nada | Expr::Nulo => Ok(V::novo("null", T::Obj)),
            Expr::Vazio => Ok(V::novo("undefined", T::Var)),
            // O parêntese do VBA some: a precedência decide se o JS precisa de um.
            Expr::Paren(x) => self.valor(x),
            Expr::Nome(n) => self.nome(n),
            Expr::Bin(op, a, b) => self.binario(*op, a, b),
            Expr::Neg(x) => {
                let v = self.valor(x)?;
                Ok(V::op(format!("-{}", if v.t == T::Num { v.em(15, true) } else { self.como_num(&v) }), T::Num, 15))
            }
            Expr::Nao(x) => {
                let v = self.valor(x)?;
                Ok(match v.t {
                    T::Num => V::op(format!("~{}", v.em(15, true)), T::Num, 15),
                    T::Bool => V::op(format!("!{}", v.em(15, true)), T::Bool, 15),
                    _ => V::op(format!("!{}", self.como_bool(&v)), T::Bool, 15),
                })
            }
            Expr::Novo(c) => match (self.criar_colecao(e), self.classe(c)) {
                (Some(js), _) => Ok(V::novo(js, T::Obj)),
                (None, Some(k)) => Ok(V::novo(self.criar_objeto(k), T::Obj)),
                (None, None) => Err(Motivo::novo(format!("New {c}"))),
            },
            Expr::TipoDe(..) => Err(Motivo::novo(feathersheet_core::tr!("TypeOf"))),
            Expr::Bang(..) => Err(Motivo::novo(feathersheet_core::tr!("acesso por nome (a!b)"))),
            Expr::Membro(..) | Expr::MembroDoCom(_) | Expr::Chamada(..) => self.composto(e),
        }
    }

    /// Converte vários argumentos (só os posicionais; nomeados vão por `argumentos_de`).
    pub fn valores(&mut self, args: &[Arg]) -> R<Vec<V>> {
        args.iter().map(|a| a.valor.as_ref().map_or_else(|| Ok(V::novo("undefined", T::Var)), |e| self.valor(e))).collect()
    }

    fn nome(&mut self, n: &str) -> R<V> {
        let chave = n.to_lowercase();
        if self.escopo.funcao.as_deref() == Some(chave.as_str()) {
            // Dentro da função, o nome dela é a variável do retorno.
            let t = self.tipo_do_retorno();
            return Ok(V::novo("$r", t));
        }
        if let Some(v) = self.var(n).or_else(|| self.global(n)) {
            return match &v.tipo {
                Tipo::Valor(t) => Ok(V::novo(v.js, if v.matriz { T::Matriz } else { *t })),
                Tipo::Faixa(_) => {
                    let f = self.faixa_da_var(&v);
                    self.valor_do_objeto(Obj::Faixa(f))
                }
                Tipo::Aba => Err(Motivo::novo(format!("a aba {n} usada como valor"))),
                Tipo::NovaPasta => Err(Motivo::novo(format!("a pasta {n} usada como valor"))),
                Tipo::Funcoes => Err(Motivo::novo(format!("WorksheetFunction ({n}) usada como valor"))),
                Tipo::Shell => Err(Motivo::novo(format!("WScript.Shell ({n}) usado como valor"))),
                Tipo::Word | Tipo::DocWord => Err(Motivo::novo(format!("o Word ({n}) usado como valor"))),
                Tipo::Colecao | Tipo::Objeto(_) => Ok(V::novo(v.js, T::Obj)),
                Tipo::Tabela => Err(Motivo::novo(format!("a tabela {n} usada como valor"))),
                Tipo::Impossivel(m) => Err(Motivo::novo(m.clone())),
            };
        }
        if let Some(r) = self.p.achar(self.modulo, n) {
            return self.chamar_proc(r, &[]);
        }
        if let Some(c) = self.controle_do_modulo(n) {
            return Ok(V::novo(format!("sheet.field({c:?}).value"), T::Var));
        }
        if let Some(c) = constante(n) {
            return Ok(c);
        }
        if let Some(v) = self.embutida_sem_args(n) {
            return Ok(v);
        }
        if matches!(chave.as_str(), "selection" | "activecell") {
            let o = self.objeto_por_nome_publico(n)?;
            return self.valor_do_objeto(o);
        }
        if self.p.codenames.contains_key(&chave) || matches!(chave.as_str(), "activesheet" | "application" | "thisworkbook" | "activeworkbook" | "worksheets" | "sheets") {
            return Err(Motivo::novo(format!("{n} usado como valor")));
        }
        // `[SUM(A1:A3)]`: o atalho do Evaluate (o léxico entrega o miolo dos colchetes como nome).
        if n.contains(|c: char| "():+-*/&,\"<>=".contains(c)) {
            return Ok(V::novo(format!("{}.evaluate({n:?})", self.atual), T::Var));
        }
        // VBA sem `Option Explicit`: nome desconhecido é uma variável que nasce vazia.
        self.escopo.implicitas.insert(chave);
        let js = self.declarar(n, Tipo::Valor(T::Var), false);
        Ok(V::novo(js, T::Var))
    }

    fn objeto_por_nome_publico(&mut self, n: &str) -> R<Obj> {
        self.objeto(&Expr::Nome(n.to_string()))
    }

    fn tipo_do_retorno(&self) -> T {
        self.escopo.vars.get("$r").map_or(T::Var, |v| match v.tipo {
            Tipo::Valor(t) => t,
            _ => T::Obj,
        })
    }

    /// Membro, chamada, índice de matriz.
    fn composto(&mut self, e: &Expr) -> R<V> {
        match e {
            Expr::Chamada(f, args) => self.chamada(f, args),
            Expr::Membro(base, nome) => self.membro(base, nome, &[]),
            Expr::MembroDoCom(nome) => {
                let o = self.com.last().cloned().ok_or_else(|| Motivo::novo(feathersheet_core::tr!("`.membro` fora de With")))??;
                self.propriedade(o, nome, &[])
            }
            _ => unreachable!("composto só recebe membro e chamada"),
        }
    }

    fn chamada(&mut self, f: &Expr, args: &[Arg]) -> R<V> {
        if let Some(js) = self.criar_colecao(&Expr::Chamada(Box::new(f.clone()), args.to_vec())) {
            return Ok(V::novo(js, T::Obj));
        }
        // `c(i)` / `d(k)`: o item.
        if let Some(js) = self.var_colecao(f) {
            return self.membro_colecao(&js, "item", args);
        }
        // `x.Exists(k)`: membro com argumentos, não o item do membro.
        if let Expr::Membro(b, n) = f {
            if let Some(base) = self.dinamico(b) {
                return self.membro_dinamico(&base, n, args);
            }
        }
        if let Some(base) = self.dinamico(f) {
            return self.item_dinamico(&base, args);
        }
        // `m(1)(2)`: item de matriz dentro de matriz (ou de dicionário) num `Variant`.
        if let Expr::Chamada(g, _) = f {
            let raiz_variant = match &**g {
                Expr::Nome(n) => match self.var(n).or_else(|| self.global(n)) {
                    Some(v) => v.matriz || matches!(v.tipo, Tipo::Valor(T::Var | T::Matriz)),
                    // `Split(s, ";")(1)`: o item direto da matriz que a função devolve.
                    None => self.p.achar(self.modulo, n).is_none() && matches!(n.to_lowercase().as_str(), "split" | "array" | "filter"),
                },
                _ => false,
            };
            if raiz_variant {
                let dentro = self.valor(f)?;
                return self.item_dinamico(&dentro.js, args);
            }
        }
        match f {
            Expr::Nome(n) => self.chamada_por_nome(n, args),
            Expr::Membro(base, nome) => self.membro(base, nome, args),
            Expr::MembroDoCom(nome) => {
                let o = self.com.last().cloned().ok_or_else(|| Motivo::novo(feathersheet_core::tr!("`.membro` fora de With")))??;
                self.propriedade(o, nome, args)
            }
            _ => {
                let o = self.objeto(&Expr::Chamada(Box::new(f.clone()), args.to_vec()))?;
                self.valor_do_objeto(o)
            }
        }
    }

    /// `CallByName(objeto, "Nome", tipo, args…)` com o nome fixo: (objeto, nome, tipo, args). O
    /// tipo é VbMethod 1, VbGet 2, VbLet 4 ou VbSet 8; a chamada vira a mesma coisa escrita direto.
    pub fn call_by_name(&mut self, args: &[Arg]) -> R<(Expr, String, i64, Vec<Arg>)> {
        let arg = |i: usize| args.get(i).and_then(|a| a.valor.clone());
        let o = arg(0).ok_or_else(|| Motivo::novo(feathersheet_core::tr!("CallByName sem objeto")))?;
        let Some(Expr::Texto(nome)) = arg(1) else {
            return Err(Motivo::novo(feathersheet_core::tr!("CallByName com o nome calculado (só nome fixo converte)")));
        };
        let tipo = match arg(2) {
            Some(Expr::Num(x)) => x as i64,
            Some(Expr::Nome(c)) => super::funcoes::valor_da_constante(&c).ok_or_else(|| Motivo::novo(format!("CallByName: tipo {c}")))?,
            _ => return Err(Motivo::novo(feathersheet_core::tr!("CallByName sem o tipo da chamada"))),
        };
        if ![1, 2, 4, 8].contains(&tipo) { return Err(Motivo::novo(format!("CallByName: tipo {tipo}"))); }
        Ok((o, nome, tipo, args.iter().skip(3).cloned().collect()))
    }

    fn chamada_por_nome(&mut self, n: &str, args: &[Arg]) -> R<V> {
        if n.eq_ignore_ascii_case("callbyname") && self.var(n).is_none() {
            let (o, nome, tipo, resto) = self.call_by_name(args)?;
            if tipo == 4 || tipo == 8 { return Err(Motivo::novo(feathersheet_core::tr!("CallByName VbLet/VbSet usado como valor"))); }
            let alvo = Expr::Membro(Box::new(o), nome);
            return self.valor(&if resto.is_empty() { alvo } else { Expr::Chamada(Box::new(alvo), resto) });
        }
        if let Some(v) = self.var(n).or_else(|| self.global(n)) {
            if v.matriz || matches!(v.tipo, Tipo::Valor(T::Var | T::Matriz)) {
                let vs = self.valores(args)?;
                // Chave de texto num Variant (`json("nome")`): é dicionário, não matriz.
                if !v.matriz && vs.iter().any(|a| a.t == T::Texto) {
                    return self.item_dinamico(&v.js, args);
                }
                let mut js = v.js.clone();
                for a in vs {
                    js.push_str(&format!("[{}]", if a.t == T::Num { a.js.clone() } else { self.como_num(&a) }));
                }
                return Ok(V::novo(js, T::Var));
            }
        }
        if let Some(r) = self.p.achar(self.modulo, n) {
            return self.chamar_proc(r, args);
        }
        if n.eq_ignore_ascii_case("intersect") || n.eq_ignore_ascii_case("union") {
            return self.interseccao(n, args);
        }
        if let Some(v) = self.tipo_de_objeto(n, args) {
            return Ok(v);
        }
        let vs = self.valores(args)?;
        if let Some(r) = self.embutida(n, &vs) {
            return r;
        }
        // `ShellExecute(0, "open", link, …)` (API do Windows declarada): abrir link no navegador.
        if n.to_lowercase().starts_with("shellexecute") && vs.len() >= 3 {
            let verbo = vs[1].js.trim_matches(|c| c == '"' || c == '\'' || c == '`').to_lowercase();
            if verbo == "open" || verbo.is_empty() || verbo == "null" {
                let alvo = self.como_texto(&vs[2]);
                // Mais que 32 é o "deu certo" do ShellExecute.
                return Ok(V::composto(format!("(app.openUrl({alvo}) ? 42 : 0)"), T::Num));
            }
        }
        if self.p.e_externa(n) {
            return Err(Motivo::novo(feathersheet_core::trf!("API do Windows ({n})")));
        }
        let o = self.objeto(&Expr::Chamada(Box::new(Expr::Nome(n.into())), args.to_vec())).map_err(|_| Motivo::novo(feathersheet_core::trf!("função {n} sem equivalente")))?;
        self.valor_do_objeto(o)
    }

    /// `TypeName`/`VarType`/`IsObject` de intervalo, aba ou pasta: o tipo sai da conversão
    /// (em tempo de execução o intervalo é só o endereço em texto).
    fn tipo_de_objeto(&mut self, n: &str, args: &[Arg]) -> Option<V> {
        let n = n.to_lowercase();
        if !matches!(n.as_str(), "typename" | "vartype" | "isobject") || args.len() != 1 {
            return None;
        }
        let e = args[0].valor.as_ref()?;
        if let Expr::Nome(x) = e {
            // Variável de valor: decide em tempo de execução.
            if self.var(x).is_some_and(|v| matches!(v.tipo, Tipo::Valor(_))) { return None; }
        }
        let nome = match self.objeto(e).ok()? {
            Obj::Faixa(_) | Obj::Dimensao(..) => "Range",
            Obj::Aba(..) => "Worksheet",
            Obj::Pasta | Obj::NovaPasta(_) => "Workbook",
            Obj::Abas => "Sheets",
            Obj::App => "Application",
            _ => "Object",
        };
        Some(match n.as_str() {
            "typename" => V::novo(format!("'{nome}'"), T::Texto),
            "vartype" => V::novo("9", T::Num),
            _ => V::novo("true", T::Bool),
        })
    }

    /// `Intersect(a, b)` → o intervalo comum (ou `null`, que o `Is Nothing` compara).
    fn interseccao(&mut self, n: &str, args: &[Arg]) -> R<V> {
        let mut faixas = Vec::new();
        for a in args.iter().filter_map(|a| a.valor.as_ref()) {
            match self.objeto(a)? {
                Obj::Faixa(f) => faixas.push(f),
                _ => return Err(Motivo::novo(feathersheet_core::trf!("{n} com algo que não é intervalo"))),
            }
        }
        let [a, b] = faixas.as_slice() else { return Err(Motivo::novo(feathersheet_core::trf!("{n} com mais de dois intervalos"))) };
        let metodo = if n.eq_ignore_ascii_case("intersect") { "intersect" } else { "union" };
        Ok(V::novo(format!("{}.{metodo}({}, {})", a.aba, a.end, b.end), T::Obj))
    }

    fn membro(&mut self, base: &Expr, nome: &str, args: &[Arg]) -> R<V> {
        if let Some(js) = self.var_colecao(base) {
            return self.membro_colecao(&js, nome, args);
        }
        if let Some((js, c)) = self.var_objeto(base) {
            return self.membro_classe(&js, c, nome, args);
        }
        if let Some(b) = self.dinamico(base) {
            return self.membro_dinamico(&b, nome, args);
        }
        // `VBA.Len(x)`, `VBA.Mid(…)`.
        if matches!(base, Expr::Nome(b) if b.eq_ignore_ascii_case("vba")) {
            let vs = self.valores(args)?;
            return self.embutida(nome, &vs).unwrap_or_else(|| Err(Motivo::novo(format!("VBA.{nome}"))));
        }
        // `Err.Number` / `Err.Description`: o erro guardado pelo `catch`.
        if matches!(base, Expr::Nome(b) if b.eq_ignore_ascii_case("err")) && self.var("err").is_none() {
            self.ajuda("erro");
            return match nome.to_lowercase().as_str() {
                "number" => Ok(V::novo("vba.erroNumero()", T::Num)),
                "description" => Ok(V::novo("vba.erroTexto()", T::Texto)),
                "source" => Ok(V::novo("''", T::Texto)),
                _ => Err(Motivo::novo(format!("Err.{nome}"))),
            };
        }
        // `Cor.Vermelho`: membro de um `Enum` do projeto.
        if let Expr::Nome(b) = base {
            if args.is_empty() && self.var(b).is_none() && self.p.modulos.iter().any(|m| m.ast.enums.iter().any(|e| e.eq_ignore_ascii_case(b))) {
                if let Some(v) = self.global(nome) {
                    return Ok(V::novo(v.js, T::Num));
                }
            }
        }
        // `Constants.ERRO_X`: constante pública de um módulo comum, com o nome do módulo na frente.
        if let Expr::Nome(m) = base {
            let do_modulo = self.p.modulos.iter().any(|x| x.tipo == TipoDeModulo::Padrao && x.nome.eq_ignore_ascii_case(m)
                && x.ast.constantes.iter().any(|d| d.nome.eq_ignore_ascii_case(nome)));
            if args.is_empty() && self.var(m).is_none() && do_modulo {
                if let Some(v) = self.global(nome) {
                    let t = match v.tipo { Tipo::Valor(t) => t, _ => T::Var };
                    return Ok(V::novo(v.js, t));
                }
            }
        }
        // `Módulo1.Foo(x)`, `Sheet8.Inversor(Target)`.
        if let Expr::Nome(m) = base {
            if let Some(r) = self.p.achar_qualificado(m, nome) {
                return self.chamar_proc(r, args);
            }
        }
        let o = self.objeto(base)?;
        self.propriedade(o, nome, args)
    }

    /// Chama um procedimento do próprio VBA (pedindo para ele entrar na macro).
    pub fn chamar_proc(&mut self, r: RefProc, args: &[Arg]) -> R<V> {
        // Método da própria classe chamado sem objeto: é do `$eu` atual.
        let eu = self.p.e_classe(r.0).then(|| "$eu".to_string());
        self.chamar_proc_de(r, args, eu)
    }

    /// [`Self::chamar_proc`] com o objeto (`$eu`) do método de classe como primeiro argumento.
    pub fn chamar_proc_de(&mut self, r: RefProc, args: &[Arg], eu: Option<String>) -> R<V> {
        let nome = self.m.pedir(self.p, r);
        let proc = self.p.proc(r);
        let caixas = super::por_ref::caixas(proc);
        let mut saida: Vec<String> = vec!["undefined".into(); proc.params.len().max(args.len())];
        let mut pos = 0;
        for a in args {
            let i = match &a.nome {
                Some(n) => proc.params.iter().position(|p| p.nome.eq_ignore_ascii_case(n)).ok_or_else(|| Motivo::novo(feathersheet_core::trf!("argumento {n} de {}", proc.nome)))?,
                None => {
                    pos += 1;
                    pos - 1
                }
            };
            if let Some(e) = &a.valor {
                saida[i] = if caixas.get(i) == Some(&true) {
                    // `Foo (x)`: o parser deixa o `Expr::Paren`, e a caixa leva só o valor.
                    let variavel = match e { Expr::Nome(n) => self.variavel_de_valor(n), _ => None };
                    let valor = self.valor(e)?.js;
                    super::por_ref::caixa(variavel.as_deref(), &valor)
                } else {
                    self.argumento_de_proc(e)?
                };
            }
        }
        while saida.last().is_some_and(|s| s == "undefined") {
            saida.pop();
        }
        if let Some(eu) = eu {
            saida.insert(0, eu);
        }
        let t = match (&proc.tipo, proc.retorno.as_deref()) {
            (TipoProc::Sub | TipoProc::PropriedadeEscrever, _) => T::Var,
            (_, Some("string")) => T::Texto,
            (_, Some("boolean")) => T::Bool,
            (_, Some("long" | "integer" | "double" | "single" | "currency" | "byte")) => T::Num,
            _ => T::Var,
        };
        Ok(V::novo(format!("{nome}({})", saida.join(", ")), t))
    }

    /// O nome JS da variável (local, parâmetro ou do módulo) de valor simples que um ByRef pode alterar.
    fn variavel_de_valor(&mut self, n: &str) -> Option<String> {
        let v = self.var(n).or_else(|| self.global(n))?;
        (matches!(v.tipo, Tipo::Valor(_)) && !v.matriz).then_some(v.js)
    }

    /// Argumento de procedimento: intervalo vai como endereço (`Target`), o resto como valor.
    fn argumento_de_proc(&mut self, e: &Expr) -> R<String> {
        if let Expr::Nome(n) = e {
            if let Some(v) = self.var(n) {
                if matches!(v.tipo, Tipo::Faixa(_) | Tipo::Aba) {
                    return Ok(v.js);
                }
            }
        }
        if !matches!(e, Expr::Nome(_)) {
            if let Ok(Obj::Faixa(f)) = self.objeto(e) {
                return Ok(f.end);
            }
        }
        // `Call Rolar(ActiveSheet, …)`, `Rolar Worksheets("X")`: a aba vai como objeto (o parâmetro `As Worksheet` a usa assim).
        if let Ok(Obj::Aba(js, _)) = self.objeto(e) {
            return Ok(js);
        }
        Ok(self.valor(e)?.js)
    }

    // ------------------------------------------------------------------ operadores

    fn binario(&mut self, op: Op, a: &Expr, b: &Expr) -> R<V> {
        if op == Op::Concat {
            return self.concatenar(a, b);
        }
        if op == Op::Is {
            // `rng Is Nothing`: a variável de intervalo/aba em si, não o valor da célula.
            let mut lado = |e: &Expr| match e {
                Expr::Nome(n) => match self.var(n).or_else(|| self.global(n)) {
                    Some(v) if matches!(v.tipo, Tipo::Faixa(_) | Tipo::Aba) => Ok(V::novo(v.js, T::Obj)),
                    _ => self.valor(e),
                },
                // `Range("A:A").Find(x) Is Nothing`: o intervalo (o endereço ou null), não o valor.
                _ => match self.objeto(e) {
                    Ok(Obj::Faixa(f)) => Ok(V::novo(f.end, T::Obj)),
                    _ => self.valor(e),
                },
            };
            let (va, vb) = (lado(a)?, lado(b)?);
            return Ok(V::op(format!("{} === {}", va.em(9, false), vb.em(9, true)), T::Bool, 9));
        }
        let (va, vb) = (self.valor(a)?, self.valor(b)?);
        match op {
            Op::Igual | Op::Dif | Op::Menor | Op::Maior | Op::MenorIg | Op::MaiorIg => Ok(self.comparar(op, &va, &vb)),
            Op::E | Op::Ou | Op::Xor => Ok(self.logico(op, &va, &vb)),
            Op::Like => {
                let (x, y) = (self.como_texto(&va), self.como_texto(&vb));
                Ok(V::novo(format!("vba.{}({x}, {y})", self.ajuda("like")), T::Bool))
            }
            Op::Eqv | Op::Imp => Err(Motivo::novo(feathersheet_core::tr!("operador Eqv/Imp"))),
            _ => Ok(self.aritmetico(op, &va, &vb)),
        }
    }

    /// `a & b & c` → `` `…${b}…` `` quando tudo é texto/número; senão `vba.cat(a, b, c)`.
    fn concatenar(&mut self, a: &Expr, b: &Expr) -> R<V> {
        let mut partes = Vec::new();
        fn achatar<'e>(e: &'e Expr, v: &mut Vec<&'e Expr>) {
            match e {
                Expr::Bin(Op::Concat, x, y) => {
                    achatar(x, v);
                    achatar(y, v);
                }
                _ => v.push(e),
            }
        }
        achatar(a, &mut partes);
        achatar(b, &mut partes);
        let vs: Vec<(V, Option<&String>)> = partes.iter().map(|e| Ok((self.valor(e)?, if let Expr::Texto(s) = e { Some(s) } else { None }))).collect::<R<_>>()?;
        // Inteiro (variável `As Long`, literal sem fração): o `String` do JavaScript já escreve igual ao CStr.
        let inteiro: Vec<bool> = partes.iter().zip(&vs).map(|(e, (v, _))| match e {
            Expr::Num(x) => x.fract() == 0.0 && x.abs() < 1e15,
            Expr::Nome(_) => self.escopo.inteiros.contains(&v.js),
            _ => false,
        }).collect();
        if vs.iter().all(|(v, _)| matches!(v.t, T::Texto | T::Num)) {
            let mut s = String::from("`");
            for ((v, lit), &inteiro) in vs.iter().zip(&inteiro) {
                match lit {
                    Some(t) => s.push_str(&t.replace('\\', "\\\\").replace('`', "\\`").replace("${", "\\${").replace('\n', "\\n").replace('\r', "\\r")),
                    // Número pelo CStr do VBA (vírgula decimal, 15 algarismos), não pelo `String` do JavaScript.
                    None if v.t == T::Num && !inteiro => s.push_str(&format!("${{{}}}", self.como_texto(v))),
                    None => s.push_str(&format!("${{{}}}", v.js)),
                }
            }
            s.push('`');
            return Ok(V::novo(s, T::Texto));
        }
        let js: Vec<String> = vs.into_iter().map(|(v, _)| v.js).collect();
        Ok(V::novo(format!("vba.{}({})", self.ajuda("cat"), js.join(", ")), T::Texto))
    }

    /// `a op b` com a regra do VBA para tipos diferentes.
    pub fn comparar(&mut self, op: Op, a: &V, b: &V) -> V {
        let js_op = match op {
            Op::Igual => "===",
            Op::Dif => "!==",
            Op::Menor => "<",
            Op::Maior => ">",
            Op::MenorIg => "<=",
            _ => ">=",
        };
        let mesmo = a.t == b.t && matches!(a.t, T::Num | T::Texto | T::Bool);
        if mesmo {
            let p = if matches!(op, Op::Igual | Op::Dif) { 9 } else { 10 };
            return V::op(format!("{} {js_op} {}", a.em(p, false), b.em(p, true)), T::Bool, p);
        }
        match op {
            Op::Igual => V::novo(format!("vba.{}({}, {})", self.ajuda("eq"), a.js, b.js), T::Bool),
            Op::Dif => V::op(format!("!vba.{}({}, {})", self.ajuda("eq"), a.js, b.js), T::Bool, 15),
            _ => V::op(format!("vba.{}({}, {}) {js_op} 0", self.ajuda("cmp"), a.js, b.js), T::Bool, 10),
        }
    }

    fn logico(&mut self, op: Op, a: &V, b: &V) -> V {
        if a.t == T::Num && b.t == T::Num {
            let (o, p) = match op {
                Op::E => ("&", 8),
                Op::Ou => ("|", 6),
                _ => ("^", 7),
            };
            return V::op(format!("{} {o} {}", a.em(p, false), b.em(p, true)), T::Num, p);
        }
        let (o, p) = match op {
            Op::E => ("&&", 5),
            Op::Ou => ("||", 4),
            _ => ("!==", 9),
        };
        let (x, y) = (self.bool_em(a, p, false), self.bool_em(b, p, true));
        V::op(format!("{x} {o} {y}"), T::Bool, p)
    }

    fn bool_em(&mut self, v: &V, p: u8, direita: bool) -> String {
        if v.t == T::Bool {
            v.em(p, direita)
        } else {
            self.como_bool(v)
        }
    }

    fn aritmetico(&mut self, op: Op, a: &V, b: &V) -> V {
        if op == Op::Soma && !(a.t == T::Num && b.t == T::Num) && !(a.t == T::Texto && b.t == T::Texto) {
            return V::novo(format!("vba.{}({}, {})", self.ajuda("soma"), a.js, b.js), T::Var);
        }
        let ambos_num = a.t == T::Num && b.t == T::Num;
        match op {
            Op::DivInt => return V::novo(format!("vba.{}({}, {})", self.ajuda("divInt"), a.js, b.js), T::Num),
            // O Mod do VBA arredonda os dois lados antes (55,9999 Mod 10 = 6): nunca o `%` cru.
            Op::Mod => return V::novo(format!("vba.{}({}, {})", self.ajuda("mod"), a.js, b.js), T::Num),
            _ => {}
        }
        let (o, p) = match op {
            Op::Soma => ("+", 12),
            Op::Sub => ("-", 12),
            Op::Mul => ("*", 13),
            Op::Div => ("/", 13),
            Op::Mod => ("%", 13),
            _ => ("**", 14),
        };
        // `**` associa à direita: o da esquerda leva parênteses.
        let (x, mut y) = if ambos_num || op == Op::Soma { (a.em(p, p == 14), b.em(p, p != 14)) } else { (self.num_em(a, p, p == 14), self.num_em(b, p, p != 14)) };
        // Divisor zero é o erro 11 do VBA, não Infinity: o `||` custa uma comparação; divisor literal diferente de zero vai puro.
        // shortcut: 0 / 0 dá 11 aqui e 6 (Estouro) no VBA; separar se alguém depender do número.
        if op == Op::Div && !b.js.parse::<f64>().is_ok_and(|d| d != 0.0) {
            let d = if ambos_num { b.em(4, false) } else { self.num_em(b, 4, false) };
            y = format!("({d} || vba.{}())", self.ajuda("div0"));
        }
        V::op(format!("{x} {o} {y}"), if a.t == T::Texto && op == Op::Soma { T::Texto } else { T::Num }, p)
    }

    fn num_em(&mut self, v: &V, p: u8, direita: bool) -> String {
        if v.t == T::Num {
            v.em(p, direita)
        } else {
            self.como_num(v)
        }
    }
}

/// `#1/31/2024 2:30 PM#` (o literal do VBA é sempre mês/dia/ano) → `"2024-01-31 14:30:00"`,
/// que o `vba.cdate` lê sem ambiguidade. Só hora (`#14:30#`) fica `"14:30:00"`.
fn literal_de_data(d: &str) -> String {
    let mut data = None;
    let mut hora = None;
    let mut tarde = None;
    for p in d.split_whitespace() {
        let n: Vec<u32> = p.split(['/', '-', ':']).filter_map(|x| x.parse().ok()).collect();
        match p.to_ascii_uppercase().as_str() {
            "AM" => tarde = Some(false),
            "PM" => tarde = Some(true),
            _ if p.contains(':') && n.len() >= 2 => hora = Some((n[0], n[1], n.get(2).copied().unwrap_or(0))),
            _ if n.len() == 3 => data = Some(if p.split(['/', '-']).next().is_some_and(|x| x.len() == 4) { (n[0], n[1], n[2]) } else { (n[2], n[0], n[1]) }),
            _ => return d.to_string(),
        }
    }
    let hora = hora.map(|(h, m, s)| (match tarde { Some(true) if h < 12 => h + 12, Some(false) if h == 12 => 0, _ => h }, m, s));
    match (data, hora) {
        (Some((a, m, dia)), Some((h, n, s))) => format!("{a:04}-{m:02}-{dia:02} {h:02}:{n:02}:{s:02}"),
        (Some((a, m, dia)), None) => format!("{a:04}-{m:02}-{dia:02}"),
        (None, Some((h, n, s))) => format!("{h:02}:{n:02}:{s:02}"),
        _ => d.to_string(),
    }
}

#[cfg(test)]
mod testes_data {
    #[test]
    fn literal_de_data_do_vba() {
        assert_eq!(super::literal_de_data("1/31/2024"), "2024-01-31");
        assert_eq!(super::literal_de_data("1/31/2024 2:30:00 PM"), "2024-01-31 14:30:00");
        assert_eq!(super::literal_de_data("12:00 AM"), "00:00:00");
        assert_eq!(super::literal_de_data("2024-01-31"), "2024-01-31");
    }
}
