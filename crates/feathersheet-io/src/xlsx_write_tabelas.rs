//! Tabelas (Ctrl+T) no `.xlsx`: cada uma num `xl/tables/tableN.xml`, como o Excel grava. Antes saía só um
//! `<autoFilter>` da primeira tabela da aba: no Excel o nome `Vendas` não existia e toda fórmula com
//! `Vendas[Preço]`, `Vendas[@Preço]` ou `Vendas.dr` virava erro; ao reabrir aqui, a tabela também sumia.
use crate::xlsx_write::escape_xml;
use feathersheet_core::celulas::refs::cell_name;
use feathersheet_core::operacoes::rules::CondStyle;
use serde_json::Value as Json;
use std::fmt::Write as _;

/// Estilo do Excel mais perto do tema, no tema padrão do Office (o que o `.xlsx` gravado leva):
/// Medium1 escuro, Medium2 ênfase 1 (azul), Medium3 ênfase 2 (laranja), Medium7 ênfase 6 (verde).
// shortcut: vermelho e roxo não existem no tema padrão do Office e saem como laranja e azul; gravar o tema
// da tabela num estilo próprio (`<tableStyles>`) se alguém sentir falta.
fn estilo_do_excel(tema: &str) -> &'static str {
    match tema {
        "cinza" => "TableStyleMedium1",
        "laranja" | "vermelho" => "TableStyleMedium3",
        "verde" => "TableStyleMedium7",
        _ => "TableStyleMedium2",
    }
}

/// O XML de uma tabela. `id`: único na pasta (o Excel exige). `titulo(c)`: o texto do cabeçalho da coluna.
/// `dxf`: o estilo diferencial dos filtros por cor, como no `<autoFilter>` da aba.
pub(crate) fn tabela_xml(t: &Json, area: (u32, u32, u32, u32), id: usize, titulo: impl Fn(u32) -> String,
    dxf: &mut dyn FnMut(&CondStyle) -> Option<usize>) -> String {
    let (r0, c0, r1, c1) = area;
    let cabecalho = t["temCabecalho"] != false;
    let nome = nome_valido(t["nome"].as_str().unwrap_or(""), id);
    let mut colunas = String::new();
    for (k, nome_col) in nomes_das_colunas(t, area, titulo).iter().enumerate() {
        let _ = write!(colunas, "<tableColumn id=\"{}\" name=\"{}\"/>", k + 1, escape_xml(nome_col));
    }
    // A linha de total (`mostrarTotais`) é a de baixo da área: entra no `ref` com `totalsRowCount`, senão o
    // `[Coluna]` dela fica fora da tabela e o Excel/LibreOffice não acham a coluna (bateria de 30/11/2026).
    let totais = t["mostrarTotais"] == true && r1 < 1_048_575;
    let referencia = format!("{}:{}", cell_name(r0, c0), cell_name(r1 + u32::from(totais), c1));
    // Sem cabeçalho não há botão de filtro.
    let filtro = if cabecalho { crate::xlsx_write_autofiltro::autofiltro_xml(area, t, dxf) } else { String::new() };
    let faixas = u8::from(t["faixas"] != false);
    let estilo = estilo_do_excel(t["estilo"]["tema"].as_str().unwrap_or("azul"));
    format!(
        "{}<table xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\" id=\"{id}\" name=\"{nome}\" displayName=\"{nome}\" ref=\"{referencia}\"{}>{filtro}<tableColumns count=\"{}\">{colunas}</tableColumns><tableStyleInfo name=\"{estilo}\" showFirstColumn=\"0\" showLastColumn=\"0\" showRowStripes=\"{faixas}\" showColumnStripes=\"0\"/></table>",
        crate::xlsx_write::XML_DECL,
        format!("{}{}", if cabecalho { "" } else { " headerRowCount=\"0\"" }, if totais { " totalsRowCount=\"1\"" } else { "" }),
        c1 - c0 + 1,
    )
}

/// Os nomes das colunas da tabela (a `k`-ésima é a `tableColumn id="k+1"`): únicos e, com cabeçalho, iguais ao
/// texto da célula (o Excel confere). A segmentação de tabela cita a coluna por este nome.
pub(crate) fn nomes_das_colunas(t: &Json, area: (u32, u32, u32, u32), titulo: impl Fn(u32) -> String) -> Vec<String> {
    let (_, c0, _, c1) = area;
    let cabecalho = t["temCabecalho"] != false;
    let mut usados: Vec<String> = Vec::new();
    for (k, c) in (c0..=c1).enumerate() {
        let base = Some(titulo(c)).filter(|s| cabecalho && !s.trim().is_empty()).unwrap_or_else(|| format!("Coluna{}", k + 1));
        let mut nome_col = base.clone();
        let mut n = 2;
        while usados.iter().any(|u| u.eq_ignore_ascii_case(&nome_col)) { nome_col = format!("{base}{n}"); n += 1; }
        usados.push(nome_col);
    }
    usados
}

/// Nome de tabela que o Excel aceita: começa com letra ou `_`, só letras, números, `_` e `.`; sem isso, `TabelaN`.
fn nome_valido(nome: &str, id: usize) -> String {
    let limpo: String = nome.chars().map(|c| if c.is_alphanumeric() || c == '_' || c == '.' { c } else { '_' }).collect();
    match limpo.chars().next() {
        Some(c) if c.is_alphabetic() || c == '_' => limpo,
        _ => format!("Tabela{id}"),
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn tabela_com_cabecalho_colunas_unicas_e_estilo() {
        let t: Json = serde_json::json!({"nome": "Vendas", "temCabecalho": true, "faixas": true, "estilo": {"tema": "verde"}, "filtros": []});
        let titulos = ["Produto", "", "produto"];
        let xml = tabela_xml(&t, (0, 0, 3, 2), 4, |c| titulos[c as usize].to_owned(), &mut |_| None);
        assert!(xml.contains(r#"id="4" name="Vendas" displayName="Vendas" ref="A1:C4""#), "{xml}");
        assert!(xml.contains(r#"<tableColumn id="1" name="Produto"/><tableColumn id="2" name="Coluna2"/><tableColumn id="3" name="produto2"/>"#), "{xml}");
        assert!(xml.contains(r#"<autoFilter ref="A1:C4""#) && xml.contains("TableStyleMedium7"), "{xml}");
        // Com a linha de total, ela entra no `ref` (o filtro continua só nos dados).
        let mut com_total = t.clone();
        com_total["mostrarTotais"] = true.into();
        let xml = tabela_xml(&com_total, (0, 0, 3, 2), 4, |c| ["Produto", "Preço", "Produto"][c as usize].into(), &mut |_| None);
        assert!(xml.contains(r#"ref="A1:C5" totalsRowCount="1""#) && xml.contains(r#"<autoFilter ref="A1:C4""#), "{xml}");
        assert_eq!(nome_valido("Minha tabela", 1), "Minha_tabela");
        assert_eq!(nome_valido("2026", 3), "Tabela3");
    }
}
