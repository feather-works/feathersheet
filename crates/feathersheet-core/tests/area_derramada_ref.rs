//! `A1#`: a referência à área derramada, como no Excel 365.
use feathersheet_core::planilha::workbook::Workbook;
use feathersheet_core::Value;

#[test]
fn a1_cerquilha_le_a_area_derramada() {
    let mut w = Workbook::new();
    w.escrever_celula(0, 0, 0, "=SEQUÊNCIA(3)".into());
    w.escrever_celula(0, 0, 2, "=SOMA(A1#)".into());
    w.escrever_celula(0, 0, 3, "=LINS(A1#)".into());
    w.escrever_celula(0, 0, 4, "=A1#*10".into());
    w.escrever_celula(0, 0, 6, "=SOMA(B1#)".into());
    w.escrever_celula(0, 0, 7, "=SE(É.ERRO(#N/D);1;2)".into());
    assert_eq!(w.valor(0, 0, 2), Value::Number(6.0));
    assert_eq!(w.valor(0, 0, 3), Value::Number(3.0));
    assert_eq!(w.valor(0, 2, 4), Value::Number(30.0), "derrama de novo");
    assert!(matches!(w.valor(0, 0, 6), Value::Error(_)), "B1 não é âncora");
    assert_eq!(w.valor(0, 0, 7), Value::Number(1.0), "literal de erro continua literal");
    // A matriz cresce: quem lê A1# acompanha.
    w.escrever_celula(0, 0, 0, "=SEQUÊNCIA(5)".into());
    assert_eq!(w.valor(0, 0, 2), Value::Number(15.0));
    // Em outra aba.
    let b = w.criar_aba("Outra");
    w.escrever_celula(b, 0, 0, "=SOMA(Planilha1!A1#)".into());
    assert_eq!(w.valor(b, 0, 0), Value::Number(15.0));
}
