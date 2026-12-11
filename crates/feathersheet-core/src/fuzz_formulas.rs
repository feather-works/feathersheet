//! ROB: nenhuma fórmula digitada ou vinda de arquivo derruba o motor. Um "fuzz" determinístico, sem
//! dependência nova: um xorshift de semente fixa monta milhares de fórmulas estranhas com pedaços reais
//! (nomes da tabela de funções em português e inglês, referências de todo tipo, números extremos, texto
//! com aspas e unicode, parênteses desbalanceados, LET/LAMBDA aninhados, matrizes) e cada uma é escrita
//! numa pasta pequena e calculada. Confere: sem panic (`catch_unwind`), sem laço sem fim (o vigia na
//! thread do teste), sem estouro de pilha (a avaliação roda numa thread de 2 MiB, a pilha padrão de
//! thread do Rust) e sem pedido de gigabytes (o [`Teto`] da thread aborta com o tamanho do pedido).
//!
//! Achou um problema: `FUZZ_VERBOSO=1 cargo test --lib fuzz_ -- --nocapture` mostra cada fórmula antes
//! de calcular, e a última antes do aborto é a culpada.
//! O grande (400 mil, `FUZZ_SEMENTE=n` muda a sequência) fica `#[ignore]`: `cargo test --release --lib fuzz_grande -- --ignored`.

use crate::celulas::values::{ErrorCode, Value};
use crate::planilha::workbook::Workbook;
use crate::teste_memoria::Teto;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::mpsc;
use std::time::{Duration, Instant};

/// xorshift64*: suficiente para embaralhar pedaços, e a semente fixa repete a mesma sequência.
struct Sorteio(u64);

impl Sorteio {
    fn proximo(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }
    fn ate(&mut self, n: usize) -> usize {
        (self.proximo() % n as u64) as usize
    }
    fn chance(&mut self, em: usize) -> bool {
        self.ate(em) == 0
    }
    fn um<'a>(&mut self, lista: &[&'a str]) -> &'a str {
        lista[self.ate(lista.len())]
    }
}

const REFERENCIAS: &[&str] = &[
    "A1", "$A$1", "B2", "A1:B2", "$A$1:$C$5", "Dados!A1", "Dados!A1:B2", "'Aba com espaço'!A1",
    "'Aba com espaço'!A1:C3", "Vendas[Preço]", "Vendas[@Preço]", "[@Preço]", "Vendas[#Tudo]",
    "Vendas[[#Cabeçalhos];[Produto]]", "A:A", "1:1", "A:C", "2:3", "XFD1048576", "XFE1", "A1048577",
    "A0", "Nada!A1", "'Aba inexistente'!B2", "A1#", "@A1:A3", "C1:A3", "Taxa", "FAT", "LACO", "NAOEXISTE",
    "A1:XFD1048576", "Dados!A:A", "#REF!", "Dados!#REF!", "R1C1", "$XFD$1048576",
];

const LITERAIS: &[&str] = &[
    "0", "-0", "1", "-1", "1E308", "1E309", "-1E308", "1E-308", "4,9E-324", "9999999999999999999999",
    "123456789012345678901234567890", "0,5", "0.5", "1e3", "2^1024", "1/0", "\"\"", "\"texto\"",
    "\"aspas \"\" dentro\"", "\"ção 日本語 🦀\"", "\"🦀🦀🦀🦀\"", "\"=SOMA(1)\"", "VERDADEIRO", "FALSO", "TRUE",
    "FALSE", "#REF!", "#N/D", "#N/A", "#DIV/0!", "#VALOR!", "#NOME?", "#NUM!", "#NULO!", "#SPILL!",
    "#DESPEJAR!", "#CALC!", "{1;2\\3}", "{1;2;3}", "{1\\2\\3}", "{1,2;3,4}", "{\"a\";1\\VERDADEIRO;#N/D}",
    "{}", "{1;}", "{;}", "1e9", "-1e9", "2147483648", "4294967296", "1048577", "16385", "-2147483649",
    "\"1E400\"", "\"-0\"", "1e18", "-1e18", "-1E308", "-1e300", "32767", "32768", "1e15", "\"31/12/9999\"", "\"\\\"",
];

const OPERADORES: &[&str] = &["+", "-", "*", "/", "^", "&", "=", "<>", "<", ">", "<=", ">=", ":", " ", "%"];

const LIXO: &[&str] = &[
    "(", ")", "((", "))", ";", ",", ";;", ",,", "+-+-", "--", "**", "^^", "&&", "==", "<<>>", "\"", "'", "!",
    "[", "]", "{", "}", "[[", "]]", "#", "@", "$", "$$", ":", "::", "\\", "\u{0}", "\u{feff}", "\t", "\n",
    "SE(", "LET(", "LAMBDA(", "=", "A1:", ":A1", "Dados!", "'", "''!A1", "1:", "E+", "1E", ".", "..",
];

/// As formas que o avaliador atende pelo nome, para entrarem mais vezes no sorteio.
const ESPECIAIS: &[&str] = &[
    "LET", "LAMBDA", "MAP", "REDUCE", "SCAN", "MAKEARRAY", "BYROW", "BYCOL", "DEIXAR", "MAPEAR", "REDUZIR",
    "SE", "SEERRO", "ESCOLHER", "INDIRETO", "DESLOC", "SEQUÊNCIA", "MATRIZALEATÓRIA", "REPT", "FILTRO",
    "CLASSIFICAR", "ÚNICO", "EMPILHARV", "EMPILHARH", "QUEBRARLINS", "PARACOL", "PROCX", "ÍNDICE",
];

/// Pasta pequena com o que as referências acima pedem: duas abas, uma tabela e nomes (com LAMBDA
/// recursiva, a sem fim inclusive).
fn pasta() -> Workbook {
    let mut w = Workbook::new();
    w.renomear_aba(0, "Dados");
    let espaco = w.criar_aba("Aba com espaço");
    for (r, (a, b, c)) in [("Produto", "Preço", "Qtd"), ("Prego", "2", "10"), ("Martelo", "40", "-3"), ("Serrote", "25,5", "texto")]
        .iter()
        .enumerate()
    {
        w.escrever_celula(0, r as u32, 0, (*a).into());
        w.escrever_celula(0, r as u32, 1, (*b).into());
        w.escrever_celula(0, r as u32, 2, (*c).into());
        w.escrever_celula(espaco, r as u32, 0, (*b).into());
    }
    w.aba_mut(0).unwrap().sheet.tb = Some(
        r#"[{"id":"t1","nome":"Vendas","area":{"r0":0,"c0":0,"r1":3,"c1":2},"temCabecalho":true,"filtros":[]}]"#.into(),
    );
    w.escrever_celula(0, 5, 0, "=1/0".into());
    w.escrever_celula(0, 6, 0, "=SEQUÊNCIA(3)".into());
    w.definir_nome_formula("Taxa", "=0,1", None);
    w.definir_nome_formula("FAT", "=LAMBDA(n;SE(n<=1;1;n*FAT(n-1)))", None);
    w.definir_nome_formula("LACO", "=LAMBDA(n;LACO(n+1))", None);
    w
}

/// Onde as fórmulas do sorteio são escritas (longe dos dados, para o derramamento ter espaço).
const LINHA: u32 = 20;
const COLUNA: u32 = 6;

fn nome_de_funcao(s: &mut Sorteio, nomes: &[&'static str]) -> &'static str {
    if s.chance(3) { s.um(ESPECIAIS) } else { nomes[s.ate(nomes.len())] }
}

fn separador(s: &mut Sorteio) -> &'static str {
    if s.chance(4) { "," } else { ";" }
}

/// Uma expressão de até `fundo` níveis; às vezes com lixo no meio.
fn expressao(s: &mut Sorteio, nomes: &[&'static str], fundo: u32, saida: &mut String) {
    if s.chance(25) {
        saida.push_str(s.um(LIXO));
    }
    let escolha = if fundo == 0 { s.ate(3) } else { s.ate(12) };
    match escolha {
        0 => saida.push_str(s.um(REFERENCIAS)),
        1 | 2 => saida.push_str(s.um(LITERAIS)),
        3 | 4 => {
            expressao(s, nomes, fundo - 1, saida);
            for _ in 0..=s.ate(3) {
                saida.push_str(s.um(OPERADORES));
            }
            expressao(s, nomes, fundo - 1, saida);
        }
        5 => {
            saida.push_str(s.um(&["-", "+", "--", "@", "-+-"]));
            expressao(s, nomes, fundo - 1, saida);
        }
        6 => {
            saida.push('(');
            expressao(s, nomes, fundo - 1, saida);
            if !s.chance(10) {
                saida.push(')');
            }
        }
        7 => {
            // LET com nome, às vezes com o nome repetido ou sem corpo.
            let v = s.um(&["x", "y", "_x", "a.b", "A1", "x1"]);
            saida.push_str(&format!("{}({v}{}", s.um(&["LET", "DEIXAR"]), separador(s)));
            expressao(s, nomes, fundo - 1, saida);
            saida.push_str(separador(s));
            if s.chance(2) {
                saida.push_str(v);
                saida.push(s.um(&["+", "*", "&"]).chars().next().unwrap());
            }
            expressao(s, nomes, fundo - 1, saida);
            saida.push(')');
        }
        8 => {
            // LAMBDA chamada na hora, aninhada ou passada a MAP/REDUCE.
            saida.push_str(s.um(&["LAMBDA(x", "LAMBDA(x;y", "LAMBDA(", "LAMBDA(x;x"]));
            saida.push_str(separador(s));
            expressao(s, nomes, fundo - 1, saida);
            saida.push(')');
            if s.chance(2) {
                saida.push('(');
                expressao(s, nomes, fundo - 1, saida);
                saida.push(')');
            }
        }
        _ => {
            saida.push_str(nome_de_funcao(s, nomes));
            saida.push('(');
            let n = s.ate(5);
            for i in 0..n {
                if i > 0 {
                    saida.push_str(separador(s));
                }
                if !s.chance(8) {
                    expressao(s, nomes, fundo - 1, saida);
                }
            }
            if !s.chance(12) {
                saida.push(')');
            }
        }
    }
}

fn formula(s: &mut Sorteio, nomes: &[&'static str]) -> String {
    let mut f = String::from("=");
    let fundo = 1 + s.ate(4) as u32;
    expressao(s, nomes, fundo, &mut f);
    if s.chance(15) {
        // Cortada em qualquer lugar (sem partir caractere).
        let corte = s.ate(f.len().max(1));
        let corte = (0..=corte).rev().find(|&i| f.is_char_boundary(i)).unwrap_or(0);
        f.truncate(corte.max(1));
    }
    f
}

/// Escreve a fórmula, calcula e devolve o valor; o panic vira `Err` com a mensagem.
fn calcular(w: &mut Workbook, f: &str) -> Result<Value, String> {
    catch_unwind(AssertUnwindSafe(|| {
        w.escrever_celula(0, LINHA, COLUNA, f.to_string());
        w.valor(0, LINHA, COLUNA)
    }))
    .map_err(|p| {
        p.downcast_ref::<String>().cloned().or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default()
    })
}

/// Roda `fazer` numa thread de 2 MiB, sob o teto de memória; o vigia falha o teste se uma fórmula
/// passar de `por_formula` (a thread presa fica para trás, mas o teste acusa qual foi). Folgado (30 s):
/// a mais lenta leva ~4 s em debug, e a máquina carregada dobra isso; o que se caça aqui é laço sem fim.
fn com_vigia(teto_mb: usize, por_formula: Duration, fazer: impl FnOnce(&mpsc::Sender<String>) + Send + 'static) {
    let (tx, rx) = mpsc::channel::<String>();
    let trabalho = std::thread::Builder::new()
        .stack_size(2 << 20)
        .spawn(move || {
            let _teto = Teto::novo("fuzz_formulas", teto_mb << 20);
            fazer(&tx);
        })
        .unwrap();
    let mut ultima = String::from("(antes da primeira)");
    loop {
        match rx.recv_timeout(por_formula) {
            Ok(f) => ultima = f,
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
            Err(mpsc::RecvTimeoutError::Timeout) => panic!("travou (mais de {por_formula:?}) em: {ultima}"),
        }
    }
    if let Err(p) = trabalho.join() {
        std::panic::resume_unwind(p);
    }
}

fn sortear(n: usize, semente: u64) {
    com_vigia(512, Duration::from_secs(30), move |tx| {
        let nomes = crate::funcoes::functions::function_names();
        let mut w = pasta();
        let mut s = Sorteio(semente);
        let verboso = std::env::var_os("FUZZ_VERBOSO").is_some();
        let mut panicos = Vec::new();
        let mut mais_lenta = (Duration::ZERO, String::new());
        let (mut compilaram, mut numeros) = (0usize, 0usize);
        for _ in 0..n {
            let f = formula(&mut s, &nomes);
            if verboso {
                eprintln!("{f}");
            }
            let _ = tx.send(f.clone());
            let t = Instant::now();
            match calcular(&mut w, &f) {
                Err(msg) => {
                    panicos.push(format!("  {f}  ->  {msg}"));
                    w = pasta();
                }
                Ok(v) => numeros += usize::from(!matches!(v, Value::Error(_))),
            }
            compilaram += usize::from(crate::parse_formula(&f[1..]).is_ok());
            if t.elapsed() > mais_lenta.0 {
                mais_lenta = (t.elapsed(), f);
            }
        }
        eprintln!("fuzz: {n} fórmulas, {compilaram} compilaram, {numeros} sem erro; a mais lenta {:?}: {}", mais_lenta.0, mais_lenta.1);
        assert!(panicos.is_empty(), "{} fórmulas derrubaram o motor:\n{}", panicos.len(), panicos.join("\n"));
    });
}

#[test]
fn fuzz_formulas_sorteadas_nao_derrubam_o_motor() {
    let n = std::env::var("FUZZ_N").ok().and_then(|v| v.parse().ok()).unwrap_or(10_000);
    sortear(n, 0x5eed_f00d_cafe_b0ba);
}

#[test]
#[ignore]
fn fuzz_grande() {
    let semente = std::env::var("FUZZ_SEMENTE").ok().and_then(|v| v.parse().ok()).unwrap_or(1u64);
    sortear(400_000, semente.wrapping_mul(0x9e37_79b9_7f4a_7c15));
}

/// O que um caso de borda tem de dar.
#[derive(Clone, Copy, Debug)]
enum Espera {
    /// Só não derrubar nem travar.
    Nada,
    /// Um erro qualquer (o Excel não documenta qual).
    Erro,
    /// Este erro, como no Excel.
    Codigo(ErrorCode),
}

/// Os casos de borda escritos à mão: fórmula → o que tem de dar.
#[test]
fn fuzz_casos_de_borda() {
    use ErrorCode::{Num, Ref, Value as Valor};
    use Espera::*;
    let fundo = |n: usize| format!("={}1{}", "(".repeat(n), ")".repeat(n));
    let casos: Vec<(String, Espera)> = vec![
        (fundo(5_000), Erro),
        (fundo(250), Nada),
        (format!("={}1{}", "SOMA(".repeat(200), ")".repeat(200)), Nada),
        (format!("={}1{}", "SE(1;".repeat(120), ")".repeat(120)), Nada),
        (format!("={}x{}", "LET(x;1;".repeat(100), ")".repeat(100)), Nada),
        (format!("={}1{}", "LAMBDA(x;".repeat(100), ")".repeat(100)), Nada),
        (format!("={}", "-".repeat(5_000)), Erro),
        ("=FAT(10)".into(), Nada),
        ("=FAT(100000)".into(), Erro),
        ("=LACO(1)".into(), Erro),
        ("=LAMBDA(f;f(f))(LAMBDA(f;f(f)))".into(), Erro),
        ("=SEQUÊNCIA(1e9)".into(), Erro),
        ("=SEQUÊNCIA(1e5;1e5)".into(), Erro),
        ("=SEQUENCE(-1)".into(), Erro),
        ("=REPT(\"a\";1e9)".into(), Codigo(Valor)),
        ("=REPT(\"abc\";20000)".into(), Codigo(Valor)),
        ("=MATRIZALEATÓRIA(1e9;1e9)".into(), Erro),
        ("=MATRIZALEATÓRIA(1e6;100)".into(), Erro),
        ("=DESLOC(A1;1e9;0)".into(), Codigo(Ref)),
        ("=DESLOC(A1;0;20000)".into(), Codigo(Ref)),
        ("=DESLOC(A1;0;0;1e9;1e9)".into(), Erro),
        ("=DESLOC(XFD1048576;1;1)".into(), Codigo(Ref)),
        ("=DATA(1e9;1;1)".into(), Codigo(Num)),
        ("=DATA(2020;1e9;1e9)".into(), Codigo(Num)),
        ("=DATA(-1e18;-1e18;-1e18)".into(), Codigo(Num)),
        ("=TEXTO(1e308;\"0\")".into(), Nada),
        ("=FATORIAL(1e9)".into(), Codigo(Num)),
        ("=COMBIN(1e9;5e8)".into(), Codigo(Num)),
        ("=COMBIN(1e18;5e17)".into(), Codigo(Num)),
        ("=PERMUT(1e18;1e18)".into(), Codigo(Num)),
        ("=FATDUPLO(1e18)".into(), Codigo(Num)),
        ("=CARACT(1e9)".into(), Codigo(Valor)),
        ("=CARACTUNICODE(1e9)".into(), Codigo(Valor)),
        ("=ESQUERDA(\"abc\";1e18)".into(), Nada),
        ("=EXT.TEXTO(\"abc\";1e18;1e18)".into(), Nada),
        ("=SUBSTITUIR(REPT(\"a\";30000);\"a\";REPT(\"b\";30000))".into(), Codigo(Valor)),
        ("=CONCAT(A:A)".into(), Nada),
        ("=LET(y;MATRIZALEATÓRIA(32767) >2147483648^#SPILL!;y&MAKEARRAY(DIST.GAMA(A1048577;);SEQUÊNCIA();(Vendas[[#Cabeçalhos];[Produto]]);A1048577))".into(), Nada),
        ("=DIA(1E308)".into(), Codigo(Num)),
        ("=MÊS(-1E308)".into(), Codigo(Num)),
        ("=DIA.DA.SEMANA(9999999999999999999999)".into(), Codigo(Num)),
        ("=NUMSEMANA(1E308)".into(), Codigo(Num)),
        ("=FIMMÊS(1E308;1)".into(), Codigo(Num)),
        ("=ÉIMPAR(-1E308)".into(), Nada),
        ("=ÉPAR(-1E308)".into(), Nada),
        ("=SQL(\"ção 日本語 🦀\";A0;C1:A3)".into(), Erro),
        ("=SQL(\"SELECT * FROM ção\";A1:B2)".into(), Erro),
        ("=SQL(\"sum ção where ã > 1\";A1:B2)".into(), Nada),
        // A coluna inteira para na última linha usada (aqui a pasta quase vazia): não é mais #NÚM!.
        ("=LIN(A:A)".into(), Nada),
        ("=LIN(A1:A10)".into(), Nada),
        ("=COL(A:XFD)".into(), Nada),
        ("=CLASSIFICAR(A1:XFD1048576;#N/D;(A:A))".into(), Nada),
        ("=CLASSIFICAR(A1:XFD1048576)".into(), Nada),
        ("=UNIRTEXTO(\";\";1;A:XFD)".into(), Nada),
        ("=SOMA(A:XFD)".into(), Nada),
        ("=CONT.VALORES(1:1048576)".into(), Nada),
        ("=INDIRETO(\"A1:XFD1048576\")".into(), Nada),
        ("=INDIRETO(REPT(\"A\";30000))".into(), Codigo(Ref)),
        ("=MATRIZ.MULT(SEQUÊNCIA(3000;3000);SEQUÊNCIA(3000;3000))".into(), Erro),
        ("=MAKEARRAY(1e5;1e5;LAMBDA(r;c;r))".into(), Erro),
        ("=QUEBRARLINS(SEQUÊNCIA(10);0)".into(), Erro),
        ("=EMPILHARV(A:A;A:A;A:A;A:A)".into(), Nada),
        ("=EXPANDIR(1;1e9;1e9)".into(), Erro),
        ("=ARRUMARV(1;1e9)".into(), Nada),
        ("=BASE(1e300;2)".into(), Codigo(Num)),
        ("=DECABIN(1e300)".into(), Codigo(Num)),
        ("=ROMANO(1e9)".into(), Erro),
        ("=ARRED(1e308;-1e9)".into(), Nada),
        ("=ARRED(1;1e9)".into(), Nada),
        ("=POTÊNCIA(10;1e9)".into(), Codigo(Num)),
        ("=MOD(1e308;1e-308)".into(), Nada),
        ("=TIRAR.ESPAÇOS(REPT(\" \";32767))".into(), Nada),
        ("=TEXTOANTES(\"abc\";\"\";1e9)".into(), Nada),
        ("=DIVIDIRTEXTO(REPT(\"a;\";16000);\";\")".into(), Nada),
        ("=REGEXEXTRAIR(REPT(\"a\";30000);\"(a*)*b\")".into(), Erro),
        ("=ÍNDICE(A:A;1e9)".into(), Codigo(Ref)),
        ("=CORRESP(1;A:A;0)".into(), Nada),
        ("=DIATRABALHO(1;1e9)".into(), Codigo(Num)),
        ("=DIATRABALHO(1;-1e18)".into(), Codigo(Num)),
        ("=DIATRABALHO.INTL(1;1e18)".into(), Codigo(Num)),
        ("=DIATRABALHO(1;-1e300)".into(), Codigo(Num)),
        ("=DIATRABALHO.INTL(1;-1e300)".into(), Codigo(Num)),
        ("=ESCOLHERLINS(A1:B2;-1E308)".into(), Codigo(Valor)),
        ("=ESCOLHERCOLS(A1:B2;-1E308)".into(), Codigo(Valor)),
        ("=DIATRABALHOTOTAL(1;2958465)".into(), Nada),
        ("=DIATRABALHOTOTAL(1048577;1e15)".into(), Codigo(Num)),
        ("=FIMMÊS(1;1e9)".into(), Codigo(Num)),
        ("=DATAM(1;1e9)".into(), Codigo(Num)),
        ("=TAXA(1e9;1;1)".into(), Nada),
        ("=XTIR({1;2};{1;2})".into(), Nada),
        ("=NPER(0;0;0)".into(), Nada),
        ("=BDV(1;0;1e18;0;1e18)".into(), Codigo(Num)),
        ("=BD(1;0;1e18;1e18)".into(), Codigo(Num)),
        ("=PGTOJURACUM(0,1;1e18;1;1;1e18;0)".into(), Codigo(Num)),
        ("=DISTR.BINOM.INTERVALO(1e18;0,5;0;1e18)".into(), Nada),
        ("=DIST.HIPERGEOM.N(1e17;1e18;1e18;1e18;VERDADEIRO)".into(), Nada),
    ];
    com_vigia(512, Duration::from_secs(20), move |tx| {
        let mut w = pasta();
        let mut errados = Vec::new();
        for (f, esperado) in &casos {
            if std::env::var_os("FUZZ_VERBOSO").is_some() {
                eprintln!("{}", f.chars().take(120).collect::<String>());
            }
            let _ = tx.send(f.chars().take(120).collect());
            let t = Instant::now();
            match calcular(&mut w, f) {
                Err(msg) => {
                    errados.push(format!("{}  ->  panic {msg}", f.chars().take(120).collect::<String>()));
                    w = pasta();
                }
                Ok(v) => {
                    let certo = match esperado {
                        Nada => true,
                        Erro => matches!(v, Value::Error(_)),
                        Codigo(e) => matches!(&v, Value::Error(c) if c.code == *e),
                    };
                    if !certo {
                        errados.push(format!("{}  ->  {v:?} (esperava {esperado:?})", f.chars().take(120).collect::<String>()));
                    }
                }
            }
            if t.elapsed() > Duration::from_secs(2) {
                errados.push(format!("{}  ->  lenta: {:?}", f.chars().take(120).collect::<String>(), t.elapsed()));
            }
        }
        assert!(errados.is_empty(), "{}", errados.join("\n"));
    });
}
