//! `.fshz` com parte estragada (cópia ou download que parou no meio): as abas antes da quebra abrem inteiras,
//! a quebrada e as seguintes ficam só com os metadados, e a lista diz quais. O leitor de sempre recusa.
use feathersheet_core::planilha::workbook::Workbook;
use feathersheet_io::da_workbook::pasta_gravar_bytes;
use feathersheet_io::fshz_read::{ler_fshz, ler_fshz_arquivo_compacto, ler_fshz_arquivo_compacto_recuperando, ler_fshz_recuperando};
use feathersheet_io::para_workbook::para_workbook_soltando;

const LINHAS: u32 = 3000;

fn pasta() -> Vec<u8> {
    let mut w = Workbook::new();
    let b = w.criar_aba("Dois");
    let c = w.criar_aba("Três");
    for (i, aba) in [0, b, c].into_iter().enumerate() {
        for r in 0..LINHAS { w.escrever_celula(aba, r, 0, format!("{}", (r as f64) * 7.31 + i as f64 * 1e6)); }
    }
    // Célula com formatação na última aba: mora nos metadados e sobrevive à quebra.
    w.escrever_celula(c, 0, 3, "título".into());
    pasta_gravar_bytes(&w, 0).unwrap()
}

#[test]
fn abas_antes_da_quebra_abrem_inteiras() {
    let bytes = pasta();
    assert_eq!(&bytes[..4], b"FSH3");
    let caminho = std::env::temp_dir().join(format!("fshz_corrompido_{}.fshz", std::process::id()));
    // Inteiro: nada na lista.
    std::fs::write(&caminho, &bytes).unwrap();
    assert!(ler_fshz_arquivo_compacto_recuperando(&caminho).unwrap().1.is_empty());
    // Cortado a 3/4: a primeira aba inteira, as outras listadas.
    std::fs::write(&caminho, &bytes[..bytes.len() * 3 / 4]).unwrap();
    let (lida, perdidas) = ler_fshz_arquivo_compacto_recuperando(&caminho).unwrap();
    let estrita = ler_fshz_arquivo_compacto(&caminho).err();
    std::fs::remove_file(&caminho).ok();
    let w = para_workbook_soltando(lida);
    assert_eq!(w.nomes(), ["Planilha1", "Dois", "Três"]);
    assert_eq!(w.aba(0).unwrap().sheet.len(), LINHAS as usize, "a aba antes da quebra vem inteira");
    assert!(!perdidas.is_empty() && perdidas.iter().all(|p| p.starts_with("Aba \"")), "{perdidas:?}");
    assert!(perdidas.last().unwrap().starts_with("Aba \"Três\""), "{perdidas:?}");
    assert!(!perdidas.iter().any(|p| p.starts_with("Aba \"Planilha1\"")), "{perdidas:?}");
    // A célula avulsa da última aba (metadados) ficou.
    assert_eq!(w.valor(2, 0, 3), feathersheet_core::Value::Text("título".into()));
    // Quem não sabe avisar recebe o erro.
    assert_eq!(estrita.as_deref(), Some(perdidas[0].as_str()));
    // Pelos bytes (o .fshz com senha chega assim, já decifrado): o mesmo resultado.
    let cortado = &bytes[..bytes.len() * 3 / 4];
    let (lida, pelos_bytes) = ler_fshz_recuperando(cortado).unwrap();
    assert_eq!(pelos_bytes, perdidas);
    assert_eq!(para_workbook_soltando(lida).aba(0).unwrap().sheet.len(), LINHAS as usize);
    assert_eq!(ler_fshz(cortado).err().as_deref(), Some(perdidas[0].as_str()));
    assert!(ler_fshz_recuperando(&bytes).unwrap().1.is_empty());
}
