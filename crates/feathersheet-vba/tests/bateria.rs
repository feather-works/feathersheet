//! Bateria de macros VBA do dia a dia (#143): cada `tests/bateria/*.bas` é convertido, roda no motor
//! das macros numa pasta montada pelo cabeçalho do próprio arquivo e as células são conferidas contra o
//! que o Excel daria (escrito à mão no arquivo). Diretivas, em comentário (o conversor as ignora):
//!
//! - `'@abas Dados, Resumo`: os nomes das abas (a primeira renomeia a `Planilha1`);
//! - `'@dados Dados!A1 = Nome | Valor`: uma linha de dados a partir da célula (`|` separa as colunas);
//! - `'@texto 42`: o que se digita no próximo `InputBox` (um por pergunta, na ordem);
//! - `'@espera Resumo!B2 = 150`: o valor da célula depois da macro (número como o Rust escreve,
//!   lógico como TRUE/FALSE, vazio com nada depois do `=`);
//! - `'@pendente motivo`: falha conhecida (relatada no #143); se passar a dar certo, o teste avisa.
//!
//! A macro que roda é a `Sub Teste`. `cargo test --test bateria -- --nocapture` mostra o placar.

use feathersheet_core::{celulas::values::Value, planilha::workbook::Workbook};
use std::time::Duration;

fn texto(v: &Value) -> String {
    match v {
        Value::Empty => String::new(),
        Value::Number(n) => format!("{n}"),
        Value::Text(t) => t.clone(),
        Value::Bool(b) => if *b { "TRUE".into() } else { "FALSE".into() },
        Value::Error(e) => e.code.as_str().to_string(),
    }
}

/// `Dados!B2` → (aba, linha, coluna), tudo a partir de 0.
fn endereco(wb: &Workbook, s: &str) -> Result<(usize, u32, u32), String> {
    let (aba, cel) = match s.split_once('!') {
        Some((a, c)) => (wb.indice_por_nome(a.trim()).ok_or_else(|| format!("a aba {} não existe", a.trim()))?, c),
        None => (0, s),
    };
    let cel = cel.trim().to_uppercase();
    let letras: String = cel.chars().take_while(char::is_ascii_alphabetic).collect();
    let col = letras.bytes().fold(0u32, |a, b| a * 26 + u32::from(b - b'A' + 1)) - 1;
    let lin: u32 = cel[letras.len()..].parse::<u32>().expect("linha") - 1;
    Ok((aba, lin, col))
}

/// Roda um arquivo da bateria; `Err` com o que deu errado.
fn rodar(codigo: &str) -> Result<(), String> {
    let diretivas: Vec<(&str, &str)> = codigo.lines()
        .filter_map(|l| l.trim().strip_prefix("'@"))
        .map(|l| l.split_once(' ').unwrap_or((l, "")))
        .collect();
    let mut wb = Workbook::new();
    for (k, v) in &diretivas {
        if *k == "abas" {
            for (i, n) in v.split(',').map(str::trim).enumerate() {
                if i == 0 { wb.renomear_aba(0, n); } else { wb.criar_aba(n); }
            }
        }
    }
    for (k, v) in &diretivas {
        if *k == "dados" {
            let (cel, linha) = v.split_once('=').expect("@dados X = a | b");
            let (aba, l, c) = endereco(&wb, cel)?;
            for (j, t) in linha.split('|').map(str::trim).enumerate() {
                if !t.is_empty() { wb.escrever_celula(aba, l, c + j as u32, t.to_string()); }
            }
        }
    }
    let c = feathersheet_vba::converter_texto(&[("Bateria", codigo)], &[]);
    let pend: Vec<String> = c.pendencias.iter().filter(|p| !p.aviso).map(|p| format!("linha {}: {}", p.linha, p.motivo)).collect();
    if !pend.is_empty() { return Err(format!("não converteu: {}", pend.join("; "))); }
    let m = c.macros.iter().find(|m| m.nome.eq_ignore_ascii_case("teste")).ok_or("a Sub Teste não converteu")?;
    let textos: Vec<Option<String>> = diretivas.iter().filter(|(k, _)| *k == "texto").map(|(_, v)| Some(v.to_string())).collect();
    let (mut respostas, mut escolhas) = (Vec::new(), Vec::new());
    let r = loop {
        let ctx = feathersheet_macros::Contexto { respostas: respostas.clone(), escolhas: escolhas.clone(), textos: textos.clone(),
            limites: feathersheet_macros::Limites { prazo: Duration::from_secs(60), parar: None }, ..Default::default() };
        let r = feathersheet_macros::executar_com(&mut wb, 0, &m.codigo, ctx);
        // Pergunta de vários botões: o padrão; Sim/Não: Sim.
        if let (Some(e), true) = (&r.escolha, escolhas.len() < 20) { escolhas.push(e.padrao as u32); continue; }
        if r.pergunta.is_some() && respostas.len() < 20 { respostas.push(true); continue; }
        break r;
    };
    if let Some(e) = r.erro { return Err(format!("erro ao rodar: {e}\n{}", m.codigo)); }
    let mut erradas = Vec::new();
    for (k, v) in &diretivas {
        if *k == "espera" {
            let (cel, esperado) = v.split_once('=').expect("@espera X = v");
            let (aba, l, col) = endereco(&wb, cel)?;
            let veio = texto(&wb.valor(aba, l, col));
            if veio != esperado.trim() { erradas.push(format!("{}: esperado {:?}, veio {veio:?}", cel.trim(), esperado.trim())); }
        }
    }
    if erradas.is_empty() { Ok(()) } else { Err(format!("{}\n{}", erradas.join("; "), m.codigo)) }
}

#[test]
fn bateria_de_macros_vba_do_dia_a_dia() {
    let pasta = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/bateria");
    let mut arquivos: Vec<_> = std::fs::read_dir(&pasta).expect("pasta da bateria").filter_map(Result::ok).map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "bas")).collect();
    arquivos.sort();
    let filtro = std::env::var("BATERIA").unwrap_or_default();
    let (mut ok, mut conhecidas, mut problemas) = (0, 0, Vec::new());
    for arq in arquivos.iter().filter(|a| a.to_string_lossy().contains(&filtro)) {
        let nome = arq.file_stem().unwrap().to_string_lossy().into_owned();
        let codigo = std::fs::read_to_string(arq).expect("ler o .bas");
        let pendente = codigo.lines().any(|l| l.trim().starts_with("'@pendente"));
        match (rodar(&codigo), pendente) {
            (Ok(()), false) => { ok += 1; println!("OK        {nome}"); }
            (Ok(()), true) => problemas.push(format!("{nome}: passou, tire o '@pendente")),
            (Err(e), true) => { conhecidas += 1; println!("PENDENTE  {nome}: {}", e.lines().next().unwrap_or("")); }
            (Err(e), false) => { println!("FALHOU    {nome}: {e}"); problemas.push(format!("{nome}: {}", e.lines().next().unwrap_or(""))); }
        }
    }
    println!("\n{ok} passam, {conhecidas} pendentes conhecidas, {} problemas", problemas.len());
    assert!(problemas.is_empty(), "{}", problemas.join("\n"));
}

/// Quanto custa o laço mais comum dos fóruns (`Cells(i, 2) = Cells(i, 1) * 2` em 100 mil linhas) e a mesma conta
/// pela matriz (`Range.Value` de uma vez). Lento no debug: `cargo test --release --test bateria -- --ignored --nocapture`.
#[test]
#[ignore]
fn tempo_do_laco_em_cells_e_da_matriz() {
    let medir = |vba: &str| {
        let mut wb = Workbook::new();
        let col: Vec<Vec<f64>> = (1..=100_000).map(|i| vec![f64::from(i)]).collect();
        let js = format!("sheet.range('A1:A100000').set({});", serde_json::to_string(&col).unwrap());
        assert!(feathersheet_macros::executar(&mut wb, 0, &js).erro.is_none());
        let c = feathersheet_vba::converter_texto(&[("M", vba)], &[]);
        let m = c.macros.iter().find(|m| m.nome == "Teste").expect("converteu");
        let t = std::time::Instant::now();
        let ctx = feathersheet_macros::Contexto { limites: feathersheet_macros::Limites { prazo: Duration::from_secs(300), parar: None }, ..Default::default() };
        let r = feathersheet_macros::executar_com(&mut wb, 0, &m.codigo, ctx);
        assert!(r.erro.is_none(), "{:?}", r.erro);
        assert_eq!(wb.valor(0, 99_999, 1), Value::Number(200_000.0));
        t.elapsed()
    };
    let laco = medir("Sub Teste()\n  Dim i As Long\n  For i = 1 To 100000\n    Cells(i, 2).Value = Cells(i, 1).Value * 2\n  Next i\nEnd Sub\n");
    let matriz = medir("Sub Teste()\n  Dim d As Variant, i As Long\n  d = Range(\"A1:A100000\").Value\n  For i = 1 To 100000\n    d(i, 1) = d(i, 1) * 2\n  Next i\n  Range(\"B1:B100000\").Value = d\nEnd Sub\n");
    println!("100 mil linhas: laço em Cells {laco:?}, matriz {matriz:?}");
    // Divisão por variável (#199: o divisor zero tem de dar o erro 11) e o mesmo laço protegido por um tratador com
    // `Resume Next` (#200: cada instrução vai num `try`), um milhão de voltas.
    let so_conta = |vba: &str| {
        let mut wb = Workbook::new();
        let c = feathersheet_vba::converter_texto(&[("M", vba)], &[]);
        let m = c.macros.iter().find(|m| m.nome == "Teste").expect("converteu");
        let t = std::time::Instant::now();
        let ctx = feathersheet_macros::Contexto { limites: feathersheet_macros::Limites { prazo: Duration::from_secs(300), parar: None }, ..Default::default() };
        let r = feathersheet_macros::executar_com(&mut wb, 0, &m.codigo, ctx);
        assert!(r.erro.is_none(), "{:?}", r.erro);
        assert!(matches!(wb.valor(0, 0, 0), Value::Number(n) if n > 1e11), "{:?}", wb.valor(0, 0, 0));
        t.elapsed()
    };
    let divisao = so_conta("Sub Teste()\n  Dim i As Long, d As Double, x As Double\n  d = 3\n  For i = 1 To 1000000\n    x = x + i / d\n  Next i\n  Range(\"A1\").Value = x\nEnd Sub\n");
    let protegida = so_conta("Sub Teste()\n  Dim i As Long, d As Double, x As Double\n  On Error GoTo T\n  d = 3\n  For i = 1 To 1000000\n    x = x + i / d\n  Next i\n  Range(\"A1\").Value = x\n  Exit Sub\nT:\n  Resume Next\nEnd Sub\n");
    println!("1 milhão de divisões: {divisao:?}; com tratador e Resume Next: {protegida:?}");
}
