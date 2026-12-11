//! Auditoria do corte de `A:A` na última linha usada (commit 2a6a3cb): realimentação do derramamento,
//! cortes diferentes entre abas, LINS/COLS/LIN, o comparador de ordenar e o cálculo paralelo.
use feathersheet_core::celulas::values::comparar_para_ordenar;
use feathersheet_core::operacoes::ops::{planejar_ordenacao, SortKey};
use feathersheet_core::planilha::workbook::Workbook;
use feathersheet_core::{ErrorCode, Rect, Value};
use std::cmp::Ordering;

/// A1:A10 = 10, 9, …, 1.
fn w10() -> Workbook {
    let mut w = Workbook::new();
    for r in 0..10u32 {
        w.escrever_celula(0, r, 0, format!("{}", 10 - r));
    }
    w
}

fn ultima(w: &Workbook) -> u32 {
    w.aba(0).unwrap().sheet.used_rect().r1
}

fn calc(f: &str) -> Value {
    let mut w = w10();
    w.escrever_celula(0, 40, 5, f.into());
    w.valor(0, 40, 5)
}

/// BUG: a área derramada conta na "última linha usada", e a fórmula de coluna inteira lê a
/// própria área derramada: cada recálculo cresce 50 mil linhas até virar #NÚM!.
#[test]
fn classificar_coluna_inteira_abaixo_dos_dados_nao_cresce_a_cada_recalculo() {
    let mut w = w10();
    w.escrever_celula(0, 50_000, 2, "=CLASSIFICAR(A:A)".into());
    let _ = w.valor(0, 50_000, 2);
    let antes = ultima(&w);
    for _ in 0..3 {
        w.calcular_tudo();
        let _ = w.valor(0, 50_000, 2);
    }
    assert!(!matches!(w.valor(0, 50_000, 2), Value::Error(_)), "{:?}", w.valor(0, 50_000, 2));
    assert_eq!(ultima(&w), antes, "o derramamento cresceu sozinho");
}

/// BUG: o mesmo com FILTRO que aceita a vazia: cada edição em A soma uma linha ao resultado.
#[test]
fn filtro_coluna_inteira_que_aceita_vazia_fica_do_mesmo_tamanho() {
    let mut w = w10();
    w.escrever_celula(0, 1, 1, "=FILTRO(A:A;A:A<>\"x\")".into());
    let _ = w.valor(0, 1, 1);
    let antes = ultima(&w);
    for i in 0..3 {
        w.escrever_celula(0, 0, 0, format!("{}", 100 + i));
        let _ = w.valor(0, 1, 1);
    }
    assert_eq!(ultima(&w), antes, "o derramamento cresceu uma linha por edição");
}

#[test]
fn filtro_que_nao_aceita_vazia_fica_estavel_e_propria_coluna_e_circular() {
    let mut w = w10();
    w.escrever_celula(0, 1, 1, "=FILTRO(A:A;A:A>0)".into());
    let _ = w.valor(0, 1, 1);
    let antes = ultima(&w);
    w.escrever_celula(0, 0, 0, "50".into());
    let _ = w.valor(0, 1, 1);
    assert_eq!(ultima(&w), antes);
    let mut w = w10();
    w.escrever_celula(0, 20, 0, "=SOMA(CLASSIFICAR(A:A))".into());
    assert!(matches!(w.valor(0, 20, 0), Value::Error(e) if e.code == ErrorCode::Circular));
}

/// BUG: cada aba tem o seu corte; `A:A` (10 linhas) contra `Plan2!A:A` (5) não batem.
/// No Excel as duas têm 1.048.576 linhas: dá as 5 linhas.
#[test]
fn filtro_com_coluna_inteira_de_outra_aba_nao_da_valor() {
    let mut w = w10();
    let p2 = w.criar_aba("Plan2");
    for r in 0..5u32 {
        w.escrever_celula(p2, r, 0, "1".into());
    }
    w.escrever_celula(0, 0, 6, "=LINS(FILTRO(A:A;Plan2!A:A>0))".into());
    assert_eq!(w.valor(0, 0, 6), Value::Number(5.0));
}

#[test]
fn outras_abas_e_faixas_grandes_que_estao_certas() {
    let mut w = w10();
    let p2 = w.criar_aba("Plan2");
    for r in 0..5u32 {
        w.escrever_celula(p2, r, 0, "1".into());
    }
    w.escrever_celula(0, 0, 6, "=SOMARPRODUTO(A:A;Plan2!A:A)".into());
    assert_eq!(w.valor(0, 0, 6), Value::Number(40.0));
    w.escrever_celula(0, 1, 6, "=SOMARPRODUTO((A:A>0)*Plan2!A:A)".into());
    assert_eq!(w.valor(0, 1, 6), Value::Number(5.0));
    assert_eq!(calc("=LINS(FILTRO(A1:A2000000;A1:A2000000>0))"), Value::Number(10.0));
    assert_eq!(calc("=SOMA(A500:A10000000)"), Value::Number(0.0));
    assert_eq!(calc("=LINS(CLASSIFICAR(A500:A10000000))"), Value::Number(1.0));
}

#[test]
fn lins_cols_lin_nao_regrediram() {
    for (f, n) in [
        ("=LINS(A1:B3)", 3.0), ("=COLS({1;2;3})", 1.0), ("=COLS({1\\2\\3})", 3.0), ("=LINS(1)", 1.0),
        ("=LINS(INDIRETO(\"A1:A5\"))", 5.0), ("=LINS(DESLOC(A1;0;0;4;2))", 4.0), ("=COLS(DESLOC(A1;0;0;4;2))", 2.0),
        ("=LINS(SEQUÊNCIA(3;2))", 3.0), ("=COLS(SEQUÊNCIA(3;2))", 2.0), ("=LIN(A:A)", 1.0), ("=LIN()", 41.0),
        ("=LIN(A5)", 5.0), ("=LIN(A5:A7)", 5.0), ("=SOMA(LIN(A5:A7))", 18.0),
        ("=ÍNDICE(CLASSIFICAR(A1:A3;1;VERDADEIRO);1)", 8.0), ("=ÍNDICE(CLASSIFICAR(A1:A3;1;FALSO);1)", 10.0),
    ] {
        assert_eq!(calc(f), Value::Number(n), "{f}");
    }
    let mut w = w10();
    let p2 = w.criar_aba("Plan2");
    w.escrever_celula(p2, 0, 0, "1".into());
    w.escrever_celula(0, 0, 6, "=LINS(Plan2!A1:A7)".into());
    assert_eq!(w.valor(0, 0, 6), Value::Number(7.0));
}

/// O comparador novo é ordem total de verdade (todos os trios) e CLASSIFICAR de mistura não entra em pânico.
#[test]
fn comparar_para_ordenar_e_ordem_total() {
    let erro = |c| Value::Error(feathersheet_core::CellError::new(c));
    let vals = [Value::Empty, Value::Number(0.0), Value::Number(-1.0), Value::Number(2.0), Value::Text("".into()),
        Value::Text("a".into()), Value::Text("A".into()), Value::Text("b".into()), Value::Bool(false), Value::Bool(true),
        erro(ErrorCode::Na), erro(ErrorCode::Div0)];
    for a in &vals {
        assert_eq!(comparar_para_ordenar(a, a), Ordering::Equal);
        for b in &vals {
            assert_eq!(comparar_para_ordenar(a, b), comparar_para_ordenar(b, a).reverse(), "{a:?} {b:?}");
            for c in &vals {
                let (ab, bc, ac) = (comparar_para_ordenar(a, b), comparar_para_ordenar(b, c), comparar_para_ordenar(a, c));
                if ab != Ordering::Greater && bc != Ordering::Greater {
                    assert_ne!(ac, Ordering::Greater, "{a:?} <= {b:?} <= {c:?}");
                }
            }
        }
    }
    let mut w = Workbook::new();
    for (r, t) in ["3", "", "=\"\"", "FALSO", "b", "=1/0", "0", "VERDADEIRO", "-1", "a"].iter().enumerate() {
        if !t.is_empty() {
            w.escrever_celula(0, r as u32, 0, t.to_string());
        }
    }
    w.escrever_celula(0, 0, 3, "=LINS(CLASSIFICAR(A1:A10))".into());
    assert_eq!(w.valor(0, 0, 3), Value::Number(10.0));
    w.escrever_celula(0, 1, 3, "=LINS(CLASSIFICARPOR(A1:A10;A1:A10;-1))".into());
    assert_eq!(w.valor(0, 1, 3), Value::Number(10.0));
}

/// BUG (anterior ao commit, mesma família): a ordenação pelo menu usa `compare_exato`, em que a vazia vira
/// 0, "" ou FALSO conforme o outro lado — não é transitiva (vazia = 0, vazia = "", 0 < "") e o `sort_by`
/// do Rust entra em pânico. Coluna com número, vazia e `=""` (ou FALSO) basta.
#[test]
fn ordenar_pelo_menu_com_vazias_misturadas_nao_entra_em_panico() {
    let vals = [Value::Number(3.0), Value::Empty, Value::Text("".into()), Value::Number(-1.0), Value::Bool(false),
        Value::Text("b".into()), Value::Number(0.0), Value::Text("a".into()), Value::Bool(true)];
    let mut s = 1u64;
    for _ in 0..50 {
        let col: Vec<Value> = (0..40).map(|_| {
            s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            vals[(s >> 33) as usize % vals.len()].clone()
        }).collect();
        let r = std::panic::catch_unwind(|| {
            planejar_ordenacao(Rect::new(0, 0, 39, 0), &[SortKey { col: 0, ascending: true }], false, 39,
                |r, _| col[r as usize].clone())
        });
        assert!(r.is_ok(), "pânico ao ordenar {col:?}");
    }
}

/// Coluna empacotada lendo `A:A`: o paralelo dá o mesmo que o preguiçoso.
#[test]
fn paralelo_e_preguicoso_dao_o_mesmo() {
    let montar = || {
        let mut w = w10();
        w.definir_calculo_manual(true);
        w.escrever_celula(0, 0, 7, "=SEQUÊNCIA(30)".into());
        for r in 0..20u32 {
            w.escrever_celula(0, r, 1, format!("=SOMARPRODUTO((A:A>=A{})*LIN(A:A))+LINS(FILTRO(A:A;A:A<>\"x\"))", r + 1));
        }
        w.definir_calculo_manual(false);
        w
    };
    let preguicoso = montar();
    let mut paralelo = montar();
    paralelo.calcular_em_paralelo();
    for r in 0..20u32 {
        assert_eq!(paralelo.valor(0, r, 1), preguicoso.valor(0, r, 1), "B{}", r + 1);
    }
}

/// A coluna alimentada por derramamento de outra fórmula entra no corte; a área da própria fórmula não.
#[test]
fn coluna_derramada_por_outra_formula_entra_no_corte() {
    let mut w = Workbook::new();
    w.escrever_celula(0, 0, 0, "=SEQUÊNCIA(10)".into());
    w.escrever_celula(0, 0, 2, "=SOMA(A:A)".into());
    w.escrever_celula(0, 1, 2, "=LINS(FILTRO(A:A;A:A>5))".into());
    w.escrever_celula(0, 2, 2, "=SOMARPRODUTO((A:A>8)*LIN(A:A))".into());
    assert_eq!(w.valor(0, 0, 2), Value::Number(55.0));
    assert_eq!(w.valor(0, 1, 2), Value::Number(5.0));
    assert_eq!(w.valor(0, 2, 2), Value::Number(19.0));
    // A célula da fórmula fora das colunas lidas não alonga o resultado.
    let mut w = w10();
    w.escrever_celula(0, 50_000, 2, "=LINS(CLASSIFICAR(A:A))".into());
    assert_eq!(w.valor(0, 50_000, 2), Value::Number(10.0));
    // Derrama em B:C lendo C:C (a própria área): não cresce a cada recálculo.
    let mut w = w10();
    w.escrever_celula(0, 0, 1, "=FILTRO(A:C;A:A<>\"x\")".into());
    let _ = w.valor(0, 0, 1);
    let antes = ultima(&w);
    w.calcular_tudo();
    let _ = w.valor(0, 0, 1);
    assert_eq!(ultima(&w), antes);
}

/// Classificar pelo menu como o Excel: números, textos, lógicos, erros; a vazia no fim nos dois sentidos.
#[test]
fn ordenar_pelo_menu_vazia_no_fim_nos_dois_sentidos() {
    let col = [Value::Empty, Value::Bool(true), Value::Text("b".into()), Value::Number(2.0), Value::Empty, Value::Number(1.0)];
    let plano = |asc| planejar_ordenacao(Rect::new(0, 0, 5, 0), &[SortKey { col: 0, ascending: asc }], false, 5,
        |r, _| col[r as usize].clone()).unwrap().ordem;
    assert_eq!(plano(true), vec![5, 3, 2, 1, 0, 4]);
    assert_eq!(plano(false), vec![1, 2, 3, 5, 0, 4]);
}
