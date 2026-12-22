//! Fórmulas comuns de planilha real sobre uma tabela de `n` linhas: recálculo total e depois de mudar UMA célula
//! dos dados, no cálculo da aba e no paralelo: `cargo run --release --example medir_formulas [linhas] ['PROCV|SOMASE']`.
//! A conferência (soma dos números e do tamanho dos textos) tem de ser a mesma entre duas versões do motor.
use feathersheet_core::celulas::values::Value;
use feathersheet_core::planilha::workbook::Workbook;
use std::time::Instant;

fn main() {
    let n: u32 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(20_000);
    let filtro = std::env::args().nth(2).unwrap_or_default();
    // (rótulo, quantas fórmulas, coluna mudada, modelo: {l} a linha, {n} a última linha, {a} a linha anterior)
    let casos: &[(&str, u32, u32, &str)] = &[
        ("CONT.SE = texto", 1000, 0, "=CONT.SE(A:A;A{l})"),
        ("CONT.SE = único", 1000, 4, "=CONT.SE(E:E;E{l})"),
        ("CONT.SE >", 1000, 1, "=CONT.SE(B:B;\">\"&B{l})"),
        ("CONT.SE <>", 1000, 0, "=CONT.SE(A:A;\"<>\"&A{l})"),
        ("CONT.SE <> único", 1000, 4, "=CONT.SE(E:E;\"<>\"&E{l})"),
        ("CONT.SE curinga", 1000, 0, "=CONT.SE(A:A;A{l}&\"*\")"),
        ("CONT.SE curinga único", 200, 4, "=CONT.SE(E:E;\"*\"&{l}&\"*\")"),
        ("SOMASE >", 1000, 1, "=SOMASE(B:B;\">\"&B{l};C:C)"),
        ("SOMASE <>", 1000, 2, "=SOMASE(A:A;\"<>\"&A{l};C:C)"),
        ("SOMASES período", 1000, 2, "=SOMASES(C:C;A:A;A{l};D:D;\">=\"&D{l};D:D;\"<=\"&(D{l}+30))"),
        ("coluna SOMASE", 20000, 2, "=SOMASE(A$1:A${n};A{l};C$1:C${n})"),
        ("coluna SOMASES", 20000, 2, "=SOMASES(C$1:C${n};A$1:A${n};A{l};D$1:D${n};\">=\"&D{l})"),
        ("LET com faixa", 200, 2, "=LET(r;C$1:C${n};SOMASE(A$1:A${n};A{l};r))"),
        ("LET com SE", 1000, 1, "=LET(x;SE(B{l}>50000;B{l};0);y;x*2;SE(y>x;y-x;x))"),
        ("LET soma", 100, 2, "=LET(r;C$1:C${n};t;SOMA(r);t+MÁXIMO(r))"),
        ("MÉDIASES <> e >", 1000, 2, "=MÉDIASES(C:C;A:A;\"<>\"&A{l};B:B;\">\"&B{l})"),
        ("MÁXIMOSES curinga", 1000, 2, "=MÁXIMOSES(C:C;A:A;\"*\"&A{l})"),
        ("uma CONT.SE <> único", 1, 4, "=CONT.SE(E:E;\"<>K1\")"),
        ("uma CONT.SE = único", 1, 4, "=CONT.SE(E:E;\"K1\")"),
        ("uma SOMASE > único", 1, 1, "=SOMASE(B:B;\">50\";C:C)"),
        ("uma SOMASE <>", 1, 2, "=SOMASE(A:A;\"<>C1\";C:C)"),
        ("três CONT.SE curinga", 3, 0, "=CONT.SE(A:A;\"C{l}*\")"),
        ("CONT.SE acumulado", 5000, 0, "=CONT.SE(A$1:A{l};A{l})"),
        ("únicos 1/CONT.SE", 1, 0, "=SOMARPRODUTO(1/CONT.SE(A1:A5000;A1:A5000))"),
        ("SOMARPRODUTO", 100, 2, "=SOMARPRODUTO((A$1:A${n}=A{l})*C$1:C${n})"),
        ("SOMARPRODUTO 2 cond.", 100, 2, "=SOMARPRODUTO((A$1:A${n}=A{l})*(D$1:D${n}>D{l})*C$1:C${n})"),
        ("SE aninhado", 20000, 1, "=SE(B{l}>90000;\"alto\";SE(B{l}>50000;\"médio\";SE(B{l}>10000;\"baixo\";\"nada\")))"),
        ("PROCV exato", 20000, 2, "=PROCV(E{l};E$1:G${n};3;FALSO)"),
        ("PROCV aproximado", 20000, 5, "=PROCV(F{l}+0,5;F$1:G${n};2;VERDADEIRO)"),
        ("PROCX exato", 20000, 2, "=PROCX(E{l};E$1:E${n};C$1:C${n})"),
        ("PROCX aproximado", 20000, 5, "=PROCX(F{l}+0,5;F$1:F${n};G$1:G${n};0;-1)"),
        ("ÍNDICE+CORRESP", 20000, 2, "=ÍNDICE(C$1:C${n};CORRESP(E{l};E$1:E${n};0))"),
        ("texto", 20000, 7, "=MAIÚSCULA(ESQUERDA(H{l};PROCURAR(\" \";H{l})-1))&\"-\"&NÚM.CARACT(H{l})&\"-\"&TEXTO(C{l};\"0,00\")"),
        ("datas", 20000, 3, "=ANO(D{l})*100+MÊS(D{l})+DIA.DA.SEMANA(D{l})+FIMMÊS(D{l};1)"),
        ("SOMA acumulada", 5000, 2, "=SOMA(C$1:C{l})"),
        ("saldo A+B", 20000, 2, "=C{l}+SOMA(J{a})"),
        ("saldo próprio", 3000, 2, "=C{l}+SOMA({p})/1000000"),
        ("SOMA da coluna", 1000, 2, "=C{l}/SOMA(C$1:C${n})"),
        ("MÉDIA e MÁXIMO", 1000, 2, "=MÉDIA(C$1:C${n})+MÁXIMO(C$1:C${n})"),
        ("FILTRO", 20, 2, "=SOMA(FILTRO(C$1:C${n};A$1:A${n}=A{l}))"),
        ("ÚNICO", 20, 0, "=LINS(ÚNICO(A$1:A${n}))+{l}"),
        ("CLASSIFICAR", 5, 1, "=SOMA(ÍNDICE(CLASSIFICAR(B$1:B${n});{l}))"),
        ("SUBTOTAL", 1000, 2, "=SUBTOTAL(9;C$1:C${n})+{l}"),
    ];
    let mut w = Workbook::new();
    w.definir_calculo_manual(true);
    for r in 0..n {
        let m = r as u64;
        let linha = [format!("C{}", r % 50), ((m * 7919) % 100_003).to_string(), format!("{},{:02}", r % 97, r % 89),
            (45_000 + r % 1000).to_string(), format!("K{}", (m * 7919) % n as u64), (r * 2).to_string(), (r % 13).to_string(),
            format!("Nome{} Sobrenome {r}", r % 300)];
        for (c, v) in linha.into_iter().enumerate() { w.escrever_celula(0, r, c as u32, v); }
    }
    let conferir = |w: &mut Workbook, qtd: u32| -> f64 {
        (0..qtd).map(|r| match w.valor(0, r, 9) { Value::Number(x) => x, Value::Text(t) => t.len() as f64, Value::Error(_) => -1e9, _ => 0.0 }).sum()
    };
    for &(rotulo, qtd, coluna, modelo) in casos {
        if !filtro.split('|').any(|f| rotulo.contains(f)) { continue; }
        let qtd = qtd.min(n);
        for paralelo in [false, true] {
            w.definir_calculo_manual(true);
            for r in 0..qtd {
                w.escrever_celula(0, r, 9, modelo.replace("{l}", &(r + 1).to_string()).replace("{n}", &n.to_string()).replace("J{a}", &if r == 0 { "Z1".into() } else { format!("J{r}") })
                    .replace("{p}", &if r == 0 { "Z1".into() } else { format!("J$1:J{r}") }));
            }
            w.sujar_tudo();
            // O cálculo da aba é sob demanda: o tempo inclui ler os resultados.
            let calcular = |w: &mut Workbook| {
                let t = Instant::now();
                w.definir_calculo_manual(false);
                if paralelo { w.calcular_em_paralelo(); } else { w.calcular_agora(); }
                let soma = conferir(w, qtd);
                (t.elapsed().as_secs_f64() * 1000.0, soma)
            };
            let (tudo, antes) = calcular(&mut w);
            // A mesma célula, três vezes: vale a do meio.
            let velho = w.aba(0).unwrap().sheet.get_raw(1, coluna);
            let mut tempos: Vec<f64> = (0..3).map(|i| {
                let novo = match coluna { 0 | 4 | 7 => format!("C{i} x"), 5 => format!("2,{}", i + 1), _ => (40_000 + i).to_string() };
                w.definir_calculo_manual(true);
                w.escrever_celula(0, 1, coluna, novo);
                calcular(&mut w).0
            }).collect();
            tempos.sort_by(f64::total_cmp);
            let depois = conferir(&mut w, qtd);
            w.definir_calculo_manual(true);
            w.escrever_celula(0, 1, coluna, velho);
            println!("{n}|{qtd} {rotulo}|{}|{tudo:.1}|{:.1}|{antes}|{depois}", if paralelo { "paralelo" } else { "da aba" }, tempos[1]);
        }
        w.definir_calculo_manual(true);
        for r in 0..qtd { w.escrever_celula(0, r, 9, String::new()); }
    }
}
