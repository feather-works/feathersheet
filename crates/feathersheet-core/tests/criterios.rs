//! SOMASE, CONT.SE e os *SES pelo agregado das faixas dão, até o último bit, o mesmo que célula por célula: a
//! mesma pasta com uma função volátil (que desliga o agregado) é o gabarito, e outra, com a faixa toda, a conta
//! feita aqui.
use feathersheet_core::celulas::values::Value;
use feathersheet_core::planilha::workbook::Workbook;

const LINHAS: u32 = 2600;

/// Valores que confundem: tipos diferentes com a mesma cara, quase iguais, maiúsculas, acentos, sigma e "İ".
const VALORES: &[&str] = &["", "", "5", "5", "-3,5", "0", "=-0", "=0,1+0,2", "0,3", "1000000", "45000", "Sul", "sul", "SUL",
    "Água", "ÁGUA", "a*b", "axb", "abc", "ABCD", "a?c", "=\"5\"", "=\"05\"", "=\"\"", "=\"0,3\"", "FALSO", "VERDADEIRO", "=1=1",
    "=\"VERDADEIRO\"", "=1/0", "=NÃO.DISP()", "~x", " Sul", "z z", "=\">5\"", "=\"1E2\"", "100"];
const INCERTOS: &[&str] = &["ΟΔΟΣ", "οδος", "οδοσ", "İstanbul", "i̇stanbul"];
/// Como aparecem na fórmula.
const CRITERIOS: &[&str] = &["5", "0", "\"5\"", "\"=5\"", "\"<>5\"", "\">5\"", "\">=5\"", "\"<5\"", "\"<=5\"", "\">0,3\"", "\"<=0,3\"",
    "\"<>0,3\"", "\"=0,3\"", "\"<>0\"", "\"Sul\"", "\"=sul\"", "\"<>SUL\"", "\"<>água\"", "\"\"", "\"=\"", "\"<>\"", "\"*\"", "\"<>*\"",
    "\"a*\"", "\"A?C\"", "\"<>a*\"", "\"=*b*\"", "\"a~*b\"", "\"a~?c\"", "\"~~x\"", "\"?ul\"", "\">b\"", "\"<=Sul\"", "\">=água\"",
    "VERDADEIRO", "FALSO", "\"VERDADEIRO\"", "\"<>VERDADEIRO\"", "Z9999", "\"nada\"", "\"<>nada\"", "\">1000000\"", "\"<-3\"",
    "\"=1E2\"", "\"<>100\"", "\"οδος\"", "\"<>ΟΔΟΣ\"", "\"i*\"", "\"<>İstanbul\"", "\" Sul\"", "\"> 5\"", "1/0", "\"=>5\""];

struct Sorteio(u64);
impl Sorteio {
    fn ate(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n as u64) as usize
    }
    fn de<'a>(&mut self, lista: &[&'a str]) -> &'a str { lista[self.ate(lista.len())] }
}

fn bits(v: &Value) -> String {
    match v { Value::Number(n) => format!("{:x}", n.to_bits()), outro => format!("{outro:?}") }
}

/// A, B e C de critérios (C de valores quase todos diferentes), D e E de soma (E com um erro).
fn dados(semente: u64, incertos: bool) -> Vec<[String; 5]> {
    let mut s = Sorteio(semente);
    (0..LINHAS).map(|r| {
        let mut valor = || if incertos && s.ate(40) == 0 { s.de(INCERTOS).to_string() } else { s.de(VALORES).to_string() };
        let (a, b) = (valor(), valor());
        let c = if s.ate(3) == 0 { format!("t{r}") } else { format!("{},{}", s.ate(100_000), s.ate(100)) };
        let d = match s.ate(6) { 0 => String::new(), 1 => "x".into(), _ => format!("{},{:02}", s.ate(1_000_000), s.ate(100)) };
        let e = if r == 2000 { "=1/0".into() } else { r.to_string() };
        [a, b, c, d, e]
    }).collect()
}

fn formulas(s: &mut Sorteio) -> Vec<String> {
    let mut f = Vec::new();
    let faixa = |s: &mut Sorteio, c: &str| match s.ate(4) { 0 => format!("{c}:{c}"), 1 => format!("{c}$1:{c}$4000"), _ => format!("{c}$1:{c}$2600") };
    // Cada critério numa função de cada, sobre a mesma coluna.
    for (i, c) in CRITERIOS.iter().enumerate() {
        let col = ["A", "B", "C"][i % 3];
        f.push(format!("=CONT.SE(A:A;{c})"));
        f.push(format!("=SOMASE({col}$1:{col}$2600;{c};D$1:D$2600)"));
        f.push(format!("=MÉDIASE(A$1:A$2600;{c};D$1:D$2600)"));
        f.push(format!("=SOMASE(A$1:A$2600;{c};E$1:E$2600)"));
        f.push(format!("=MÍNIMOSES(D$1:D$2600;B$1:B$2600;{c})"));
        f.push(format!("=SOMASE(A$1:B$2600;{c};D$1:E$2600)"));
    }
    // Dois e três critérios, às vezes na mesma faixa (de um valor até outro), às vezes de tamanhos diferentes.
    for _ in 0..30 {
        let (x, y, z) = (s.de(&["A", "B", "C"]), s.de(&["A", "B", "C"]), s.de(&["A", "B"]));
        let (c1, c2, c3) = (s.de(CRITERIOS), s.de(CRITERIOS), s.de(CRITERIOS));
        let nome = s.de(&["SOMASES", "MÉDIASES", "MÁXIMOSES", "MÍNIMOSES"]);
        let tamanho = s.de(&["2600", "2600", "2600", "4000"]);
        let outro = if s.ate(12) == 0 { "2100" } else { tamanho };
        f.push(format!("={nome}(D$1:D${tamanho};{x}$1:{x}${tamanho};{c1};{y}$1:{y}${outro};{c2})"));
        f.push(format!("=CONT.SES({x}$1:{x}${tamanho};{c1};{y}$1:{y}${tamanho};{c2};{z}$1:{z}${tamanho};{c3})"));
        f.push(format!("=CONT.SES({};{c1})", faixa(s, x)));
        f.push(format!("=SOMASES(D$1:D$2600;C$1:C$2600;\">\"&{};C$1:C$2600;\"<=\"&{};{z}$1:{z}$2600;{c3})", s.ate(100_000), s.ate(100_000)));
    }
    f
}

fn montar(dados: &[[String; 5]], formulas: &[String], volatil: bool) -> Workbook {
    let mut w = Workbook::new();
    w.definir_calculo_manual(true);
    for (r, linha) in dados.iter().enumerate() {
        for (c, v) in linha.iter().enumerate() {
            if !v.is_empty() { w.escrever_celula(0, r as u32, c as u32, v.clone()); }
        }
    }
    for (i, f) in formulas.iter().enumerate() { w.escrever_celula(0, i as u32, 8, f.clone()); }
    if volatil { w.escrever_celula(0, 0, 20, "=ALEATÓRIO()".into()); }
    w.definir_calculo_manual(false);
    w
}

fn conferir(rapida: &mut Workbook, gabarito: &mut Workbook, formulas: &[String], quando: &str) {
    for (i, f) in formulas.iter().enumerate() {
        let (a, b) = (rapida.valor(0, i as u32, 8), gabarito.valor(0, i as u32, 8));
        assert_eq!(bits(&a), bits(&b), "{quando}: {f}: {a:?}, célula a célula {b:?}");
    }
}

#[test]
fn agregado_igual_a_celula_por_celula_e_depois_de_editar() {
    for (semente, incertos) in [(0x9e37_79b9_7f4a_7c15u64, false), (77, true)] {
        let d = dados(semente, incertos);
        let mut s = Sorteio(semente ^ 0xabcdef);
        let f = formulas(&mut s);
        let (mut serial, mut paralelo, mut gabarito) = (montar(&d, &f, false), montar(&d, &f, false), montar(&d, &f, true));
        paralelo.calcular_em_paralelo();
        conferir(&mut serial, &mut gabarito, &f, "da aba");
        conferir(&mut paralelo, &mut gabarito, &f, "paralelo");
        // O índice de antes da edição não pode responder: critério, valor somado, célula apagada e linha nova.
        for (r, c, v) in [(10u32, 0u32, "5"), (11, 1, "Sul"), (12, 3, "123456,78"), (13, 0, ""), (2000, 4, "7"), (2599, 2, "99999"), (3000, 0, "abc")] {
            for w in [&mut serial, &mut paralelo, &mut gabarito] { w.escrever_celula(0, r, c, v.into()); }
        }
        paralelo.calcular_em_paralelo();
        conferir(&mut serial, &mut gabarito, &f, "da aba, editada");
        conferir(&mut paralelo, &mut gabarito, &f, "paralelo, editada");
    }
}

/// O gabarito acima usa a mesma função; aqui cada valor é perguntado sozinho (`CONT.SE` de uma célula, sem faixa
/// lida nem agregado) e a coluna repete os valores.
#[test]
fn contagem_igual_a_uma_pergunta_por_celula() {
    const VEZES: usize = 80;
    let d: Vec<[String; 5]> = (0..VALORES.len() * VEZES)
        .map(|i| [VALORES[i % VALORES.len()].into(), String::new(), String::new(), String::new(), String::new()]).collect();
    let f: Vec<String> = CRITERIOS.iter().map(|c| format!("=CONT.SE(A$1:A${};{c})", d.len())).collect();
    let mut w = montar(&d, &f, false);
    for (i, c) in CRITERIOS.iter().enumerate() {
        for l in 0..VALORES.len() { w.escrever_celula(0, l as u32, 30 + i as u32, format!("=CONT.SE(A{};{c})", l + 1)); }
    }
    // As primeiras lidas varrem a coluna; as outras vão pelo agregado.
    for (i, c) in CRITERIOS.iter().enumerate().rev() {
        let uma_a_uma: f64 = (0..VALORES.len()).map(|l| {
            match w.valor(0, l as u32, 30 + i as u32) { Value::Number(n) => n, outro => panic!("{outro:?}") }
        }).sum();
        assert_eq!(w.valor(0, i as u32, 8), Value::Number(uma_a_uma * VEZES as f64), "{c}");
    }
}

/// Coluna de fórmulas empacotadas (o cálculo paralelo) com critério por linha.
#[test]
fn coluna_de_formulas_no_paralelo_igual_ao_gabarito() {
    let d = dados(99, false);
    let f: Vec<String> = (1..=600).map(|l| match l % 4 {
        0 => format!("=SOMASE(C$1:C$2600;\">\"&C{l};D$1:D$2600)"),
        1 => format!("=CONT.SE(A$1:A$2600;\"<>\"&A{l})"),
        2 => format!("=CONT.SE(C$1:C$2600;\"*\"&{l}&\"*\")"),
        _ => format!("=SOMA(CONT.SE(A$1:A$2600;B{l}:B{}))", l + 3),
    }).collect();
    let (mut paralelo, mut gabarito) = (montar(&d, &f, false), montar(&d, &f, true));
    paralelo.calcular_em_paralelo();
    conferir(&mut paralelo, &mut gabarito, &f, "coluna");
}

/// O que a fórmula tem de dar, percorrendo as células na ordem (linha a linha).
fn percorrer(w: &Workbook, nome: &str, (r0, c0, r1, c1): (u32, u32, u32, u32)) -> Value {
    let mut ns: Vec<f64> = Vec::new();
    for r in r0..=r1 {
        for c in c0..=c1 {
            match w.valor(0, r, c) { Value::Number(n) => ns.push(n), e @ Value::Error(_) => return e, _ => {} }
        }
    }
    Value::Number(match nome {
        "SOMA" => ns.iter().sum(),
        "MÉDIA" => ns.iter().sum::<f64>() / ns.len() as f64,
        "MÁXIMO" => ns.iter().copied().fold(f64::NEG_INFINITY, f64::max),
        "MÍNIMO" => ns.iter().copied().fold(f64::INFINITY, f64::min),
        "CONT.NÚM" => ns.len() as f64,
        _ => ns.iter().filter(|n| **n > 500_000.0).count() as f64,
    })
}

/// SOMA, MÉDIA, MÁXIMO, MÍNIMO e CONT.NÚM de uma faixa só saem dos parciais da faixa lida, e as faixas do mesmo
/// canto dividem a leitura: o mesmo, bit a bit, que percorrer as células, também depois de editar.
#[test]
fn acumulados_e_totais_iguais_a_percorrer_a_faixa() {
    let mut s = Sorteio(31);
    let d: Vec<[String; 5]> = (0..LINHAS).map(|r| {
        let n = format!("{},{:02}", s.ate(1_000_000), s.ate(100));
        // C é fórmula: o adiantado para na célula por calcular.
        let c = if r > 0 { format!("=C{r}*0,5+A{}", r + 1) } else { "1".into() };
        let e = if r == 1500 { "=1/0".to_string() } else { s.de(VALORES).replace("=1/0", "").replace("=NÃO.DISP()", "") };
        [n, if r % 7 == 0 { "x".into() } else { r.to_string() }, c, "7".into(), e]
    }).collect();
    let casos: Vec<(&str, (u32, u32, u32, u32))> = (0..500u32).map(|i| {
        let ultima = [i, 126 + i, 2599 - i, 1400 + i, s.ate(2600) as u32][i as usize % 5];
        let nome = s.de(&["SOMA", "MÉDIA", "MÁXIMO", "MÍNIMO", "CONT.NÚM", "CONT.SE"]);
        let c1 = s.ate(5) as u32;
        let (r0, c0) = (if i % 4 == 0 { ultima.min(1000) } else { 0 }, if nome != "CONT.SE" && i % 3 == 0 { 0 } else { c1 });
        (nome, (r0, c0, ultima, c1))
    }).collect();
    let f: Vec<String> = casos.iter().map(|&(nome, (r0, c0, r1, c1))| {
        let col = |c: u32| char::from(b'A' + c as u8);
        format!("={nome}({}${}:{}{}{})", col(c0), r0 + 1, col(c1), r1 + 1, if nome == "CONT.SE" { ";\">500000\"" } else { "" })
    }).collect();
    let (mut serial, mut paralelo) = (montar(&d, &f, false), montar(&d, &f, false));
    for editada in [false, true] {
        if editada {
            for (r, c, v) in [(3u32, 0u32, "0,1"), (1500, 4, "2"), (700, 4, "=1/0"), (2600, 1, "9")] {
                for w in [&mut serial, &mut paralelo] { w.escrever_celula(0, r, c, v.into()); }
            }
        }
        paralelo.calcular_em_paralelo();
        for (i, (nome, faixa)) in casos.iter().enumerate() {
            let (a, b) = (serial.valor(0, i as u32, 8), paralelo.valor(0, i as u32, 8));
            let certo = percorrer(&serial, nome, *faixa);
            if matches!(certo, Value::Error(_)) && *nome == "CONT.SE" { continue; }
            // Faixa sem número: MÉDIA é #DIV/0!, MÁXIMO e MÍNIMO são 0.
            if matches!(certo, Value::Number(n) if !n.is_finite()) { continue; }
            assert_eq!(bits(&a), bits(&certo), "da aba, editada {editada}: {}", f[i]);
            assert_eq!(bits(&b), bits(&certo), "paralelo, editada {editada}: {}", f[i]);
        }
    }
}

/// A faixa somada mais curta que a do critério vale do canto dela, do tamanho do critério, em faixa curta ou longa.
#[test]
fn faixa_somada_curta_segue_o_tamanho_do_criterio() {
    let mut w = Workbook::new();
    for r in 0..3000u32 {
        w.escrever_celula(0, r, 0, "x".into());
        w.escrever_celula(0, r, 1, (r + 1).to_string());
    }
    for (criterio, soma) in [("A1:A100", "B1:B10"), ("A1:A500", "B1:B200"), ("A1:A3000", "B1:B200"), ("A1:A3000", "B1")] {
        let n: f64 = criterio[4..].parse().unwrap();
        for i in 0..5 {
            w.escrever_celula(0, i, 3, format!("=SOMASE({criterio};\"x\";{soma})"));
            w.escrever_celula(0, i, 4, format!("=MÉDIASE({criterio};\"x\";{soma})"));
        }
        for i in 0..5 {
            assert_eq!(w.valor(0, i, 3), Value::Number(n * (n + 1.0) / 2.0), "{criterio} {soma}");
            assert_eq!(w.valor(0, i, 4), Value::Number((n + 1.0) / 2.0), "{criterio} {soma}");
        }
    }
}

fn com_dados(aba_dos_dados: usize) -> Workbook {
    let mut w = Workbook::new();
    if aba_dos_dados == 1 { w.criar_aba("Dados"); }
    for r in 0..500u32 {
        w.escrever_celula(aba_dos_dados, r, 0, "x".into());
        w.escrever_celula(aba_dos_dados, r, 1, "1".into());
    }
    w
}

/// `SOMASE(A1:A500;"x";B1:B200)` soma até B500: mudar B300 tem de recalcular, avulsa, empacotada, em outra aba,
/// no serial e no paralelo, com função no lugar da faixa e depois de inserir ou excluir linha.
#[test]
fn editar_alem_da_faixa_somada_recalcula() {
    let n = |w: &Workbook, a: usize, r: u32, c: u32| match w.valor(a, r, c) { Value::Number(n) => n, v => panic!("{v:?}") };
    for paralelo in [false, true] {
        for formula in ["=SOMASE(A$1:A$500;\"x\";B$1:B$200)", "=SOMASE(A1:A500;\"x\";B1:B200)", "=SOMASE(A$1:A$500;\"x\";B$1)",
            "=SUMIF(A$1:A$500,\"x\",B$1:B$200)", "=500*MÉDIASE(A$1:A$500;\"x\";B$1:B$200)", "=SOMASE(A$1:A$500;\"x\";AJUSTARINTERVALO(B$1:B$200))",
            "=SOMASE(Dados!A$1:A$500;\"x\";Dados!B$1:B$200)", "=500*MÉDIASE(Dados!A$1:A$500;\"x\";Dados!B$1)",
            "=SOMASE(A$1:A$500;\"x\";Plan1!B$1:B$200)", "=SOMASE(A$1:B$500;\"x\";B$1:B$200)"] {
            let fora = formula.contains("Dados!") as usize;
            let mut w = com_dados(fora);
            let formula = formula.replace("Plan1", &w.nomes()[0]);
            // Uma avulsa e uma coluna preenchida (empacotada).
            for r in 0..40u32 {
                w.escrever_celula(0, r, 5, if r == 0 { formula.clone() } else { formula.replace("A1:A500", &format!("A{}:A{}", r + 1, r + 500)).replace("B1:B200", &format!("B{}:B{}", r + 1, r + 200)) });
            }
            if paralelo { w.calcular_em_paralelo(); }
            let antes: Vec<f64> = (0..40).map(|r| n(&w, 0, r, 5)).collect();
            assert_eq!(antes[0], 500.0, "{formula}");
            w.escrever_celula(fora, 299, 1, "11".into());
            if paralelo { w.calcular_em_paralelo(); }
            for r in 0..40 { assert_eq!(n(&w, 0, r, 5), antes[r as usize] + 10.0, "paralelo {paralelo} linha {r}: {formula}"); }
        }
    }
}

#[test]
fn inserir_e_excluir_linha_na_extensao_da_soma() {
    // Critério em D1:D500 da outra aba: inserir na aba da soma não muda o texto da fórmula, só o que a extensão pega.
    for (aba_da_formula, criterio, soma) in [(0usize, "Dados!D$1:D$500", "B$1:B$200"), (1, "D$1:D$500", "Plan1!B$1:B$200")] {
        for fixa in [true, false] {
            let mut w = com_dados(0);
            w.criar_aba("Dados");
            for r in 0..500 { w.escrever_celula(1, r, 3, "x".into()); }
            let f = format!("=SOMASE({criterio};\"x\";{soma})").replace("Plan1", &w.nomes()[0]);
            let f = if fixa { f } else { f.replace('$', "") };
            // Com `$`, também uma coluna preenchida (empacotada).
            let ultima = if fixa { 39 } else { 0 };
            for r in 0..=ultima { w.escrever_celula(aba_da_formula, r, 6, f.clone()); }
            let v = |w: &Workbook| {
                let valor = w.valor(aba_da_formula, 0, 6);
                for r in 0..=ultima { assert_eq!(w.valor(aba_da_formula, r, 6), valor, "linha {r}"); }
                valor
            };
            assert_eq!(v(&w), Value::Number(500.0));
            w.mover_estrutura(0, false, 299, 1, false);
            assert_eq!(v(&w), Value::Number(499.0), "linha vazia inserida em B300");
            w.escrever_celula(0, 299, 1, "5".into());
            assert_eq!(v(&w), Value::Number(504.0));
            w.mover_estrutura(0, false, 299, 2, true);
            assert_eq!(v(&w), Value::Number(499.0), "duas excluídas, sobra B500 vazia");
            w.escrever_celula(0, 499, 1, "7".into());
            assert_eq!(v(&w), Value::Number(506.0), "B500 continua na soma");
        }
    }
}

/// O total embaixo da faixa somada fica dentro da extensão, mas só se lê quando o critério casa na linha dele.
#[test]
fn total_dentro_da_extensao_so_e_circular_se_o_criterio_casar() {
    for ultima in [50u32, 200] {
        for paralelo in [false, true] {
            let mut w = Workbook::new();
            for r in 0..ultima {
                w.escrever_celula(0, r, 0, "x".into());
                w.escrever_celula(0, r, 1, "1".into());
            }
            w.escrever_celula(0, ultima, 1, format!("=SOMASE(A$1:A$500;\"x\";B$1:B${ultima})"));
            if paralelo { w.calcular_em_paralelo(); }
            assert_eq!(w.valor(0, ultima, 1), Value::Number(ultima as f64), "total na linha {}", ultima + 1);
            w.escrever_celula(0, 9, 1, "2".into());
            assert_eq!(w.valor(0, ultima, 1), Value::Number(ultima as f64 + 1.0));
            w.escrever_celula(0, ultima, 0, "x".into());
            assert!(matches!(w.valor(0, ultima, 1), Value::Error(_)), "{:?}", w.valor(0, ultima, 1));
        }
    }
}

/// A = "x", B = 1, C = 10, D = 100 em 500 linhas (e na aba Dados); E1 = 2 escolhe a coluna C.
fn com_colunas() -> Workbook {
    let mut w = Workbook::new();
    w.criar_aba("Dados");
    for aba in 0..2 {
        for r in 0..500u32 {
            for (c, v) in ["x", "1", "10", "100"].iter().enumerate() { w.escrever_celula(aba, r, c as u32, v.to_string()); }
        }
    }
    w.escrever_celula(0, 0, 4, "2".into());
    let plan = w.nomes()[0].clone();
    w.definir_nome("MinhaFaixa", feathersheet_core::celulas::refs::Rect { sheet: Some(plan.clone()), ..feathersheet_core::celulas::refs::Rect::new(0, 2, 199, 2) });
    w.definir_nome("Criterio", feathersheet_core::celulas::refs::Rect { sheet: Some(plan.clone()), ..feathersheet_core::celulas::refs::Rect::new(0, 0, 499, 0) });
    w.definir_nome_formula("Dinamica", &format!("=ÍNDICE('{plan}'!$B$1:$D$200;0;'{plan}'!$E$1)"), None);
    w
}

/// Função ou nome que devolve referência no lugar da faixa: lê a coluna escolhida (antes o SOMASE somava calado a do
/// critério), recalcula ao editar a coluna e o índice, e vale na coluna preenchida, no serial e no paralelo.
#[test]
fn funcao_que_devolve_faixa_nas_funcoes_de_criterio() {
    // (a referência; se segue o E1; a aba da coluna C)
    let faixas = [
        ("ÍNDICE(B$1:D$500;0;E$1)", true, 0), ("ÍNDICE($B$1:$D$500;0;$E$1)", true, 0), ("ÍNDICE(Dados!B$1:D$500;0;E$1)", true, 1),
        ("ESCOLHER(E$1;B$1:B$500;C$1:C$500;D$1:D$500)", true, 0), ("ESCOLHER(E$1;B$1:B$500;Dados!C$1:C$500;D$1:D$500)", true, 1),
        ("SE(E$1=2;C$1:C$500;D$1:D$500)", true, 0), ("SE(E$1=2;ÍNDICE(B$1:D$500;0;2);D$1:D$500)", true, 0),
        ("DESLOC(A$1;0;E$1;500;1)", true, 0), ("INDIRETO(ESCOLHER(E$1;\"B1:B500\";\"C1:C500\";\"D1:D500\"))", true, 0),
    ];
    // Só o SOMASE e o MÉDIASE estendem a faixa curta.
    let curtas = [
        ("ÍNDICE(B$1:D$200;0;E$1)", true, 0), ("ÍNDICE(B$1:D$500;1;E$1)", true, 0), ("ÍNDICE(Dados!B$1:D$200;0;E$1)", true, 1),
        ("ESCOLHER(E$1;B$1:B$200;Dados!C$1:C$200;D$1:D$200)", true, 1), ("SE(E$1=2;C$1;D$1)", true, 0),
        ("DESLOC(A$1;0;E$1)", true, 0), ("MinhaFaixa", false, 0), ("Dinamica", true, 0),
    ];
    // Com a coluna toda igual a v: soma 500·v, e cada função volta a esse número.
    let todas = ["SOMASE(A$1:A$500;\"x\";#)", "500*MÉDIASE(A$1:A$500;\"x\";#)", "SOMASES(#;A$1:A$500;\"x\")",
        "500*MÉDIASES(#;A$1:A$500;\"x\")", "SOMARPRODUTO(#)"];
    let so_estendem = ["SOMASE(A$1:A$500;\"x\";#)", "500*MÉDIASE(A$1:A$500;\"x\";#)", "SOMASE(Criterio;\"x\";#)"];
    let casos = todas.iter().flat_map(|f| faixas.iter().map(move |r| (f, r))).chain(so_estendem.iter().flat_map(|f| curtas.iter().map(move |r| (f, r))));
    let mut erros = Vec::new();
    for (funcao, (faixa, segue, aba)) in casos {
        let formula = format!("={}", funcao.replace('#', faixa));
        for paralelo in [false, true] {
            let mut w = com_colunas();
            for r in 0..40 { w.escrever_celula(0, r, 6, formula.clone()); }
            let mut confere = |w: &mut Workbook, quando: &str, certo: f64| {
                if paralelo { w.calcular_em_paralelo(); }
                for r in [0, 1, 39] {
                    let v = w.valor(0, r, 6);
                    if !matches!(v, Value::Number(n) if (n - certo).abs() < 1e-6) {
                        erros.push(format!("{formula} {quando}, paralelo {paralelo}, linha {r}: {v:?} e não {certo}"));
                        break;
                    }
                }
            };
            confere(&mut w, "ao escrever", 5000.0);
            w.escrever_celula(*aba, 299, 2, "1010".into());
            confere(&mut w, "ao editar C300", 6000.0);
            if *segue {
                w.escrever_celula(0, 0, 4, "3".into());
                confere(&mut w, "ao editar o índice", 50000.0);
            }
        }
    }
    assert!(erros.is_empty(), "{} erros:\n{}", erros.len(), erros.join("\n"));
}

#[test]
fn funcao_que_devolve_faixa_nas_outras_funcoes_e_erro_sem_faixa() {
    let n = |x: f64| Ok(x);
    let casos: Vec<(&str, Result<f64, &str>)> = vec![
        ("CONT.SE(ÍNDICE(B1:D500;0;E1);10)", n(500.0)), ("CONT.SES(ESCOLHER(E1;B1:B500;C1:C500);10;A1:A500;\"x\")", n(500.0)),
        ("SOMASE(ÍNDICE(A1:D500;0;1);\"x\";C1:C500)", n(5000.0)),
        ("MÁXIMOSES(ÍNDICE(B1:D500;0;E1);A1:A500;\"x\")", n(10.0)), ("MÍNIMOSES(SE(E1=2;C1:C500;D1:D500);A1:A500;\"x\")", n(10.0)),
        ("CONTAR.VAZIO(ÍNDICE(B1:D501;0;E1))", n(1.0)),
        ("PROCV(\"x\";SE(E1=2;A1:C500;A1:D500);3;FALSO)", n(10.0)), ("PROCV(\"x\";ESCOLHER(E1;A1:B500;A1:C500);3;FALSO)", n(10.0)),
        ("CORRESP(10;ÍNDICE(B1:D500;1;0);0)", n(2.0)), ("LINS(ÍNDICE(B1:D500;0;E1))", n(500.0)), ("COL(ÍNDICE(B1:D500;0;E1))", n(3.0)),
        ("SOMARPRODUTO(ÍNDICE(B1:D500;0;1);ÍNDICE(B1:D500;0;2))", n(5000.0)), ("SOMARPRODUTO(SE(B1:B500=1;C1:C500;0))", n(5000.0)),
        ("SOMASE(A1:A500;\"x\";5)", Err("#VALUE!")), ("MÉDIASE(A1:A500;\"x\";\"C\")", Err("#VALUE!")),
        ("SOMASE(A1:A500;\"x\";SE(E1=9;C1:C500))", Err("#VALUE!")), ("SOMASE(A1:A500;\"x\";SE(B1:B500=1;C1:C500;D1:D500))", Err("#VALUE!")),
        ("SOMASE(A1:A500;\"x\";ESCOLHER(9;B1:B500;C1:C500))", Err("#VALUE!")), ("SOMASE(A1:A500;\"x\";ÍNDICE(B1:D500;0;9))", Err("#REF!")),
        ("MÉDIASE(A1:A500;\"x\";NomeQueNaoExiste)", Err("#NAME?")),
        ("SOMASE(A1:A500;\"x\";)", n(0.0)),
    ];
    conferir_casos(casos);
    // Um nome de fórmula que depende dele mesmo não gira para sempre.
    let mut w = com_colunas();
    w.definir_nome_formula("Gira", "=Gira", None);
    w.escrever_celula(0, 0, 6, "=SOMASE(A1:A500;\"x\";Gira)".into());
    assert!(matches!(w.valor(0, 0, 6), Value::Error(_)));
}

/// Variável de LET que aponta para faixa, direta, por outra variável, por LET aninhado, por função, por nome e por
/// parâmetro de LAMBDA; e a conta segue a faixa (também a parte estendida, C201 em diante) ao editar.
#[test]
fn variavel_de_let_com_faixa_recalcula_no_serial_e_no_paralelo() {
    let formulas = [
        "LET(r;C$1:C$500;SOMASE(A$1:A$500;\"x\";r))", "LET(r;C$1:C$200;SOMASE(A$1:A$500;\"x\";r))", "LET(r;C$1;SOMASE(A$1:A$500;\"x\";r))",
        "LET(a;A$1:A$500;s;C$1:C$200;500*MÉDIASE(a;\"x\";s))", "LET(r;C$1:C$200;q;r;SOMASE(A$1:A$500;\"x\";q))",
        "LET(r;LET(s;C$1:C$200;s);SOMASE(A$1:A$500;\"x\";r))", "SOMASE(A$1:A$500;\"x\";LET(s;C$1:C$200;s))",
        "LET(r;C$1:C$200;LET(q;r;SOMASE(A$1:A$500;\"x\";q)))",
        // Nome sombreado: vale o de dentro, também sobre um nome definido.
        "LET(r;B$1:B$500;LET(r;C$1:C$200;SOMASE(A$1:A$500;\"x\";r)))", "LET(r;B$1:B$500;r;C$1:C$500;SOMASE(A$1:A$500;\"x\";r))",
        "LET(Criterio;C$1:C$200;SOMASE(A$1:A$500;\"x\";Criterio))",
        "LET(r;ÍNDICE(B$1:D$200;0;E$1);SOMASE(A$1:A$500;\"x\";r))", "LET(r;SE(E$1=2;C$1:C$200;D$1:D$200);SOMASE(A$1:A$500;\"x\";r))",
        "LET(r;DESLOC(A$1;0;E$1;500;1);SOMASES(r;A$1:A$500;\"x\"))", "LET(r;ESCOLHER(E$1;B$1:B$200;C$1:C$200);SOMASE(A$1:A$500;\"x\";r))",
        "LET(r;MinhaFaixa;SOMASE(Criterio;\"x\";r))", "LET(r;Dinamica;SOMASE(Criterio;\"x\";r))",
        "LET(r;C$1:C$500;SOMASES(r;A$1:A$500;\"x\"))", "LET(r;C$1:C$500;500*MÉDIASES(r;A$1:A$500;\"x\"))", "LET(r;C$1:C$500;SOMARPRODUTO(r))",
        "LET(r;C$1:C$500;SOMA(r))", "LET(r;C$1:C$500;SUBTOTAL(9;r))",
        "LET(f;LAMBDA(r;SOMASE(A$1:A$500;\"x\";r));f(C$1:C$200))", "LET(f;LAMBDA(r;SOMASE(A$1:A$500;\"x\";r));q;C$1:C$200;f(q))",
    ];
    let mut erros = Vec::new();
    for formula in formulas {
        for aba in [0usize, 1] {
            // Na outra aba a faixa somada é a da aba Dados (o nome definido e o DESLOC são da primeira).
            if aba == 1 && !formula.contains("C$1") { continue; }
            let formula = if aba == 1 { formula.replace("C$1", "Dados!C$1").replace("B$1", "Dados!B$1").replace("D$1", "Dados!D$1") } else { formula.to_string() };
            for paralelo in [false, true] {
                let mut w = com_colunas();
                for r in 0..10 { w.escrever_celula(0, r, 6, format!("={formula}")); }
                let mut confere = |w: &mut Workbook, quando: &str, certo: f64| {
                    if paralelo { w.calcular_em_paralelo(); }
                    for r in [0, 1, 9] {
                        let v = w.valor(0, r, 6);
                        if !matches!(v, Value::Number(n) if (n - certo).abs() < 1e-6) {
                            erros.push(format!("={formula} {quando}, paralelo {paralelo}, linha {r}: {v:?} e não {certo}"));
                            break;
                        }
                    }
                };
                confere(&mut w, "ao escrever", 5000.0);
                w.escrever_celula(aba, 299, 2, "1010".into());
                confere(&mut w, "ao editar C300", 6000.0);
                w.escrever_celula(aba, 299, 2, "=H1".into());
                confere(&mut w, "com fórmula em C300", 4990.0);
                w.escrever_celula(aba, 0, 7, "20".into());
                confere(&mut w, "ao editar o H1 que C300 lê", 5010.0);
                w.mover_estrutura(aba, false, 100, 1, true);
                // Excluída uma linha, a faixa fixa encurta com ela; a curta segue o tamanho do critério.
                if aba == 0 && !formula.contains("DESLOC") && !formula.contains("500*") { confere(&mut w, "ao excluir a linha 101", 5000.0); }
            }
        }
    }
    assert!(erros.is_empty(), "{} erros:\n{}", erros.len(), erros.join("\n"));
}

#[test]
fn variavel_de_let_com_faixa_nas_outras_funcoes() {
    let casos: Vec<(&str, Result<f64, &str>)> = vec![
        ("LET(r;C1:C500;CONT.SE(r;10))", Ok(500.0)), ("LET(r;C1:C500;a;A1:A500;CONT.SES(r;10;a;\"x\"))", Ok(500.0)),
        ("LET(r;C1:C500;MÁXIMOSES(r;A1:A500;\"x\"))", Ok(10.0)), ("LET(r;C1:C500;MÍNIMOSES(r;A1:A500;\"x\"))", Ok(10.0)),
        ("LET(t;A1:C500;PROCV(\"x\";t;3;FALSO))", Ok(10.0)), ("LET(l;B1:D1;CORRESP(10;l;0))", Ok(2.0)), ("LET(r;C5:D9;LINS(r))", Ok(5.0)),
        ("LET(r;C5:D9;COLS(r))", Ok(2.0)), ("LET(r;C5:D5;LIN(r))", Ok(5.0)), ("LET(r;C5;COL(r))", Ok(3.0)), ("LET(r;C1:C501;CONTAR.VAZIO(r))", Ok(1.0)),
        ("LET(r;C1:C500;ÍNDICE(r;3))", Ok(10.0)), ("LET(r;C1:C500;SOMA(DESLOC(r;0;1)))", Ok(50000.0)),
        ("LET(r;C1:C500;SOMA(r*2)+MÁXIMO(r))", Ok(10010.0)),
        // Valor não vira faixa, mesmo com o nome de uma, nem a variável vaza para fora do LET ou para dentro do nome.
        ("LET(r;C1:C500*1;SOMASE(A1:A500;\"x\";r))", Err("#VALUE!")), ("LET(MinhaFaixa;5;SOMASE(A1:A500;\"x\";MinhaFaixa))", Err("#VALUE!")),
        ("LET(r;C1:C500;LET(r;5;SOMASE(A1:A500;\"x\";r)))", Err("#VALUE!")), ("LET(r;C1:C500;1)+SOMASE(A1:A500;\"x\";r)", Err("#NAME?")),
        ("LET(x;SE(E1=9;C1:C500);x*1)", Ok(0.0)), ("LET(x;SE(E1=2;;5);x+1)", Ok(1.0)), ("LET(x;SE(E1=2;-Z1);1/(1+x))", Ok(1.0)),
        ("LET(r;C1:C500;SOMA(SE(r>5;1;0)))", Ok(500.0)), ("LET(m;SE(C1:C500>5;1;0);SOMA(m))", Ok(500.0)),
    ];
    conferir_casos(casos);
}

/// A documentação do Excel pede as mesmas linhas e colunas em SOMASES, CONT.SES, MÉDIASES, MÁXIMOSES e MÍNIMOSES.
#[test]
fn faixas_de_tamanhos_diferentes_nas_de_varios_criterios_dao_valor() {
    let ruim = Err("#VALUE!");
    conferir_casos(vec![
        ("SOMASES(C1:C500;A1:A200;\"x\")", ruim), ("SOMASES(C1:C200;A1:A500;\"x\")", ruim), ("SOMASES(C1:C9;A1:A9;\"x\";B1:B8;1)", ruim),
        ("SOMASES(C1:C3;A1:C1;\"x\")", ruim), ("SOMASES(C1:D9;A1:A9;\"x\")", ruim), ("SOMASES(C:C;A1:A500;\"x\")", ruim),
        ("CONT.SES(A1:A9;\"x\";B1:B10;1)", ruim), ("MÉDIASES(C1:C9;A1:A10;\"x\")", ruim), ("MÁXIMOSES(C1:C9;A1:A10;\"x\")", ruim),
        ("MÍNIMOSES(C1:C9;A1:A10;\"x\")", ruim), ("LET(r;C1:C9;SOMASES(r;A1:A10;\"x\"))", ruim),
        // Do mesmo tamanho, mas em outras linhas, vale.
        ("SOMASES(C1:C9;A11:A19;\"x\")", Ok(90.0)), ("CONT.SES(A1:A9;\"x\";B2:B10;1)", Ok(9.0)), ("SOMASES(C1:D9;A1:B9;\"x\")", Ok(90.0)),
        // A coluna inteira do Excel e a daqui; e a do .xlsx escrita por extenso.
        ("SOMASES(C:C;A1:A1048576;\"x\")", Ok(5000.0)), ("SOMASES(C2:C1048576;A2:A1048576;\"x\")", Ok(4990.0)), ("CONT.SES(A1:A1048576;\"x\";B:B;1)", Ok(500.0)),
        // O SOMASE e o MÉDIASE seguem com o tamanho do critério.
        ("SOMASE(A1:A500;\"x\";C1:C9)", Ok(5000.0)), ("MÉDIASE(A1:A500;\"x\";C1:C9)", Ok(10.0)),
    ]);
    let mut w = com_colunas();
    w.escrever_celula(0, 0, 6, "=SOMASES(C1:C9;Dados!A1:A10;\"x\")".into());
    let Value::Error(e) = w.valor(0, 0, 6) else { panic!() };
    assert_eq!(e.detail.as_deref(), Some("As faixas C1:C9 e Dados!A1:A10 precisam ter o mesmo número de linhas e de colunas"));
}

fn conferir_casos(casos: Vec<(&str, Result<f64, &str>)>) {
    let mut erros = Vec::new();
    for (formula, certo) in casos {
        let mut w = com_colunas();
        w.escrever_celula(0, 0, 6, format!("={formula}"));
        let v = w.valor(0, 0, 6);
        let ok = match (&v, certo) { (Value::Number(x), Ok(c)) => *x == c, (Value::Error(e), Err(c)) => e.code.as_str() == c, _ => false };
        if !ok { erros.push(format!("={formula}: {v:?} e não {certo:?}")); }
    }
    assert!(erros.is_empty(), "{} erros:\n{}", erros.len(), erros.join("\n"));
}
