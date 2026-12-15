//! Fidelidade do `.xlsx` (ROADMAP): linhas de altura zero e bordas médias, grossas e com traço diferente
//! por lado sobrevivem a abrir → salvar → reabrir (e ao `.fshz` no meio).
use feathersheet_core::operacoes::desenho_borda::{desenhar_borda, CanetaBorda, ModoBorda};
use feathersheet_core::celulas::refs::Rect;
use feathersheet_core::planilha::workbook::Workbook;
use feathersheet_io::da_workbook::pasta_gravar_bytes;
use feathersheet_io::fshz_read::ler_fshz;
use feathersheet_io::para_workbook::para_workbook;
use feathersheet_io::{xlsx_read::ler_xlsx_workbook, xlsx_write::gerar_xlsx};
use std::io::{Cursor, Read, Write};

fn xlsx() -> Vec<u8> {
    let mut saida = Cursor::new(Vec::new());
    {
        let mut zip = zip::ZipWriter::new(&mut saida);
        let o = zip::write::SimpleFileOptions::default();
        let estilos = r#"<styleSheet><fonts count="1"><font><sz val="11"/><name val="Calibri"/></font></fonts><fills count="2"><fill><patternFill patternType="none"/></fill><fill><patternFill patternType="gray125"/></fill></fills><borders count="4"><border><left/><right/><top/><bottom/><diagonal/></border><border><left style="medium"/><right style="medium"/><top style="medium"/><bottom style="medium"/><diagonal/></border><border><left style="thick"/><right style="thick"/><top style="thick"/><bottom style="thick"/><diagonal/></border><border><left style="thin"/><right/><top/><bottom style="thick"/><diagonal/></border></borders><cellXfs count="4"><xf numFmtId="0" fontId="0" fillId="0" borderId="0"/><xf numFmtId="0" fontId="0" fillId="0" borderId="1" applyBorder="1"/><xf numFmtId="0" fontId="0" fillId="0" borderId="2" applyBorder="1"/><xf numFmtId="0" fontId="0" fillId="0" borderId="3" applyBorder="1"/></cellXfs></styleSheet>"#;
        let folha = r#"<worksheet><sheetFormatPr defaultRowHeight="15"/><sheetData><row r="1"><c r="A1" s="1"><v>1</v></c><c r="B1" s="2"><v>2</v></c><c r="C1" s="3"><v>3</v></c></row><row r="2" ht="0" customHeight="1"><c r="A2"><v>4</v></c></row><row r="3" hidden="1"><c r="A3"><v>5</v></c></row><row r="4" ht="0"><c r="A4"><v>6</v></c></row><row r="5"><c r="A5"><v>7</v></c></row></sheetData></worksheet>"#;
        let partes = [
            ("xl/workbook.xml", r#"<workbook xmlns:r="x"><sheets><sheet name="A" sheetId="1" r:id="rId1"/></sheets></workbook>"#),
            ("xl/_rels/workbook.xml.rels", r#"<Relationships><Relationship Id="rId1" Target="worksheets/sheet1.xml"/><Relationship Id="rId2" Target="styles.xml"/></Relationships>"#),
            ("xl/styles.xml", estilos),
            ("xl/worksheets/sheet1.xml", folha),
        ];
        for (n, c) in partes { zip.start_file(n, o).unwrap(); zip.write_all(c.as_bytes()).unwrap(); }
        zip.finish().unwrap();
    }
    saida.into_inner()
}

fn parte(bytes: &[u8], nome: &str) -> String {
    let mut z = zip::ZipArchive::new(Cursor::new(bytes.to_vec())).unwrap();
    let mut xml = String::new();
    z.by_name(nome).unwrap().read_to_string(&mut xml).unwrap();
    xml
}

/// Os traços de cada lado das bordas de A1:C1, como o `styles.xml` gravado os declara.
fn tracos(bytes: &[u8]) -> Vec<String> {
    let st = parte(bytes, "xl/styles.xml");
    let folha = parte(bytes, "xl/worksheets/sheet1.xml");
    let bordas: Vec<&str> = st.split("<border>").skip(1).map(|b| b.split("</border>").next().unwrap()).collect();
    let xfs: Vec<&str> = st[st.find("<cellXfs").unwrap()..].split("<xf ").skip(1).collect();
    ["A1", "B1", "C1"].iter().map(|c| {
        let s: usize = folha.split(&format!("r=\"{c}\" s=\"")).nth(1).unwrap().split('"').next().unwrap().parse().unwrap();
        let id: usize = xfs[s].split("borderId=\"").nth(1).unwrap().split('"').next().unwrap().parse().unwrap();
        ["left", "right", "top", "bottom"].iter()
            .map(|l| bordas[id].split(&format!("<{l} style=\"")).nth(1).map_or("-", |r| r.split('"').next().unwrap()))
            .collect::<Vec<_>>().join(",")
    }).collect()
}

fn conferir(wb: &Workbook, origem: &str) {
    let b = gerar_xlsx(wb).unwrap();
    assert_eq!(tracos(&b), ["medium,medium,medium,medium", "thick,thick,thick,thick", "thin,-,-,thick"], "{origem}");
    let folha = parte(&b, "xl/worksheets/sheet1.xml");
    for r in 2..=4 { assert!(folha.contains(&format!("<row r=\"{r}\" hidden=\"1\"")), "{origem}: linha {r}: {folha}"); }
    assert!(folha.contains("<row r=\"5\">"), "{origem}: {folha}");
    let (de_novo, _) = ler_xlsx_workbook(b).unwrap();
    let alturas = &de_novo.aba(0).unwrap().sheet.row_heights;
    assert_eq!((1..=4).map(|r| alturas.get(&r).copied()).collect::<Vec<_>>(), [Some(0), Some(0), Some(0), None], "{origem}");
}

#[test]
fn linhas_zeradas_e_bordas_de_cada_lado_vao_e_voltam() {
    let (wb, _) = ler_xlsx_workbook(xlsx()).unwrap();
    conferir(&wb, ".xlsx");
    let (wb2, _) = ler_xlsx_workbook(gerar_xlsx(&wb).unwrap()).unwrap();
    conferir(&wb2, ".xlsx duas vezes");
    let fshz = pasta_gravar_bytes(&wb, 0).unwrap();
    conferir(&para_workbook(&ler_fshz(&fshz).unwrap()), ".fshz");
}

#[test]
fn mudar_a_borda_volta_a_um_traco_so() {
    let (mut wb, _) = ler_xlsx_workbook(xlsx()).unwrap();
    // Contorno médio em C1 (fina à esquerda, grossa embaixo): os quatro lados ficam médios.
    wb.editar(0, |s| {
        let caneta = CanetaBorda { cor: None, estilo: Some("Média".into()) };
        desenhar_borda(s, &Rect::cell(0, 2), ModoBorda::Contorno, &caneta).unwrap();
    });
    assert_eq!(tracos(&gerar_xlsx(&wb).unwrap())[2], "medium,medium,medium,medium");
}
