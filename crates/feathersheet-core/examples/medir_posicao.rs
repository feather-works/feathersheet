//! Estatística de posição em massa: 1000 fórmulas da mesma coluna (ORDEM, MAIOR, PERCENTIL…) e, para comparar,
//! CONT.SE e SOMASE: `cargo run --release --example medir_posicao [linhas]` (padrão 100 mil).
use feathersheet_core::celulas::values::Value;
use feathersheet_core::planilha::workbook::Workbook;
use std::time::Instant;

fn main() {
    let n: u32 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(100_000);
    let mut w = Workbook::new();
    w.definir_calculo_manual(true);
    for r in 0..n {
        w.escrever_celula(0, r, 0, format!("C{}", r % 50));
        w.escrever_celula(0, r, 1, ((r as u64 * 7919) % 100_003).to_string());
    }
    let casos = [
        ("ORDEM.EQ", "=ORDEM.EQ(B{l};B:B)"),
        ("ORDEM.MÉD", "=ORDEM.MÉD(B{l};B:B)"),
        ("MAIOR", "=MAIOR(B:B;{l})"),
        ("MENOR", "=MENOR(B:B;{l})"),
        ("PERCENTIL", "=PERCENTIL(B:B;{l}/1000)"),
        ("ORDEM.PORCENTUAL", "=ORDEM.PORCENTUAL(B:B;B{l})"),
        ("MED", "=MED(B:B)+{l}"),
        ("CONT.SE >", "=CONT.SE(B:B;\">\"&B{l})"),
        ("CONT.SE <>", "=CONT.SE(A:A;\"<>\"&A{l})"),
        ("CONT.SE curinga", "=CONT.SE(A:A;A{l}&\"*\")"),
        ("SOMASE >", "=SOMASE(B:B;\">\"&B{l};B:B)"),
        ("SOMARPRODUTO", "=SOMARPRODUTO((A$1:A$5000=A{l})*B$1:B$5000)"),
    ];
    for (rotulo, modelo) in casos {
        for paralelo in [false, true] {
            w.definir_calculo_manual(true);
            for r in 0..1000u32 {
                w.escrever_celula(0, r, 9, modelo.replace("{l}", &(r + 1).to_string()));
            }
            w.sujar_tudo();
            let t = Instant::now();
            w.definir_calculo_manual(false);
            if paralelo { w.calcular_em_paralelo(); } else { w.calcular_agora(); }
            let (mut soma, mut erros) = (0.0, 0);
            for r in 0..1000 { match w.valor(0, r, 9) { Value::Number(x) => soma += x, _ => erros += 1 } }
            println!("{n} linhas · 1000 {rotulo} · {}: {:.0} ms · conferência {soma} ({erros} sem número)",
                if paralelo { "paralelo" } else { "da aba" }, t.elapsed().as_secs_f64() * 1000.0);
        }
    }
}
