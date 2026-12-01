//! As opções de uma validação de lista e a conferência do valor digitado,
//! com a pasta em volta. Vale para as três formas de lista:
//!
//! - valores fixos (`"SIM,NÃO"` no Excel);
//! - intervalo, da mesma aba ou de outra (`=Dados!$A$2:$A$9`);
//! - fórmula: nome definido (`=Inversores`) ou `INDIRETO(E28)` /
//!   `INDIRETO("Inversores")` — a lista dependente do Excel, que muda
//!   conforme o que está em outra célula.
//!
//! O `INDIRETO` não existe como função do motor: aqui ele é resolvido à
//! parte, só para a lista (texto → nome ou referência → intervalo).
use crate::celulas::number::to_js_string;
use crate::celulas::refs::Rect;
use crate::celulas::values::Value;
use crate::formula::ast::Node;
use crate::operacoes::validation::{validar, GrupoLista, Regra, ResultadoValidacao, Validacao};
use crate::planilha::workbook::Workbook;

/// Teto de opções lidas de uma origem: uma coluna inteira não trava a tela.
pub const MAXIMO_OPCOES: usize = 10_000;

fn texto(v: &Value) -> Option<String> {
    let t = match v {
        Value::Empty | Value::Error(_) => return None,
        Value::Text(s) => s.clone(),
        Value::Number(n) => to_js_string(*n),
        Value::Bool(b) => if *b { "VERDADEIRO".into() } else { "FALSO".into() },
    };
    (!t.trim().is_empty()).then_some(t)
}

impl Workbook {
    /// O índice da aba com este nome (sem diferenciar maiúsculas).
    fn indice_da_aba(&self, nome: &str) -> Option<usize> {
        (0..self.len()).find(|&i| self.aba(i).is_some_and(|a| a.sheet.name.eq_ignore_ascii_case(nome)))
    }

    /// Os textos de um intervalo, na ordem de leitura, sem vazios.
    fn textos_do_intervalo(&self, indice: usize, origem: &Rect) -> Vec<String> {
        let indice = origem.sheet.as_deref().and_then(|n| self.indice_da_aba(n)).unwrap_or(indice);
        let o = origem.normalized();
        // Coluna inteira: só até a última linha usada.
        let usado = self.aba(indice).map(|a| a.sheet.used_rect());
        let r1 = usado.as_ref().map_or(o.r1, |u| o.r1.min(u.r1));
        let c1 = usado.map_or(o.c1, |u| o.c1.min(u.c1));
        let mut saida = Vec::new();
        'fora: for r in o.r0..=r1 {
            for c in o.c0..=c1 {
                if saida.len() >= MAXIMO_OPCOES { break 'fora; }
                if let Some(t) = texto(&self.valor(indice, r, c)) { saida.push(t); }
            }
        }
        saida
    }

    /// Um texto como `Inversores`, `Dados!A2:A9` ou `$B$3:$B$9` vira o
    /// intervalo a que ele se refere (o que o `INDIRETO` faz).
    fn intervalo_do_texto(&self, texto: &str) -> Option<Rect> {
        let t = texto.trim().trim_start_matches('=');
        if t.is_empty() { return None; }
        let nome = |n: &str| self.nomeados().into_iter().find(|x| x.nome.eq_ignore_ascii_case(n)).map(|x| x.area);
        if let Some(r) = nome(t) { return Some(r); }
        // Nome com espaço não existe no Excel: "Inversores 2" vira "Inversores_2".
        if let Some(r) = nome(&t.replace(' ', "_")) { return Some(r); }
        match crate::formula::parser::parse_formula(t).ok()? {
            Node::Range { r0, c0, r1, c1, sheet } => Some(Rect { r0, c0, r1, c1, sheet }),
            Node::Ref { row, col, sheet } => Some(Rect { r0: row, c0: col, r1: row, c1: col, sheet }),
            _ => None,
        }
    }

    /// As opções da lista de `regra` para a célula (`row`, `col`) da aba
    /// `indice`. `None` quando a regra não é de lista.
    pub fn opcoes_da_lista(&self, indice: usize, row: u32, col: u32, regra: &Regra) -> Option<Vec<String>> {
        match regra {
            Regra::Lista { valores } => Some(valores.iter().filter(|s| !s.trim().is_empty())
                .take(MAXIMO_OPCOES).cloned().collect()),
            Regra::Intervalo { origem } => Some(self.textos_do_intervalo(indice, origem)),
            Regra::Formula { formula } => Some(self.opcoes_da_formula(indice, row, col, formula)),
            Regra::Listas { grupos } => Some(self.grupos_da_lista(indice, row, col, grupos).into_iter()
                .flat_map(|(_, itens)| itens).take(MAXIMO_OPCOES).collect()),
            _ => None,
        }
    }

    /// "Várias listas" (#176): cada grupo com os itens dele (separador vem sem itens).
    pub fn grupos_da_lista<'g>(&self, indice: usize, row: u32, col: u32, grupos: &'g [GrupoLista]) -> Vec<(&'g GrupoLista, Vec<String>)> {
        grupos.iter().map(|g| {
            let itens = if g.separador { Vec::new() } else {
                g.itens_literais().unwrap_or_else(|| self.opcoes_da_formula(indice, row, col, &g.fonte))
            };
            (g, itens)
        }).collect()
    }

    fn opcoes_da_formula(&self, indice: usize, row: u32, col: u32, formula: &str) -> Vec<String> {
        let corpo = formula.trim().trim_start_matches('=').trim();
        // INDIRETO(x): x é avaliado na célula e o texto vira o intervalo.
        let maiusculo = corpo.to_uppercase();
        for prefixo in ["INDIRETO(", "INDIRECT("] {
            if maiusculo.starts_with(prefixo) && corpo.ends_with(')') {
                let dentro = &corpo[prefixo.len()..corpo.len() - 1];
                let Ok(arg) = crate::formula::parser::parse_formula(dentro) else { return Vec::new() };
                let alvo = match self.avaliar_em(indice, row, col, &arg) {
                    Value::Text(t) => t,
                    outro => texto(&outro).unwrap_or_default(),
                };
                return self.intervalo_do_texto(&alvo)
                    .map(|r| self.textos_do_intervalo(indice, &r)).unwrap_or_default();
            }
        }
        if let Some(r) = self.intervalo_do_texto(corpo) {
            return self.textos_do_intervalo(indice, &r);
        }
        // Outra fórmula: o valor dela, se der um só.
        let Ok(no) = crate::formula::parser::parse_formula(corpo) else { return Vec::new() };
        texto(&self.avaliar_em(indice, row, col, &no)).into_iter().collect()
    }

    /// Confere `valor` contra `regra` com a pasta em volta: as listas leem
    /// outra aba, nomes e `INDIRETO`; o resto é o [`validar`] de sempre.
    pub fn validar_na_pasta(&self, indice: usize, row: u32, col: u32, valor: &Value, regra: &Regra) -> ResultadoValidacao {
        let digitado = texto(valor).map(|t| t.trim().to_string());
        match (regra, digitado) {
            (_, None) => ResultadoValidacao { ok: true, motivo: None },
            (Regra::Intervalo { .. } | Regra::Formula { .. } | Regra::Listas { .. }, Some(t)) => {
                let opcoes = self.opcoes_da_lista(indice, row, col, regra).unwrap_or_default();
                if opcoes.iter().any(|o| o.trim() == t) {
                    ResultadoValidacao { ok: true, motivo: None }
                } else {
                    ResultadoValidacao { ok: false, motivo: Some(crate::trf!("O valor \"{t}\" não está presente na lista de opções.")) }
                }
            }
            _ => validar(valor, regra, Some(|r, c| self.valor(indice, r, c))),
        }
    }

    /// [`Self::validar_na_pasta`] com a regra inteira: a Personalizada precisa saber a primeira célula da regra,
    /// para onde a fórmula foi escrita. Aqui a célula vale `valor` (o que se cola ou o que já está nela).
    // shortcut: na Personalizada, só a referência à própria célula vê `valor`; um intervalo que a inclui (CONT.SE($A:$A;A1)) vê o de antes. Digitando, `validar_regra_digitando` é exata.
    pub fn validar_regra(&self, indice: usize, row: u32, col: u32, valor: &Value, v: &Validacao) -> ResultadoValidacao {
        let Regra::Personalizada { formula } = &v.regra else { return self.validar_na_pasta(indice, row, col, valor, &v.regra) };
        if texto(valor).is_none() { return ResultadoValidacao { ok: true, motivo: None }; }
        let Some(mut no) = formula_personalizada_em(formula, v, row, col) else { return personalizada_falhou() };
        let literal = match valor {
            Value::Text(t) => crate::celulas::input::parse_literal(t).value,
            outro => outro.clone(),
        };
        no.walk_mut(&mut |n| if matches!(n, Node::Ref { row: r, col: c, sheet: None } if *r == row && *c == col) {
            *n = match &literal {
                Value::Number(x) => Node::Num(*x),
                Value::Bool(b) => Node::Bool(*b),
                outro => Node::Str(texto(outro).unwrap_or_default()),
            };
        });
        resultado_personalizada(&self.avaliar_em(indice, row, col, &no))
    }

    /// A conferência do que se digita: na Personalizada, o valor entra na célula numa transação, a fórmula é
    /// avaliada como no Excel (com o valor no lugar) e a transação é desfeita. Com outra transação aberta, a
    /// aproximação de [`Self::validar_regra`].
    pub fn validar_regra_digitando(&mut self, indice: usize, row: u32, col: u32, digitado: &str, v: &Validacao) -> ResultadoValidacao {
        let Regra::Personalizada { formula } = &v.regra else {
            let valor = if digitado.is_empty() { Value::Empty } else { Value::Text(digitado.to_owned()) };
            return self.validar_regra(indice, row, col, &valor, v);
        };
        if digitado.trim().is_empty() { return ResultadoValidacao { ok: true, motivo: None }; }
        let Some(no) = formula_personalizada_em(formula, v, row, col) else { return personalizada_falhou() };
        let livre = self.aba(indice).is_some_and(|a| !a.sheet.tem_transacao_aberta());
        if !livre {
            return self.validar_regra(indice, row, col, &Value::Text(digitado.to_owned()), v);
        }
        let Some(aba) = self.aba_mut(indice) else { return personalizada_falhou() };
        // Transação por fora: a do `set_cell` não fecha (não vai ao histórico) e o reverter a leva junto.
        aba.sheet.abrir_transacao();
        aba.sheet.set_cell(row, col, digitado);
        aba.sheet.tocar();
        let resultado = resultado_personalizada(&self.avaliar_em(indice, row, col, &no));
        // `tocar`: as faixas lidas (CONT.SE de coluna) guardadas com o valor provisório não valem mais.
        if let Some(aba) = self.aba_mut(indice) { aba.sheet.reverter_transacao(); aba.sheet.tocar(); }
        resultado
    }

    /// A regra que vale na célula (a primeira que a cobre) entre as `regras`
    /// da aba — a GUI usa para mostrar a mensagem de entrada ao selecionar e
    /// o alerta ao digitar. (O núcleo não lê JSON: quem chama decodifica o
    /// `Sheet.va`, por exemplo com `carregar_regras` da GUI.)
    pub fn validacao_da_celula(regras: &[Validacao], row: u32, col: u32) -> Option<&Validacao> {
        regras.iter().find(|v| v.ranges.iter().any(|r| r.contains(row, col)))
    }

    /// "Circular dados inválidos": as células da aba que têm valor e violam a
    /// regra que as cobre, em ordem de linha e coluna. Célula vazia nunca é
    /// inválida (como no Excel, que ignora em branco).
    pub fn circular_dados_invalidos(&self, indice: usize, regras: &[Validacao]) -> Vec<(u32, u32)> {
        let Some(aba) = self.aba(indice) else { return Vec::new() };
        let mut vistas = std::collections::BTreeSet::new();
        let mut invalidas = Vec::new();
        for regra in regras {
            for rect in &regra.ranges {
                let rect = rect.normalized();
                for chave in aba.sheet.chaves_no_retangulo(&rect) {
                    let par = crate::planilha::sheet::Sheet::key_to_coord(chave);
                    // A primeira regra que cobre a célula é a que vale.
                    if !vistas.insert(par) {
                        continue;
                    }
                    let (r, c) = par;
                    let primeira = Self::validacao_da_celula(regras, r, c);
                    if !primeira.is_some_and(|p| std::ptr::eq(p, regra)) {
                        continue;
                    }
                    let valor = self.valor(indice, r, c);
                    if !self.validar_regra(indice, r, c, &valor, regra).ok {
                        invalidas.push(par);
                    }
                }
            }
        }
        invalidas.sort_unstable();
        invalidas
    }
}

/// A fórmula da Personalizada (escrita para a primeira célula da regra) levada à célula, como a alça levaria.
fn formula_personalizada_em(formula: &str, v: &Validacao, row: u32, col: u32) -> Option<Node> {
    let ancora = v.ranges.first()?.normalized();
    let cru = if formula.trim_start().starts_with('=') { formula.trim().to_owned() } else { format!("={}", formula.trim()) };
    let movida = crate::operacoes::fill::shift_formula(&cru, row as i32 - ancora.r0 as i32, col as i32 - ancora.c0 as i32);
    crate::formula::parser::parse_formula(&movida[1..]).ok()
}

/// VERDADEIRO (ou número diferente de zero) passa; FALSO, erro ou texto não, como no Excel.
fn resultado_personalizada(v: &Value) -> ResultadoValidacao {
    match v {
        Value::Bool(true) => ResultadoValidacao { ok: true, motivo: None },
        Value::Number(n) if *n != 0.0 => ResultadoValidacao { ok: true, motivo: None },
        _ => personalizada_falhou(),
    }
}

fn personalizada_falhou() -> ResultadoValidacao {
    ResultadoValidacao { ok: false, motivo: Some(crate::tr!("O valor não atende à fórmula da validação.").into()) }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn pasta() -> Workbook {
        let mut w = Workbook::new();
        w.criar_aba("Dados");
        for (r, t) in ["Sungrow", "Growatt", "Fronius"].iter().enumerate() {
            w.escrever_celula(1, r as u32, 0, (*t).into());
        }
        w.definir_nome("Inversores", Rect { r0: 0, c0: 0, r1: 2, c1: 0, sheet: Some("Dados".into()) });
        w.escrever_celula(0, 0, 4, "Inversores".into());
        w
    }

    #[test]
    fn varias_listas_agrupam_validam_e_dao_a_categoria() {
        let mut w = pasta();
        let grupos = vec![
            GrupoLista { nome: "Inversores".into(), fonte: "=Dados!A1:A3".into(), separador: false },
            GrupoLista { separador: true, ..Default::default() },
            GrupoLista { nome: "Pregos".into(), fonte: "Prego 2cm; Prego 5cm".into(), separador: false },
        ];
        let regra = Regra::Listas { grupos: grupos.clone() };
        let vistos = w.grupos_da_lista(0, 7, 1, &grupos);
        assert_eq!(vistos.iter().map(|(g, i)| (g.nome.as_str(), i.len())).collect::<Vec<_>>(), [("Inversores", 3), ("", 0), ("Pregos", 2)]);
        assert_eq!(w.opcoes_da_lista(0, 7, 1, &regra).unwrap().len(), 5, "os itens de todas as listas");
        assert!(w.validar_na_pasta(0, 7, 1, &Value::Text("Prego 5cm".into()), &regra).ok);
        assert!(!w.validar_na_pasta(0, 7, 1, &Value::Text("Serrote".into()), &regra).ok);
        // CATEGORIA lê os grupos que o app decodificou para a aba.
        w.editar(0, |s| s.listas_nomeadas = vec![(vec![Rect::cell(7, 1)], grupos.clone())]);
        w.escrever_celula(0, 7, 1, "Prego 2cm".into());
        w.escrever_celula(0, 7, 2, "=CATEGORIA(B8)".into());
        assert_eq!(w.valor(0, 7, 2), Value::Text("Pregos".into()));
        w.escrever_celula(0, 7, 1, "Growatt".into());
        assert_eq!(w.valor(0, 7, 2), Value::Text("Inversores".into()), "fonte em outra aba, e acompanha a mudança");
        w.escrever_celula(0, 7, 1, "Serrote".into());
        assert!(matches!(w.valor(0, 7, 2), Value::Error(_)));
    }

    #[test]
    fn lista_por_nome_outra_aba_e_indireto() {
        let w = pasta();
        let nome = Regra::Formula { formula: "=Inversores".into() };
        assert_eq!(w.opcoes_da_lista(0, 5, 5, &nome).unwrap(), ["Sungrow", "Growatt", "Fronius"]);
        let outra = Regra::Intervalo { origem: Rect { r0: 0, c0: 0, r1: 1_048_575, c1: 0, sheet: Some("Dados".into()) } };
        assert_eq!(w.opcoes_da_lista(0, 5, 5, &outra).unwrap().len(), 3, "coluna inteira para no usado");
        // INDIRETO(E1): E1 tem o nome da lista.
        let dependente = Regra::Formula { formula: "=INDIRECT(E1)".into() };
        assert_eq!(w.opcoes_da_lista(0, 1, 4, &dependente).unwrap().len(), 3);
        let literal = Regra::Formula { formula: "=INDIRETO(\"Inversores\")".into() };
        assert!(w.validar_na_pasta(0, 1, 4, &Value::Text("Growatt".into()), &literal).ok);
        assert!(!w.validar_na_pasta(0, 1, 4, &Value::Text("Outro".into()), &literal).ok);
        assert!(w.validar_na_pasta(0, 1, 4, &Value::Empty, &literal).ok);
    }

    #[test]
    fn numero_inteiro_e_operadores_novos() {
        use crate::operacoes::validation::NumeroOp;
        let w = Workbook::new();
        let inteiro = Regra::Numero { op: NumeroOp::MaiorIgual, a: 1.0, b: None, inteiro: true };
        assert!(w.validar_na_pasta(0, 0, 0, &Value::Text("3".into()), &inteiro).ok);
        assert!(!w.validar_na_pasta(0, 0, 0, &Value::Text("2,5".into()), &inteiro).ok);
        let fora = Regra::Numero { op: NumeroOp::Fora, a: 1.0, b: Some(5.0), inteiro: false };
        assert!(!w.validar_na_pasta(0, 0, 0, &Value::Text("3".into()), &fora).ok);
        assert!(w.validar_na_pasta(0, 0, 0, &Value::Text("9".into()), &fora).ok);
    }

    #[test]
    fn circular_dados_invalidos_e_regra_da_celula() {
        use crate::operacoes::validation::{NumeroOp, QuandoValidacao, Validacao};
        let mut w = Workbook::new();
        for (r, t) in ["10", "5", "abc", "99", ""].iter().enumerate() {
            w.escrever_celula(0, r as u32, 0, (*t).into());
        }
        w.escrever_celula(0, 0, 1, "07:30".into());
        w.escrever_celula(0, 1, 1, "23:59".into());
        let regras = vec![
            Validacao {
                ranges: vec![Rect { r0: 0, c0: 0, r1: 9, c1: 0, sheet: None }],
                regra: Regra::Numero { op: NumeroOp::Entre, a: 1.0, b: Some(50.0), inteiro: false },
                quando: QuandoValidacao::Avisar, mensagem: None, mensagens: Default::default(),
            },
            Validacao {
                ranges: vec![Rect { r0: 0, c0: 1, r1: 9, c1: 1, sheet: None }],
                regra: Regra::Hora { op: NumeroOp::Entre, a: "08:00".into(), b: Some("18:00".into()) },
                quando: QuandoValidacao::Recusar, mensagem: None,
                mensagens: crate::operacoes::validation::MensagensValidacao {
                    entrada_titulo: Some("Hora".into()), ..Default::default() },
            },
        ];
        assert_eq!(w.circular_dados_invalidos(0, &regras), vec![(0, 1), (1, 1), (2, 0), (3, 0)]);
        assert!(Workbook::validacao_da_celula(&regras, 0, 1).unwrap().mensagem_de_entrada().is_some());
        assert!(Workbook::validacao_da_celula(&regras, 5, 5).is_none());
    }

    /// "Personalizado" do Excel (01/12/2026): `=CONT.SE($A:$A;A1)=1` não deixa repetir; `=B1>A1` compara com o vizinho.
    #[test]
    fn personalizada_confere_como_o_excel() {
        use crate::operacoes::validation::QuandoValidacao;
        let mut w = Workbook::new();
        for (r, t) in ["10", "20", "30"].iter().enumerate() { w.escrever_celula(0, r as u32, 0, (*t).into()); }
        let unico = Validacao { ranges: vec![Rect::new(0, 0, 99, 0)], regra: Regra::Personalizada { formula: "=CONT.SE($A:$A;A1)=1".into() },
            quando: QuandoValidacao::Recusar, mensagem: None, mensagens: Default::default() };
        // Digitando: o valor entra no lugar, como no Excel.
        assert!(w.validar_regra_digitando(0, 3, 0, "40", &unico).ok);
        assert!(!w.validar_regra_digitando(0, 3, 0, "20", &unico).ok, "20 já existe");
        assert!(w.validar_regra_digitando(0, 1, 0, "20", &unico).ok, "a própria célula não conta duas vezes");
        assert_eq!(w.valor(0, 3, 0), Value::Empty, "a conferência não deixa nada escrito");
        assert!(!w.aba(0).unwrap().sheet.tem_transacao_aberta());
        assert!(w.validar_regra_digitando(0, 3, 0, "", &unico).ok, "em branco passa");
        // Circular dados inválidos: com um repetido, as duas células.
        w.escrever_celula(0, 3, 0, "10".into());
        assert_eq!(w.circular_dados_invalidos(0, std::slice::from_ref(&unico)), vec![(0, 0), (3, 0)]);
        // Vizinho, levada a cada linha.
        w.escrever_celula(0, 0, 1, "5".into());
        let maior = Validacao { ranges: vec![Rect::new(0, 2, 9, 2)], regra: Regra::Personalizada { formula: "=C1>B1".into() },
            quando: QuandoValidacao::Recusar, mensagem: None, mensagens: Default::default() };
        assert!(w.validar_regra_digitando(0, 0, 2, "6", &maior).ok);
        assert!(!w.validar_regra_digitando(0, 0, 2, "4", &maior).ok);
        assert!(!w.validar_regra(0, 0, 2, &Value::Text("4".into()), &maior).ok, "a colagem também confere");
    }
}
