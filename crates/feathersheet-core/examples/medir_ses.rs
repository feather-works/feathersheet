//! SOMASES, CONT.SES e MÉDIASES em massa (#142): 2000 fórmulas sobre uma tabela grande, critério de texto e de
//! número (igualdade e comparação), nos dois modos de cálculo (o da aba, `calcular_agora`, e o paralelo):
//! `cargo run --release --example medir_ses [linhas]` (padrão 200 mil).
use feathersheet_core::celulas::values::Value;
use feathersheet_core::planilha::workbook::Workbook;
use std::time::Instant;

fn main() {
    let n: u32 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(200_000);
    let mut w = Workbook::new();
    w.definir_calculo_manual(true);
    for r in 0..n {
        w.escrever_celula(0, r, 0, format!("C{}", r % 50));
        w.escrever_celula(0, r, 1, (r % 1000).to_string());
        w.escrever_celula(0, r, 2, (r % 97).to_string());
    }
    // Critérios por linha (cada fórmula lê o seu): texto, número igual, número maior que.
    for r in 0..2000u32 {
        w.escrever_celula(0, r, 6, format!("C{}", r % 50));
        w.escrever_celula(0, r, 7, (r % 1000).to_string());
        w.escrever_celula(0, r, 8, format!(">{}", r % 1000));
    }
    let casos = [
        ("SOMASES texto", "=SOMASES(C:C;A:A;G{l})"),
        ("SOMASES número =", "=SOMASES(C:C;B:B;H{l})"),
        ("SOMASES número >", "=SOMASES(C:C;B:B;I{l})"),
        ("SOMASES texto + número >", "=SOMASES(C:C;A:A;G{l};B:B;I{l})"),
        ("CONT.SES texto", "=CONT.SES(A:A;G{l})"),
        ("CONT.SES número =", "=CONT.SES(B:B;H{l})"),
        ("CONT.SES número >", "=CONT.SES(B:B;I{l})"),
        ("MÉDIASES texto", "=MÉDIASES(C:C;A:A;G{l})"),
        ("MÉDIASES número =", "=MÉDIASES(C:C;B:B;H{l})"),
        ("MÉDIASES número >", "=MÉDIASES(C:C;B:B;I{l})"),
    ];
    for (rotulo, modelo) in casos {
        for paralelo in [false, true] {
            w.definir_calculo_manual(true);
            for r in 0..2000u32 {
                w.escrever_celula(0, r, 9, modelo.replace("{l}", &(r + 1).to_string()));
            }
            w.sujar_tudo();
            let t = Instant::now();
            w.definir_calculo_manual(false);
            if paralelo { w.calcular_em_paralelo(); } else { w.calcular_agora(); }
            let soma: f64 = (0..2000).filter_map(|r| match w.valor(0, r, 9) { Value::Number(x) => Some(x), _ => None }).sum();
            println!("{n} linhas · 2000 {rotulo} · {}: {:.0} ms · conferência {soma}",
                if paralelo { "paralelo" } else { "da aba" }, t.elapsed().as_secs_f64() * 1000.0);
        }
    }
}
