//! Segmentação de tabela comum no `.xlsx` (#145): o cartão vai e volta (`x15:tableSlicerCache`), a escolha vai
//! como filtro da tabela, e o arquivo com ela não cai mais em "não convertido".
use std::collections::BTreeMap;
use std::io::Write;

use feathersheet_core::planilha::workbook::Workbook;
use feathersheet_io::xlsx_read::ler_xlsx_workbook;
use feathersheet_io::xlsx_read::nao_convertidos::nao_convertidos;
use feathersheet_io::xlsx_write::{gerar_xlsx, montar_partes};
use serde_json::{json, Value as Json};

const DADOS: [[&str; 2]; 4] = [["Região", "Valor"], ["Norte", "10"], ["Sul", "20"], ["Norte", "30"]];

fn pasta(tabela: Json) -> Workbook {
    let mut w = Workbook::new();
    for (r, linha) in DADOS.iter().enumerate() {
        for (c, t) in linha.iter().enumerate() {
            let _ = w.escrever_celula(0, r as u32, c as u32, t.to_string());
        }
    }
    w.aba_mut(0).unwrap().sheet.tb = Some(json!([tabela]).to_string());
    w
}

fn tabelas(w: &Workbook) -> Vec<Json> {
    serde_json::from_str(w.aba(0).unwrap().sheet.tb.as_deref().expect("a tabela voltou")).unwrap()
}

#[test]
fn segmentacao_de_tabela_vai_e_volta() {
    let w = pasta(json!({"id": "tb_1", "nome": "Vendas", "area": {"r0": 0, "c0": 0, "r1": 3, "c1": 1}, "temCabecalho": true,
        "filtros": [{"col": 0, "criterio": ["Norte"]}], "segmentacoes": [{"col": 0}, {"col": 1}]}));
    let p: BTreeMap<String, String> = montar_partes(&w).into_iter().map(|(n, b)| (n, String::from_utf8(b).unwrap())).collect();
    let cache = &p["xl/slicerCaches/slicerCache1.xml"];
    assert!(cache.contains("sourceName=\"Região\"") && cache.contains("<x15:tableSlicerCache tableId=\"1\" column=\"1\"/>"), "{cache}");
    assert!(p["xl/slicerCaches/slicerCache2.xml"].contains("column=\"2\""));
    assert!(p["xl/slicers/slicerTabela1.xml"].contains("cache=\"Slicer_Região\""));
    assert!(p["xl/drawings/drawing1.xml"].contains("<sle:slicer "));
    assert!(p["xl/worksheets/sheet1.xml"].contains("<x14:slicer r:id=\"rIdSegmentacoesTabela\"/>"));
    assert!(p["xl/worksheets/_rels/sheet1.xml.rels"].contains("Target=\"../slicers/slicerTabela1.xml\""));
    let livro = &p["xl/workbook.xml"];
    assert!(livro.contains("<x15:slicerCaches") && livro.contains("<definedName name=\"Slicer_Região\">#N/A</definedName>"), "{livro}");
    assert!(p["[Content_Types].xml"].contains("/xl/slicers/slicerTabela1.xml"));
    // A escolha é o filtro da tabela.
    assert!(p["xl/tables/table1.xml"].contains("<filter val=\"Norte\"/>"), "{}", p["xl/tables/table1.xml"]);

    let bytes = gerar_xlsx(&w).unwrap();
    assert!(nao_convertidos(bytes.clone()).unwrap().is_empty());
    let (lida, _) = ler_xlsx_workbook(bytes).unwrap();
    let t = &tabelas(&lida)[0];
    assert_eq!(t["segmentacoes"], json!([{"col": 0}, {"col": 1}]));
    assert_eq!(t["filtros"], json!([{"col": 0, "criterio": ["Norte"]}]));
}

fn montar_xlsx(partes: &[(&str, &str)]) -> Vec<u8> {
    let mut buf = std::io::Cursor::new(Vec::new());
    {
        let mut zip = zip::ZipWriter::new(&mut buf);
        for (nome, conteudo) in partes {
            zip.start_file(*nome, zip::write::SimpleFileOptions::default()).unwrap();
            zip.write_all(conteudo.as_bytes()).unwrap();
        }
        zip.finish().unwrap();
    }
    buf.into_inner()
}

/// As partes como o Excel 365 grava uma tabela com segmentação na coluna "Região" e "Norte" escolhido (o
/// filtro da tabela). Montadas à mão a partir do formato do Excel: o repositório não tem um `.xlsx` dele com isso.
#[test]
fn segmentacao_de_tabela_do_excel_abre_e_salva_sem_perder() {
    const X14: &str = "http://schemas.microsoft.com/office/spreadsheetml/2009/9/main";
    const X15: &str = "http://schemas.microsoft.com/office/spreadsheetml/2010/11/main";
    const NS: &str = r#"xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships""#;
    let livro = format!(r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><workbook {NS}><sheets><sheet name="Planilha1" sheetId="1" r:id="rId1"/></sheets><definedNames><definedName name="SegmentaçãodeDados_Região">#N/A</definedName></definedNames><extLst><ext uri="{{46BE6895-7355-4a93-B00E-2C351335B9C9}}" xmlns:x15="{X15}"><x15:slicerCaches xmlns:x14="{X14}"><x14:slicerCache r:id="rId4"/></x15:slicerCaches></ext></extLst></workbook>"#);
    let rels_livro = r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/><Relationship Id="rId4" Type="http://schemas.microsoft.com/office/2007/relationships/slicerCache" Target="slicerCaches/slicerCache1.xml"/></Relationships>"#;
    let celulas: String = DADOS.iter().enumerate().map(|(r, l)| {
        let c: String = l.iter().enumerate().map(|(c, v)| {
            let end = format!("{}{}", ["A", "B"][c], r + 1);
            if v.parse::<f64>().is_ok() { format!(r#"<c r="{end}"><v>{v}</v></c>"#) } else { format!(r#"<c r="{end}" t="str"><v>{v}</v></c>"#) }
        }).collect();
        // Linha 4 (o outro Norte) visível; a do Sul, escondida pelo filtro.
        let oculta = if r == 2 { r#" hidden="1""# } else { "" };
        format!(r#"<row r="{}"{oculta}>{c}</row>"#, r + 1)
    }).collect();
    let aba = format!(r#"<?xml version="1.0"?><worksheet {NS}><sheetData>{celulas}</sheetData><drawing r:id="rId2"/><tableParts count="1"><tablePart r:id="rId1"/></tableParts><extLst><ext uri="{{3A4CF648-6AED-40f4-86FF-DC5316D8AED3}}" xmlns:x15="{X15}"><x14:slicerList xmlns:x14="{X14}"><x14:slicer r:id="rId3"/></x14:slicerList></ext></extLst></worksheet>"#);
    let rels_aba = r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/table" Target="../tables/table1.xml"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/drawing" Target="../drawings/drawing1.xml"/><Relationship Id="rId3" Type="http://schemas.microsoft.com/office/2007/relationships/slicer" Target="../slicers/slicer1.xml"/></Relationships>"#;
    let tabela = r#"<?xml version="1.0"?><table xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" id="3" name="Tabela1" displayName="Tabela1" ref="A1:B4" totalsRowShown="0"><autoFilter ref="A1:B4"><filterColumn colId="0"><filters><filter val="Norte"/></filters></filterColumn></autoFilter><tableColumns count="2"><tableColumn id="1" name="Região"/><tableColumn id="2" name="Valor"/></tableColumns><tableStyleInfo name="TableStyleMedium2" showFirstColumn="0" showLastColumn="0" showRowStripes="1" showColumnStripes="0"/></table>"#;
    let cache = format!(r#"<?xml version="1.0"?><slicerCacheDefinition xmlns="{X14}" xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006" mc:Ignorable="x xr10" xmlns:x="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:xr10="http://schemas.microsoft.com/office/spreadsheetml/2016/revision10" name="SegmentaçãodeDados_Região" xr10:uid="{{00000000-0000-0000-0000-000000000001}}" sourceName="Região"><extLst><x:ext uri="{{2F2917AC-EB37-4324-AD4E-5DD8C200BD13}}" xmlns:x15="{X15}"><x15:tableSlicerCache tableId="3" column="1"/></x:ext></extLst></slicerCacheDefinition>"#);
    let cartao = format!(r#"<?xml version="1.0"?><slicers xmlns="{X14}" xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006" mc:Ignorable="x" xmlns:x="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><slicer name="Região" cache="SegmentaçãodeDados_Região" caption="Região" rowHeight="241300"/></slicers>"#);
    let desenho = r#"<?xml version="1.0"?><xdr:wsDr xmlns:xdr="http://schemas.openxmlformats.org/drawingml/2006/spreadsheetDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><xdr:twoCellAnchor editAs="oneCell"><xdr:from><xdr:col>3</xdr:col><xdr:colOff>0</xdr:colOff><xdr:row>0</xdr:row><xdr:rowOff>0</xdr:rowOff></xdr:from><xdr:to><xdr:col>6</xdr:col><xdr:colOff>0</xdr:colOff><xdr:row>10</xdr:row><xdr:rowOff>0</xdr:rowOff></xdr:to><mc:AlternateContent xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006"><mc:Choice xmlns:sle15="http://schemas.microsoft.com/office/drawing/2012/slicer" Requires="sle15"><xdr:graphicFrame macro=""><xdr:nvGraphicFramePr><xdr:cNvPr id="2" name="Região"/><xdr:cNvGraphicFramePr/></xdr:nvGraphicFramePr><xdr:xfrm><a:off x="0" y="0"/><a:ext cx="0" cy="0"/></xdr:xfrm><a:graphic><a:graphicData uri="http://schemas.microsoft.com/office/drawing/2010/slicer"><sle:slicer xmlns:sle="http://schemas.microsoft.com/office/drawing/2010/slicer" name="Região"/></a:graphicData></a:graphic></xdr:graphicFrame></mc:Choice><mc:Fallback><xdr:sp macro="" textlink=""><xdr:nvSpPr><xdr:cNvPr id="0" name=""/><xdr:cNvSpPr><a:spLocks noTextEdit="1"/></xdr:cNvSpPr></xdr:nvSpPr><xdr:spPr><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></xdr:spPr><xdr:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:t>Esta forma representa uma segmentação de dados de tabela.</a:t></a:r></a:p></xdr:txBody></xdr:sp></mc:Fallback></mc:AlternateContent><xdr:clientData/></xdr:twoCellAnchor></xdr:wsDr>"#;
    let bytes = montar_xlsx(&[
        ("xl/workbook.xml", &livro),
        ("xl/_rels/workbook.xml.rels", rels_livro),
        ("xl/worksheets/sheet1.xml", &aba),
        ("xl/worksheets/_rels/sheet1.xml.rels", rels_aba),
        ("xl/tables/table1.xml", tabela),
        ("xl/slicerCaches/slicerCache1.xml", &cache),
        ("xl/slicers/slicer1.xml", &cartao),
        ("xl/drawings/drawing1.xml", desenho),
    ]);
    let avisos = nao_convertidos(bytes.clone()).unwrap();
    assert!(avisos.is_empty(), "{avisos:?}");
    let (lida, _) = ler_xlsx_workbook(bytes).unwrap();
    let t = &tabelas(&lida)[0];
    assert_eq!(t["segmentacoes"], json!([{"col": 0}]));
    assert_eq!(t["filtros"], json!([{"col": 0, "criterio": ["Norte"]}]));
    // O nome `#N/A` do cache não vira nome do usuário (a gravação o refaz).
    assert!(lida.nomes_formula().is_empty() && lida.nomeados().is_empty());
    // Salvar de novo leva a segmentação (agora com o id da tabela no pacote gravado).
    let p: BTreeMap<String, String> = montar_partes(&lida).into_iter().map(|(n, b)| (n, String::from_utf8(b).unwrap())).collect();
    assert!(p["xl/slicerCaches/slicerCache1.xml"].contains("<x15:tableSlicerCache tableId=\"1\" column=\"1\"/>"));
}
