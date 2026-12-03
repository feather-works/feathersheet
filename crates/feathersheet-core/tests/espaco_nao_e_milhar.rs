//! Troca a língua do processo (francês): em arquivo próprio, senão os testes da biblioteca que formatam
//! números no mesmo instante pegavam o espaço do francês como milhar e falhavam de vez em quando.
use feathersheet_core::celulas::locale::{set_locale_config, LocaleConfig};
use feathersheet_core::celulas::input::parse_literal;
use feathersheet_core::Value;

#[test]
fn espaco_comum_nao_e_milhar_no_analisador_em_nenhuma_lingua() {
    // "01 310" de um arquivo em português não vira 1310 quando o app está em francês.
    set_locale_config(LocaleConfig::fr_fr());
    let lido = (parse_literal("01 310").value, parse_literal("1 250,50").value, parse_literal("1\u{202f}250,50").value);
    set_locale_config(LocaleConfig::pt_br());
    assert_eq!(lido, (Value::Text("01 310".into()), Value::Text("1 250,50".into()), Value::Number(1250.5)));
}
