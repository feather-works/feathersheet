//! Instruções e blocos. Uma instrução que não converte vira comentário com o VBA original
//! e entra na lista de pendências — o resto do procedimento continua sendo convertido.

use super::contexto::{e_inteiro, Gerador, Laco, Pendencia, Var};
use super::funcoes::num;
use super::tipos::{Inteira, Motivo, Obj, Tipo, R, T, V};
use crate::sintaxe::{Arg, Caso, Decl, Expr, Instr, Op, TipoInstr};

/// O nome é atribuído em algum lugar do corpo (para saber se o fim do `For` pode ficar sem cópia).
fn atribuido_em(nome: &str, corpo: &[Instr]) -> bool {
    corpo.iter().any(|i| match &i.k {
        TipoInstr::Atribuir { alvo: Expr::Nome(n), .. } => n.eq_ignore_ascii_case(nome),
        TipoInstr::Se { ramos, senao } => ramos.iter().any(|(_, c)| atribuido_em(nome, c)) || senao.as_ref().is_some_and(|s| atribuido_em(nome, s)),
        TipoInstr::Escolha { casos, senao, .. } => casos.iter().any(|(_, c)| atribuido_em(nome, c)) || senao.as_ref().is_some_and(|s| atribuido_em(nome, s)),
        TipoInstr::Para { var, corpo, .. } => var.eq_ignore_ascii_case(nome) || atribuido_em(nome, corpo),
        TipoInstr::ParaCada { corpo, .. } | TipoInstr::Faca { corpo, .. } | TipoInstr::Com { corpo, .. } => atribuido_em(nome, corpo),
        // Chamada pode mudar a variável (ByRef): melhor copiar o fim.
        TipoInstr::Chamar(_) => true,
        _ => false,
    })
}

/// O nome JS do bloco de um rótulo do VBA.
fn gosub_js(r: &str) -> String {
    format!("gosub_{}", r.chars().map(|c| if c.is_alphanumeric() { c.to_ascii_lowercase() } else { '_' }).collect::<String>())
}

/// O rótulo de um `GoSub rótulo`.
fn alvo_gosub(e: &Expr) -> Option<&str> {
    match e {
        Expr::Chamada(f, args) if matches!(&**f, Expr::Nome(n) if n.eq_ignore_ascii_case("gosub")) => match args.as_slice() {
            [Arg { nome: None, valor: Some(Expr::Nome(r)) }] => Some(r),
            _ => None,
        },
        _ => None,
    }
}

fn e_return(i: &Instr) -> bool {
    matches!(&i.k, TipoInstr::Chamar(Expr::Nome(n)) if n.eq_ignore_ascii_case("return"))
}

/// Algum `GoSub rotulo` em `i` (também dentro de blocos).
fn chama_gosub(i: &Instr, rotulo: &str) -> bool {
    algum(i, &|x| matches!(&x.k, TipoInstr::Chamar(e) if alvo_gosub(e).is_some_and(|r| r.eq_ignore_ascii_case(rotulo))))
}

fn rotulo_js(r: &str) -> String {
    format!("rotulo_{}", r.chars().map(|c| if c.is_alphanumeric() { c.to_ascii_lowercase() } else { '_' }).collect::<String>())
}

/// A instrução (ou algo dentro dela) faz `GoTo rotulo`.
/// Os rótulos de `On Error GoTo x` desta instrução (solta ou nos ramos de um `If`).
fn emerro_goto(i: &Instr) -> Vec<String> {
    let goto = |t: &str| t.strip_prefix("goto ").filter(|n| *n != "0" && *n != "-1").map(str::to_owned);
    match &i.k {
        TipoInstr::EmErro(t) => goto(t).into_iter().collect(),
        TipoInstr::Se { ramos, senao } => ramos.iter().flat_map(|(_, c)| c.iter()).chain(senao.iter().flatten())
            .filter_map(|x| match &x.k { TipoInstr::EmErro(t) => goto(t), _ => None }).collect(),
        _ => Vec::new(),
    }
}

/// Os alvos dos `Resume` em `i` (também dentro de blocos): `""`/`"0"` repete, `"next"` segue, o resto é rótulo.
fn retomadas<'a>(i: &'a Instr, v: &mut Vec<&'a str>) {
    let mut em = |c: &'a [Instr]| c.iter().for_each(|x| retomadas(x, v));
    match &i.k {
        TipoInstr::Retomar(t) => v.push(t),
        TipoInstr::Se { ramos, senao } => {
            ramos.iter().for_each(|(_, c)| em(c));
            senao.iter().for_each(|c| em(c));
        }
        TipoInstr::Escolha { casos, senao, .. } => {
            casos.iter().for_each(|(_, c)| em(c));
            senao.iter().for_each(|c| em(c));
        }
        TipoInstr::Para { corpo, .. } | TipoInstr::ParaCada { corpo, .. } | TipoInstr::Faca { corpo, .. } | TipoInstr::Com { corpo, .. } => em(corpo),
        _ => {}
    }
}

fn chama(i: &Instr, rotulo: &str) -> bool {
    algum(i, &|x| matches!(&x.k, TipoInstr::IrPara(n) if n.eq_ignore_ascii_case(rotulo)))
}

/// `f` vale para `i` ou para alguma instrução dentro dele.
fn algum(i: &Instr, f: &dyn Fn(&Instr) -> bool) -> bool {
    let em = |c: &[Instr]| c.iter().any(|x| algum(x, f));
    f(i) || match &i.k {
        TipoInstr::Se { ramos, senao } => ramos.iter().any(|(_, c)| em(c)) || senao.as_deref().is_some_and(em),
        TipoInstr::Escolha { casos, senao, .. } => casos.iter().any(|(_, c)| em(c)) || senao.as_deref().is_some_and(em),
        TipoInstr::Para { corpo, .. } | TipoInstr::ParaCada { corpo, .. } | TipoInstr::Faca { corpo, .. } | TipoInstr::Com { corpo, .. } => em(corpo),
        _ => false,
    }
}

/// O laço `rotulo_x_volta: for (;;)` de um rótulo que um `Resume x` (ou `GoTo x`) alcança de depois dele.
fn volta_js(r: &str) -> String {
    format!("{}_volta", rotulo_js(r))
}

/// O motivo de uma instrução que o analisador não entendeu.
fn motivo_da_desconhecida(t: &str) -> String {
    let primeira = t.split_whitespace().next().unwrap_or("").to_lowercase();
    match primeira.as_str() {
        "open" | "close" | "line" | "print" | "input" | "kill" | "mkdir" | "rmdir" | "chdir" | "filecopy" | "write" | "get" | "put" | "seek" => "acesso a arquivo".into(),
        _ => "o conversor não entendeu esta linha".into(),
    }
}

impl Gerador<'_> {
    /// Anota a instrução como não convertida: comentário no código e item na lista.
    pub fn pendente(&mut self, i: &Instr, m: &Motivo) {
        let fonte = self.p.fonte(self.modulo, i);
        self.linha(format!("// VBA não convertido ({}):", m.0));
        for l in &fonte {
            self.linha(format!("//   {l}"));
        }
        self.m.pendencias.push(Pendencia { modulo: self.p.modulos[self.modulo].nome.clone(), linha: i.linha, vba: fonte.join("\n"), motivo: m.0.clone(), aviso: false });
    }

    /// Um aviso: a instrução foi convertida, mas o comportamento pode mudar.
    pub fn avisar(&mut self, linha: usize, vba: &str, motivo: &str) {
        let modulo = self.p.modulos[self.modulo].nome.clone();
        if self.m.pendencias.iter().any(|p| p.aviso && p.modulo == modulo && p.linha == linha && p.motivo == motivo) {
            return;
        }
        self.m.pendencias.push(Pendencia { modulo, linha, vba: vba.into(), motivo: motivo.into(), aviso: true });
    }

    pub fn instrucoes(&mut self, v: &[Instr]) {
        for i in v {
            self.instrucao(i);
        }
    }

    fn instrucao(&mut self, i: &Instr) {
        let r = match &i.k {
            TipoInstr::Se { ramos, senao } => self.se(ramos, senao.as_deref()),
            TipoInstr::Escolha { expr, casos, senao } => self.escolha(expr, casos, senao.as_deref()),
            TipoInstr::Para { var, de, ate, passo, corpo } => self.para(var, de, ate, passo.as_ref(), corpo),
            TipoInstr::ParaCada { var, em, corpo } => self.para_cada(var, em, corpo),
            TipoInstr::Faca { antes, depois, corpo } => self.faca(antes.as_ref(), depois.as_ref(), corpo),
            TipoInstr::Com { obj, corpo } => self.bloco_com(obj, corpo),
            _ => self.simples(i).map(|js| {
                // shortcut: só a instrução simples é protegida; erro na condição de um If/For ainda para a macro.
                let protege = !js.is_empty() && !js.starts_with("//") && !js.starts_with("const ") && !js.starts_with("let ") && !js.starts_with('$');
                if self.pular_erro && protege {
                    let e = self.ajuda("erro");
                    self.linha(format!("try {{ {js} }} catch ($e) {{ vba.{e}($e); }}"));
                } else if let Some(repetir) = self.retomar.filter(|_| protege && !js.starts_with("break") && !js.starts_with("return")) {
                    let js = self.retomada(&js, repetir);
                    self.linha(js);
                } else {
                    self.linha(js);
                }
            }),
        };
        match r {
            Ok(()) => self.m.convertidas += 1,
            Err(m) => self.pendente(i, &m),
        }
    }

    fn simples(&mut self, i: &Instr) -> R<String> {
        Ok(match &i.k {
            TipoInstr::Dim(decls) => self.dim(decls)?,
            TipoInstr::Const(decls) => self.constantes(decls)?,
            TipoInstr::ReDim { preservar, decls } => self.redim(*preservar, decls)?,
            TipoInstr::Atribuir { alvo, valor, set } => self.atribuir(i, alvo, valor, *set)?,
            TipoInstr::Chamar(e) => self.chamar(e)?,
            // No `$trata`, sair do procedimento é devolver 0: quem chamou o `$trata` sai.
            TipoInstr::Sair(o) if self.em_tratador && matches!(o.as_str(), "sub" | "function" | "property") => "return 0;".into(),
            TipoInstr::Sair(o) => self.sair(o)?,
            // `Resume x` para um rótulo fora do topo do trecho protegido: não há para onde voltar.
            TipoInstr::Retomar(t) if self.em_tratador && !matches!(t.as_str(), "" | "0" | "next") && !self.rotulos_retomar.contains(t) =>
                return Err(Motivo::novo(format!("Resume {t}"))),
            TipoInstr::Retomar(t) if self.em_tratador => {
                let e = self.ajuda("erro");
                let k = match t.as_str() { "" | "0" => "2".to_string(), "next" => "1".into(), r => format!("'{r}'") };
                format!("$tratando = false; vba.{e}(null); return {k}; // Resume {t}")
            }
            TipoInstr::Retomar(t) => return Err(Motivo::novo(format!("Resume {t}").trim_end().to_string())),
            TipoInstr::Terminar => {
                self.avisar(i.linha, "End", "End parava a macro inteira; aqui só sai deste procedimento");
                "return;".into()
            }
            // `On Error GoTo 0` no trecho protegido desliga o tratador ao rodar: o erro vai para quem chamou.
            TipoInstr::EmErro(t) if t == "goto 0" && self.desligavel => {
                self.pular_erro = false;
                "$ativo = false; // On Error GoTo 0".into()
            }
            TipoInstr::EmErro(t) if t == "goto 0" || t == "goto -1" => {
                self.pular_erro = false;
                String::new()
            }
            TipoInstr::EmErro(t) if t == "resume next" => {
                self.pular_erro = true;
                "// On Error Resume Next: um erro nas linhas seguintes só fica anotado no Err".into()
            }
            // Rótulo que ninguém chama (ou já tratado pelo bloco): não faz nada.
            TipoInstr::Rotulo(_) => String::new(),
            TipoInstr::IrPara(n) if self.rotulos.contains(&n.to_lowercase()) => format!("break {};", rotulo_js(n)),
            TipoInstr::IrPara(n) if self.rotulos_volta.contains(&n.to_lowercase()) => format!("continue {};", volta_js(n)),
            // `GoTo trata` de dentro do `try`: vai para o `catch` sem erro (o `Err.Number` fica 0, como no VBA).
            TipoInstr::IrPara(n) if self.tratador.as_deref() == Some(n.to_lowercase().as_str()) => "throw { number: 0, message: '' }; // GoTo para o tratador de erro".into(),
            TipoInstr::IrPara(_) => return Err(Motivo::novo(feathersheet_core::tr!("GoTo para trás ou para dentro de um bloco (reescrever com laço ou if)"))),
            // Outro `On Error GoTo trata` dentro do `try` do mesmo tratador: religa o que o `Resume Next` ou o `GoTo 0` desligou.
            TipoInstr::EmErro(t) if self.tratador.as_deref().is_some_and(|r| t.strip_prefix("goto ") == Some(r)) => {
                self.pular_erro = false;
                if self.desligavel { "$ativo = true; // On Error GoTo de novo".into() } else { String::new() }
            }
            TipoInstr::EmErro(_) => return Err(Motivo::novo(feathersheet_core::tr!("On Error GoTo fora do começo do procedimento (reescrever com try/catch)"))),
            TipoInstr::Desconhecida(t) => return Err(Motivo::novo(motivo_da_desconhecida(t))),
            _ => unreachable!("blocos vão por instrucao()"),
        })
    }

    // ------------------------------------------------------------------ rótulos e erros

    /// O corpo do procedimento. `On Error GoTo trata` … `trata:` … vira
    /// `try { … } catch ($erro) { … }`; um `GoTo fim` para a frente vira `break`
    /// de um bloco rotulado que termina no `fim:`.
    pub fn corpo_do_proc(&mut self, corpo: &[Instr]) {
        let sem_gosub = self.sub_rotinas(corpo);
        let corpo = sem_gosub.as_slice();
        let rotulo_em = |nome: &str| corpo.iter().position(|i| matches!(&i.k, TipoInstr::Rotulo(r) if r.eq_ignore_ascii_case(nome)));
        // O primeiro `On Error GoTo trata` (solto ou num `If` do topo, como
        // `If DEPURAR Then On Error GoTo 0 Else On Error GoTo trata`) com `trata:` no topo, depois dele.
        let tratador = corpo.iter().enumerate().find_map(|(i, x)| {
            emerro_goto(x).into_iter().filter_map(|n| rotulo_em(&n)).find(|&k| k > i).map(|k| (i, k))
        });
        let Some((i, k)) = tratador else { return self.com_rotulos(corpo) };
        let solto = matches!(corpo[i].k, TipoInstr::EmErro(_));
        let protegido = &corpo[if solto { i + 1 } else { i }..k];
        // Um `On Error GoTo 0` no trecho: o tratador liga e desliga ao rodar (`$ativo`).
        self.desligavel = protegido.iter().any(|x| algum(x, &|y| matches!(&y.k, TipoInstr::EmErro(t) if t == "goto 0")));
        let mut alvos = Vec::new();
        corpo[k + 1..].iter().for_each(|x| retomadas(x, &mut alvos));
        if !alvos.is_empty() {
            let alvos: Vec<String> = alvos.into_iter().map(str::to_owned).collect();
            return self.com_retomada(corpo, i, k, &alvos);
        }
        // O `On Error` solto sai; o `If` com ele entra no `try` (o `On Error` de dentro vira nada).
        self.com_rotulos(&corpo[..i]);
        self.m.convertidas += 2;
        if self.desligavel { self.linha("let $ativo = true;"); }
        self.linha("try {");
        self.nivel += 1;
        if let TipoInstr::Rotulo(r) = &corpo[k].k { self.tratador = Some(r.to_lowercase()); }
        self.com_rotulos(protegido);
        self.tratador = None;
        self.nivel -= 1;
        let guardar = self.ajuda("erro");
        self.linha("} catch ($erro) {");
        self.nivel += 1;
        if std::mem::take(&mut self.desligavel) { self.linha("if (!$ativo) throw $erro;"); }
        self.linha(format!("vba.{guardar}($erro);"));
        self.com_rotulos(&corpo[k + 1..]);
        self.nivel -= 1;
        self.linha("}");
    }

    /// `On Error GoTo trata` com `Resume` no tratador: o tratador vira `const $trata = ($erro) => { … }`, que devolve
    /// 1 (`Resume Next`), 2 (`Resume`), o rótulo (`Resume rotulo`) ou nada (sai do procedimento), e cada instrução
    /// simples do trecho protegido vai num `try` que o chama. Sem erro, o custo é só o `try`.
    fn com_retomada(&mut self, corpo: &[Instr], i: usize, k: usize, alvos: &[String]) {
        let solto = matches!(corpo[i].k, TipoInstr::EmErro(_));
        let protegido = &corpo[if solto { i + 1 } else { i }..k];
        self.com_rotulos(&corpo[..i]);
        self.m.convertidas += 2;
        let guardar = self.ajuda("erro");
        // `Resume x` só alcança rótulo no topo do trecho protegido (antes ou depois do erro); os outros ficam pendentes.
        self.rotulos_retomar = alvos.iter().filter(|t| protegido.iter().any(|x| matches!(&x.k, TipoInstr::Rotulo(r) if r.eq_ignore_ascii_case(t)))).cloned().collect();
        let ativo = if self.desligavel { self.linha("let $ativo = true;"); "!$ativo || " } else { "" };
        self.linha("let $tratando = false;");
        self.linha("const $trata = ($erro) => {");
        self.nivel += 1;
        // Erro dentro do próprio tratador (ou com o tratador desligado) vai para quem chamou, como no VBA.
        self.linha(format!("if ({ativo}$tratando) throw $erro; $tratando = true; vba.{guardar}($erro);"));
        self.em_tratador = true;
        self.com_rotulos(&corpo[k + 1..]);
        self.em_tratador = false;
        self.pular_erro = false;
        self.nivel -= 1;
        self.linha("};");
        self.linha("try {");
        self.nivel += 1;
        if let TipoInstr::Rotulo(r) = &corpo[k].k { self.tratador = Some(r.to_lowercase()); }
        self.retomar = Some(alvos.iter().any(|t| t.is_empty() || t == "0"));
        self.com_rotulos(protegido);
        self.retomar = None;
        self.rotulos_retomar.clear();
        self.desligavel = false;
        self.tratador = None;
        self.nivel -= 1;
        self.linha("} catch ($erro) {");
        // shortcut: erro na condição de um If/laço roda o tratador, mas o Resume não volta para dentro dele;
        // envolver a condição no seu próprio `try` se uma macro real depender disso.
        self.linha("  $trata($erro);");
        self.linha("}");
    }

    /// Uma instrução simples do trecho protegido de um tratador com `Resume`: o `catch` chama o `$trata` e
    /// segue (1), repete (2, só se algum `Resume` repete), vai ao rótulo ou sai do procedimento.
    fn retomada(&self, js: &str, repetir: bool) -> String {
        let sair = if self.escopo.funcao.is_some() { "return $r;" } else { "return;" };
        let mut pega = String::from("catch ($e) { const $k = $trata($e);");
        if repetir { pega.push_str(" if ($k === 2) continue;"); }
        for r in self.rotulos_retomar.iter().filter(|r| self.rotulos.contains(r)) {
            pega.push_str(&format!(" if ($k === '{r}') break {};", rotulo_js(r)));
        }
        for r in &self.rotulos_volta {
            pega.push_str(&format!(" if ($k === '{r}') continue {};", volta_js(r)));
        }
        pega.push_str(&format!(" if ($k !== 1) {sair} }}"));
        if repetir { format!("for (;;) {{ try {{ {js} }} {pega} break; }}") } else { format!("try {{ {js} }} {pega}") }
    }

    /// `GoSub x` … `x:` … `Return` (no topo do procedimento): o trecho vira `const gosub_x = () => { … };` no começo,
    /// que enxerga as variáveis do procedimento como no VBA; devolve o corpo sem esses trechos.
    // shortcut: `Exit Sub` dentro da sub-rotina só sai dela, e `GoTo` de dentro para fora não converte; reescrever se aparecer.
    fn sub_rotinas(&mut self, corpo: &[Instr]) -> Vec<Instr> {
        self.gosubs.clear();
        let mut fora = vec![false; corpo.len()];
        for (k, x) in corpo.iter().enumerate() {
            let TipoInstr::Rotulo(r) = &x.k else { continue };
            if !corpo.iter().any(|y| chama_gosub(y, r)) { continue }
            let Some(fim) = corpo[k + 1..].iter().position(e_return).map(|p| k + 1 + p) else { continue };
            self.linha(format!("const {} = () => {{", gosub_js(r)));
            self.nivel += 1;
            self.gosubs.push(r.to_lowercase());
            self.em_gosub = true;
            self.instrucoes(&corpo[k + 1..fim]);
            self.em_gosub = false;
            self.nivel -= 1;
            self.linha("};");
            self.m.convertidas += 2;
            fora[k..=fim].iter_mut().for_each(|f| *f = true);
        }
        corpo.iter().zip(fora).filter(|(_, f)| !f).map(|(x, _)| x.clone()).collect()
    }

    /// As instruções, com um bloco `rotulo_x: { … }` para cada rótulo que um `GoTo`
    /// anterior chama. Os blocos se aninham: o do último rótulo fica por fora.
    fn com_rotulos(&mut self, v: &[Instr]) {
        // O rótulo de um `Resume x`: erro antes dele salta para a frente (bloco `rotulo_x`), erro depois volta a ele
        // (laço `rotulo_x_volta`, o "tentar de novo"). Um `GoTo` que atravessa o rótulo fica pendente.
        if let Some((k, r)) = v.iter().enumerate().find_map(|(k, x)| match &x.k {
            TipoInstr::Rotulo(r) if self.rotulos_retomar.contains(&r.to_lowercase()) && !self.rotulos_volta.contains(&r.to_lowercase()) => Some((k, r.to_lowercase())),
            _ => None,
        }) {
            if k > 0 {
                self.linha(format!("{}: {{", rotulo_js(&r)));
                self.nivel += 1;
                self.rotulos.push(r.clone());
                self.com_rotulos(&v[..k]);
                self.rotulos.retain(|x| *x != r);
                self.nivel -= 1;
                self.linha("}");
            }
            self.linha(format!("{}: for (;;) {{", volta_js(&r)));
            self.nivel += 1;
            self.rotulos_volta.push(r.clone());
            self.com_rotulos(&v[k + 1..]);
            self.rotulos_volta.retain(|x| *x != r);
            self.linha("break;");
            self.nivel -= 1;
            self.linha("}");
            self.m.convertidas += 1;
            return;
        }
        let chamados: Vec<(usize, String)> = v.iter().enumerate().filter_map(|(k, x)| match &x.k {
            TipoInstr::Rotulo(r) if v[..k].iter().any(|y| chama(y, r)) => Some((k, r.to_lowercase())),
            _ => None,
        }).collect();
        for (_, r) in chamados.iter().rev() {
            self.linha(format!("{}: {{", rotulo_js(r)));
            self.nivel += 1;
            self.rotulos.push(r.clone());
        }
        let mut inicio = 0;
        for (k, r) in &chamados {
            self.instrucoes(&v[inicio..*k]);
            self.nivel -= 1;
            self.linha("}");
            self.rotulos.retain(|x| x != r);
            self.m.convertidas += 1;
            inicio = k + 1;
        }
        self.instrucoes(&v[inicio..]);
    }

    // ------------------------------------------------------------------ declarações

    /// `Dim`: a variável já foi declarada no topo do procedimento; aqui só a matriz com tamanho.
    fn dim(&mut self, decls: &[Decl]) -> R<String> {
        let mut saida = Vec::new();
        for d in decls {
            if d.novo {
                // `Dim c As New Collection` / `As New Classe`: o objeto nasce no Dim.
                let nova = match d.tipo.as_deref().and_then(|t| self.classe(t)) {
                    Some(c) => Some(self.criar_objeto(c)),
                    None => d.tipo.as_deref().and_then(|t| self.criar_colecao(&Expr::Novo(t.to_string()))),
                };
                if let Some(nova) = nova {
                    let js = self.var(&d.nome).map_or_else(|| d.nome.clone(), |v| v.js);
                    saida.push(format!("{js} = {nova};"));
                    continue;
                }
                return Err(Motivo::novo(format!("As New {}", d.tipo.as_deref().unwrap_or(""))));
            }
            if let Some(dims) = d.dims.as_ref().filter(|x| !x.is_empty()) {
                let js = self.var(&d.nome).map_or_else(|| d.nome.clone(), |v| v.js);
                let lim = self.limites(dims)?;
                saida.push(format!("{js} = vba.{}({});", self.ajuda("matriz"), lim.join(", ")));
            }
        }
        Ok(saida.join(" "))
    }

    /// Os limites de cada dimensão para o `vba.matriz`: `n`, ou `[1, n]` no `1 To n`.
    fn limites(&mut self, dims: &[(Option<Expr>, Expr)]) -> R<Vec<String>> {
        dims.iter()
            .map(|(lb, ub)| {
                let ub = self.valor(ub)?.js;
                Ok(match lb {
                    None | Some(Expr::Num(0.0)) => ub,
                    Some(lb) => format!("[{}, {ub}]", self.valor(lb)?.js),
                })
            })
            .collect()
    }

    fn constantes(&mut self, decls: &[Decl]) -> R<String> {
        let mut saida = Vec::new();
        for d in decls {
            let Some(e) = &d.valor else { continue };
            let v = self.valor(e)?;
            let js = self.var(&d.nome).map_or_else(|| d.nome.clone(), |x| x.js);
            saida.push(format!("{js} = {};", v.js));
        }
        Ok(saida.join(" "))
    }

    fn redim(&mut self, preservar: bool, decls: &[Decl]) -> R<String> {
        let mut saida = Vec::new();
        for d in decls {
            let js = match self.var(&d.nome) {
                Some(v) => v.js,
                None => self.declarar(&d.nome, Tipo::Valor(T::Matriz), true),
            };
            let lim = self.limites(d.dims.as_deref().unwrap_or_default())?;
            saida.push(format!("{js} = vba.{}({js}, {preservar}, {});", self.ajuda("redim"), lim.join(", ")));
        }
        Ok(saida.join(" "))
    }

    // ------------------------------------------------------------------ atribuição e chamada

    fn atribuir(&mut self, i: &Instr, alvo: &Expr, valor: &Expr, set: bool) -> R<String> {
        // `d(k) = v` / `d.Item(k) = v`.
        if let Expr::Chamada(f, idx) = alvo {
            let base = match &**f {
                Expr::Membro(b, m) if m.eq_ignore_ascii_case("item") => &**b,
                outro => outro,
            };
            if let Some(js) = self.var_colecao(base) {
                return self.atribuir_colecao(&js, idx, valor);
            }
            // `d.Key(antiga) = nova`.
            if let Expr::Membro(b, m) = &**f {
                if let Some(js) = self.var_colecao(b).filter(|_| m.eq_ignore_ascii_case("key")) {
                    let (k, v) = (self.valores(idx)?, self.valor(valor)?);
                    let k = k.into_iter().next().ok_or_else(|| Motivo::novo(feathersheet_core::tr!("Key sem chave")))?;
                    return Ok(format!("{js}.key({}, {});", k.js, v.js));
                }
            }
        }
        // `obj.Propriedade = v`, `obj.campo = v`.
        if let Expr::Membro(b, m) = alvo {
            if let Some((js, c)) = self.var_objeto(b) {
                return self.atribuir_classe(&js, c, m, valor);
            }
        }
        // `d.CompareMode = vbTextCompare`.
        if let Expr::Membro(b, m) = alvo {
            if let Some(js) = self.var_colecao(b).filter(|_| m.eq_ignore_ascii_case("comparemode")) {
                let v = self.valor(valor)?;
                return Ok(format!("{js}.compareMode = {};", v.js));
            }
        }
        match alvo {
            Expr::Nome(n) => self.atribuir_nome(i, n, valor, set),
            // `Mid(s, início, [quantos]) = x`: troca os caracteres no lugar, sem mudar o tamanho de `s`.
            Expr::Chamada(f, idx) if matches!(&**f, Expr::Nome(m) if m.eq_ignore_ascii_case("mid") || m.eq_ignore_ascii_case("mid$")) => {
                let alvo_var = match idx.first().and_then(|a| a.valor.as_ref()) {
                    Some(Expr::Nome(n)) => self.var(n).or_else(|| self.global(n)).filter(|v| matches!(v.tipo, Tipo::Valor(_))).map(|v| v.js),
                    _ => None,
                };
                let js = alvo_var.ok_or_else(|| Motivo::novo(feathersheet_core::tr!("Mid(...) = sobre algo que não é variável de texto")))?;
                let args = self.valores(&idx[1..])?;
                let v = self.valor(valor)?;
                let quantos = args.get(1).map_or_else(|| "undefined".to_string(), |a| a.js.clone());
                let inicio = args.first().ok_or_else(|| Motivo::novo(feathersheet_core::tr!("Mid(...) = sem início")))?.js.clone();
                Ok(format!("{js} = vba.{}({js}, {inicio}, {quantos}, {});", self.ajuda("midTroca"), v.js))
            }
            Expr::Chamada(f, idx) if matches!(&**f, Expr::Nome(n) if self.var(n).is_some_and(|v| v.matriz || matches!(v.tipo, Tipo::Valor(T::Var | T::Matriz)))) => {
                let Expr::Nome(n) = &**f else { unreachable!() };
                let js = self.var(n).map(|v| v.js).unwrap_or_default();
                let mut alvo_js = js;
                for a in self.valores(idx)? {
                    alvo_js.push_str(&format!("[{}]", if a.t == T::Num { a.js.clone() } else { self.como_num(&a) }));
                }
                let v = self.valor(valor)?;
                Ok(format!("{alvo_js} = {};", v.js))
            }
            Expr::Membro(base, prop) => {
                let o = self.objeto(base)?;
                self.atribuir_propriedade(o, prop, valor)
            }
            Expr::MembroDoCom(prop) => {
                let o = self.com.last().cloned().ok_or_else(|| Motivo::novo(feathersheet_core::tr!("`.membro` fora de With")))??;
                self.atribuir_propriedade(o, prop, valor)
            }
            Expr::Chamada(..) => {
                // `Range("A3") = "CNPJ"`, `Cells(3, 2) = x`: o valor padrão do intervalo.
                let o = self.objeto(alvo)?;
                self.atribuir_propriedade(o, "value", valor)
            }
            _ => Err(Motivo::novo(feathersheet_core::tr!("atribuição a algo que não é variável nem propriedade"))),
        }
    }

    /// Os `Set` que já dizem o que a variável guarda: tabela, retorno da função, objeto de classe,
    /// objeto que só se conhece ao rodar, coleção. `None`: segue o caminho comum.
    fn atribuir_set_especial(&mut self, n: &str, chave: &str, valor: &Expr) -> R<Option<String>> {
        // `Set c = New Collection`, `Set d = CreateObject("Scripting.Dictionary")`, `Set c = outra`,
        // `Set c = Nothing`: a variável passa a guardar coleção (mesmo declarada `As Object`).
        // `Set t = ws.ListObjects("X")`: a variável guarda o nome da tabela; a aba fica anotada.
        if matches!(valor, Expr::Chamada(f, _) if matches!(&**f, Expr::Membro(_, m) | Expr::MembroDoCom(m) if m.eq_ignore_ascii_case("listobjects"))) {
            let atual = self.var(n).or_else(|| self.global(n));
            if atual.as_ref().is_none_or(|v| matches!(v.tipo, Tipo::Tabela | Tipo::Impossivel(_) | Tipo::Valor(T::Var | T::Obj))) {
                if let Obj::Tabela(aba, quem) = self.objeto(valor)? {
                    let js = match atual {
                        Some(v) => {
                            if let Some(v) = self.escopo.vars.get_mut(chave) { v.tipo = Tipo::Tabela; }
                            v.js
                        }
                        None => self.declarar(n, Tipo::Tabela, false),
                    };
                    self.escopo.aba_da_faixa.insert(js.clone(), aba);
                    return Ok(Some(format!("{js} = {quem};")));
                }
            }
        }
        // `Set NomeDaFuncao = objeto`: é o retorno, não uma variável nova.
        if self.escopo.funcao.as_deref() == Some(chave) {
            let v = self.valor(valor)?;
            return Ok(Some(format!("$r = {};", v.js)));
        }
        // `Set obj = New Classe` / `Set obj = outro`: a variável passa a guardar objeto da classe.
        {
            if let Some(c) = self.classe_de_expr(valor) {
                let atual = self.var(n).or_else(|| self.global(n));
                let js = match atual {
                    Some(v) if matches!(v.tipo, Tipo::Objeto(_) | Tipo::Impossivel(_) | Tipo::Valor(T::Var | T::Obj)) => {
                        if let Some(v) = self.escopo.vars.get_mut(chave) { v.tipo = Tipo::Objeto(c); }
                        v.js
                    }
                    Some(_) => return Err(Motivo::novo(feathersheet_core::trf!("objeto da classe guardado em {n}, que tem outro tipo"))),
                    None => self.declarar(n, Tipo::Objeto(c), false),
                };
                let v = self.valor(valor)?;
                return Ok(Some(format!("{js} = {};", v.js)));
            }
        }
        // `Set json = JsonConverter.ParseJson(texto)`: objeto que só se conhece ao rodar (ver `gerar/dinamico.rs`).
        if self.e_chamada_de_funcao_do_projeto(valor) || self.dinamico(valor).is_some() {
            let atual = self.var(n).or_else(|| self.global(n));
            let js = match atual {
                Some(v) if matches!(v.tipo, Tipo::Impossivel(_) | Tipo::Valor(T::Var | T::Obj)) && !v.matriz => {
                    if let Some(v) = self.escopo.vars.get_mut(chave) { v.tipo = Tipo::Valor(T::Obj); }
                    v.js
                }
                Some(v) if v.tipo == Tipo::Colecao => v.js,
                Some(_) => return Err(Motivo::novo(feathersheet_core::trf!("objeto guardado em {n}, que tem outro tipo"))),
                None => self.declarar(n, Tipo::Valor(T::Obj), false),
            };
            let v = self.valor(valor)?;
            return Ok(Some(format!("{js} = {};", v.js)));
        }
        {
            let nova = match self.criar_colecao(valor) {
                Some(js) => Some(js),
                None => self.var_colecao(valor),
            };
            let atual = self.var(n).or_else(|| self.global(n));
            if nova.is_some() || matches!(valor, Expr::Nada) && atual.as_ref().is_some_and(|v| v.tipo == Tipo::Colecao) {
                let js = match atual {
                    Some(v) if matches!(v.tipo, Tipo::Colecao | Tipo::Impossivel(_) | Tipo::Valor(T::Var | T::Obj)) => {
                        if let Some(v) = self.escopo.vars.get_mut(chave) { v.tipo = Tipo::Colecao; }
                        v.js
                    }
                    Some(_) => return Err(Motivo::novo(feathersheet_core::trf!("coleção guardada em {n}, que tem outro tipo"))),
                    None => self.declarar(n, Tipo::Colecao, false),
                };
                return Ok(Some(format!("{js} = {};", nova.unwrap_or_else(|| "null".into()))));
            }
        }
        Ok(None)
    }

    fn atribuir_nome(&mut self, i: &Instr, n: &str, valor: &Expr, set: bool) -> R<String> {
        let chave = n.to_lowercase();
        if set {
            if let Some(js) = self.atribuir_set_especial(n, &chave, valor)? { return Ok(js); }
        }
        if self.escopo.funcao.as_deref() == Some(chave.as_str()) {
            let t = self.escopo.vars.get("$r").map(|v| v.tipo.clone()).unwrap_or(Tipo::Valor(T::Var));
            let v = self.valor(valor)?;
            if self.escopo.inteiros.contains("$r") && !self.ja_inteiro(&v) {
                return Ok(format!("$r = vba.{}({});", self.ajuda("cint"), v.js));
            }
            return Ok(format!("$r = {};", self.converter_para(&t, &v)));
        }
        let var = match self.var(n).or_else(|| self.global(n)) {
            Some(v) => v,
            None if self.p.codenames.contains_key(&chave) => return Err(Motivo::novo(feathersheet_core::tr!("atribuir a uma aba"))),
            // `TextBox1 = "x"` no código do formulário: o valor padrão do controle.
            None if self.controle_do_modulo(n).is_some() => {
                let c = self.controle_do_modulo(n).unwrap_or_default();
                return self.escrever_no_controle(&c, "value", valor);
            }
            None if set => {
                // `Set rng = Range(…)` sem `Dim`: o tipo vem do que é atribuído. Se não dá para
                // converter, a variável fica marcada: o que a usa depois cai no mesmo motivo.
                let obj = match self.objeto(valor) {
                    Ok(o) => o,
                    Err(_) => {
                        let m = self.motivo_do_objeto(valor);
                        self.declarar(n, Tipo::Impossivel(m.0.clone()), false);
                        return Err(m);
                    }
                };
                let tipo = match obj {
                    Obj::Faixa(_) => Tipo::Faixa(None),
                    Obj::Aba(..) => Tipo::Aba,
                    Obj::NovaPasta(_) => Tipo::NovaPasta,
                    Obj::FuncoesDaPlanilha => Tipo::Funcoes,
                    _ => return Err(Motivo::novo(feathersheet_core::tr!("Set de objeto que não é aba nem intervalo"))),
                };
                self.declarar(n, tipo, false);
                self.var(n).expect("acabou de declarar")
            }
            None => {
                self.escopo.implicitas.insert(chave.clone());
                self.declarar(n, Tipo::Valor(T::Var), false);
                self.var(n).expect("acabou de declarar")
            }
        };
        if var.por_ref {
            self.avisar(i.linha, n, "parâmetro ByRef alterado: no JavaScript a mudança não volta para quem chamou");
        }
        // `Set wf = Application.WorksheetFunction` (wf As Object/Variant/WorksheetFunction): só apelido.
        if set && !matches!(var.tipo, Tipo::Aba | Tipo::Faixa(_) | Tipo::NovaPasta) {
            let apelido = match self.objeto(valor) {
                Ok(Obj::FuncoesDaPlanilha) => Some(Tipo::Funcoes),
                Ok(Obj::Shell) => Some(Tipo::Shell),
                Ok(Obj::Word) => Some(Tipo::Word),
                Ok(Obj::DocWord(js)) => {
                    if let Some(v) = self.escopo.vars.get_mut(&chave) { v.tipo = Tipo::DocWord; }
                    return Ok(format!("{} = {js};", var.js));
                }
                _ => None,
            };
            if let Some(t) = apelido {
                if let Some(v) = self.escopo.vars.get_mut(&chave) { v.tipo = t; }
                return Ok(String::new());
            }
        }
        self.atribuir_pelo_tipo(&var, &chave, valor, set)
    }

    /// `var = valor` / `Set var = valor` pelo tipo que a variável já tem.
    fn atribuir_pelo_tipo(&mut self, var: &Var, chave: &str, valor: &Expr, set: bool) -> R<String> {
        match &var.tipo {
            Tipo::Funcoes => Err(Motivo::novo(feathersheet_core::tr!("WorksheetFunction guardada em variável e trocada depois"))),
            // `Set sh = Nothing` no fim: nada a soltar.
            Tipo::Shell if matches!(valor, Expr::Nada) => Ok(String::new()),
            Tipo::Shell => Err(Motivo::novo(feathersheet_core::tr!("WScript.Shell guardado em variável e trocado depois"))),
            Tipo::Word | Tipo::DocWord if matches!(valor, Expr::Nada) => Ok(String::new()),
            Tipo::Word | Tipo::DocWord => Err(Motivo::novo(feathersheet_core::tr!("objeto do Word guardado em variável e trocado depois"))),
            // `Set c = FuncaoQueDevolveColecao()`.
            Tipo::Colecao | Tipo::Objeto(_) => Ok(format!("{} = {};", var.js, self.valor(valor)?.js)),
            Tipo::Tabela => match self.objeto(valor)? {
                Obj::Tabela(aba, quem) => {
                    self.escopo.aba_da_faixa.insert(var.js.clone(), aba);
                    Ok(format!("{} = {quem};", var.js))
                }
                _ => Err(Motivo::novo(feathersheet_core::tr!("Set de tabela com algo que não é tabela"))),
            },
            Tipo::Impossivel(antes) if set && antes.starts_with("objeto do tipo") => {
                // O `Set` diz o motivo melhor que o `As Object` (ex.: `CreateObject("WScript.Shell")`).
                let m = self.motivo_do_objeto(valor);
                if let Some(v) = self.escopo.vars.get_mut(chave) {
                    v.tipo = Tipo::Impossivel(m.0.clone());
                }
                Err(m)
            }
            Tipo::Impossivel(m) => Err(Motivo::novo(m.clone())),
            Tipo::NovaPasta => match valor {
                Expr::Nada => Ok(format!("{} = null;", var.js)),
                _ => match self.objeto(valor)? {
                    Obj::NovaPasta(js) => Ok(format!("{} = {js};", var.js)),
                    _ => Err(Motivo::novo(feathersheet_core::tr!("outra pasta de trabalho (só Workbooks.Add converte)"))),
                },
            },
            Tipo::Aba => match self.objeto(valor)? {
                Obj::Aba(js, _) => Ok(format!("{} = {js};", var.js)),
                _ => Err(Motivo::novo(feathersheet_core::tr!("Set de aba com algo que não é aba"))),
            },
            Tipo::Faixa(_) if set || matches!(valor, Expr::Nada) => match valor {
                Expr::Nada => Ok(format!("{} = null;", var.js)),
                _ => match self.objeto(valor)? {
                    Obj::Faixa(f) => {
                        self.escopo.aba_da_faixa.insert(var.js.clone(), f.aba.clone());
                        Ok(format!("{} = {};", var.js, f.end))
                    }
                    _ => Err(Motivo::novo(feathersheet_core::tr!("Set de intervalo com algo que não é intervalo"))),
                },
            },
            Tipo::Faixa(_) => {
                let f = self.faixa_da_var(var);
                self.atribuir_propriedade(Obj::Faixa(f), "value", valor)
            }
            Tipo::Valor(_) => {
                let v = self.valor(valor)?;
                // `Dim m() As String: m = Split(...)`: a matriz inteira é atribuída; o
                // `As String` vale para cada item, não vira texto ("A,B,C").
                if var.matriz {
                    return Ok(format!("{} = {};", var.js, v.js));
                }
                if self.escopo.inteiros.contains(&var.js) && !self.ja_inteiro(&v) {
                    return Ok(format!("{} = vba.{}({});", var.js, self.ajuda("cint"), v.js));
                }
                Ok(format!("{} = {};", var.js, self.converter_para(&var.tipo, &v)))
            }
        }
    }

    /// Por que o lado direito de um `Set` não converte: a conversão como valor sabe dizer
    /// (`CreateObject` → "automação de outro programa"); a como objeto, só "desconhecido".
    fn motivo_do_objeto(&mut self, e: &Expr) -> Motivo {
        let como_objeto = self.objeto(e).err();
        match self.valor(e) {
            Err(m) if !m.0.contains("desconhecido") && !m.0.contains("não é objeto") => m,
            _ => como_objeto.unwrap_or_else(|| Motivo::novo(feathersheet_core::tr!("objeto sem equivalente"))),
        }
    }

    /// O valor já é inteiro com certeza (literal inteiro, variável inteira, `vba.cint`, `Len`…)?
    fn ja_inteiro(&self, v: &V) -> bool {
        v.js.parse::<i64>().is_ok() || self.escopo.inteiros.contains(&v.js) || ["vba.cint(", "vba.len(", "vba.instr(", "vba.linha(", "vba.coluna(", "Math.floor(", "Math.trunc(", "vba.mod(", "vba.divInt("].iter().any(|p| v.js.starts_with(p) && v.atomico)
    }

    /// O valor convertido para o tipo da variável, como o VBA faz ao atribuir.
    fn converter_para(&mut self, t: &Tipo, v: &V) -> String {
        match t {
            Tipo::Valor(T::Texto) if v.t != T::Texto => format!("vba.{}({})", self.ajuda("str"), v.js),
            Tipo::Valor(T::Num) if v.t != T::Num => format!("vba.{}({})", self.ajuda("n"), v.js),
            Tipo::Valor(T::Bool) if v.t != T::Bool => self.como_bool(v),
            _ => v.js.clone(),
        }
    }

    fn chamar(&mut self, e: &Expr) -> R<String> {
        if let Some(r) = alvo_gosub(e).filter(|r| self.gosubs.contains(&r.to_lowercase())) {
            return Ok(format!("{}();", gosub_js(r)));
        }
        if self.em_gosub && matches!(e, Expr::Nome(n) if n.eq_ignore_ascii_case("return")) {
            return Ok("return;".into());
        }
        match e {
            Expr::Nome(n) => {
                if let Some(r) = self.p.achar(self.modulo, n) {
                    return Ok(format!("{};", self.chamar_proc(r, &[])?.js));
                }
                if matches!(n.to_lowercase().as_str(), "doevents" | "beep") {
                    return Ok(String::new());
                }
                if n.eq_ignore_ascii_case("randomize") {
                    self.ajuda("rnd");
                    return Ok("vba.randomize();".into());
                }
                Err(Motivo::novo(feathersheet_core::trf!("{n} sem equivalente")))
            }
            Expr::Chamada(f, args) if matches!(&**f, Expr::Nome(n) if n.eq_ignore_ascii_case("callbyname")) => {
                match self.call_by_name(args)? {
                    (o, nome, 4 | 8, resto) => {
                        let valor = resto.first().and_then(|a| a.valor.clone()).ok_or_else(|| Motivo::novo(feathersheet_core::tr!("CallByName VbLet sem valor")))?;
                        let obj = self.objeto(&o)?;
                        self.atribuir_propriedade(obj, &nome, &valor)
                    }
                    (o, nome, _, resto) => self.chamar(&Expr::Chamada(Box::new(Expr::Membro(Box::new(o), nome)), resto)),
                }
            }
            Expr::Chamada(f, args) => match &**f {
                // `Unload Me` / `Unload UserForm1` fecha o formulário; `Load` não tem o que fazer.
                Expr::Nome(n) if n.eq_ignore_ascii_case("unload") || n.eq_ignore_ascii_case("load") => {
                    let alvo = args.first().and_then(|a| a.valor.as_ref()).map(|e| match e { Expr::Paren(x) => &**x, x => x });
                    match alvo {
                        Some(Expr::Nome(f)) if self.formulario_por_nome(f).is_some() => {
                            Ok(if n.eq_ignore_ascii_case("unload") { "sheet.hideComponent();".into() } else { String::new() })
                        }
                        _ => Err(Motivo::novo(feathersheet_core::trf!("{n} de algo que não é formulário"))),
                    }
                }
                Expr::Nome(_) => Ok(format!("{};", self.valor(e)?.js)),
                Expr::Membro(base, m) => self.chamar_membro(base, m, args),
                Expr::MembroDoCom(m) => {
                    let o = self.com.last().cloned().ok_or_else(|| Motivo::novo(feathersheet_core::tr!("`.membro` fora de With")))??;
                    self.metodo(o, m, args)
                }
                _ => Err(Motivo::novo(feathersheet_core::tr!("chamada estranha"))),
            },
            Expr::Membro(base, m) => self.chamar_membro(base, m, &[]),
            Expr::MembroDoCom(m) => {
                let o = self.com.last().cloned().ok_or_else(|| Motivo::novo(feathersheet_core::tr!("`.membro` fora de With")))??;
                self.metodo(o, m, &[])
            }
            _ => Err(Motivo::novo(feathersheet_core::tr!("instrução estranha"))),
        }
    }

    fn chamar_membro(&mut self, base: &Expr, m: &str, args: &[crate::sintaxe::Arg]) -> R<String> {
        if let Some(js) = self.var_colecao(base) {
            return self.chamar_colecao(&js, m, args);
        }
        if let Some((js, c)) = self.var_objeto(base) {
            return self.chamar_classe(&js, c, m, args);
        }
        if let Some(b) = self.dinamico(base) {
            return Ok(format!("{};", self.membro_dinamico(&b, m, args)?.js));
        }
        if let Expr::Nome(b) = base {
            if b.eq_ignore_ascii_case("debug") {
                let vs = self.valores(args)?;
                return Ok(format!("console.log({});", vs.iter().map(|v| v.js.as_str()).collect::<Vec<_>>().join(", ")));
            }
            if b.eq_ignore_ascii_case("err") && self.var("err").is_none() {
                let e = self.ajuda("erro");
                return match m.to_lowercase().as_str() {
                    "clear" => Ok(format!("vba.{e}(null);")),
                    "raise" => {
                        let vs = self.valores(args)?;
                        let num = vs.first().map_or("1".to_string(), |v| v.js.clone());
                        let texto = vs.get(2).map_or_else(|| format!("'Erro ' + {num}"), |v| v.js.clone());
                        Ok(format!("throw Object.assign(new Error({texto}), {{ number: {num} }});"))
                    }
                    _ => Err(Motivo::novo(format!("Err.{m}"))),
                };
            }
            if b.eq_ignore_ascii_case("vba") || self.p.achar_qualificado(b, m).is_some() {
                return Ok(format!("{};", self.valor(&Expr::Chamada(Box::new(Expr::Membro(Box::new(base.clone()), m.into())), args.to_vec()))?.js));
            }
        }
        let o = self.objeto(base)?;
        self.metodo(o, m, args)
    }

    // ------------------------------------------------------------------ blocos

    fn bloco(&mut self, corpo: &[Instr]) {
        self.nivel += 1;
        self.instrucoes(corpo);
        self.nivel -= 1;
    }

    fn se(&mut self, ramos: &[(Expr, Vec<Instr>)], senao: Option<&[Instr]>) -> R<()> {
        let conds: Vec<String> = ramos.iter().map(|(c, _)| self.valor(c).map(|v| self.como_bool(&v))).collect::<R<_>>()?;
        for (k, ((_, corpo), c)) in ramos.iter().zip(conds).enumerate() {
            self.linha(if k == 0 { format!("if ({c}) {{") } else { format!("}} else if ({c}) {{") });
            self.bloco(corpo);
        }
        if let Some(s) = senao {
            self.linha("} else {");
            self.bloco(s);
        }
        self.linha("}");
        Ok(())
    }

    fn escolha(&mut self, e: &Expr, casos: &[(Vec<Caso>, Vec<Instr>)], senao: Option<&[Instr]>) -> R<()> {
        let v = self.valor(e)?;
        let id = self.novo_id();
        let sel = format!("$caso{id}");
        let alvo = V::novo(sel.clone(), v.t);
        let mut conds = Vec::new();
        for (lista, _) in casos {
            let mut partes = Vec::new();
            for c in lista {
                partes.push(self.caso(&alvo, c)?);
            }
            conds.push(partes.join(" || "));
        }
        self.linha(format!("const {sel} = {};", v.js));
        for (k, ((_, corpo), c)) in casos.iter().zip(conds).enumerate() {
            self.linha(if k == 0 { format!("if ({c}) {{") } else { format!("}} else if ({c}) {{") });
            self.bloco(corpo);
        }
        if let Some(s) = senao {
            self.linha(if casos.is_empty() { "{".to_string() } else { "} else {".to_string() });
            self.bloco(s);
        }
        if !casos.is_empty() || senao.is_some() {
            self.linha("}");
        }
        Ok(())
    }

    fn caso(&mut self, alvo: &V, c: &Caso) -> R<String> {
        Ok(match c {
            Caso::Valor(x) => {
                let v = self.valor(x)?;
                self.comparar(Op::Igual, alvo, &v).js
            }
            Caso::Comparacao(op, x) => {
                let v = self.valor(x)?;
                self.comparar(*op, alvo, &v).js
            }
            Caso::Faixa(a, b) => {
                let (va, vb) = (self.valor(a)?, self.valor(b)?);
                format!("({} && {})", self.comparar(Op::MaiorIg, alvo, &va).js, self.comparar(Op::MenorIg, alvo, &vb).js)
            }
        })
    }

    /// Abre um laço: devolve o índice da linha do cabeçalho (para pôr o rótulo se precisar).
    fn abrir_laco(&mut self, tipo: &'static str, cabecalho: String) -> usize {
        let id = self.novo_id();
        self.lacos.push(Laco { tipo, id, rotulado: false });
        self.linha(cabecalho);
        self.linhas.len() - 1
    }

    fn fechar_laco(&mut self, linha_do_cabecalho: usize, fecho: &str) {
        let l = self.lacos.pop().expect("laço aberto");
        if l.rotulado {
            let cab = &mut self.linhas[linha_do_cabecalho];
            let recuo = cab.len() - cab.trim_start().len();
            cab.insert_str(recuo, &format!("L{}: ", l.id));
        }
        self.linha(fecho);
    }

    fn para(&mut self, var: &str, de: &Expr, ate: &Expr, passo: Option<&Expr>, corpo: &[Instr]) -> R<()> {
        let v = match self.var(var).or_else(|| self.global(var)) {
            Some(v) => v.js,
            None => self.declarar(var, Tipo::Valor(T::Num), false),
        };
        let (vde, vate) = (self.valor(de)?, self.valor(ate)?);
        let inicio = self.como_num(&vde);
        let fixo = matches!(ate, Expr::Num(_)) || matches!(ate, Expr::Nome(n) if self.var(n).is_some() && !atribuido_em(n, corpo));
        let fim = if fixo {
            self.como_num(&vate)
        } else {
            let id = self.novo_id();
            let f = self.como_num(&vate);
            self.linha(format!("const $fim{id} = {f};"));
            format!("$fim{id}")
        };
        let (cond, inc) = match passo {
            None => (format!("{v} <= {fim}"), format!("{v}++")),
            Some(Expr::Num(p)) if *p >= 0.0 => (format!("{v} <= {fim}"), format!("{v} += {}", num(*p))),
            Some(Expr::Neg(x)) if matches!(**x, Expr::Num(_)) => {
                let Expr::Num(p) = **x else { unreachable!() };
                (format!("{v} >= {fim}"), format!("{v} -= {}", num(p)))
            }
            Some(p) => {
                let vp = self.valor(p)?;
                let id = self.novo_id();
                let pj = self.como_num(&vp);
                self.linha(format!("const $passo{id} = {pj};"));
                (format!("($passo{id} >= 0 ? {v} <= {fim} : {v} >= {fim})"), format!("{v} += $passo{id}"))
            }
        };
        let cab = self.abrir_laco("for", format!("for ({v} = {inicio}; {cond}; {inc}) {{"));
        self.bloco(corpo);
        self.fechar_laco(cab, "}");
        Ok(())
    }

    fn para_cada(&mut self, var: &str, em: &Expr, corpo: &[Instr]) -> R<()> {
        let (lista, tipo) = match self.objeto(em) {
            Ok(Obj::Faixa(f)) => {
                let h = self.ajuda("celulas");
                (format!("vba.{h}({}, {})", f.aba, f.end), Some((Tipo::Faixa(None), Some(f.aba))))
            }
            Ok(Obj::Abas) => (format!("vba.{}()", self.ajuda("abas")), Some((Tipo::Aba, None))),
            // `For Each linha In rg.Rows`: o endereço de cada linha (coluna) do intervalo.
            Ok(Obj::Dimensao(f, eixo)) => {
                let h = self.ajuda("fatias");
                (format!("vba.{h}({}, {}, {})", f.aba, f.end, eixo == Inteira::Linhas), Some((Tipo::Faixa(None), Some(f.aba))))
            }
            Ok(_) => return Err(Motivo::novo(feathersheet_core::tr!("For Each sobre coleção do Excel"))),
            Err(m) if matches!(em, Expr::Nome(n) if self.var(n).is_some() || self.global(n).is_some()) => {
                let _ = m;
                (self.valor(em)?.js, None)
            }
            Err(m) => match self.valor(em) {
                Ok(v) => (v.js, None),
                Err(_) => return Err(m),
            },
        };
        let js = match self.var(var) {
            Some(v) => v.js,
            None => self.declarar(var, Tipo::Valor(T::Var), false),
        };
        if let Some((t, aba)) = tipo {
            if let Some(v) = self.escopo.vars.get_mut(&var.to_lowercase()) {
                v.tipo = t;
            }
            if let Some(a) = aba {
                self.escopo.aba_da_faixa.insert(js.clone(), a);
            }
        }
        let cab = self.abrir_laco("for", format!("for ({js} of {lista}) {{"));
        self.bloco(corpo);
        self.fechar_laco(cab, "}");
        Ok(())
    }

    fn condicao(&mut self, c: &(bool, Expr)) -> R<String> {
        let v = self.valor(&c.1)?;
        let b = self.como_bool(&v);
        Ok(if c.0 { format!("!({b})") } else { b })
    }

    fn faca(&mut self, antes: Option<&(bool, Expr)>, depois: Option<&(bool, Expr)>, corpo: &[Instr]) -> R<()> {
        let ca = antes.map(|c| self.condicao(c)).transpose()?;
        let cd = depois.map(|c| self.condicao(c)).transpose()?;
        let (cab, fecho) = match (ca, cd) {
            (Some(c), _) => (format!("while ({c}) {{"), "}".to_string()),
            (None, Some(c)) => ("do {".to_string(), format!("}} while ({c});")),
            (None, None) => ("for (;;) {".to_string(), "}".to_string()),
        };
        let l = self.abrir_laco("do", cab);
        self.bloco(corpo);
        self.fechar_laco(l, &fecho);
        Ok(())
    }

    fn bloco_com(&mut self, obj: &Expr, corpo: &[Instr]) -> R<()> {
        let o = self.objeto(obj)?;
        self.linha("{");
        // `With .FormatConditions.Add(…)`: a regra fica numa constante e entra na planilha no fim.
        let regra = if let Obj::Condicao(js) = &o {
            let nome = format!("$regra{}", self.novo_id());
            self.linha(&format!("  const {nome} = {js};"));
            Some(nome)
        } else {
            None
        };
        self.com.push(Ok(regra.clone().map_or(o, Obj::Condicao)));
        self.bloco(corpo);
        if regra.is_some() {
            let a = self.ajuda("condAplicar");
            self.linha(&format!("  vba.{a}();"));
        }
        self.linha("}");
        self.com.pop();
        Ok(())
    }

    fn sair(&mut self, o: &str) -> R<String> {
        match o {
            "sub" => Ok("return;".into()),
            "function" | "property" => Ok(if self.escopo.funcao.is_some() { "return $r;".into() } else { "return;".into() }),
            "for" | "do" => {
                let n = self.lacos.len();
                let alvo = self.lacos.iter().rposition(|l| l.tipo == o).ok_or_else(|| Motivo::novo(feathersheet_core::trf!("Exit {o} fora de laço")))?;
                if alvo + 1 == n {
                    return Ok("break;".into());
                }
                self.lacos[alvo].rotulado = true;
                Ok(format!("break L{};", self.lacos[alvo].id))
            }
            _ => Err(Motivo::novo(format!("Exit {o}"))),
        }
    }

    /// Junta as declarações do procedimento inteiro (o VBA declara para o procedimento todo,
    /// não para o bloco), para o `let` sair no topo.
    /// `Dim sh1, sh2 As Worksheet` (a pegadinha do VBA: só `sh2` tem tipo) e `Dim ws` sem tipo: a variável local
    /// sem tipo cujos `Set` todos recebem uma aba (`Sheets(…)`, `Worksheets(…)`, `ActiveSheet`, codinome) vira aba.
    pub fn inferir_abas(&mut self, corpo: &[Instr]) {
        fn sets<'a>(corpo: &'a [Instr], saida: &mut Vec<(&'a str, &'a Expr)>) {
            for i in corpo {
                match &i.k {
                    TipoInstr::Atribuir { alvo: Expr::Nome(n), valor, set: true } => saida.push((n, valor)),
                    TipoInstr::Se { ramos, senao } => {
                        ramos.iter().for_each(|(_, c)| sets(c, saida));
                        if let Some(s) = senao { sets(s, saida); }
                    }
                    TipoInstr::Escolha { casos, senao, .. } => {
                        casos.iter().for_each(|(_, c)| sets(c, saida));
                        if let Some(s) = senao { sets(s, saida); }
                    }
                    TipoInstr::Para { corpo, .. } | TipoInstr::ParaCada { corpo, .. } | TipoInstr::Faca { corpo, .. } | TipoInstr::Com { corpo, .. } => sets(corpo, saida),
                    _ => {}
                }
            }
        }
        let e_aba = |g: &Self, e: &Expr| match e {
            Expr::Chamada(f, _) => matches!(&**f, Expr::Nome(n) | Expr::Membro(_, n) if matches!(n.to_lowercase().as_str(), "sheets" | "worksheets")),
            Expr::Nome(n) => n.eq_ignore_ascii_case("activesheet") || g.p.codenames.contains_key(&n.to_lowercase()),
            Expr::Membro(_, n) => n.eq_ignore_ascii_case("activesheet"),
            _ => false,
        };
        let mut todos = Vec::new();
        sets(corpo, &mut todos);
        let nomes: Vec<String> = todos.iter().map(|(n, _)| n.to_lowercase()).collect();
        for nome in nomes {
            let variant = self.escopo.vars.get(&nome).is_some_and(|v| !v.matriz && matches!(v.tipo, Tipo::Valor(T::Var)));
            if variant && todos.iter().filter(|(n, _)| n.eq_ignore_ascii_case(&nome)).all(|(_, e)| e_aba(self, e)) {
                if let Some(v) = self.escopo.vars.get_mut(&nome) { v.tipo = Tipo::Aba; }
            }
        }
    }

    pub fn coletar_declaracoes(&mut self, corpo: &[Instr]) {
        for i in corpo {
            match &i.k {
                TipoInstr::Dim(ds) | TipoInstr::Const(ds) | TipoInstr::ReDim { decls: ds, .. } => {
                    for d in ds {
                        let tipo = self.tipo_de(d.tipo.as_deref());
                        let mut js = self.declarar(&d.nome, tipo, d.dims.is_some());
                        if d.estatico {
                            js = format!("{}.{js}", self.escopo.prefixo_estatico);
                            if let Some(v) = self.escopo.vars.get_mut(&d.nome.to_lowercase()) { v.js = js.clone(); }
                            self.escopo.estaticas.push(js.clone());
                        }
                        if d.dims.is_none() && d.tipo.as_deref() == Some("date") {
                            self.escopo.datas.insert(js.clone());
                        }
                        if e_inteiro(d.tipo.as_deref()) && d.dims.is_none() {
                            self.escopo.inteiros.insert(js);
                        }
                    }
                }
                TipoInstr::Se { ramos, senao } => {
                    ramos.iter().for_each(|(_, c)| self.coletar_declaracoes(c));
                    if let Some(s) = senao {
                        self.coletar_declaracoes(s);
                    }
                }
                TipoInstr::Escolha { casos, senao, .. } => {
                    casos.iter().for_each(|(_, c)| self.coletar_declaracoes(c));
                    if let Some(s) = senao {
                        self.coletar_declaracoes(s);
                    }
                }
                TipoInstr::Para { corpo, .. } | TipoInstr::ParaCada { corpo, .. } | TipoInstr::Faca { corpo, .. } | TipoInstr::Com { corpo, .. } => self.coletar_declaracoes(corpo),
                _ => {}
            }
        }
    }
}
