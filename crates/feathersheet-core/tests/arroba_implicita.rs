//! `=@A1:A3`: a interseção implícita digitada, como no Excel 365 (vira SINGLE).
use feathersheet_core::planilha::workbook::Workbook;
use feathersheet_core::Value;

#[test]
fn arroba_pega_o_valor_da_mesma_linha() {
    let mut w = Workbook::new();
    for r in 0..3 { w.escrever_celula(0, r, 0, format!("{}", (r + 1) * 10)); }
    w.escrever_celula(0, 1, 1, "=@A1:A3".into());
    w.escrever_celula(0, 1, 2, "=@A1:A3*2".into());
    w.escrever_celula(0, 0, 3, "=SOMA(@SEQUÊNCIA(3))".into());
    w.escrever_celula(0, 0, 4, "=Tabela1[@Preço]".into());
    assert_eq!(w.valor(0, 1, 1), Value::Number(20.0), "mesma linha");
    assert_eq!(w.valor(0, 1, 2), Value::Number(40.0), "@ vale para o intervalo, não para a conta");
    assert_eq!(w.valor(0, 0, 3), Value::Number(1.0), "da matriz, o primeiro");
    assert!(!matches!(w.valor(0, 1, 1), Value::Error(_)));
}
