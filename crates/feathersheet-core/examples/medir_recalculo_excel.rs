//! Recálculo nos casos de quem vem do Excel (#142):
//! `cargo run --release --example medir_recalculo_excel [linhas] [vezes]` (padrão 100 mil; `vezes` repete o
//! "recalcular tudo" para o perfilador ver o cálculo e não o preenchimento).
//! Aba Vendas: A produto (1..1000), B quantidade, C região (10 textos); D `PROCV` do preço na tabela
//! J:K (1000 produtos), E `=B*D`, F `PROCX`, G `ÍNDICE+CORRESP`, H soma acumulada de E, I `=E*1,1+H/1000`
//! (encadeada). Resumo em M:N: `SOMASE` por produto (1000) e `CONT.SE`/`SOMASE` por região em O:P.
//! Depois: mudar um preço (K5), uma quantidade no meio (B), e a CONT.SE por linha (duplicados).
use feathersheet_core::planilha::workbook::Workbook;
use std::time::Instant;

fn ms(t: Instant) -> String { format!("{:.0} ms", t.elapsed().as_secs_f64() * 1000.0) }

/// Como o app: marca (F9), calcula em paralelo e lê todas as células de `cols` (o que sobrou fica
/// para o preguiçoso). Devolve "paralelo X ms + ler Y ms" e a soma das leituras para conferir.
fn calcular(w: &mut Workbook, n: u32, cols: &[u32], extra: &[(u32, u32)]) -> String {
    let t = Instant::now();
    w.calcular_agora();
    let feitas = w.calcular_em_paralelo();
    let p = ms(t);
    let t2 = Instant::now();
    let mut soma = 0.0;
    for &c in cols {
        for r in 0..n {
            if let feathersheet_core::celulas::values::Value::Number(x) = w.valor(0, r, c) { soma += x; }
        }
    }
    for &(r, c) in extra {
        if let feathersheet_core::celulas::values::Value::Number(x) = w.valor(0, r, c) { soma += x; }
    }
    format!("paralelo {p} ({feitas} fórmulas) + ler {} = {} · conferência {soma}", ms(t2), ms(t))
}

fn main() {
    let n: u32 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(100_000);
    let mut w = Workbook::new();
    w.definir_calculo_manual(true);
    let t = Instant::now();
    for p in 0..1000u32 {
        w.escrever_celula(0, p, 9, (p + 1).to_string());
        w.escrever_celula(0, p, 10, format!("{}", 10 + (p * 7) % 90));
        w.escrever_celula(0, p, 12, (p + 1).to_string());
        w.escrever_celula(0, p, 13, format!("=SOMASE(A:A;M{};E:E)", p + 1));
    }
    for g in 0..10u32 {
        w.escrever_celula(0, g, 14, format!("Região {g}"));
        w.escrever_celula(0, g, 15, format!("=CONT.SE(C:C;O{})", g + 1));
        w.escrever_celula(0, g, 16, format!("=SOMASE(C:C;O{};I:I)", g + 1));
    }
    for r in 0..n {
        let l = r + 1;
        w.escrever_celula(0, r, 0, ((r * 37) % 1000 + 1).to_string());
        w.escrever_celula(0, r, 1, ((r * 13) % 50 + 1).to_string());
        w.escrever_celula(0, r, 2, format!("Região {}", r % 10));
        w.escrever_celula(0, r, 3, format!("=PROCV(A{l};$J$1:$K$1000;2;0)"));
        w.escrever_celula(0, r, 4, format!("=B{l}*D{l}"));
        w.escrever_celula(0, r, 5, format!("=PROCX(A{l};$J$1:$J$1000;$K$1:$K$1000)"));
        w.escrever_celula(0, r, 6, format!("=ÍNDICE($K$1:$K$1000;CORRESP(A{l};$J$1:$J$1000;0))"));
        w.escrever_celula(0, r, 7, if r == 0 { "=E1".into() } else { format!("=H{r}+E{l}") });
        w.escrever_celula(0, r, 8, format!("=E{l}*1,1+H{l}/1000"));
    }
    println!("{n} linhas · escrever (cálculo manual): {}", ms(t));
    // Resumos: N (1000 SOMASE por produto), P e Q (região).
    let resumo: Vec<(u32, u32)> = (0..1000).map(|p| (p, 13)).chain((0..10).flat_map(|g| [(g, 15), (g, 16)])).collect();
    let cols = [3, 4, 5, 6, 7, 8];
    w.definir_calculo_manual(false);
    let vezes: u32 = std::env::args().nth(2).and_then(|s| s.parse().ok()).unwrap_or(1);
    for _ in 1..vezes {
        w.sujar_tudo();
        calcular(&mut w, n, &cols, &resumo);
    }
    w.sujar_tudo();
    println!("recalcular tudo: {}", calcular(&mut w, n, &cols, &resumo));
    w.escrever_celula(0, 4, 10, "55".into());
    println!("mudar o preço K5 (PROCV/PROCX/ÍNDICE de toda linha): {}", calcular(&mut w, n, &cols, &resumo));
    w.escrever_celula(0, n / 2, 1, "3".into());
    println!("mudar B{} (meio; H corre até o fim e os resumos): {}", n / 2 + 1, calcular(&mut w, n, &cols, &resumo));
    w.escrever_celula(0, 0, 1, "4".into());
    println!("mudar B1 (a corrente H inteira): {}", calcular(&mut w, n, &cols, &resumo));

    // Duplicados: CONT.SE por linha sobre a coluna inteira (N² se feito célula a célula).
    let mut w = Workbook::new();
    w.definir_calculo_manual(true);
    for r in 0..n {
        let l = r + 1;
        w.escrever_celula(0, r, 0, ((r * 37) % 5000).to_string());
        w.escrever_celula(0, r, 1, format!("=CONT.SE(A:A;A{l})"));
        w.escrever_celula(0, r, 2, format!("=SOMASE($A$1:$A${n};A{l};$A$1:$A${n})"));
    }
    w.definir_calculo_manual(false);
    w.sujar_tudo();
    println!("CONT.SE e SOMASE por linha ({n}): {}", calcular(&mut w, n, &[1, 2], &[]));
    w.escrever_celula(0, 7, 0, "1".into());
    println!("mudar A8 (todas as CONT.SE): {}", calcular(&mut w, n, &[1, 2], &[]));
}
