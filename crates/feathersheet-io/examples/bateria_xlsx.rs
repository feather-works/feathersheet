//! Bateria de ida e volta em `.xlsx` reais: abre cada arquivo da pasta, grava de novo em `.xlsx`, reabre e
//! compara, aba por aba, o texto digitado (fórmula ou valor) e o valor calculado. Pânico, erro ou lentidão
//! viram uma linha do relatório. Os arquivos gravados ficam em SAIDA (para o LibreOffice abrir depois).
//!
//! cargo run --profile medir --example bateria_xlsx -- PASTA SAIDA
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::time::Instant;

use feathersheet_core::planilha::workbook::Workbook;
use feathersheet_io::xlsx_read::ler_xlsx_arquivo;
use feathersheet_io::xlsx_write::gerar_xlsx;

/// Célula a célula (até 20 mil por aba, o bastante para estes arquivos): (aba, linha, coluna, texto, valor).
fn retrato(w: &Workbook) -> Vec<(String, u32, u32, String, String)> {
    let mut saida = Vec::new();
    for i in 0..w.len() {
        let nome = w.nomes()[i].clone();
        let u = w.aba(i).unwrap().sheet.used_rect();
        let mut n = 0;
        'aba: for r in u.r0..=u.r1 {
            for c in u.c0..=u.c1 {
                let raw = w.aba(i).unwrap().sheet.get_raw(r, c).to_string();
                if raw.is_empty() { continue; }
                let valor = format!("{:?}", w.valor(i, r, c));
                saida.push((nome.clone(), r, c, raw, valor));
                n += 1;
                if n >= 20_000 { break 'aba; }
            }
        }
    }
    saida
}

fn conferir(arquivo: &Path, saida: &Path) -> Result<String, String> {
    let t = Instant::now();
    let (a, _) = ler_xlsx_arquivo(arquivo)?;
    let abrir = t.elapsed().as_secs_f64();
    let antes = retrato(&a);
    let bytes = gerar_xlsx(&a)?;
    std::fs::write(saida, &bytes).map_err(|e| e.to_string())?;
    let (b, _) = ler_xlsx_arquivo(saida)?;
    if a.nomes() != b.nomes() {
        return Err(format!("abas mudaram: {:?} → {:?}", a.nomes(), b.nomes()));
    }
    let depois = retrato(&b);
    let mut difs = Vec::new();
    let mapa: std::collections::HashMap<_, _> = depois.iter().map(|(s, r, c, x, v)| ((s, r, c), (x, v))).collect();
    for (s, r, c, x, v) in &antes {
        match mapa.get(&(s, r, c)) {
            Some((x2, v2)) if *x2 == x && *v2 == v => {}
            Some((x2, v2)) => difs.push(format!("{s}!({r},{c}) {x:?}={v} → {x2:?}={v2}")),
            None => difs.push(format!("{s}!({r},{c}) {x:?} sumiu")),
        }
    }
    if depois.len() > antes.len() { difs.push(format!("{} células a mais", depois.len() - antes.len())); }
    let lento = if abrir > 2.0 { format!(" LENTO {abrir:.1}s") } else { String::new() };
    if difs.is_empty() {
        Ok(format!("ok {} células{lento}", antes.len()))
    } else {
        Err(format!("{} diferenças{lento}: {}", difs.len(), difs.iter().take(3).cloned().collect::<Vec<_>>().join(" | ")))
    }
}

fn main() {
    let pasta = PathBuf::from(std::env::args().nth(1).expect("pasta com .xlsx"));
    let destino = PathBuf::from(std::env::args().nth(2).expect("pasta de saída"));
    std::fs::create_dir_all(&destino).expect("criar saída");
    let mut arquivos: Vec<PathBuf> = std::fs::read_dir(&pasta).expect("ler pasta").filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "xlsx" || x == "xlsm")).collect();
    arquivos.sort();
    std::panic::set_hook(Box::new(|_| {}));
    let (mut ok, mut falhas) = (0, 0);
    for arq in &arquivos {
        let nome = arq.file_name().unwrap().to_string_lossy().to_string();
        let saida = destino.join(nome.replace(".xlsm", ".xlsx"));
        match catch_unwind(AssertUnwindSafe(|| conferir(arq, &saida))) {
            Ok(Ok(_)) => ok += 1,
            Ok(Err(e)) => { falhas += 1; println!("FALHA {nome}: {e}"); }
            Err(p) => {
                falhas += 1;
                let msg = p.downcast_ref::<String>().cloned().or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default();
                println!("PÂNICO {nome}: {msg}");
            }
        }
    }
    println!("TOTAL {} arquivos: {ok} ok, {falhas} com problema", arquivos.len());
}
