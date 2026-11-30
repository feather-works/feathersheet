//! Robustez 0.4.3 (30/11/2026): `=SQL` com JOIN e coluna inteira de `[@Coluna]` em N linhas (padrão 1 milhão).
//! Vendas (Código, Preço, Qtd) × Produtos (10 mil códigos com nome).
//!
//! cargo run --profile medir --example medir_sql_join -- [linhas]
use feathersheet_core::celulas::values::Value;
use feathersheet_core::planilha::workbook::Workbook;
use std::time::Instant;

fn rss() -> f64 {
    std::fs::read_to_string("/proc/self/status").unwrap_or_default().lines()
        .find_map(|l| l.strip_prefix("VmRSS:")).and_then(|r| r.trim().trim_end_matches(" kB").trim().parse::<f64>().ok())
        .map_or(0.0, |kb| kb / 1024.0)
}

fn main() {
    let n: u32 = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(1_000_000);
    let produtos = 10_000u32;
    let mut w = Workbook::new();
    w.inserir_aba("Produtos", 1);
    let t = Instant::now();
    {
        let s = &mut w.aba_mut(0).unwrap().sheet;
        for (c, titulo) in ["Codigo", "Preco", "Qtd", "Total"].iter().enumerate() { s.set_cell(0, c as u32, titulo); }
        for r in 1..=n {
            s.set_cell(r, 0, &(r % produtos).to_string());
            s.set_cell(r, 1, &((r % 97) as f64 + 0.5).to_string());
            s.set_cell(r, 2, &(r % 7 + 1).to_string());
        }
        s.tb = Some(format!(r#"[{{"id":"t1","nome":"Vendas","area":{{"r0":0,"c0":0,"r1":{n},"c1":3}},"temCabecalho":true,"filtros":[]}}]"#));
    }
    {
        let s = &mut w.aba_mut(1).unwrap().sheet;
        s.set_cell(0, 0, "Codigo");
        s.set_cell(0, 1, "Nome");
        // Um código a menos: o LEFT JOIN tem o que não casar.
        for r in 1..produtos {
            s.set_cell(r, 0, &r.to_string());
            s.set_cell(r, 1, &format!("Produto {r}"));
        }
    }
    println!("{n} linhas montadas: {:.1?} · RSS {:.0} MB", t.elapsed(), rss());

    let medir = |w: &mut Workbook, nome: &str, formula: &str| {
        let t = Instant::now();
        w.escrever_celula(0, 0, 6, formula.into());
        let v = w.valor(0, 0, 6);
        let segunda = w.valor(0, 1, 6);
        println!("{nome}: {:.2?} · RSS {:.0} MB · {v:?} / {segunda:?}", t.elapsed(), rss());
    };
    let fim = n + 1;
    medir(&mut w, "JOIN + GROUP BY (10 mil grupos)",
        &format!("=SQL(\"SELECT p.Nome, SUM(v.Preco) FROM Planilha1!A1:C{fim} v JOIN Produtos!A1:B{produtos} p ON v.Codigo = p.Codigo GROUP BY p.Nome ORDER BY p.Nome LIMIT 3\")"));
    medir(&mut w, "LEFT JOIN sem par (IS NULL)",
        &format!("=SQL(\"SELECT COUNT(*) FROM Planilha1!A1:C{fim} v LEFT JOIN Produtos!A1:B{produtos} p ON v.Codigo = p.Codigo WHERE p.Nome IS NULL\")"));
    medir(&mut w, "uma tabela, WHERE e SUM",
        &format!("=SQL(\"SELECT SUM(Preco) FROM Planilha1!A1:C{fim} WHERE Qtd > 3\")"));

    // [@Coluna] na coluna D inteira da tabela.
    let t = Instant::now();
    w.escrever_celula(0, 1, 3, "=[@Preco]*[@Qtd]".into());
    let ok = {
        let s = &mut w.aba_mut(0).unwrap().sheet;
        s.faixa_vazia(3, 2, n) && s.preencher_formula_faixa_vazia(3, 2, n, "=[@Preco]*[@Qtd]")
    };
    // Sem o bloco (nome não cabe na coluna empacotada): uma fórmula por célula, numa transação, como o Ctrl+D.
    if !ok {
        let s = &mut w.aba_mut(0).unwrap().sheet;
        s.abrir_transacao();
        for r in 2..=n { s.set_cell(r, 3, "=[@Preco]*[@Qtd]"); }
        s.fechar_transacao();
    }
    println!("[@Preco]*[@Qtd] preenchida em {n} linhas: {ok} · {:.2?} · RSS {:.0} MB", t.elapsed(), rss());
    let t = Instant::now();
    let mut soma = 0.0;
    let mut erros = 0;
    for r in 1..=n {
        match w.valor(0, r, 3) { Value::Number(x) => soma += x, _ => erros += 1 }
    }
    let esperado: f64 = (1..=n).map(|r| ((r % 97) as f64 + 0.5) * (r % 7 + 1) as f64).sum();
    println!("[@] calculada: {:.2?} · RSS {:.0} MB · soma {soma} (esperado {esperado}) · {erros} erros", t.elapsed(), rss());
}
