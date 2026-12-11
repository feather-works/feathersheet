//! Segunda auditoria do motor de regex (zerar grupos por volta, lookahead quantificado, literais
//! exigidos, pulo de inícios, teto da pilha, `new_sem_caixa`): diferencial sorteado contra o
//! JavaScript do Node (se houver `node` na máquina) e os casos que ele achou, fixos.

use feathersheet_core::funcoes::regex::{ErroRegex, Regex};

type Res = Option<(usize, usize, Vec<Option<(usize, usize)>>)>;

fn exec(r: &Regex, t: &str) -> Result<Res, ErroRegex> {
    Ok(r.procura(t)?.map(|c| (c.inicio, c.fim, c.grupos[1..].to_vec())))
}

/// O que o REGEXTESTE faz com a bandeira de ignorar maiúsculas.
fn teste_i(p: &str, t: &str) -> Result<bool, ErroRegex> {
    Regex::new_sem_caixa(p)?.casa(&t.to_lowercase())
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

fn atomo(s: &mut Sorteio, prof: usize, g: &mut usize) -> String {
    let k = if prof > 2 { s.n(16) } else { s.n(24) };
    let a: String = match k {
        0 | 1 => "a".into(),
        2 => "b".into(),
        3 => "A".into(),
        4 => ".".into(),
        5 => "[ab]".into(),
        6 => "[^a]".into(),
        7 => "[A-Z]".into(),
        8 => "[Z-a]".into(),
        9 => r"\w".into(),
        10 => r"\W".into(),
        11 => "é".into(),
        12 => "É".into(),
        13 => "[^A]".into(),
        14 => r"\x41".into(),
        15 => "x".into(),
        16 | 17 => {
            *g += 1;
            format!("({})", alt(s, prof + 1, g))
        }
        18 => format!("(?:{})", alt(s, prof + 1, g)),
        19 => format!("(?={})", alt(s, prof + 1, g)),
        20 => format!("(?!{})", alt(s, prof + 1, g)),
        21 => if *g > 0 { format!(r"\{}", 1 + s.n(*g)) } else { "b".into() },
        _ => ["^", "$", r"\b", r"\B"][s.n(4)].into(),
    };
    if ["^", "$", r"\b", r"\B"].contains(&a.as_str()) {
        return a;
    }
    let q = ["", "", "", "*", "+", "?", "*?", "+?", "??", "{0,2}", "{2}", "{0}", "{1,3}?", "{2,}"][s.n(14)];
    a + q
}

fn seq(s: &mut Sorteio, prof: usize, g: &mut usize) -> String {
    (0..s.n(4)).map(|_| atomo(s, prof, g)).collect()
}

fn alt(s: &mut Sorteio, prof: usize, g: &mut usize) -> String {
    let mut x = seq(s, prof, g);
    if s.n(4) == 0 {
        x += "|";
        x += &seq(s, prof, g);
    }
    x
}

fn texto(s: &mut Sorteio) -> String {
    (0..s.n(12)).map(|_| ['a', 'a', 'b', 'A', 'B', 'x', 'é', 'É', ' ', '\n', '_'][s.n(11)]).collect()
}

fn padrao(s: &mut Sorteio) -> String {
    let mut g = 0;
    // Metade começa com `x*`/`x+` guloso, para exercitar o pulo de inícios.
    let cabeca = if s.n(2) == 0 { ["a*", "a+", ".*", ".+", r"\w*", r"\w+", "[ab]*", "[^a]+", "A*", "x+"][s.n(10)] } else { "" };
    format!("{cabeca}{}", alt(s, 0, &mut g))
}

const NODE: &str = r#"
const casos = JSON.parse(require('fs').readFileSync(0, 'utf8'));
const out = casos.map(([p, t, i]) => {
  let re;
  try { re = new RegExp(p, i ? 'di' : 'd'); } catch (e) { return 'erro'; }
  if (i) return re.test(t);
  const m = re.exec(t);
  const r = t.replace(new RegExp(p, 'g'), '[$1|$&]');
  if (!m) return [null, r];
  return [[m.index, m.index + m[0].length, m.indices.slice(1).map(x => x ? [x[0], x[1]] : null)], r];
});
process.stdout.write(JSON.stringify(out));
"#;

fn node(casos: &[(String, String, bool)]) -> Option<Vec<serde_json::Value>> {
    use std::io::Write;
    let mut filho = std::process::Command::new("node")
        .args(["-e", NODE])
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

/// Sorteia expressões e textos (um quarto com a bandeira `i`) e compara com o Node.
#[test]
fn diferencial_contra_o_node() {
    let mut s = Sorteio(0x2545f4914f6cdd1d);
    let casos: Vec<(String, String, bool)> = (0..60_000)
        .map(|k| {
            let p = padrao(&mut s);
            let t = if k % 3 == 0 { texto(&mut s) + &texto(&mut s) + &texto(&mut s) } else { texto(&mut s) };
            (p, t, k % 4 == 0)
        })
        .collect();
    let Some(js) = node(&casos) else {
        eprintln!("sem node: diferencial pulado");
        return;
    };
    let mut diferentes = Vec::new();
    for ((p, t, i), j) in casos.iter().zip(&js) {
        if j.as_str() == Some("erro") {
            if Regex::new(p).is_ok() {
                diferentes.push(format!("/{p}/ aceita aqui, recusada no JS"));
            }
            continue;
        }
        if *i {
            match teste_i(p, t) {
                Err(ErroRegex::Demorada) => {}
                Err(e) => diferentes.push(format!("/{p}/i em {t:?}: {e:?}")),
                Ok(b) if Some(b) != j.as_bool() => diferentes.push(format!("/{p}/i em {t:?}: novo {b}, js {j}")),
                Ok(_) => {}
            }
            continue;
        }
        let r = match Regex::new(p) {
            Ok(r) => r,
            Err(e) => {
                diferentes.push(format!("/{p}/ recusada aqui ({e:?}), aceita no JS"));
                continue;
            }
        };
        match exec(&r, t) {
            Err(_) => continue,
            Ok(n) => {
                let esperado = res_js(&j[0]);
                if n != esperado {
                    diferentes.push(format!("/{p}/ em {t:?}: novo {n:?}, js {esperado:?}"));
                    continue;
                }
            }
        }
        if let Ok(troca) = r.troca_todos(t, "[$1|$&]") {
            if Some(troca.as_str()) != j[1].as_str() {
                diferentes.push(format!("/{p}/g troca em {t:?}: novo {troca:?}, js {}", j[1]));
            }
        }
    }
    assert!(diferentes.is_empty(), "{} diferenças, as primeiras:\n{}", diferentes.len(), diferentes[..diferentes.len().min(40)].join("\n"));
}

/// Os casos que o pedido citou, com a resposta do Node (`exec` com a bandeira `d`). Passam.
#[test]
fn casos_citados_batem_com_o_node() {
    type G = Vec<Option<(usize, usize)>>;
    let casos: [(&str, &str, Option<(usize, usize, G)>); 21] = [
        (r"(abc)?\1d", "d", Some((0, 1, vec![None]))),
        (r"(a)\1", "xaa", Some((1, 3, vec![Some((1, 2))]))),
        ("a{0}b", "b", Some((0, 1, vec![]))),
        ("(?:x|y)z", "yz", Some((0, 2, vec![]))),
        ("[a]b", "ab", Some((0, 2, vec![]))),
        (r"\.\n\x41é", ".\nAé", Some((0, 4, vec![]))),
        ("a*b", "aaac aab", Some((5, 8, vec![]))),
        ("a+b", "aaac aab", Some((5, 8, vec![]))),
        (".*x", "aaa\nbx", Some((4, 6, vec![]))),
        (r"a*\1(b)", "aab", Some((0, 3, vec![Some((2, 3))]))),
        ("a*(?=b)", "aac ab", Some((4, 5, vec![]))),
        (r"a*\bc", "aa c", Some((3, 4, vec![]))),
        ("[ab]*ab", "abaab", Some((0, 5, vec![]))),
        ("a*?b", "aab", Some((0, 3, vec![]))),
        ("(a*)b", "aac aab", Some((4, 7, vec![Some((4, 6))]))),
        (r"\w*\b-", "ab-", Some((0, 3, vec![]))),
        ("(?:(a)|(b))+", "ab", Some((0, 2, vec![None, Some((1, 2))]))),
        ("(?:(a)|b)*?c", "abc", Some((0, 3, vec![None]))),
        ("((a)|b)+c", "abx", None),
        ("((a)|b)+", "ab", Some((0, 2, vec![Some((1, 2)), None]))),
        (r"(?:(a)|b)+\1", "aba", Some((0, 2, vec![None]))),
    ];
    for (p, t, js) in casos {
        assert_eq!(exec(&Regex::new(p).unwrap(), t).unwrap(), js, "/{p}/ em {t:?}");
    }
    for (p, g) in [("(?=(a))?a", None), ("(?=(a))*a", None), ("(?=(a)){1}a", Some((0, 1)))] {
        assert_eq!(exec(&Regex::new(p).unwrap(), "a").unwrap(), Some((0, 1, vec![g])), "/{p}/");
    }
}

/// BUG (regressão do `new_sem_caixa`): `İ` (I com ponto) tem minúscula de dois caracteres ("i̇"),
/// então `minusculas` deixa o `Char('İ')` como está, mas o texto vai para "i̇" e o `İ` some dele.
/// O `exige` responde "não casa" sem procurar. Node: `/İ/i.test("İ")` é `true`; antes do conserto
/// (expressão baixada como texto) também dava VERDADEIRO.
#[test]
fn regexteste_ignorando_maiusculas_com_i_pontuado() {
    use feathersheet_core::celulas::values::Value;
    use feathersheet_core::planilha::sheet::Sheet;
    let mut s = Sheet::new("P");
    s.set_cell_raw(0, 0, "=REGEXTESTE(\"İstanbul\"; \"İstanbul\"; 1)".into(), None);
    assert_eq!(s.get_value(0, 0), Value::Bool(true));
}

/// BUG (anterior ao conserto, mas a bandeira `i` promete o JavaScript): baixar o TEXTO para
/// minúsculas não é a comparação do JS (que sobe os dois lados para maiúscula, caractere a
/// caractere). `str::to_lowercase` troca o Σ do fim de palavra por ς; o K do Kelvin (U+212A)
/// vira k ASCII, coisa que o JS sem a bandeira `u` recusa; o ẞ vira ß.
#[test]
fn ignorar_maiusculas_como_o_javascript() {
    for (p, t, js) in [("σ", "AΣ", true), ("[σ]", "AΣ", true), ("^.$", "İ", true), ("k", "\u{212A}", false), (r"\w", "\u{212A}", false), ("ẞ", "ß", false)] {
        assert_eq!(teste_i(p, t), Ok(js), "/{p}/i em {t:?}");
    }
}

/// BUG (regressão do teto da pilha): dez grupos aninhados em volta de um caractere empilham uns
/// 33 registros por volta (zerar, abrir e fechar cada grupo); em 32.767 caracteres passa de 1
/// milhão e vira `Demorada`, com só ~400 mil passos (antes respondia). Node casa o texto todo.
#[test]
fn texto_de_celula_nao_vira_demorada_pelo_teto_da_pilha() {
    let longo = "ab".repeat(16_383) + "a";
    let r = Regex::new("((((((((((.))))))))))*").unwrap().procura(&longo).map(|c| c.map(|c| (c.inicio, c.fim)));
    assert_eq!(r, Ok(Some((0, 32_767))));
}
