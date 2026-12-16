//! Um PROCV numa tabela grande e a edição de outra coluna da mesma aba (#142):
//! `cargo run --release --example medir_procv_edicao [linhas]` (padrão 200 mil).
//! A edição muda a geração da aba e a faixa lida (e o índice exato dela) é montada de novo; aqui se mede
//! quanto isso custa a cada edição, com chave número e texto, exata e aproximada. No fim, 2000 PROCV
//! aproximados de uma vez (a busca binária), e o mesmo com PROCX e CORRESPX aproximados.
use feathersheet_core::planilha::workbook::Workbook;
use std::time::Instant;

fn main() {
    let n: u32 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(200_000);
    for (nome, texto) in [("número", false), ("texto", true)] {
        let mut w = Workbook::new();
        w.definir_calculo_manual(true);
        let chave = |i: u32| if texto { format!("P{i:07}") } else { (i * 2).to_string() };
        for r in 0..n {
            w.escrever_celula(0, r, 0, chave(r));
            w.escrever_celula(0, r, 1, (r % 97).to_string());
        }
        w.escrever_celula(0, 0, 2, chave(n / 2));
        w.escrever_celula(0, 0, 3, "=PROCV(C1;A:B;2;0)".into());
        w.escrever_celula(0, 1, 3, "=PROCV(C1;A:B;2)".into());
        w.definir_calculo_manual(false);
        w.calcular_agora();
        w.calcular_em_paralelo();
        let _ = (w.valor(0, 0, 3), w.valor(0, 1, 3));
        let vezes = 20u32;
        let mut medir = |rotulo: &str, editar: &dyn Fn(&mut Workbook, u32)| {
            let t = Instant::now();
            let mut conferencia = 0.0;
            for k in 0..vezes {
                editar(&mut w, k);
                w.calcular_agora();
                w.calcular_em_paralelo();
                for r in [0, 1] {
                    if let feathersheet_core::celulas::values::Value::Number(x) = w.valor(0, r, 3) { conferencia += x; }
                }
            }
            println!("{nome}, {n} linhas · {rotulo}: {:.2} ms por edição · conferência {conferencia}",
                t.elapsed().as_secs_f64() * 1000.0 / vezes as f64);
        };
        medir("mudar C1 (o procurado; os dois PROCV refazem)", &|w, k| { w.escrever_celula(0, 0, 2, chave(n / 3 + k * 7)); });
        medir("mudar F7 (sem dependentes)", &|w, k| { w.escrever_celula(0, 6, 5, k.to_string()); });
        // Muitas aproximadas (busca binária desde a rodada 5; antes, cada uma varria a tabela).
        w.definir_calculo_manual(true);
        for r in 0..2000u32 {
            w.escrever_celula(0, r, 6, chave((r * 89) % n));
            w.escrever_celula(0, r, 7, format!("=PROCV(G{};A:B;2)", r + 1));
        }
        w.definir_calculo_manual(false);
        w.sujar_tudo();
        let t = Instant::now();
        w.calcular_agora();
        w.calcular_em_paralelo();
        let soma: f64 = (0..2000).filter_map(|r| match w.valor(0, r, 7) {
            feathersheet_core::celulas::values::Value::Number(x) => Some(x),
            _ => None,
        }).sum();
        println!("{nome}, {n} linhas · 2000 PROCV aproximados, recalcular tudo: {:.0} ms · conferência {soma}",
            t.elapsed().as_secs_f64() * 1000.0);
        // PROCX e CORRESPX aproximados: próximo menor, próximo maior, do fim e a binária (±2).
        let casos = [
            ("PROCX próximo menor", "=PROCX(G{l};A:A;B:B;;-1)"),
            ("PROCX próximo maior, do fim", "=PROCX(G{l};A:A;B:B;;1;-1)"),
            ("PROCX binária crescente", "=PROCX(G{l};A:A;B:B;;-1;2)"),
            ("CORRESPX próximo maior", "=CORRESPX(G{l};A:A;1)"),
            ("CORRESPX próximo menor, binária", "=CORRESPX(G{l};A:A;-1;2)"),
            ("PROCX exato, do fim", "=PROCX(G{l};A:A;B:B;;0;-1)"),
        ];
        for (rotulo, modelo) in casos {
            w.definir_calculo_manual(true);
            for r in 0..2000u32 {
                w.escrever_celula(0, r, 7, modelo.replace("{l}", &(r + 1).to_string()));
            }
            w.definir_calculo_manual(false);
            w.sujar_tudo();
            let t = Instant::now();
            w.calcular_agora();
            w.calcular_em_paralelo();
            let soma: f64 = (0..2000).filter_map(|r| match w.valor(0, r, 7) {
                feathersheet_core::celulas::values::Value::Number(x) => Some(x),
                _ => None,
            }).sum();
            println!("{nome}, {n} linhas · 2000 {rotulo}: {:.0} ms · conferência {soma}", t.elapsed().as_secs_f64() * 1000.0);
        }
    }
}
