//! Quem lê a célula escrita é achado pelo índice da tabela de fórmulas (#142): referência relativa, travada,
//! intervalo que anda e intervalo fixo continuam recalculando depois de mudar a origem.
use feathersheet_core::planilha::sheet::Sheet;
use feathersheet_core::Value;

#[test]
fn padroes_recalculam_quando_a_origem_muda() {
    let mut s = Sheet::new("A");
    for r in 0..50u32 {
        s.set_cell(r, 0, &r.to_string());
        s.set_cell(r, 1, "1");
        s.set_cell(r, 5, &format!("=A{}*{}+B{}", r + 1, r, r + 1)); // relativa, um padrão por linha
        s.set_cell(r, 6, &format!("=A{}+$B$1", r + 1)); // relativa + travada
        s.set_cell(r, 7, &format!("=SOMA(A{}:A{})", r + 1, r + 3)); // intervalo que anda
        s.set_cell(r, 8, "=SOMA($A$1:$A$5)"); // intervalo fixo
    }
    let _ = (s.get_value(10, 5), s.get_value(10, 6), s.get_value(10, 7), s.get_value(10, 8));
    s.set_cell(10, 0, "100");
    assert_eq!(s.get_value(10, 5), Value::Number(100.0 * 10.0 + 1.0));
    assert_eq!(s.get_value(10, 6), Value::Number(101.0));
    assert_eq!(s.get_value(8, 7), Value::Number(8.0 + 9.0 + 100.0));
    s.set_cell(0, 1, "5");
    assert_eq!(s.get_value(10, 6), Value::Number(105.0));
    assert_eq!(s.get_value(0, 5), Value::Number(5.0));
    s.set_cell(2, 0, "1000");
    assert_eq!(s.get_value(30, 8), Value::Number(0.0 + 1.0 + 1000.0 + 3.0 + 4.0));
}
