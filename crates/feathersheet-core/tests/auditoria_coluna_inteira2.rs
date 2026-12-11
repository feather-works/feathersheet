//! Auditoria 2 do corte de `A:A` (corte pelas colunas lidas, `Evaluator::com_raiz`, paralelo) e do
//! `comparar_menu` (Classificar pelo menu, `ordenacao_ext`, ORDER BY do SQL).
use feathersheet_core::formula::parser::parse_formula;
use feathersheet_core::planilha::workbook::Workbook;
use feathersheet_core::{ErrorCode, Rect, Value};

/// A1:A10 = 10, 9, …, 1.
fn w10() -> Workbook {
    let mut w = Workbook::new();
    for r in 0..10u32 {
        w.escrever_celula(0, r, 0, format!("{}", 10 - r));
    }
    w
}

/// Era bug (exposto pelo corte por coluna): coluna com conteúdo só na linha 1 (ou vazia) vira faixa de uma
/// célula, e `FILTRO` de uma linha dá #VALOR! (`fn_filter` exige `include.len() > 1` para filtrar por
/// linha). Antes o corte era a última linha da aba, e B:B tinha as 10 linhas de A.
#[test]
fn filtro_de_coluna_inteira_com_uma_linha_so() {
    let mut w = w10();
    w.escrever_celula(0, 0, 1, "7".into());
    w.escrever_celula(0, 0, 3, "=SOMA(FILTRO(B:B;ÉNÚM(B:B)))".into());
    assert_eq!(w.valor(0, 0, 3), Value::Number(7.0), "B só tem B1");
    // Coluna vazia: nada passa no filtro, o mesmo erro da faixa de duas linhas (não #VALOR!).
    w.escrever_celula(0, 1, 3, "=LINS(FILTRO(G:G;G:G<>\"\"))".into());
    w.escrever_celula(0, 2, 3, "=LINS(FILTRO(G1:G2;G1:G2<>\"\"))".into());
    assert_eq!(w.valor(0, 1, 3), w.valor(0, 2, 3));
}

/// A raiz do bug acima, anterior ao commit: Excel dá 7 para `FILTRO(B1;ÉNÚM(B1))` e `FILTRO({7};{VERDADEIRO})`.
#[test]
fn filtro_de_uma_celula() {
    let mut w = Workbook::new();
    w.escrever_celula(0, 0, 1, "7".into());
    w.escrever_celula(0, 0, 3, "=SOMA(FILTRO(B1;ÉNÚM(B1)))".into());
    w.escrever_celula(0, 1, 3, "=SOMA(FILTRO({7};{VERDADEIRO}))".into());
    assert_eq!(w.valor(0, 0, 3), Value::Number(7.0));
    assert_eq!(w.valor(0, 1, 3), Value::Number(7.0));
}

/// Era bug: `Workbook::avaliar_em` (formatação condicional, validação de dados) passa a célula avaliada como
/// `here`, e o corte tira a área derramada da âncora `here` como se fosse a da própria fórmula. A regra
/// `=SOMA(A:A*1)` sobre A1:A10 (A1 = SEQUÊNCIA(10)) dá 1 em A1 e 55 nas outras.
#[test]
fn avaliar_em_na_celula_ancora_ve_o_derramamento() {
    let mut w = Workbook::new();
    w.escrever_celula(0, 0, 0, "=SEQUÊNCIA(10)".into());
    let _ = w.valor(0, 0, 0);
    for f in ["SOMA(A:A*1)", "LINS(FILTRO(A:A;A:A>5))", "LINS(A:A*1)"] {
        let no = parse_formula(f).unwrap();
        assert_eq!(w.avaliar_em(0, 0, 0, &no), w.avaliar_em(0, 1, 0, &no), "{f} em A1 e em A2");
    }
}

/// Âncora em outra coluna que derrama para dentro das colunas lidas: o valor de fora (`Workbook::valor`)
/// garante os derramamentos antes; dá certo na primeira avaliação, com cálculo manual também.
#[test]
fn ancora_de_outra_coluna_derramando_para_dentro() {
    for f in ["=SEQUÊNCIA(10;3)", "=TRANSPOR(SEQUÊNCIA(3;10))", "=SE(SEQUÊNCIA(10;3)>0;1;0)"] {
        for manual in [false, true] {
            let mut w = Workbook::new();
            w.definir_calculo_manual(manual);
            w.escrever_celula(0, 0, 0, f.into());
            w.escrever_celula(0, 0, 5, "=LINS(FILTRO(B:B;B:B>0))".into());
            w.escrever_celula(0, 1, 5, "=LINS(C:C*1)".into());
            w.definir_calculo_manual(false);
            assert_eq!((w.valor(0, 0, 5), w.valor(0, 1, 5)), (Value::Number(10.0), Value::Number(10.0)), "{f}");
            w.calcular_tudo();
            assert_eq!((w.valor(0, 0, 5), w.valor(0, 1, 5)), (Value::Number(10.0), Value::Number(10.0)), "{f}");
        }
    }
    // A âncora derrama mais ou menos: o corte acompanha.
    for (lida, anc) in [("A", "=SEQUÊNCIA(C1)"), ("B", "=SEQUÊNCIA(C1;2)")] {
        let mut w = Workbook::new();
        w.escrever_celula(0, 0, 2, "10".into());
        w.escrever_celula(0, 0, 0, anc.into());
        w.escrever_celula(0, 0, 4, format!("=LINS(FILTRO({lida}:{lida};{lida}:{lida}<>\"x\"))"));
        for n in [10, 20, 5] {
            w.escrever_celula(0, 0, 2, n.to_string());
            assert_eq!(w.valor(0, 0, 4), Value::Number(n as f64), "{anc} com {n}");
        }
    }
}

/// Apagar a última linha encolhe o corte; desfazer/refazer acompanham.
#[test]
fn apagar_desfazer_refazer_mexem_no_corte() {
    let f = "=LINS(FILTRO(A:A;A:A<>\"x\"))";
    let mut w = w10();
    w.escrever_celula(0, 0, 2, f.into());
    assert_eq!(w.valor(0, 0, 2), Value::Number(10.0));
    w.escrever_celula(0, 9, 0, "".into());
    assert_eq!(w.valor(0, 0, 2), Value::Number(9.0));
    let mut w = w10();
    w.escrever_celula(0, 0, 2, f.into());
    w.escrever_celula(0, 14, 0, "15".into());
    assert_eq!(w.valor(0, 0, 2), Value::Number(15.0));
    w.editar(0, |s| { s.undo(); });
    assert_eq!(w.valor(0, 0, 2), Value::Number(10.0));
    w.editar(0, |s| { s.redo(); });
    assert_eq!(w.valor(0, 0, 2), Value::Number(15.0));
}

/// Nome de intervalo, nome de fórmula, LET e LAMBDA com coluna inteira de outra aba: o mesmo corte.
#[test]
fn nomes_let_lambda_levam_o_corte_comum() {
    let mut w = w10();
    let p2 = w.criar_aba("Plan2");
    for r in 0..5u32 {
        w.escrever_celula(p2, r, 0, "1".into());
    }
    w.definir_nome("Dados", Rect { sheet: Some("Planilha1".into()), ..Rect::new(0, 0, 99_999_999, 0) });
    w.definir_nome_formula("DadosF", "=Planilha1!A:A", None);
    w.definir_nome_formula("Lf", "=LAMBDA(c;LINS(FILTRO(c;Plan2!A:A>0)))", None);
    for (r, f) in ["=LINS(FILTRO(Dados;Plan2!A:A>0))", "=LINS(FILTRO(DadosF;Plan2!A:A>0))",
        "=LINS(FILTRO(Planilha1!A:A;Plan2!A:A>0))", "=LET(x;Planilha1!A:A;LINS(FILTRO(x;Plan2!A:A>0)))", "=Lf(A:A)"]
        .iter().enumerate() {
        w.escrever_celula(0, r as u32, 6, f.to_string());
        assert_eq!(w.valor(0, r as u32, 6), Value::Number(5.0), "{f}");
    }
    // shortcut conhecido: INDIRETO leva só o corte das próprias colunas (10 contra 5).
    w.escrever_celula(0, 9, 6, "=LINS(FILTRO(INDIRETO(\"A:A\");Plan2!A:A>0))".into());
    assert!(matches!(w.valor(0, 9, 6), Value::Error(e) if e.code == ErrorCode::Value));
}

/// Fórmula na coluna lida, abaixo dos dados: conta no corte (não é circular, ninguém a lê de volta).
#[test]
fn formula_abaixo_dos_dados_na_coluna_lida() {
    let mut w = w10();
    w.escrever_celula(0, 99, 0, "=LINS(FILTRO(A1:A10;A1:A10>0))".into());
    w.escrever_celula(0, 0, 3, "=LINS(FILTRO(A:A;A:A<>\"x\"))".into());
    assert_eq!(w.valor(0, 0, 3), Value::Number(100.0));
    // A que se lê é circular.
    w.escrever_celula(0, 120, 0, "=LINS(FILTRO(A:A;A:A<>\"x\"))".into());
    assert!(matches!(w.valor(0, 120, 0), Value::Error(e) if e.code == ErrorCode::Circular));
}

/// O teste `paralelo_e_preguicoso_dao_o_mesmo` (auditoria 1) não passa pelo paralelo: FILTRO faz a
/// fórmula virar âncora de matriz (avulsa) e `definir_calculo_manual(false)` já calcula tudo. Sem FILTRO
/// e sem o cálculo manual, o paralelo calcula a coluna; o sorteio abaixo cobre o resto.
#[test]
fn coluna_inteira_entra_no_paralelo() {
    let mut w = w10();
    w.escrever_celula(0, 0, 7, "=SEQUÊNCIA(30)".into());
    for r in 0..40u32 {
        w.escrever_celula(0, r, 1, format!("=SOMARPRODUTO((A:A>=A{})*LIN(A:A))", r % 10 + 1));
    }
    assert_eq!(w.calcular_em_paralelo(), 40);
    let mut preg = w10();
    preg.escrever_celula(0, 0, 7, "=SEQUÊNCIA(30)".into());
    for r in 0..40u32 {
        preg.escrever_celula(0, r, 1, format!("=SOMARPRODUTO((A:A>=A{})*LIN(A:A))", r % 10 + 1));
        assert_eq!(w.valor(0, r, 1), preg.valor(0, r, 1), "B{}", r + 1);
    }
}

struct Lcg(u64);
impl Lcg {
    fn n(&mut self, m: u32) -> u32 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((self.0 >> 33) % m as u64) as u32
    }
}

/// Monta a pasta do sorteio `semente`; `inteira`: `A:A`, senão `A1:A300` (a verdade).
fn montar(semente: u64, inteira: bool) -> Workbook {
    let mut g = Lcg(semente);
    let f = |s: &str| -> String {
        // `{X}` vira `X:X` ou `X1:X300`; `{X-Y}` vira `X:Y` ou `X1:Y300`.
        let mut out = String::new();
        let mut it = s.split('{');
        out.push_str(it.next().unwrap());
        for p in it {
            let (dentro, resto) = p.split_once('}').unwrap();
            let (a, b) = dentro.split_once('-').unwrap_or((dentro, dentro));
            if inteira { out.push_str(&format!("{a}:{b}")) } else { out.push_str(&format!("{a}1:{b}300")) }
            out.push_str(resto);
        }
        out
    };
    let mut w = Workbook::new();
    for c in 0..2u32 {
        let n = 3 + g.n(40);
        for r in 0..n {
            let t = match g.n(6) { 0 => String::new(), 1 => format!("t{}", g.n(9)), _ => format!("{}", g.n(20)) };
            // As duas primeiras linhas sempre com número: FILTRO de uma linha tem bug próprio (acima).
            let t = if r < 2 { format!("{}", 1 + g.n(20)) } else { t };
            if !t.is_empty() { w.escrever_celula(0, r, c, t); }
        }
    }
    // C: âncora que derrama para C e D (D só tem derramamento de outra coluna).
    let rc = g.n(5);
    let ancora = match g.n(4) {
        0 => format!("=SEQUÊNCIA({};2)", 2 + g.n(30)),
        1 => f("=FILTRO({A-B};({A}<>\"\")*({B}<>\"\"))"),
        2 => format!("=TRANSPOR(SEQUÊNCIA(2;{}))", 2 + g.n(30)),
        _ => f("=CLASSIFICARPOR(FILTRO({A-B};{A}<>\"\");FILTRO({A};{A}<>\"\");-1)"),
    };
    w.escrever_celula(0, rc, 2, ancora);
    // F: âncora que lê D (alimentada pela âncora de C, de outra coluna).
    let rf = g.n(5);
    w.escrever_celula(0, rf, 5, f(["=CLASSIFICAR(FILTRO({D};{D}<>\"\"))", "=FILTRO({C-D};{D}<>\"\")"][g.n(2) as usize]));
    // H: leitores escalares (soltos) de várias colunas.
    let leitores = ["=SOMARPRODUTO(({X}>5)*1)", "=SOMARPRODUTO(ÉNÚM({X})*{X})", "=LINS(FILTRO({X};{X}<>\"\"))",
        "=SOMA(FILTRO({X};ÉNÚM({X})))", "=SOMARPRODUTO(({X}>3)*LIN({X}))"];
    let colunas = ["A", "B", "C", "D", "F"];
    for r in 0..12u32 {
        let l = leitores[g.n(leitores.len() as u32) as usize].replace('X', colunas[g.n(colunas.len() as u32) as usize]);
        w.escrever_celula(0, r, 7, f(&l));
    }
    // I: coluna empacotada (o paralelo calcula a que não lê área derramada). Sem FILTRO: função de
    // matriz dinâmica faz a fórmula virar âncora avulsa, fora do paralelo.
    let col = colunas[g.n(colunas.len() as u32) as usize];
    for r in 0..40u32 {
        w.escrever_celula(0, r, 8, f(&format!("=SOMARPRODUTO(({{{col}}}>A{})*1)+SOMARPRODUTO(ÉNÚM({{{col}}})*LIN({{{col}}}))", r + 1)));
    }
    w
}

fn grade(w: &Workbook) -> Vec<Value> {
    let mut v = Vec::new();
    for r in 0..120u32 { for c in 0..10u32 { v.push(w.valor(0, r, c)); } }
    v
}

#[test]
fn sorteio_paralelo_preguicoso_e_verdade() {
    let mut falhas = Vec::new();
    let mut no_paralelo = 0;
    for semente in 1..300u64 {
        let verdade = grade(&montar(semente, false));
        let preg = grade(&montar(semente, true));
        let mut w = montar(semente, true);
        if w.calcular_em_paralelo() > 0 { no_paralelo += 1; }
        let par = grade(&w);
        let mut w2 = montar(semente, true);
        let _ = grade(&w2);
        w2.calcular_tudo();
        let tudo = grade(&w2);
        for (nome, g) in [("preguiçoso", &preg), ("paralelo", &par), ("calcular_tudo", &tudo)] {
            if let Some(i) = (0..g.len()).find(|&i| g[i] != verdade[i]) {
                let w = montar(semente, true);
                let s = &w.aba(0).unwrap().sheet;
                let (r, c) = (i as u32 / 10, i as u32 % 10);
                falhas.push(format!("semente {semente} {nome}: {}{} {} = {:?}, verdade {:?} | C:{} F:{}",
                    feathersheet_core::celulas::refs::col_name(c), r + 1, s.get_raw(r, c), g[i], verdade[i],
                    (0..5).map(|r| s.get_raw(r, 2)).collect::<String>(), (0..5).map(|r| s.get_raw(r, 5)).collect::<String>()));
            }
        }
    }
    assert!(falhas.is_empty(), "{} falhas:\n{}", falhas.len(), falhas.join("\n"));
    assert!(no_paralelo > 50, "o paralelo quase não entrou: {no_paralelo}");
}

#[test]
fn sorteio_deterministico() {
    for semente in [3u64, 17, 42, 99] {
        let base = { let mut w = montar(semente, true); w.calcular_em_paralelo(); grade(&w) };
        for _ in 0..20 {
            let mut w = montar(semente, true);
            w.calcular_em_paralelo();
            assert_eq!(grade(&w), base, "semente {semente}");
            assert_eq!(grade(&montar(semente, true)), grade(&montar(semente, true)));
        }
    }
}

// ------------------------------------------------------------------ Classificar pelo menu

use feathersheet_core::operacoes::ops::{planejar_ordenacao_com, SortKey};
use feathersheet_core::operacoes::ordenacao_ext::{planejar_por_linhas, ChaveOrdem, CriterioOrdem};
use feathersheet_core::CellError;

fn mistura() -> Vec<Value> {
    let e = |c| Value::Error(CellError::new(c));
    vec![Value::Empty, Value::Number(0.0), Value::Number(-1.0), Value::Number(2.0), Value::Number(10.0),
        Value::Text("".into()), Value::Text("a".into()), Value::Text("A".into()), Value::Text("b".into()),
        Value::Text("5".into()), Value::Text("ter".into()), Value::Text("seg".into()), Value::Bool(false),
        Value::Bool(true), e(ErrorCode::Na), e(ErrorCode::Div0)]
}

/// Classe do Excel no Classificar crescente: números, textos, lógicos, erros; vazia à parte.
fn classe(v: &Value) -> u8 {
    match v { Value::Number(_) => 0, Value::Text(_) => 1, Value::Bool(_) => 2, Value::Error(_) => 3, _ => 9 }
}

/// Confere o resultado: vazias todas no fim; antes delas, classe e valor em ordem (invertida no decrescente).
fn conferir_ordem(vals: &[Value], crescente: bool) {
    let n_vazias = vals.iter().filter(|v| v.is_empty()).count();
    assert!(vals[vals.len() - n_vazias..].iter().all(Value::is_empty), "vazia fora do fim: {vals:?}");
    for par in vals[..vals.len() - n_vazias].windows(2) {
        let (a, b) = if crescente { (&par[0], &par[1]) } else { (&par[1], &par[0]) };
        let ok = match (a, b) {
            _ if classe(a) != classe(b) => classe(a) < classe(b),
            (Value::Number(x), Value::Number(y)) => x <= y,
            (Value::Text(x), Value::Text(y)) => x.to_lowercase() <= y.to_lowercase(),
            (Value::Bool(x), Value::Bool(y)) => x <= y,
            _ => true,
        };
        assert!(ok, "fora de ordem ({}): {a:?} antes de {b:?} em {vals:?}", if crescente { "crescente" } else { "decrescente" });
    }
}

#[test]
fn classificar_menu_mistura_sorteada_uma_e_duas_chaves() {
    let m = mistura();
    let mut g = Lcg(7);
    for rodada in 0..300 {
        let n = 2 + g.n(30);
        let col: Vec<[Value; 2]> = (0..n).map(|_| [m[g.n(m.len() as u32) as usize].clone(), m[g.n(m.len() as u32) as usize].clone()]).collect();
        let (asc0, asc1, mai) = (g.n(2) == 0, g.n(2) == 0, g.n(2) == 0);
        let keys = [SortKey { col: 0, ascending: asc0 }, SortKey { col: 1, ascending: asc1 }];
        let plano = std::panic::catch_unwind(|| planejar_ordenacao_com(Rect::new(0, 0, n - 1, 1), &keys, false, n - 1, mai,
            |r, c| col[r as usize][c as usize].clone()));
        let Ok(plano) = plano else { panic!("rodada {rodada}: pânico com {col:?}") };
        let ordem: Vec<u32> = plano.map_or_else(|| (0..n).collect(), |p| p.ordem);
        let primeira: Vec<Value> = ordem.iter().map(|&r| col[r as usize][0].clone()).collect();
        conferir_ordem(&primeira, asc0);
        // Segunda chave: dentro de cada grupo empatado na primeira (mesmo valor), em ordem.
        let mut i = 0;
        while i < ordem.len() {
            let mut j = i;
            let igual = |a: &Value, b: &Value| a == b || (matches!((a, b), (Value::Error(_), Value::Error(_))))
                || matches!((a, b), (Value::Text(x), Value::Text(y)) if !mai && x.to_lowercase() == y.to_lowercase());
            while j + 1 < ordem.len() && igual(&col[ordem[i] as usize][0], &col[ordem[j + 1] as usize][0]) { j += 1; }
            let segunda: Vec<Value> = ordem[i..=j].iter().map(|&r| col[r as usize][1].clone()).collect();
            conferir_ordem(&segunda, asc1);
            i = j + 1;
        }
        // Mesma coisa pela janela (planejar_por_linhas), por valor e por lista personalizada.
        let lista = ChaveOrdem { indice: 0, ascendente: asc0, criterio: CriterioOrdem::Lista(vec!["seg".into(), "ter".into()]) };
        for chaves in [vec![ChaveOrdem { indice: 0, ascendente: asc0, criterio: CriterioOrdem::Valor }], vec![lista]] {
            let r = std::panic::catch_unwind(|| planejar_por_linhas(Rect::new(0, 0, n - 1, 1), &chaves, false, mai, n - 1,
                &|r, c| col[r as usize][c as usize].clone(), &|_, _| (None, None)));
            let Ok(p) = r else { panic!("rodada {rodada}: pânico na janela com {col:?}") };
            let ordem: Vec<u32> = p.map_or_else(|| (0..n).collect(), |p| p.ordem);
            let v: Vec<Value> = ordem.iter().map(|&r| col[r as usize][0].clone()).collect();
            let n_vazias = v.iter().filter(|x| x.is_empty()).count();
            assert!(v[v.len() - n_vazias..].iter().all(Value::is_empty), "{chaves:?}: vazia fora do fim: {v:?}");
            if matches!(chaves[0].criterio, CriterioOrdem::Valor) {
                conferir_ordem(&v, asc0);
            }
        }
    }
}

#[test]
fn classificar_menu_lista_personalizada_como_o_excel() {
    let col = [Value::Text("ter".into()), Value::Empty, Value::Number(3.0), Value::Text("seg".into()), Value::Text("x".into()),
        Value::Text("SEG".into())];
    let plano = |asc| {
        let chaves = [ChaveOrdem { indice: 0, ascendente: asc, criterio: CriterioOrdem::Lista(vec!["seg".into(), "ter".into()]) }];
        planejar_por_linhas(Rect::new(0, 0, 5, 0), &chaves, false, false, 5, &|r, _| col[r as usize].clone(), &|_, _| (None, None))
            .unwrap().ordem
    };
    // seg, SEG (empate, ordem original), ter; fora da lista em ordem normal (3, "x"); vazia no fim.
    assert_eq!(plano(true), vec![3, 5, 0, 2, 4, 1]);
    // Decrescente inverte tudo menos a vazia.
    assert_eq!(plano(false), vec![4, 2, 0, 3, 5, 1]);
}

#[test]
fn sql_order_by_com_tipos_misturados() {
    let mut w = Workbook::new();
    for (r, t) in ["V", "10", "c", "9", "VERDADEIRO", "=NÃO.DISP()", "b", "", "-2", "a"].iter().enumerate() {
        if !t.is_empty() { w.escrever_celula(0, r as u32, 0, t.to_string()); }
    }
    w.escrever_celula(0, 0, 2, "=SQL(\"SELECT V FROM A1:A10 ORDER BY V\")".into());
    w.escrever_celula(0, 0, 3, "=SQL(\"SELECT V FROM A1:A10 ORDER BY V DESC\")".into());
    let col = |c| (0..11u32).map(|r| w.valor(0, r, c)).collect::<Vec<_>>();
    // Números (e VERDADEIRO = 1) antes dos textos, erro depois, vazia no fim nos dois sentidos.
    let (asc, desc) = (col(2), col(3));
    assert_eq!(&asc[1..5], &[Value::Number(-2.0), Value::Bool(true), Value::Number(9.0), Value::Number(10.0)]);
    assert!(matches!(asc[8], Value::Error(_)) && asc[9].is_empty(), "{asc:?}");
    assert!(matches!(desc[1], Value::Error(_)) && desc[9].is_empty(), "{desc:?}");
    assert_eq!(&desc[5..9], &[Value::Number(10.0), Value::Number(9.0), Value::Bool(true), Value::Number(-2.0)]);
}

