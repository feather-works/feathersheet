//! Auditoria do motor de regex com pilha explícita (df6ef90): casos-limite contra o que o
//! JavaScript (Node) responde, e um diferencial sorteado contra a versão recursiva anterior.

#[path = "auditoria_regex/antigo.rs"]
mod antigo;

use feathersheet_core::funcoes::regex::{ErroRegex, Regex};

type Res = Option<(usize, usize, Vec<Option<(usize, usize)>>)>;

fn novo(p: &str, t: &str) -> Result<Res, ErroRegex> {
    let r = Regex::new(p)?;
    Ok(r.procura(t)?.map(|c| (c.inicio, c.fim, c.grupos[1..].to_vec())))
}

fn velho(p: &str, t: &str) -> Option<Res> {
    let r = antigo::Regex::new(p).ok()?;
    r.procura(t).ok().map(|o| o.map(|c| (c.inicio, c.fim, c.grupos[1..].to_vec())))
}

/// Gerador pseudoaleatório simples (sem dependência).
struct Sorteio(u64);
impl Sorteio {
    fn n(&mut self, ate: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % ate as u64) as usize
    }
}

thread_local! {
    /// A expressão sorteada tem grupo de captura dentro de repetição?
    static GRUPO_REPETIDO: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

fn atomo(s: &mut Sorteio, prof: usize, grupos: &mut usize) -> String {
    let antes = *grupos;
    let k = if prof > 2 { s.n(8) } else { s.n(15) };
    let a = match k {
        0 | 1 => "a".into(),
        2 => "b".into(),
        3 => ".".into(),
        4 => "[ab]".into(),
        5 => "[^a]".into(),
        6 => "é".into(),
        7 => r"\w".into(),
        8 | 9 => {
            *grupos += 1;
            format!("({})", alt(s, prof + 1, grupos))
        }
        10 => format!("(?:{})", alt(s, prof + 1, grupos)),
        11 => format!("(?={})", alt(s, prof + 1, grupos)),
        12 => format!("(?!{})", alt(s, prof + 1, grupos)),
        13 => if *grupos > 0 { format!(r"\{}", 1 + s.n(*grupos)) } else { "b".into() },
        _ => ["^", "$", r"\b", r"\B"][s.n(4)].into(),
    };
    let repetivel = !(a.starts_with("(?=") || a.starts_with("(?!") || ["^", "$", r"\b", r"\B"].contains(&a.as_str()));
    if !repetivel {
        return a;
    }
    let q = ["", "", "", "*", "+", "?", "*?", "+?", "??", "{0,2}", "{2}", "{0}", "{1,3}?", "{2,}"][s.n(14)];
    if !q.is_empty() && *grupos > antes {
        GRUPO_REPETIDO.set(true);
    }
    a + q
}

fn seq(s: &mut Sorteio, prof: usize, grupos: &mut usize) -> String {
    (0..s.n(4)).map(|_| atomo(s, prof, grupos)).collect()
}

fn alt(s: &mut Sorteio, prof: usize, grupos: &mut usize) -> String {
    let mut x = seq(s, prof, grupos);
    if s.n(4) == 0 {
        x += "|";
        x += &seq(s, prof, grupos);
    }
    x
}

fn texto(s: &mut Sorteio) -> String {
    (0..s.n(9)).map(|_| ['a', 'a', 'b', 'é', ' ', '\n'][s.n(6)]).collect()
}

/// Diferencial contra a versão recursiva: onde as duas respondem, a resposta tem de ser a mesma.
/// Exceção de propósito: a versão antiga não zerava os grupos a cada volta de uma repetição (ver
/// `grupo_dentro_de_repeticao_zera_a_cada_volta`). Com grupo dentro de repetição, compara-se só o
/// trecho casado; e se ainda há `\n`, nem isso (o `\n` vê o grupo zerado e o trecho muda).
#[test]
fn diferencial_contra_a_versao_recursiva() {
    let mut s = Sorteio(0x9e3779b97f4a7c15);
    let mut diferentes = Vec::new();
    for k in 0..120_000 {
        let mut g = 0;
        GRUPO_REPETIDO.set(false);
        let p = alt(&mut s, 0, &mut g);
        let repetido = GRUPO_REPETIDO.get();
        if repetido && p.as_bytes().windows(2).any(|w| w[0] == b'\\' && w[1].is_ascii_digit()) {
            continue;
        }
        // Um terço com texto mais longo (até 24 caracteres).
        let t = if k % 3 == 0 { texto(&mut s) + &texto(&mut s) + &texto(&mut s) } else { texto(&mut s) };
        let (n, v) = (novo(&p, &t), velho(&p, &t));
        if let (Err(ErroRegex::Demorada), Some(v)) = (&n, &v) {
            diferentes.push(format!("/{p}/ em {t:?}: novo Demorada, antigo {v:?}"));
        }
        let (Ok(n), Some(v)) = (n, v) else { continue };
        let so_trecho = |r: &Res| r.as_ref().map(|c| (c.0, c.1));
        if if repetido { so_trecho(&n) != so_trecho(&v) } else { n != v } {
            diferentes.push(format!("/{p}/ em {t:?}: novo {n:?}, antigo {v:?}"));
        }
    }
    assert!(diferentes.is_empty(), "{} divergências:\n{}", diferentes.len(), diferentes[..diferentes.len().min(20)].join("\n"));
}

/// Casos-limite com a resposta do Node (`new RegExp(p, 'd').exec(t)`, posições e grupos).
#[test]
fn casos_limite_como_o_javascript() {
    let casos: &[(&str, &str, Res)] = &[
        ("(a|ab)(c|bcd)(d*)", "abcd", Some((0,4,vec![Some((0,1)),Some((1,4)),Some((4,4))]))),
        ("(a+)+b", "aaab", Some((0,4,vec![Some((0,3))]))),
        ("(a)?b", "b", Some((0,1,vec![None]))),
        ("(a|b)\\1", "abb", Some((1,3,vec![Some((1,2))]))),
        ("(?:(a)|b)\\1", "ba", Some((0,1,vec![None]))),
        ("(a*)b\\1", "aabaa", Some((0,5,vec![Some((0,2))]))),
        ("(a|ab)\\1c", "ababc", Some((0,5,vec![Some((0,2))]))),
        ("^(a+)\\1$", "aaaa", Some((0,4,vec![Some((0,2))]))),
        ("(a)|(b)", "b", Some((0,1,vec![None,Some((0,1))]))),
        ("(?:(a)x|(a)y)", "ay", Some((0,2,vec![None,Some((0,1))]))),
        ("a{0,0}b", "ab", Some((1,2,vec![]))),
        ("a{0}", "aaa", Some((0,0,vec![]))),
        ("(ab){0,1}c", "abc", Some((0,3,vec![Some((0,2))]))),
        ("a*?b", "aaab", Some((0,4,vec![]))),
        ("a+?", "aaa", Some((0,1,vec![]))),
        ("a??b", "ab", Some((0,2,vec![]))),
        ("a{2,5}?", "aaaaaa", Some((0,2,vec![]))),
        ("(a{2,5}?)b", "aaaab", Some((0,5,vec![Some((0,4))]))),
        ("(a*)*", "aaa", Some((0,3,vec![Some((0,3))]))),
        ("(a?)+", "aa", Some((0,2,vec![Some((1,2))]))),
        ("(|a)+", "aa", Some((0,2,vec![Some((1,2))]))),
        ("(?:)*", "x", Some((0,0,vec![]))),
        ("(a{2}){3}", "aaaaaaa", Some((0,6,vec![Some((4,6))]))),
        ("(a*)+b", "aab", Some((0,3,vec![Some((0,2))]))),
        ("(a|)*b", "aab", Some((0,3,vec![Some((1,2))]))),
        ("(a?){2}", "a", Some((0,1,vec![Some((1,1))]))),
        ("(a*?)*b", "aab", Some((0,3,vec![Some((1,2))]))),
        ("(a*)*?b", "aab", Some((0,3,vec![Some((0,2))]))),
        ("(?:a|b)*?c", "abc", Some((0,3,vec![]))),
        ("^.é$", "aé", Some((0,2,vec![]))),
        (".+", "a\nb", Some((0,1,vec![]))),
        ("[^a]+", "açãõ", Some((1,4,vec![]))),
        ("\\w+", "çab", Some((1,3,vec![]))),
        ("é+", "éé", Some((0,2,vec![]))),
        ("a.c", "a\nc a c abc", Some((8,11,vec![]))),
        ("[^\\n]+", "x\ny", Some((0,1,vec![]))),
        ("\\d{2,}", "1 22 333", Some((2,4,vec![]))),
        ("\\D+", "12ab34", Some((2,4,vec![]))),
        ("$", "abc", Some((3,3,vec![]))),
        ("^", "abc", Some((0,0,vec![]))),
        ("x*$", "abxx", Some((2,4,vec![]))),
        ("(?=(a+))a*b\\1", "baaabac", Some((3,6,vec![Some((3,4))]))),
        ("(?!(a)b)\\w", "abac", Some((1,2,vec![None]))),
        ("(?=a)", "bab", Some((1,1,vec![]))),
        ("^$", "", Some((0,0,vec![]))),
        ("\\bx\\b", "axb x", Some((4,5,vec![]))),
        ("\\Bx\\B", "axb x", Some((1,2,vec![]))),
        ("(?=(\\w))(?!\\1a)\\w", "aab", Some((1,2,vec![Some((1,2))]))),
        ("(?:a(?=(b))|a(?=(c)))+", "acab", Some((0,1,vec![None,Some((1,2))]))),
        ("(a)(?=\\1)", "aa", Some((0,1,vec![Some((0,1))]))),
        ("(.)\\1+", "abbbc", Some((1,4,vec![Some((1,2))]))),
        ("(a)|b", "b", Some((0,1,vec![None]))),
        ("(z)?(?:\\1x)", "x", Some((0,1,vec![None]))),
        ("([ab])*?c", "abc", Some((0,3,vec![Some((1,2))]))),
        ("(?:(?:a)*b)*c", "aababc", Some((0,6,vec![]))),
        ("(a+|b+)*c", "aabbc", Some((0,5,vec![Some((2,4))]))),
        ("(a{1,2}){2}", "aaa", Some((0,3,vec![Some((2,3))]))),
        ("\\b", "é a", Some((2,2,vec![]))),
        ("[à-ú]+", "xàéúy", Some((1,4,vec![]))),
    ];
    let mut erradas = Vec::new();
    for (p, t, esperado) in casos {
        let obtido = novo(p, t);
        if obtido.as_ref() != Ok(esperado) {
            erradas.push(format!("/{p}/ em {t:?}: esperado {esperado:?}, obtido {obtido:?}"));
        }
    }
    assert!(erradas.is_empty(), "\n{}", erradas.join("\n"));
}

/// Era bug (já existia antes de df6ef90, as duas versões erram igual): no JavaScript, cada volta de
/// uma repetição zera os grupos que estão dentro dela (RepeatMatcher, passo 4 da especificação).
/// Aqui o grupo da volta anterior fica, e o `\1` dentro da repetição enxerga a volta anterior.
#[test]
fn grupo_dentro_de_repeticao_zera_a_cada_volta() {
    let casos: &[(&str, &str, Res)] = &[
        ("((a)|b)+", "ab", Some((0, 2, vec![Some((1, 2)), None]))),
        ("((a)|b){2}", "ab", Some((0, 2, vec![Some((1, 2)), None]))),
        ("(?:(a)|(b))+", "ab", Some((0, 2, vec![None, Some((1, 2))]))),
        ("(?:(a)|b)*", "ab", Some((0, 2, vec![None]))),
        // O `\1` da segunda volta é vazio no JavaScript: casa "aaa" com o grupo "a".
        ("(a\\1)+", "aaa", Some((0, 3, vec![Some((2, 3))]))),
    ];
    let mut erradas = Vec::new();
    for (p, t, esperado) in casos {
        let obtido = novo(p, t);
        if obtido.as_ref() != Ok(esperado) {
            erradas.push(format!("/{p}/ em {t:?}: esperado {esperado:?}, obtido {obtido:?}"));
        }
    }
    assert!(erradas.is_empty(), "\n{}", erradas.join("\n"));
}

/// Era bug menor (já existia): o Anexo B do JavaScript aceita quantificar um lookahead
/// (`/(?=(a))?b/.exec("b")` dá `["b", undefined]`); aqui é erro de sintaxe e a função dá `#VALUE!`.
#[test]
fn lookahead_quantificado_como_no_anexo_b() {
    assert_eq!(novo("(?=(a))?b", "b"), Ok(Some((0, 1, vec![None]))));
    assert_eq!(novo("(?=a)*b", "b"), Ok(Some((0, 1, vec![]))));
}

/// Era bug (limite do teto de passos, a versão anterior errava antes ainda): o passo é contado no
/// casamento inteiro, somando todos os inícios, então `.*x` sem `x` é quadrático e passa do teto
/// com ~2.300 caracteres. O JavaScript diz "não casa"; aqui vira `Demorada` (`#VALUE!`).
#[test]
fn ponto_estrela_sem_casamento_em_texto_longo_nao_e_demorada() {
    let longo = "a".repeat(32_767);
    for p in [".*x", ".*?x", r"\w+x", "a+b"] {
        assert_eq!(Regex::new(p).unwrap().procura(&longo), Ok(None), "/{p}/ em 32.767 'a'");
    }
    assert_eq!(Regex::new(".*x").unwrap().procura(&"a".repeat(2_500)), Ok(None), "2.500 'a'");
}

#[test]
fn texto_longo_casa_sem_pilha_do_sistema() {
    let r = std::thread::Builder::new()
        .stack_size(256 << 10)
        .spawn(|| {
            let longo = "a".repeat(32_766) + "x";
            let ab = "ab".repeat(16_383);
            let fim = |p: &str, t: &str| Regex::new(p).unwrap().procura(t).map(|c| c.map(|c| (c.inicio, c.fim, c.grupos.get(1).copied().flatten())));
            vec![
                fim(".*", &longo),
                fim("(.)*", &longo),
                fim("(?:a|b)*", &ab),
                fim(".*?x", &longo),
                fim("^(a|b)*?x$", &longo),
                fim("(?=(a*))\\1x", &longo),
            ]
        })
        .unwrap()
        .join()
        .expect("não pode estourar a pilha");
    assert_eq!(r[0], Ok(Some((0, 32_767, None))));
    assert_eq!(r[1], Ok(Some((0, 32_767, Some((32_766, 32_767))))));
    assert_eq!(r[2], Ok(Some((0, 32_766, None))));
    assert_eq!(r[3], Ok(Some((0, 32_767, None))));
    assert_eq!(r[4], Ok(Some((0, 32_767, Some((32_765, 32_766))))));
    assert_eq!(r[5], Ok(Some((0, 32_767, Some((0, 32_766))))));
}

#[test]
fn patologica_para_no_teto_e_rapido() {
    // O "b" na frente: sem nenhum "b" no texto, a resposta "não casa" sai sem procurar.
    let t = "b".to_string() + &"a".repeat(40);
    for (p, t) in [("(a+)+b$", t.clone()), ("(a*)*b$", t.clone()), ("(a|a)*b$", t.clone()), ("(?:a|aa)+$", "a".repeat(60) + "b"), ("((a+)\\2)+b$", t)] {
        let i = std::time::Instant::now();
        assert_eq!(Regex::new(p).unwrap().procura(&t), Err(ErroRegex::Demorada), "/{p}/");
        assert!(i.elapsed() < std::time::Duration::from_secs(3), "/{p}/ levou {:?}", i.elapsed());
    }
}

/// `replace` global do JavaScript, conferido no Node.
#[test]
fn troca_com_casamento_vazio_como_o_javascript() {
    let casos = [
        ("a*", "baaac", "-", "-b--c-"),
        ("(?:)", "abc", "-", "-a-b-c-"),
        ("\\b", "ab cd", "|", "|ab| |cd|"),
        ("$", "abc", "!", "abc!"),
        ("^", "abc", "!", "!abc"),
        ("a*?", "aa", "-", "-a-a-"),
        ("(a)|b", "ab", "[$1]", "[a][]"),
        ("ã*", "ação", "_", "_a_ç__o_"),
        // O JavaScript sem `u` partiria o emoji em duas metades; aqui ele fica inteiro (de propósito).
        ("x?", "😀", "-", "-😀-"),
        ("(?=a)", "baa", "|", "b|a|a"),
    ];
    for (p, t, troca, esperado) in casos {
        assert_eq!(Regex::new(p).unwrap().troca_todos(t, troca).unwrap(), esperado, "/{p}/g em {t:?}");
    }
}
