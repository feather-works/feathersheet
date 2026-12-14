//! Auditoria do motor de 14/12/2026, parte em inglês: texto com `$`, vírgula de
//! milhar e `%` vira número pelos separadores da língua. Arquivo próprio porque
//! troca a língua do processo inteiro (o pt-BR está em `auditoria_2026_12_14.rs`
//! e nos testes de `values.rs`).
use feathersheet_core::celulas::values::{to_number, Value};
use feathersheet_core::planilha::workbook::Workbook;
use feathersheet_core::{set_locale_config, LocaleConfig};

fn calc(f: &str) -> Value {
    let mut w = Workbook::new();
    w.escrever_celula(0, 0, 0, f.to_string());
    w.valor(0, 0, 0)
}

#[test]
fn texto_em_numero_com_separadores_do_ingles() {
    set_locale_config(LocaleConfig::en_us());
    assert_eq!(calc("=\"$1,234.56\"+0"), Value::Number(1234.56));
    assert_eq!(calc("=VALUE(\"$1,000\")"), Value::Number(1000.0));
    assert_eq!(calc("=\"1.5%\"+0"), Value::Number(0.015));
    assert_eq!(calc("=\"1,000%\"+0"), Value::Number(10.0));

    // A volta ao português mantém o comportamento de antes.
    set_locale_config(LocaleConfig::pt_br());
    let n = |t: &str| to_number(&Value::Text(t.into())).unwrap();
    assert_eq!(n("R$ 1.234,56"), 1234.56);
    assert_eq!(n("1,5%"), 0.015);
    assert_eq!(n("$1.250"), 1250.0);
}
