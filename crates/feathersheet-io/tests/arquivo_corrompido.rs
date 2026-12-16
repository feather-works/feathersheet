//! Abrir `.xlsx` estragado (ROADMAP "Open and repair a corrupted file"): a aba quebrada fica vazia e as outras abrem,
//! com a lista do que se perdeu; o leitor de sempre (MCP, quem grava de volta) recusa como antes; zip cortado no fim diz isso.
use feathersheet_core::planilha::workbook::Workbook;
use feathersheet_io::{xlsx_read::{ler_xlsx_recuperando, ler_xlsx_workbook}, xlsx_write::gerar_xlsx};
use std::io::{Cursor, Read, Write};

fn pasta() -> Vec<u8> {
    let mut w = Workbook::new();
    let b = w.criar_aba("Dois");
    for r in 0..200 { w.escrever_celula(0, r, 0, format!("linha {r}")); w.escrever_celula(b, r, 0, format!("{r}")); }
    gerar_xlsx(&w).unwrap()
}

fn trocar(bytes: &[u8], nome: &str, novo: &str) -> Vec<u8> {
    let mut z = zip::ZipArchive::new(Cursor::new(bytes.to_vec())).unwrap();
    let mut saida = Cursor::new(Vec::new());
    { let mut out = zip::ZipWriter::new(&mut saida);
      for i in 0..z.len() { let mut f = z.by_index(i).unwrap(); let n = f.name().to_string(); let mut c = Vec::new(); f.read_to_end(&mut c).unwrap();
        out.start_file(&n, zip::write::SimpleFileOptions::default()).unwrap(); out.write_all(if n == nome { novo.as_bytes() } else { &c }).unwrap(); }
      out.finish().unwrap(); }
    saida.into_inner()
}

fn conferir_recuperada(bytes: Vec<u8>, caso: &str) {
    let (w, _, perdidas) = ler_xlsx_recuperando(bytes.clone()).unwrap_or_else(|e| panic!("{caso}: {e}"));
    assert_eq!(w.nomes(), ["Planilha1", "Dois"], "{caso}");
    assert_eq!(w.aba(0).unwrap().sheet.len(), 200, "{caso}: a aba boa abre inteira");
    assert!(w.aba(1).unwrap().sheet.is_empty(), "{caso}");
    assert!(perdidas.len() == 1 && perdidas[0].starts_with("Aba \"Dois\""), "{caso}: {perdidas:?}");
    // Quem não sabe avisar recebe o erro, e não uma pasta sem a aba para gravar por cima.
    let erro = ler_xlsx_workbook(bytes).err().expect("recusa");
    assert_eq!(erro, perdidas[0], "{caso}");
}

#[test]
fn aba_estragada_fica_vazia_e_as_outras_abrem() {
    let b = pasta();
    // XML cortado no meio da aba.
    conferir_recuperada(trocar(&b, "xl/worksheets/sheet2.xml", "<worksheet><sheetData><row r=\"1\"><c r=\"A1\"><v>1</v></c></row><row"), "XML");
    // Bytes comprimidos estragados (disco ou cópia ruim).
    let mut z = zip::ZipArchive::new(Cursor::new(b.clone())).unwrap();
    let ini = z.by_name("xl/worksheets/sheet2.xml").unwrap().data_start() as usize;
    let mut estragado = b.clone();
    for b in &mut estragado[ini + 20..ini + 60] { *b ^= 0x5a; }
    conferir_recuperada(estragado, "deflate");
    // Arquivo bom não deixa lista.
    assert!(ler_xlsx_recuperando(b.clone()).unwrap().2.is_empty());
    // Todas as abas estragadas: erro, dizendo qual.
    let so_ruins = trocar(&trocar(&b, "xl/worksheets/sheet2.xml", "<worksheet><sheetData><row"), "xl/worksheets/sheet1.xml", "<worksheet><sheetData><row");
    let erro = ler_xlsx_recuperando(so_ruins).err().expect("todas estragadas");
    assert!(erro.starts_with("Aba \""), "{erro}");
    // Cortado no fim (download pela metade): as partes inteiras do começo abrem, e o aviso diz o que faltou.
    let mut z = zip::ZipArchive::new(Cursor::new(b.clone())).unwrap();
    let fim_aba1 = { let f = z.by_name("xl/worksheets/sheet1.xml").unwrap(); (f.data_start() + f.compressed_size()) as usize };
    let cortado = b[..fim_aba1 + 40].to_vec();
    let (w, _, perdidas) = ler_xlsx_recuperando(cortado.clone()).unwrap();
    assert_eq!(w.aba(0).unwrap().sheet.len(), 200, "a primeira aba estava inteira antes do corte");
    assert!(w.aba(1).unwrap().sheet.is_empty());
    assert!(perdidas[0].starts_with("O arquivo estava cortado no fim; faltam: ") && perdidas[0].contains("xl/worksheets/sheet2.xml"), "{perdidas:?}");
    assert!(!perdidas[0].contains("sheet1.xml"), "{perdidas:?}");
    assert_eq!(ler_xlsx_workbook(cortado).err().as_deref(), Some(perdidas[0].as_str()));
    // Cortado já no começo: nada a remontar.
    let erro = ler_xlsx_recuperando(b[..40].to_vec()).err().expect("cortado no começo");
    assert!(erro.contains("cortado no fim") || erro.contains("ZIP"), "{erro}");
}
