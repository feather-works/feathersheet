//! Auditoria dos atalhos `sheet.*` que deixaram de passar por `range(a)` (b97c4cd) e do NumberFormat (061cb32).

use feathersheet_core::{celulas::values::Value, planilha::workbook::Workbook};
use feathersheet_macros::executar;

fn rodar(wb: &mut Workbook, js: &str) {
    let r = executar(wb, 0, js);
    assert!(r.erro.is_none(), "{:?}\n{js}", r.erro);
}

fn txt(wb: &Workbook, l: u32, c: u32) -> String {
    match wb.valor(0, l, c) { Value::Text(t) => t, Value::Number(n) => format!("{n}"), Value::Bool(b) => b.to_string(), v => format!("{v:?}") }
}

#[test]
fn atalhos_encadeiam_e_leem() {
    let mut wb = Workbook::new();
    rodar(&mut wb, "sheet.set('A1', 0.25).set('A2', 2).setBold('A1');");
    assert_eq!(wb.valor(0, 1, 0), Value::Number(2.0));
    let r = executar(&mut wb, 0, "sheet.set('B1', sheet.value('A1') * 4); sheet.set('B2', sheet.getRaw('A2'));");
    assert!(r.erro.is_none(), "{:?}", r.erro);
    assert_eq!(wb.valor(0, 0, 1), Value::Number(1.0));
}

#[test]
fn numberformat_comum_le_de_volta_e_exibe() {
    let mut wb = Workbook::new();
    rodar(&mut wb, "sheet.set('A1', 1234.5); sheet.set('A2', 0.1234); sheet.set('A3', 1234567.891); sheet.set('A4', 1234.5);
        sheet.setNumberFormat('A1', '0'); sheet.setNumberFormat('A2', '0.0%'); sheet.setNumberFormat('A3', '#,##0'); sheet.setNumberFormat('A4', '0.00');
        for (let i = 1; i <= 4; i++) { sheet.set('B' + i, 'x' + sheet.range('A' + i).getFormat().numberFormat); sheet.set('C' + i, 'x' + sheet.getText('A' + i)); }");
    let fmt: Vec<String> = (0..4).map(|l| txt(&wb, l, 1)).collect();
    let exib: Vec<String> = (0..4).map(|l| txt(&wb, l, 2)).collect();
    // Excel (pt-BR): 1235 | 12,3% | 1.234.568 | 1234,50
    assert_eq!(fmt, ["x0", "x0.0%", "x#,##0", "x0.00"], "códigos lidos de volta; exibidos: {exib:?}");
    assert_eq!(exib, ["x1235", "x12,3%", "x1.234.568", "x1234,50"]);
}

#[test]
fn percentual_grande_nao_separa_milhar() {
    // Excel: 0% e 0.0% não têm vírgula de milhar no código, então 1234,5678 mostra 123457% e 123456,8%.
    let mut wb = Workbook::new();
    rodar(&mut wb, "sheet.set('A1', 1234.5678); sheet.set('A2', 1234.5678); sheet.setNumberFormat('A1', '0%'); sheet.setNumberFormat('A2', '0.0%');
        sheet.set('C1', 'x' + sheet.getText('A1')); sheet.set('C2', 'x' + sheet.getText('A2'));");
    assert_eq!([txt(&wb, 0, 2), txt(&wb, 1, 2)], ["x123457%", "x123456,8%"]);
}
