//! Terceira auditoria do motor de regex (Canonicalize do JS para a bandeira `i`, teto da pilha que
//! cresce com a expressão e conferido só no `RepVolta`, pulo de inícios pelo fim do primeiro
//! `Simples`): diferencial contra o Node com caracteres difíceis, varredura da tabela de caixa do
//! BMP inteiro, casos fixos e memória de pico.

use feathersheet_core::funcoes::regex::{ErroRegex, Regex};

type Res = Option<(usize, usize, Vec<Option<(usize, usize)>>)>;

fn exec(r: &Regex, t: &str) -> Result<Res, ErroRegex> {
    Ok(r.procura(t)?.map(|c| (c.inicio, c.fim, c.grupos[1..].to_vec())))
}

struct Sorteio(u64);
impl Sorteio {
    fn n(&mut self, ate: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % ate as u64) as usize
    }
}

/// Caracteres de caixa difícil: sigma (três formas), I com e sem ponto, Kelvin, sharp s (duas),
/// micro, s longo, mais ASCII.
const DIFICEIS: [&str; 14] = ["Σ", "σ", "ς", "İ", "ı", "\u{212A}", "ß", "ẞ", "µ", "μ", "ſ", "s", "k", "i"];

fn atomo(s: &mut Sorteio, prof: usize, g: &mut usize, duro: bool) -> String {
    let k = if prof > 2 { s.n(18) } else { s.n(26) };
    let a: String = match k {
        0 => "a".into(),
        1 => "A".into(),
        2 => ".".into(),
        3 => "[ab]".into(),
        4 => "[^a]".into(),
        5 => "[A-Z]".into(),
        6 => "[Z-a]".into(),
        7 => r"\w".into(),
        8 => r"\W".into(),
        9 => "[^\\W]".into(),
        10 => if duro { DIFICEIS[s.n(14)].into() } else { "b".into() },
        11 => if duro { format!("[{}{}]", DIFICEIS[s.n(14)], DIFICEIS[s.n(14)]) } else { "[ab]".into() },
        12 => if duro { format!("[^{}]", DIFICEIS[s.n(14)]) } else { "x".into() },
        13 => "[α-ω]".into(),
        14 => r"\s".into(),
        15 => "\n".into(),
        16 => "x".into(),
        17 => "b".into(),
        18 | 19 => {
            *g += 1;
            format!("({})", alt(s, prof + 1, g, duro))
        }
        20 => format!("(?:{})", alt(s, prof + 1, g, duro)),
        21 => format!("(?={})", alt(s, prof + 1, g, duro)),
        22 => format!("(?!{})", alt(s, prof + 1, g, duro)),
        23 => if *g > 0 { format!(r"\{}", 1 + s.n(*g)) } else { "b".into() },
        _ => ["^", "$", r"\b", r"\B"][s.n(4)].into(),
    };
    if ["^", "$", r"\b", r"\B"].contains(&a.as_str()) {
        return a;
    }
    let q = ["", "", "", "*", "+", "?", "*?", "+?", "??", "{0,2}", "{2}", "{0}", "{1,3}?", "{2,}"][s.n(14)];
    a + q
}

fn alt(s: &mut Sorteio, prof: usize, g: &mut usize, duro: bool) -> String {
    let mut x: String = (0..s.n(4)).map(|_| atomo(s, prof, g, duro)).collect();
    if s.n(4) == 0 {
        x += "|";
        x += &(0..s.n(4)).map(|_| atomo(s, prof, g, duro)).collect::<String>();
    }
    x
}

fn texto(s: &mut Sorteio, duro: bool) -> String {
    let base = ["a", "a", "b", "A", "B", "x", "X", " ", "\n", "_", "é", "É"];
    (0..s.n(12))
        .map(|_| if duro && s.n(2) == 0 { DIFICEIS[s.n(14)] } else { base[s.n(base.len())] })
        .collect()
}

fn padrao(s: &mut Sorteio, duro: bool) -> String {
    let mut g = 0;
    // Metade começa com `x*`/`x+` guloso, para o pulo de inícios.
    let cabeca = if s.n(2) == 0 {
        ["a*", "a+", ".*", ".+", r"\w*", r"\w+", "[ab]*", "[^a]+", "A*", "x+", "[^\\n]*", "σ*", "[sS]+"][s.n(13)]
    } else {
        ""
    };
    format!("{cabeca}{}", alt(s, 0, &mut g, duro))
}

const NODE: &str = r#"
// Cada caso numa caixa com tempo: expressão que no V8 é exponencial vira 'lenta' e fica de fora.
const vm = require('vm');
const casos = JSON.parse(require('fs').readFileSync(0, 'utf8'));
const roda = vm.compileFunction(`
  let re;
  try { re = new RegExp(p, i ? 'di' : 'd'); } catch (e) { return 'erro'; }
  const m = re.exec(t);
  const r = t.replace(new RegExp(p, i ? 'gi' : 'g'), '[$1|$&]');
  if (!m) return [null, r];
  return [[m.index, m.index + m[0].length, m.indices.slice(1).map(x => x ? [x[0], x[1]] : null)], r];`, ['p', 't', 'i']);
const ctx = vm.createContext({ roda });
const out = casos.map(([p, t, i]) => {
  try { return vm.runInContext('roda(p, t, i)', Object.assign(ctx, { p, t, i }), { timeout: 200 }); }
  catch (e) { return 'lenta'; }
});
process.stdout.write(JSON.stringify(out));
"#;

fn node<T: serde::Serialize>(script: &str, casos: &T) -> Option<serde_json::Value> {
    use std::io::Write;
    let mut filho = std::process::Command::new("node")
        .args(["-e", script])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .ok()?;
    let entrada = serde_json::to_string(casos).unwrap();
    let mut stdin = filho.stdin.take().unwrap();
    let escreve = std::thread::spawn(move || stdin.write_all(entrada.as_bytes()));
    let saida = filho.wait_with_output().ok()?;
    escreve.join().unwrap().ok()?;
    serde_json::from_slice(&saida.stdout).ok()
}

fn res_js(v: &serde_json::Value) -> Res {
    let m = v.as_array()?;
    let par = |x: &serde_json::Value| (x[0].as_u64().unwrap() as usize, x[1].as_u64().unwrap() as usize);
    let g = m[2].as_array().unwrap().iter().map(|x| if x.is_null() { None } else { Some(par(x)) }).collect();
    Some((m[0].as_u64().unwrap() as usize, m[1].as_u64().unwrap() as usize, g))
}

fn diferencial(semente: u64, n: usize, duro: bool) {
    let mut s = Sorteio(semente);
    let casos: Vec<(String, String, bool)> = (0..n)
        .map(|k| {
            let p = padrao(&mut s, duro);
            let t = if k % 3 == 0 { texto(&mut s, duro) + &texto(&mut s, duro) + &texto(&mut s, duro) } else { texto(&mut s, duro) };
            (p, t, k % 2 == 0)
        })
        .collect();
    let Some(js) = node(NODE, &casos) else {
        eprintln!("sem node: diferencial pulado");
        return;
    };
    let mut diferentes = Vec::new();
    let mut lentas = 0;
    for ((p, t, i), j) in casos.iter().zip(js.as_array().unwrap()) {
        let r = if *i { Regex::new_sem_caixa(p) } else { Regex::new(p) };
        let flag = if *i { "i" } else { "" };
        if j.as_str() == Some("lenta") {
            lentas += 1;
            continue;
        }
        if j.as_str() == Some("erro") {
            if r.is_ok() {
                diferentes.push(format!("/{p}/{flag} aceita aqui, recusada no JS"));
            }
            continue;
        }
        let r = match r {
            Ok(r) => r,
            Err(e) => {
                diferentes.push(format!("/{p}/{flag} recusada aqui ({e:?})"));
                continue;
            }
        };
        match exec(&r, t) {
            Err(_) => continue,
            Ok(n) => {
                let esperado = res_js(&j[0]);
                if n != esperado {
                    diferentes.push(format!("/{p}/{flag} em {t:?}: novo {n:?}, js {esperado:?}"));
                    continue;
                }
            }
        }
        if let Ok(troca) = r.troca_todos(t, "[$1|$&]") {
            if Some(troca.as_str()) != j[1].as_str() {
                diferentes.push(format!("/{p}/g{flag} troca em {t:?}: novo {troca:?}, js {}", j[1]));
            }
        }
    }
    eprintln!("CONTA {n} casos, {lentas} lentos no Node");
    assert!(lentas < n / 100, "{lentas} casos lentos no Node");
    assert!(diferentes.is_empty(), "{} diferenças, as primeiras:\n{}", diferentes.len(), diferentes[..diferentes.len().min(40)].join("\n"));
}

/// Metade com `i`, só caracteres comuns.
#[test]
fn diferencial_contra_o_node_comum() {
    diferencial(0xd1b54a32d192ed03, 60_000, false);
}

/// Metade com `i`, com Σσς İı K ß ẞ µ ſ na expressão e no texto.
#[test]
fn diferencial_contra_o_node_caixa_dificil() {
    diferencial(0x8bb84b93962eacc9, 60_000, true);
}

const NODE_CAIXA: &str = r#"
// Todo caractere do BMP com cada um da sua turma: mesma maiúscula, mesma minúscula, ou ele mesmo.
const h = c => '\\u' + c.toString(16).padStart(4, '0');
const turma = new Map();
const poe = (k, c) => { if (!turma.has(k)) turma.set(k, new Set()); turma.get(k).add(c); };
for (let c = 0; c < 0x10000; c++) {
  if (c >= 0xd800 && c < 0xe000) continue;
  const s = String.fromCharCode(c);
  poe('u' + s.toUpperCase(), c); poe('l' + s.toLowerCase(), c);
}
const out = [];
for (let c = 0; c < 0x10000; c++) {
  if (c >= 0xd800 && c < 0xe000) continue;
  const s = String.fromCharCode(c);
  const outros = new Set([c, ...turma.get('u' + s.toUpperCase()), ...turma.get('l' + s.toLowerCase())]);
  for (const s2 of [s.toUpperCase(), s.toLowerCase()]) if (s2.length === 1) for (const d of turma.get('u' + s2.toUpperCase()) || []) outros.add(d);
  if (outros.size === 1 && s.toUpperCase() === s && s.toLowerCase() === s) continue;
  const a = new RegExp(h(c), 'i'), b = new RegExp('[' + h(c) + ']', 'i'), n = new RegExp('[^' + h(c) + ']', 'i');
  for (const d of outros) { const t = String.fromCharCode(d); out.push([c, d, a.test(t), b.test(t), n.test(t)]); }
}
process.stdout.write(JSON.stringify(out));
"#;

/// Cada caractere do BMP que tem caixa contra os da sua turma, em `\uXXXX`, `[\uXXXX]` e `[^\uXXXX]`.
#[test]
fn caixa_do_bmp_inteiro_como_o_node() {
    let Some(js) = node(NODE_CAIXA, &()) else {
        eprintln!("sem node: varredura pulada");
        return;
    };
    let mut diferentes = Vec::new();
    let pares = js.as_array().unwrap();
    eprintln!("CONTA {} pares de caixa", pares.len());
    assert!(pares.len() > 2_000);
    for v in pares {
        let (c, d) = (v[0].as_u64().unwrap() as u32, v[1].as_u64().unwrap() as u32);
        let t = char::from_u32(d).unwrap().to_string();
        for (k, p) in [format!(r"\u{c:04x}"), format!(r"[\u{c:04x}]"), format!(r"[^\u{c:04x}]")].iter().enumerate() {
            let nosso = Regex::new_sem_caixa(p).unwrap().casa(&t).unwrap();
            if Some(nosso) != v[2 + k].as_bool() {
                diferentes.push(format!("/{p}/i em U+{d:04X}: novo {nosso}, js {}", v[2 + k]));
            }
        }
    }
    assert!(diferentes.is_empty(), "{} diferenças, as primeiras:\n{}", diferentes.len(), diferentes[..diferentes.len().min(40)].join("\n"));
}

/// O pulo de inícios pelo fim do primeiro `Simples`, com quebras de linha e com `i` (Node).
#[test]
fn pulo_de_inicios_casos_fixos() {
    type Caso = (&'static str, &'static str, bool, Option<(usize, usize)>);
    let casos: [Caso; 12] = [
        ("a*b", "aac\naab", false, Some((4, 7))),
        (r"\w+x", "ab ab\ncx", false, Some((6, 8))),
        ("[^\\n]*x", "aaa\nbbx", false, Some((4, 7))),
        ("[^\\n]*x", "aaa\nbbb", false, None),
        (".*x", "ab\n\nx", false, Some((4, 5))),
        ("A*b", "aAaB", true, Some((0, 4))),
        ("A*b", "aAaC aB", true, Some((5, 7))),
        ("σ+x", "ΣσςX", true, Some((0, 4))),
        ("a+$", "aab\naa", false, Some((4, 6))),
        (".+\\b", "ab cd", false, Some((0, 5))),
        ("[ab]*ab", "aabab", false, Some((0, 5))),
        ("a*(?=b)", "aac ab", false, Some((4, 5))),
    ];
    for (p, t, i, js) in casos {
        let r = if i { Regex::new_sem_caixa(p) } else { Regex::new(p) }.unwrap();
        assert_eq!(r.procura(t).unwrap().map(|c| (c.inicio, c.fim)), js, "/{p}/ em {t:?} (i={i})");
    }
}

/// Pico de memória do processo (VmHWM), em MB.
fn pico_mb() -> u64 {
    let s = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    s.lines().find(|l| l.starts_with("VmHWM")).and_then(|l| l.split_whitespace().nth(1)?.parse::<u64>().ok()).unwrap_or(0) / 1024
}

/// Texto de 2 milhões de caracteres: a pilha tem de parar antes de pesar (o teto prometido é
/// 16 bytes por entrada, piso de 16 MB, e cresce com a expressão até 64 MB). Em processo próprio para o
/// pico não misturar com os outros testes: `cargo test --release --test auditoria_regex3 memoria
/// -- --ignored --nocapture --test-threads 1`.
#[test]
#[ignore]
fn memoria_de_pico_em_texto_de_dois_milhoes() {
    let longo = "a".repeat(2_000_000);
    let texto: Vec<char> = longo.chars().collect();
    let base = pico_mb();
    let trinta = format!("{}.{}*", "(".repeat(30), ")".repeat(30));
    let muitas_reps = format!("{}{}", trinta, "(?:xy)?".repeat(40));
    for p in [
        "(.)*".to_string(),
        "(?:(a)|b)*".to_string(),
        "((((((((((.))))))))))*".to_string(),
        trinta,
        muitas_reps,
        "(?:(?=(.))(.))*".to_string(),
        "(?:a|(?:b|(?:c|(a))))*".to_string(),
        "(?:(a)\\1?)*".to_string(),
        "(.)*?$".to_string(),
    ] {
        let r = Regex::new(&p).unwrap();
        let i = std::time::Instant::now();
        let res = r.procura_em(&texto, 0).map(|c| c.map(|c| c.fim));
        println!("MEDIDA /{}/ -> {res:?} em {:?}, pico {} MB (base {base})", &p[..p.len().min(40)], i.elapsed(), pico_mb());
    }
}

/// Roda num processo filho (o pico do processo de teste mistura tudo): a pilha de uma expressão
/// grande (30 grupos aninhados numa repetição e mais 40 repetições opcionais) em 2 milhões de "a".
#[test]
#[ignore]
fn filho_pico_da_expressao_grande() {
    let texto: Vec<char> = "a".repeat(2_000_000).chars().collect();
    let base = pico_mb();
    let p = format!("{}.{}*{}", "(".repeat(30), ")".repeat(30), "(?:xy)?".repeat(40));
    let r = Regex::new(&p).unwrap().procura_em(&texto, 0);
    println!("PICO {} {r:?}", pico_mb() - base);
}

/// Era bug (teto da pilha): o teto é `2 x 32.768 x (prog.len() + reps x grupos)`; numa expressão
/// grande ele passa de 100 milhões de entradas (1,6 GB), e quem para a busca é o teto de PASSOS,
/// depois de uns 15 milhões de entradas: ~220 MB numa célula só (medido em release), contra o
/// "vira Demorada antes de pesar (16 MB de piso)" prometido. Várias células assim em paralelo
/// estouram a memória.
#[test]
fn pilha_de_expressao_grande_nao_passa_de_64_mb() {
    let saida = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["filho_pico_da_expressao_grande", "--exact", "--ignored", "--nocapture", "--test-threads", "1"])
        .output()
        .unwrap();
    let s = String::from_utf8_lossy(&saida.stdout);
    let linha = s.lines().find_map(|l| l.split("PICO ").nth(1)).expect("o filho não mediu");
    let mb: u64 = linha.split_whitespace().next().unwrap().parse().unwrap();
    assert!(mb <= 64, "pico de {mb} MB ({linha})");
}
