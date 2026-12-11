//! `A:A` (100 milhões de linhas) em conta de matriz para na última linha usada da aba,
//! a mesma para todas as colunas: FILTRO, CLASSIFICAR, ÚNICO e `(A:A=0)*LIN(A:A)`.
use feathersheet_core::celulas::values::{ErrorCode, Value};
use feathersheet_core::planilha::workbook::Workbook;

/// A: 5, 0, 7 (linhas 1–3); B: só até a linha 2. Fórmula em Z1.
fn calc(f: &str) -> Value {
    let mut w = Workbook::new();
    for (r, c, t) in [(0, 0, "5"), (1, 0, "0"), (2, 0, "7"), (0, 1, "1"), (1, 1, "1")] {
        w.escrever_celula(0, r, c, t.into());
    }
    w.escrever_celula(0, 0, 25, f.into());
    w.valor(0, 0, 25)
}

#[test]
fn coluna_inteira_da_o_mesmo_que_a_faixa_usada() {
    assert_eq!(calc("=LINS(FILTRO(A:A;A:A>=5))"), Value::Number(2.0));
    assert_eq!(calc("=SOMA(CLASSIFICAR(A:A))"), calc("=SOMA(CLASSIFICAR(A1:A3))"));
    assert_eq!(calc("=ÍNDICE(CLASSIFICAR(A:A;1;-1);1)"), Value::Number(7.0));
    assert_eq!(calc("=ÍNDICE(CLASSIFICAR(A1:A3;1;1);1)"), Value::Number(0.0));
    assert!(matches!(calc("=CLASSIFICAR(A1:A3;1;2)"), Value::Error(e) if e.code == ErrorCode::Value));
    assert_eq!(calc("=LINS(ÚNICO(A:A))"), Value::Number(3.0));
    assert_eq!(calc("=SOMARPRODUTO((A:A=0)*LIN(A:A))"), Value::Number(2.0));
    // Colunas de alturas diferentes: o corte é o da aba, os tamanhos batem.
    assert_eq!(calc("=SOMA(FILTRO(A:A;B:B=1))"), Value::Number(5.0));
}

#[test]
fn lins_e_cols_de_um_erro_passam_o_erro() {
    assert!(matches!(calc("=LINS(FILTRO(A:A;A:A>100))"), Value::Error(_)));
    assert!(matches!(calc("=COLS(1/0)"), Value::Error(e) if e.code == ErrorCode::Div0));
    assert_eq!(calc("=LINS(SEQUÊNCIA(4))"), Value::Number(4.0));
    assert_eq!(calc("=COLS(5)"), Value::Number(1.0));
}
