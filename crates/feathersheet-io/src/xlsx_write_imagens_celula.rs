//! Imagens "Colocar na célula" do Excel, na gravação (o inverso do `xlsx_read/imagens_celula.rs`). A célula
//! vai com `t="e" vm="N"` e `#VALUE!`; a figura em `xl/media/`, ligada por `xl/richData/` e pelo bloco N de
//! `valueMetadata` do `xl/metadata.xml`. Até 30/11/2026 a imagem saía como o texto `data:image/…`, que o
//! Excel corta em 32.767 caracteres.

/// A imagem de um `data:image/…;base64,…` que o Excel aceita na célula: (extensão, bytes).
pub(crate) fn decodificar(url: &str) -> Option<(&'static str, Vec<u8>)> {
    let (cabeca, dados) = url.split_once(";base64,")?;
    let ext = match cabeca.strip_prefix("data:image/")? {
        "png" => "png",
        "jpeg" | "jpg" => "jpeg",
        "gif" => "gif",
        _ => return None,
    };
    Some((ext, crate::base64::decodificar(dados)?))
}

/// `xl/metadata.xml`: a marca de matriz dinâmica (`cm="1"`, sempre o tipo 1) e/ou `n_imagens` valores ricos
/// (`vm="1"` a `vm="n"`).
pub(crate) fn metadata_xml(dinamica: bool, n_imagens: usize) -> String {
    let flags = "minSupportedVersion=\"120000\" copy=\"1\" pasteAll=\"1\" pasteValues=\"1\" merge=\"1\" splitFirst=\"1\" rowColShift=\"1\" clearFormats=\"1\" clearComments=\"1\" assign=\"1\" coerce=\"1\"";
    let mut tipos = Vec::new();
    let mut corpo = String::new();
    if dinamica {
        tipos.push(format!("<metadataType name=\"XLDAPR\" {flags} cellMeta=\"1\"/>"));
    }
    if n_imagens > 0 {
        tipos.push(format!("<metadataType name=\"XLRICHVALUE\" {flags}/>"));
    }
    if dinamica {
        corpo.push_str("<futureMetadata name=\"XLDAPR\" count=\"1\"><bk><extLst><ext uri=\"{bdbb8cdc-fa1e-496e-a857-3c3f30c029c3}\"><xda:dynamicArrayProperties fDynamic=\"1\" fCollapsed=\"0\"/></ext></extLst></bk></futureMetadata>");
    }
    if n_imagens > 0 {
        corpo.push_str(&format!("<futureMetadata name=\"XLRICHVALUE\" count=\"{n_imagens}\">"));
        for i in 0..n_imagens {
            corpo.push_str(&format!("<bk><extLst><ext uri=\"{{3e2802c4-a4d2-4d8b-9148-e3be6c30e623}}\"><xlrd:rvb i=\"{i}\"/></ext></extLst></bk>"));
        }
        corpo.push_str("</futureMetadata>");
    }
    if dinamica {
        corpo.push_str("<cellMetadata count=\"1\"><bk><rc t=\"1\" v=\"0\"/></bk></cellMetadata>");
    }
    if n_imagens > 0 {
        let tipo = if dinamica { 2 } else { 1 };
        corpo.push_str(&format!("<valueMetadata count=\"{n_imagens}\">"));
        for i in 0..n_imagens {
            corpo.push_str(&format!("<bk><rc t=\"{tipo}\" v=\"{i}\"/></bk>"));
        }
        corpo.push_str("</valueMetadata>");
    }
    format!(
        "{}<metadata xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\" xmlns:xda=\"http://schemas.microsoft.com/office/spreadsheetml/2017/dynamicarray\" xmlns:xlrd=\"http://schemas.microsoft.com/office/spreadsheetml/2017/richdata\"><metadataTypes count=\"{}\">{}</metadataTypes>{corpo}</metadata>",
        crate::xlsx_write::XML_DECL, tipos.len(), tipos.concat()
    )
}

/// As partes de `xl/richData/` e `xl/media/celulaN.ext`, os `Override` do `[Content_Types].xml` e as relações
/// do `workbook.xml.rels`.
pub(crate) fn partes(imagens: &[(&'static str, Vec<u8>)]) -> (Vec<(String, Vec<u8>)>, String, String) {
    const RD: &str = "http://schemas.microsoft.com/office/spreadsheetml/2017/richdata";
    let decl = crate::xlsx_write::XML_DECL;
    let n = imagens.len();
    let valores: String = (0..n).map(|i| format!("<rv s=\"0\"><v>{i}</v><v>5</v></rv>")).collect();
    let rels: String = (0..n).map(|i| format!("<rel r:id=\"rId{}\"/>", i + 1)).collect();
    let alvos: String = imagens.iter().enumerate().map(|(i, (ext, _))| format!(
        "<Relationship Id=\"rId{}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/image\" Target=\"../media/celula{}.{ext}\"/>",
        i + 1, i + 1)).collect();
    let mut saida = vec![
        ("xl/richData/rdrichvaluestructure.xml".to_string(), format!("{decl}<rvStructures xmlns=\"{RD}\" count=\"1\"><s t=\"_localImage\"><k n=\"_rvRel:LocalImageIdentifier\" t=\"i\"/><k n=\"CalcOrigin\" t=\"i\"/></s></rvStructures>").into_bytes()),
        ("xl/richData/rdrichvalue.xml".to_string(), format!("{decl}<rvData xmlns=\"{RD}\" count=\"{n}\">{valores}</rvData>").into_bytes()),
        ("xl/richData/richValueRel.xml".to_string(), format!("{decl}<richValueRels xmlns=\"http://schemas.microsoft.com/office/spreadsheetml/2022/richvaluerel\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\">{rels}</richValueRels>").into_bytes()),
        ("xl/richData/_rels/richValueRel.xml.rels".to_string(), format!("{decl}<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">{alvos}</Relationships>").into_bytes()),
    ];
    for (i, (ext, bytes)) in imagens.iter().enumerate() {
        saida.push((format!("xl/media/celula{}.{ext}", i + 1), bytes.clone()));
    }
    let tipos = "<Override PartName=\"/xl/richData/rdrichvalue.xml\" ContentType=\"application/vnd.ms-excel.rdrichvalue+xml\"/><Override PartName=\"/xl/richData/rdrichvaluestructure.xml\" ContentType=\"application/vnd.ms-excel.rdrichvaluestructure+xml\"/><Override PartName=\"/xl/richData/richValueRel.xml\" ContentType=\"application/vnd.ms-excel.richvaluerel+xml\"/>".to_string();
    let wb = "<Relationship Id=\"rIdRichRel\" Type=\"http://schemas.microsoft.com/office/2022/10/relationships/richValueRel\" Target=\"richData/richValueRel.xml\"/><Relationship Id=\"rIdRichValue\" Type=\"http://schemas.microsoft.com/office/2017/06/relationships/rdRichValue\" Target=\"richData/rdrichvalue.xml\"/><Relationship Id=\"rIdRichStruct\" Type=\"http://schemas.microsoft.com/office/2017/06/relationships/rdRichValueStructure\" Target=\"richData/rdrichvaluestructure.xml\"/>".to_string();
    (saida, tipos, wb)
}
