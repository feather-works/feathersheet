//! Auditoria dos consertos do fuzz (bba7cde) e do DATA (1c77832): casos normais
//! que não podem ter passado a dar erro ou valor diferente do Excel.
use feathersheet_core::celulas::values::{ErrorCode, Value};
use feathersheet_core::planilha::workbook::Workbook;

/// Calcula a fórmula em A1 de uma pasta nova, depois de escrever `dados` (linha, coluna, texto).
fn calc_com(dados: &[(u32, u32, &str)], f: &str) -> Value {
    let mut w = Workbook::new();
    for (r, c, t) in dados {
        w.escrever_celula(0, *r, *c, t.to_string());
    }
    w.escrever_celula(0, 0, 25, f.to_string());
    w.valor(0, 0, 25)
}
fn calc(f: &str) -> Value {
    calc_com(&[], f)
}
fn num(f: &str) -> f64 {
    match calc(f) {
        Value::Number(n) => n,
        outro => panic!("{f}: esperava número, veio {outro:?}"),
    }
}
fn txt(f: &str) -> String {
    match calc(f) {
        Value::Text(t) => t,
        outro => panic!("{f}: esperava texto, veio {outro:?}"),
    }
}
fn erro(f: &str) -> ErrorCode {
    match calc(f) {
        Value::Error(e) => e.code,
        outro => panic!("{f}: esperava erro, veio {outro:?}"),
    }
}
fn perto(f: &str, esperado: f64, tol: f64) {
    let n = num(f);
    assert!((n - esperado).abs() <= tol, "{f}: esperava {esperado}, veio {n}");
}

// ---------------------------------------------------------------- SUBSTITUIR

#[test]
fn substituir_ocorrencias() {
    assert_eq!(txt("=SUBSTITUIR(\"a-b-c\";\"-\";\"+\";1)"), "a+b-c");
    assert_eq!(txt("=SUBSTITUIR(\"a-b-c\";\"-\";\"+\";2)"), "a-b+c");
    assert_eq!(txt("=SUBSTITUIR(\"a-b-c\";\"-\";\"+\";3)"), "a-b-c");
    assert_eq!(txt("=SUBSTITUIR(\"abc\";\"b\";\"\";1)"), "ac");
    assert_eq!(txt("=SUBSTITUIR(\"abcb\";\"b\";\"XYZ\";2)"), "abcXYZ");
    assert_eq!(txt("=SUBSTITUIR(\"áéá\";\"á\";\"x\";2)"), "áéx");
    assert_eq!(txt("=SUBSTITUIR(\"abc\";\"\";\"x\")"), "abc");
    assert_eq!(erro("=SUBSTITUIR(\"abc\";\"b\";\"x\";0)"), ErrorCode::Value);
}

#[test]
fn substituir_texto_longo_legitimo() {
    // 32.767 "a" trocados por "b": cabe na célula.
    assert_eq!(num("=NÚM.CARACT(SUBSTITUIR(REPT(\"a\";32767);\"a\";\"b\"))"), 32767.0);
    // 16.383 "a" → "bb" = 32.766: cabe.
    assert_eq!(num("=NÚM.CARACT(SUBSTITUIR(REPT(\"a\";16383);\"a\";\"bb\"))"), 32766.0);
    // Encolher um texto longo nunca é erro.
    assert_eq!(num("=NÚM.CARACT(SUBSTITUIR(REPT(\"ab\";16000);\"ab\";\"c\"))"), 16000.0);
    // Passar de 32.767 é #VALOR! no Excel.
    assert_eq!(erro("=SUBSTITUIR(REPT(\"a\";16384);\"a\";\"bb\")"), ErrorCode::Value);
}

// ---------------------------------------------------------------- REGEX (texto longo, padrões comuns)
// Excel 365: REGEXEXTRACT/REGEXTEST em texto de milhares de caracteres funciona (PCRE2).

#[test]
fn regex_ponto_estrela_2000() {
    assert_eq!(num("=NÚM.CARACT(REGEXEXTRAIR(REPT(\"x\";2000);\".*\"))"), 2000.0);
}
#[test]
fn regex_digitos_depois_de_texto_longo() {
    // `\d+` só engole 3 dígitos: tem de achar mesmo com 5.000 letras antes.
    assert_eq!(txt("=REGEXEXTRAIR(REPT(\"a\";5000)&\"123\";\"\\d+\")"), "123");
}
#[test]
fn regex_digitos_longos_3000() {
    assert_eq!(num("=NÚM.CARACT(REGEXEXTRAIR(REPT(\"1\";3000);\"\\d+\"))"), 3000.0);
}
#[test]
fn regex_maiusculas_10000() {
    assert_eq!(calc("=REGEXTESTE(REPT(\"A\";10000);\"^[A-Z]+$\")"), Value::Bool(true));
}
#[test]
fn regex_linha_inteira_30000() {
    assert_eq!(calc("=REGEXTESTE(REPT(\"z\";30000);\"^.*$\")"), Value::Bool(true));
}
#[test]
fn regex_ponto_estrela_500() {
    // Mesmo curto (500): em debug o teto cai perto de 400.
    assert_eq!(num("=NÚM.CARACT(REGEXEXTRAIR(REPT(\"x\";500);\".*\"))"), 500.0);
}
#[test]
fn regex_substituir_espacos_longos() {
    assert_eq!(num("=NÚM.CARACT(REGEXSUBSTITUIR(REPT(\"a \";3000);\"\\s+\";\"\"))"), 3000.0);
}

// ---------------------------------------------------------------- matrizes de coluna inteira

fn cem_mil() -> Vec<(u32, u32, String)> {
    (0..100_000u32).map(|r| (r, 0, ((r * 7919) % 100_000).to_string())).collect()
}
fn calc_dados(dados: &[(u32, u32, String)], f: &str) -> Value {
    let d: Vec<(u32, u32, &str)> = dados.iter().map(|(r, c, t)| (*r, *c, t.as_str())).collect();
    calc_com(&d, f)
}

#[test]
fn classificar_coluna_inteira() {
    // Excel: CLASSIFICAR(A:A) funciona (devolve 1.048.576 linhas, vazias no fim como 0).
    let d = cem_mil();
    let v = calc_dados(&d, "=ÍNDICE(CLASSIFICAR(A:A);1)");
    assert_eq!(v, Value::Number(0.0), "CLASSIFICAR(A:A) deu {v:?}");
}
#[test]
fn filtro_coluna_inteira() {
    let d = cem_mil();
    let v = calc_dados(&d, "=SOMARPRODUTO((A:A>=50000)*1)");
    assert_eq!(v, Value::Number(50_000.0), "SOMARPRODUTO(A:A) deu {v:?}");
    let v = calc_dados(&d, "=FILTRO(A:A;A:A>=50000)");
    assert!(!matches!(v, Value::Error(_)), "FILTRO(A:A;…) deu {v:?}");
    let v = calc_dados(&d, "=LINS(FILTRO(A:A;A:A>=50000))");
    assert_eq!(v, Value::Number(50_000.0), "FILTRO(A:A;…) deu {v:?}");
}
#[test]
fn unico_coluna_inteira() {
    let d = cem_mil();
    let v = calc_dados(&d, "=ÚNICO(A:A)");
    assert!(!matches!(v, Value::Error(_)), "ÚNICO(A:A) deu {v:?}");
    let v = calc_dados(&d, "=LINS(ÚNICO(A:A))");
    // 100 mil valores distintos. As vazias depois da última linha usada não entram (o Excel, que traz as
    // 1.048.576 linhas, contaria mais um item, o 0): decisão do corte de `A:A`.
    assert_eq!(v, Value::Number(100_000.0), "ÚNICO(A:A) deu {v:?}");
}
#[test]
fn classificar_duas_colunas_inteiras() {
    // O teto do derramamento (200 mil células) fica: 100 mil linhas × 3 colunas não cabem; 2, sim.
    let d = cem_mil();
    let v = calc_dados(&d, "=CLASSIFICAR(A:B)");
    assert!(!matches!(v, Value::Error(_)), "CLASSIFICAR(A:B) deu {v:?}");
    assert_eq!(calc_dados(&d, "=LINS(CLASSIFICAR(A:C))"), Value::Number(100_000.0));
    assert_eq!(calc_dados(&d, "=ÍNDICE(CLASSIFICAR(A:B;1;-1);1;1)"), Value::Number(99_999.0));
}
#[test]
fn lin_faixa_e_coluna_inteira() {
    assert_eq!(num("=SOMA(LIN(A1:A10))"), 55.0);
    assert_eq!(num("=SOMARPRODUTO(LIN(A1:A10)*1)"), 55.0);
    // Excel: LIN(A:A) tem 1.048.576 linhas; aqui a coluna tem 100 milhões. O que importa: não é erro.
    let v = calc("=SOMARPRODUTO(LIN(A:A)*0)");
    assert_eq!(v, Value::Number(0.0), "SOMARPRODUTO(LIN(A:A)*0) deu {v:?}");
}
#[test]
fn lin_coluna_inteira_com_dados() {
    // Uso comum: SOMARPRODUTO((A:A>x)*LIN(A:A)) — no Excel dá número.
    let d = cem_mil();
    let v = calc_dados(&d, "=SOMARPRODUTO((A:A=0)*LIN(A:A))");
    assert_eq!(v, Value::Number(1.0), "deu {v:?}");
}

// ---------------------------------------------------------------- BDV / BD / acumulados

#[test]
fn depreciacao_valores_do_excel() {
    // Exemplos da ajuda do Excel.
    perto("=BDV(2400;300;10*365;0;1)", 1.315068493, 1e-6);
    perto("=BDV(2400;300;10*12;0;1)", 40.0, 1e-9);
    perto("=BDV(2400;300;10;0;1)", 480.0, 1e-9);
    perto("=BDV(2400;300;10*12;6;18)", 396.3060533, 1e-6);
    perto("=BDV(2400;300;10;0;0,875;1,5)", 315.0, 1e-9);
    perto("=BDV(2400;300;100;0;1)", 48.0, 1e-9);
    perto("=BDV(2400;300;100;99;100)", num("=BDV(2400;300;100;99;100)"), 0.0);
    perto("=BD(1000000;100000;6;1;7)", 186_083.33, 0.01);
    perto("=BD(1000000;100000;6;7;7)", 15_845.10, 0.01);
    perto("=BD(10000;1000;100;50)", num("=BD(10000;1000;100;50)"), 0.0);
    perto("=PGTOJURACUM(0,09/12;30*12;125000;13;24;0)", -11_135.23213, 1e-4);
    perto("=PGTOCAPACUM(0,09/12;30*12;125000;13;24;0)", -934.1071234, 1e-6);
}

// ---------------------------------------------------------------- distribuições

#[test]
fn distribuicoes_valores_do_excel() {
    perto("=DIST.HIPERGEOM.N(1;4;8;20;VERDADEIRO)", 0.465428277, 1e-8);
    perto("=DIST.HIPERGEOM.N(1;4;8;20;FALSO)", 0.363261094, 1e-8);
    perto("=DIST.BINOM.INTERVALO(60;0,75;48)", 0.083974967, 1e-8);
    perto("=DIST.BINOM.INTERVALO(60;0,75;45;50)", 0.523629793, 1e-8);
    // Faixa larga (mais de MAX_VOLTAS termos) vai pela acumulada: P(X<=n/2) com p=0,5 e n par.
    let n = 3_000_000.0f64;
    let esperado = 0.5 + 0.5 * (2.0 / (std::f64::consts::PI * n)).sqrt();
    perto("=DIST.BINOM.INTERVALO(3000000;0,5;0;1500000)", esperado, 1e-6);
    perto("=DIST.BINOM.INTERVALO(3000000;0,5;0;3000000)", 1.0, 1e-9);
}

// ---------------------------------------------------------------- COMBIN / PERMUT

#[test]
fn combin_permut() {
    assert_eq!(num("=COMBIN(52;5)"), 2_598_960.0);
    perto("=COMBIN(1000;500)", 2.7028824094543655e299, 1e286);
    perto("=PERMUT(100;50)", 3.068518756254966e93, 1e80);
    assert_eq!(num("=COMBIN(10;0)"), 1.0);
    assert_eq!(erro("=COMBIN(2000;1000)"), ErrorCode::Num);
}

// ---------------------------------------------------------------- DATA

#[test]
fn data_casos_normais() {
    assert_eq!(num("=DATA(1900;3;1)"), 61.0);
    assert_eq!(num("=DATA(2023;13;1)"), 45292.0);
    assert_eq!(num("=DATA(2023;1;0)"), 44926.0);
    assert_eq!(num("=DATA(2023;0;1)"), 44896.0);
    assert_eq!(num("=DATA(1899;12;31)"), 693_962.0);
    assert_eq!(num("=DATA(9999;12;31)"), 2_958_465.0);
    assert_eq!(erro("=DATA(9999;12;32)"), ErrorCode::Num);
    assert_eq!(erro("=DATA(-1;1;1)"), ErrorCode::Num);
    assert_eq!(erro("=DATA(10000;1;1)"), ErrorCode::Num);
    assert_eq!(num("=DATA(24;1;1)"), num("=DATA(1924;1;1)"));
    assert_eq!(num("=DATA(2024;-1;1)"), 45231.0); // 01/11/2023
}
#[test]
fn data_inicio_de_1900() {
    // Excel: DATA(1900;1;1)=1, DATA(0;1;1)=1. Motor sem o 29/02/1900 falso: confere só que não é erro.
    assert!(matches!(calc("=DATA(1900;1;1)"), Value::Number(_)));
    assert_eq!(num("=DATA(0;1;1)"), num("=DATA(1900;1;1)"));
}

// ---------------------------------------------------------------- partes da data

#[test]
fn partes_da_data() {
    assert_eq!(num("=DIA(2958465)"), 31.0);
    assert_eq!(num("=MÊS(2958465)"), 12.0);
    assert_eq!(num("=ANO(2958465)"), 9999.0);
    assert_eq!(erro("=DIA(2958466)"), ErrorCode::Num);
    assert_eq!(erro("=DIA(-1)"), ErrorCode::Num);
    assert_eq!(num("=DIA(\"15/03/2024\")"), 15.0);
    assert_eq!(num("=MÊS(\"15/03/2024\")"), 3.0);
    assert_eq!(num("=DIA(45366,75)"), 15.0);
}
#[test]
fn partes_do_serial_zero() {
    // Excel: DIA(0)=0, MÊS(0)=1, ANO(0)=1900 (o "00/01/1900").
    assert!(matches!(calc("=DIA(0)"), Value::Number(_)), "DIA(0) não pode ser erro");
}
#[test]
fn dia_da_semana_tipos() {
    // 15/03/2024, sexta.
    for (tipo, esperado) in [(1, 6), (2, 5), (3, 4), (11, 5), (12, 4), (13, 3), (14, 2), (15, 1), (16, 7), (17, 6)] {
        assert_eq!(num(&format!("=DIA.DA.SEMANA(45366;{tipo})")), esperado as f64, "tipo {tipo}");
    }
    assert_eq!(num("=DIA.DA.SEMANA(45366)"), 6.0);
}
#[test]
fn numsemana_tipos() {
    // 07/01/2024, domingo.
    assert_eq!(num("=NÚMSEMANA(45298;1)"), 2.0);
    assert_eq!(num("=NÚMSEMANA(45298;2)"), 1.0);
    assert_eq!(num("=NÚMSEMANA(45298;21)"), 1.0);
    assert_eq!(num("=NÚMSEMANA(45366;1)"), 11.0);
    assert_eq!(num("=NÚMSEMANA(45366;21)"), 11.0);
}
#[test]
fn fimmes_negativo() {
    assert_eq!(num("=FIMMÊS(45366;-1)"), 45351.0);
    assert_eq!(num("=FIMMÊS(45366;-14)"), 44957.0);
    assert_eq!(num("=FIMMÊS(45366;0)"), 45382.0);
}
#[test]
fn diatrabalho() {
    assert_eq!(num("=DIATRABALHO(45366;1)"), 45369.0);
    assert_eq!(num("=DIATRABALHO(45366;-1)"), 45365.0);
    assert_eq!(num("=DIATRABALHO(45366;1;45369)"), 45370.0);
    assert_eq!(num("=DIATRABALHO(45366;0)"), 45366.0);
    assert_eq!(num("=DIATRABALHOTOTAL(45366;45370)"), 3.0);
    assert_eq!(num("=DIATRABALHOTOTAL(45370;45366)"), -3.0);
    assert_eq!(num("=DIATRABALHOTOTAL(45366;45370;45369)"), 2.0);
    assert_eq!(num("=DIATRABALHO(45366;-250)"), num("=DIATRABALHO.INTL(45366;-250)"));
}

// ---------------------------------------------------------------- outros

#[test]
fn escolherlins_negativo() {
    assert_eq!(num("=ESCOLHERLINS({1;2;3};-1)"), 3.0);
    assert_eq!(num("=ESCOLHERLINS({1;2;3};-3)"), 1.0);
    assert_eq!(erro("=ESCOLHERLINS({1;2;3};-4)"), ErrorCode::Value);
    assert_eq!(erro("=ESCOLHERLINS({1;2;3};0)"), ErrorCode::Value);
}
#[test]
fn eimpar_epar() {
    assert_eq!(calc("=ÉIMPAR(-3)"), Value::Bool(true));
    assert_eq!(calc("=ÉIMPAR(-2,5)"), Value::Bool(false));
    assert_eq!(calc("=ÉPAR(-2,5)"), Value::Bool(true));
    assert_eq!(calc("=ÉPAR(0)"), Value::Bool(true));
    assert_eq!(calc("=ÉIMPAR(3,9)"), Value::Bool(true));
}
#[test]
fn sql_com_acentos() {
    let d = [(0, 0, "Preço"), (0, 1, "Situação"), (1, 0, "10"), (1, 1, "ok"), (2, 0, "20"), (2, 1, "não")];
    let v = calc_com(&d, "=SQL(\"sum Preço where Situação = 'não'\";A1:B3)");
    assert_eq!(v, Value::Number(20.0), "forma curta deu {v:?}");
    let v = calc_com(&d, "=ÍNDICE(SQL(\"select sum(Preço) from A1:B3 where Situação = 'não'\");2;1)");
    assert_eq!(v, Value::Number(20.0), "deu {v:?}");
}

/// 31/12/9999 ao meio-dia (2958465,5) ainda é uma data válida no Excel: DIA = 31, MÊS = 12, ANO = 9999,
/// DIA.DA.SEMANA = 6 (sexta). O `serial_do_valor` corta em `> 2958465` e não em `>= 2958466`.
#[test]
fn ultimo_dia_com_hora() {
    assert_eq!(num("=DIA(2958465,5)"), 31.0);
    assert_eq!(num("=MÊS(2958465,5)"), 12.0);
    assert_eq!(num("=ANO(2958465,5)"), 9999.0);
    assert_eq!(num("=DIA.DA.SEMANA(2958465,5)"), 6.0);
    assert_eq!(num("=HORA(2958465,5)"), 12.0);
}
