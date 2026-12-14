//! Auditoria do motor de 14/12/2026: cada teste é um defeito achado e o que o
//! Excel dá. A parte que depende da língua inglesa mora em
//! `auditoria_2026_12_14_en.rs` (troca a língua do processo inteiro).
use feathersheet_core::celulas::values::{ErrorCode, Value};
use feathersheet_core::planilha::workbook::Workbook;

fn calc(f: &str) -> Value {
    let mut w = Workbook::new();
    w.escrever_celula(0, 0, 0, f.to_string());
    w.valor(0, 0, 0)
}

fn num(f: &str) -> f64 {
    match calc(f) {
        Value::Number(n) => n,
        outro => panic!("{f}: esperava número, veio {outro:?}"),
    }
}

fn erro(f: &str) -> ErrorCode {
    match calc(f) {
        Value::Error(e) => e.code,
        outro => panic!("{f}: esperava erro, veio {outro:?}"),
    }
}

#[test]
fn aleatorioentre_com_limites_enormes_nao_derruba() {
    assert_eq!(erro("=RANDBETWEEN(-1E19;1E19)"), ErrorCode::Num);
    assert_eq!(erro("=RANDBETWEEN(5;1)"), ErrorCode::Num);
    let n = num("=RANDBETWEEN(-3;3)");
    assert!((-3.0..=3.0).contains(&n) && n.fract() == 0.0, "{n}");
    assert_eq!(num("=RANDBETWEEN(7;7)"), 7.0);
}

/// Monta a Plan1 lendo a Dados por INDIRETO: uma célula e uma coluna preenchida.
fn pasta_indireto() -> Workbook {
    let mut w = Workbook::new();
    let dados = w.criar_aba("Dados");
    for r in 0..50u32 {
        w.escrever_celula(dados, r, 0, (r + 1).to_string());
    }
    w.escrever_celula(0, 0, 0, "=INDIRECT(\"Dados!A1\")".into());
    for r in 0..50u32 {
        w.escrever_celula(0, r, 1, "=INDIRECT(\"Dados!A\"&ROW())".into());
    }
    w
}

fn confere_indireto(w: &mut Workbook, paralelo: bool) {
    let dados = 1;
    if paralelo {
        w.calcular_em_paralelo();
    }
    assert_eq!(w.valor(0, 0, 0), Value::Number(1.0));
    assert_eq!(w.valor(0, 9, 1), Value::Number(10.0));
    w.escrever_celula(dados, 0, 0, "100".into());
    w.escrever_celula(dados, 9, 0, "200".into());
    if paralelo {
        w.calcular_em_paralelo();
    }
    assert_eq!(w.valor(0, 0, 0), Value::Number(100.0));
    assert_eq!(w.valor(0, 0, 1), Value::Number(100.0));
    assert_eq!(w.valor(0, 9, 1), Value::Number(200.0));
    assert_eq!(w.valor(0, 10, 1), Value::Number(11.0));
}

#[test]
fn indireto_de_outra_aba_recalcula() {
    confere_indireto(&mut pasta_indireto(), false);
}

#[test]
fn indireto_de_outra_aba_recalcula_no_paralelo() {
    confere_indireto(&mut pasta_indireto(), true);
}

#[test]
fn juntar_texto_e_cont_unico_devolvem_o_erro_do_argumento() {
    assert_eq!(erro("=TEXTJOIN(\",\";TRUE;1/0;2)"), ErrorCode::Div0);
    assert_eq!(erro("=TEXTJOIN(\",\";TRUE;{1,2};NA())"), ErrorCode::Na);
    assert_eq!(erro("=JOIN(\",\";1;NA())"), ErrorCode::Na);
    assert_eq!(erro("=COUNTUNIQUE(1;1/0)"), ErrorCode::Div0);
    assert_eq!(calc("=TEXTJOIN(\"-\";TRUE;1;\"\";2)"), Value::Text("1-2".into()));
}

#[test]
fn chao_e_teto_como_no_excel() {
    assert_eq!(num("=FLOOR(0.3;0.1)"), 0.3);
    assert_eq!(num("=CEILING(0.1*3;0.1)"), 0.3);
    assert_eq!(num("=FLOOR(1.15;0.05)"), 1.15);
    assert_eq!(erro("=FLOOR(2.5;-2)"), ErrorCode::Num);
    assert_eq!(erro("=CEILING(2.5;-2)"), ErrorCode::Num);
    assert_eq!(erro("=FLOOR(5;0)"), ErrorCode::Div0);
    assert_eq!(num("=CEILING(5;0)"), 0.0);
    assert_eq!(num("=FLOOR(-2.5;-2)"), -2.0);
    assert_eq!(num("=CEILING(-2.5;-2)"), -4.0);
    assert_eq!(num("=FLOOR(-2.5;2)"), -4.0);
    assert_eq!(num("=CEILING(-2.5;2)"), -2.0);
    assert_eq!(num("=FLOOR(7;2)"), 6.0);
    assert_eq!(num("=CEILING(7;2)"), 8.0);
}

#[test]
fn excluir_todas_as_linhas_do_intervalo_da_ref() {
    let mut w = Workbook::new();
    for r in 0..5u32 {
        w.escrever_celula(0, r, 0, "1".into());
    }
    w.escrever_celula(0, 9, 1, "=SUM(A2:A4)".into());
    w.excluir_linhas(0, 1, 3);
    let aba = &w.aba(0).unwrap().sheet;
    assert_eq!(aba.get_raw(6, 1), "=SUM(#REF!)");
    assert!(matches!(w.valor(0, 6, 1), Value::Error(e) if e.code == ErrorCode::Ref));
}

#[test]
fn texto_digitado_que_nao_e_numero_da_valor() {
    assert_eq!(erro("=SUM(\"x\")"), ErrorCode::Value);
    assert_eq!(erro("=MAX(\"x\";1)"), ErrorCode::Value);
    assert_eq!(erro("=AVERAGE(\"x\";1)"), ErrorCode::Value);
    assert_eq!(num("=SUM(\"3\";1)"), 4.0);
    assert_eq!(num("=SUM(TRUE;1)"), 2.0);
    // Dentro de intervalo o texto segue ignorado.
    let mut w = Workbook::new();
    w.escrever_celula(0, 0, 0, "x".into());
    w.escrever_celula(0, 1, 0, "2".into());
    w.escrever_celula(0, 0, 1, "=SUM(A1:A2)".into());
    w.escrever_celula(0, 1, 1, "=MAX(A1:A2;1)".into());
    assert_eq!(w.valor(0, 0, 1), Value::Number(2.0));
    assert_eq!(w.valor(0, 1, 1), Value::Number(2.0));
    assert_eq!(num("=SUM({\"x\",2})"), 2.0);
}

#[test]
fn atan2_de_zero_zero_e_div0() {
    assert_eq!(erro("=ATAN2(0;0)"), ErrorCode::Div0);
    assert!((num("=ATAN2(1;1)") - std::f64::consts::FRAC_PI_4).abs() < 1e-12);
}
