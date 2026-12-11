//! Expressão regular escrita à mão, para `REGEXEXTRAIR`, `REGEXCORRESP` e
//! `REGEXSUBSTITUIR`.
//!
//! O TypeScript usava o `RegExp` do navegador. O `sheet-core` não ganha
//! dependência (regra 11), então o que se usa numa planilha veio para cá, com
//! a semântica do JavaScript sem bandeira nenhuma (o TypeScript não passava
//! `i` nem `m`). A exceção é o `[i]` do `REGEXTESTE` sem diferenciar maiúsculas
//! ([`Regex::new_sem_caixa`]), que compara como o `Canonicalize` do JS sem `u`.
//! O que se aceita:
//!
//! - literais, `.` (tudo menos quebra de linha), `^` e `$` do texto inteiro;
//! - classes `[a-z0-9_]`, `[^...]`, e os atalhos `\d \w \s \D \W \S`;
//! - `\b` e `\B`, com a "letra" do JavaScript (`[A-Za-z0-9_]`);
//! - grupos `( )`, `(?: )` e `(?<nome> )` — o nome é aceito e ignorado;
//! - alternativa `|`, quantificadores `* + ? {n} {n,} {n,m}` e as versões
//!   preguiçosas com `?`;
//! - referência a grupo `\1`…`\9` e lookahead `(?= )` e `(?! )` (também
//!   quantificado, como no Anexo B).
//!
//! **Não há lookbehind** (`(?<= )`, `(?<! )`): a expressão é recusada, e a
//! função dá `#VALUE!` — onde o navegador aceitaria. É a única diferença
//! conhecida, e está travada por teste.
//!
//! O casamento é por retrocesso (numa pilha no heap, com teto [`TETO_DA_PILHA`]),
//! como o do JavaScript, então a resposta é a
//! mesma (o casamento mais à esquerda, e entre as alternativas, a primeira que
//! casa). Uma expressão patológica, que no navegador travaria a aba, aqui para
//! num teto de passos e vira erro — ver [`LIMITE_DE_PASSOS`].

/// Quantos passos o casamento pode dar antes de desistir. Uma expressão como
/// `(a+)+b` contra trinta `a` levaria bilhões de passos: o navegador trava, e
/// aqui a função devolve erro.
const LIMITE_DE_PASSOS: u64 = 5_000_000;

/// Piso do teto da pilha de retrocesso, em entradas de 16 bytes (16 MB). O teto de verdade cresce
/// com a expressão, não com o texto: ver [`Regex::teto_da_pilha`].
const PISO_DA_PILHA: usize = 1 << 20;

/// Teto absoluto da pilha (64 MB): expressão enorme em texto enorme vira `Demorada` aqui. Os dez
/// grupos aninhados numa repetição em 32.767 caracteres usam uns 1,1 milhão. Um pouco abaixo da
/// potência de 2, para o `Vec` não dobrar para 128 MB por causa das últimas entradas.
const TETO_DA_PILHA: usize = (1 << 22) - 4096;

/// O maior texto de célula (o do Excel): o teto da pilha é feito para nunca cortar um deles.
const TEXTO_DE_CELULA: usize = 32_768;

#[derive(Clone, Debug)]
enum Item {
    Char(char),
    Range(char, char),
    Digito(bool),
    Palavra(bool),
    Espaco(bool),
    /// Sem distinção de maiúsculas (bandeira `i` do JavaScript): o caractere serve se algum
    /// membro da classe tem a mesma forma canônica ([`canonico`]) que ele.
    SemCaixa(Vec<Item>),
}

#[derive(Clone, Debug)]
enum No {
    Vazio,
    Char(char),
    Qualquer,
    Classe { itens: Vec<Item>, negada: bool },
    Inicio,
    Fim,
    Borda(bool),
    Grupo { dentro: Box<No>, captura: Option<usize> },
    Seq(Vec<No>),
    Alt(Vec<No>),
    Repete { dentro: Box<No>, min: usize, max: Option<usize>, guloso: bool },
    Retorno(usize),
    Adiante { dentro: Box<No>, negado: bool },
}

/// Uma expressão já compilada.
#[derive(Clone, Debug)]
pub struct Regex {
    prog: Vec<Instr>,
    grupos: usize,
    /// Quantas repetições gerais (com contador próprio) o programa tem.
    reps: usize,
    /// Caracteres que todo casamento contém: se um falta no texto, não casa, sem procurar. Com
    /// a bandeira `i`, na forma canônica.
    exige: Vec<char>,
    sem_caixa: bool,
}

/// Um casamento: o trecho inteiro e os grupos, em posições de CARACTERE.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Casamento {
    pub inicio: usize,
    pub fim: usize,
    pub grupos: Vec<Option<(usize, usize)>>,
}

/// Por que a expressão não serve.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ErroRegex {
    Sintaxe(String),
    /// Passou do [`LIMITE_DE_PASSOS`].
    Demorada,
}

// ------------------------------------------------------------------- análise

struct Analisador {
    c: Vec<char>,
    i: usize,
    grupos: usize,
}

fn erro<T>(msg: &str) -> Result<T, ErroRegex> {
    Err(ErroRegex::Sintaxe(crate::tr!(msg)))
}

impl Analisador {
    fn espia(&self) -> Option<char> {
        self.c.get(self.i).copied()
    }

    fn alternativa(&mut self) -> Result<No, ErroRegex> {
        let mut ramos = vec![self.sequencia()?];
        while self.espia() == Some('|') {
            self.i += 1;
            ramos.push(self.sequencia()?);
        }
        Ok(if ramos.len() == 1 { ramos.pop().unwrap() } else { No::Alt(ramos) })
    }

    fn sequencia(&mut self) -> Result<No, ErroRegex> {
        let mut itens = Vec::new();
        while let Some(ch) = self.espia() {
            if ch == '|' || ch == ')' {
                break;
            }
            let atomo = self.atomo()?;
            let atomo = self.quantificador(atomo)?;
            itens.push(atomo);
        }
        Ok(match itens.len() {
            0 => No::Vazio,
            1 => itens.pop().unwrap(),
            _ => No::Seq(itens),
        })
    }

    /// Lê `{n}`, `{n,}` ou `{n,m}` a partir de `self.i` (no `{`). Devolve
    /// `None` sem mexer na posição quando não é quantificador — aí o `{` é um
    /// caractere comum, como no JavaScript sem a bandeira `u`.
    fn chaves(&mut self) -> Option<(usize, Option<usize>)> {
        let inicio = self.i;
        let mut j = self.i + 1;
        let numero = |j: &mut usize, c: &[char]| -> Option<usize> {
            let k = *j;
            while *j < c.len() && c[*j].is_ascii_digit() {
                *j += 1;
            }
            if *j == k {
                None
            } else {
                c[k..*j].iter().collect::<String>().parse().ok()
            }
        };
        let min = numero(&mut j, &self.c)?;
        let max = if self.c.get(j) == Some(&',') {
            j += 1;
            if self.c.get(j) == Some(&'}') { None } else { Some(numero(&mut j, &self.c)?) }
        } else {
            Some(min)
        };
        if self.c.get(j) != Some(&'}') {
            self.i = inicio;
            return None;
        }
        self.i = j + 1;
        Some((min, max))
    }

    fn quantificador(&mut self, atomo: No) -> Result<No, ErroRegex> {
        let (min, max) = match self.espia() {
            Some('*') => {
                self.i += 1;
                (0, None)
            }
            Some('+') => {
                self.i += 1;
                (1, None)
            }
            Some('?') => {
                self.i += 1;
                (0, Some(1))
            }
            Some('{') => match self.chaves() {
                Some(q) => q,
                None => return Ok(atomo),
            },
            _ => return Ok(atomo),
        };
        if let Some(m) = max {
            if m < min {
                return erro("números fora de ordem no quantificador");
            }
        }
        // O lookahead pode ser repetido (Anexo B do JavaScript): como não anda, vale 0 ou 1 vez.
        if matches!(atomo, No::Inicio | No::Fim | No::Borda(_)) {
            return erro("nada para repetir");
        }
        let guloso = if self.espia() == Some('?') {
            self.i += 1;
            false
        } else {
            true
        };
        Ok(No::Repete { dentro: Box::new(atomo), min, max, guloso })
    }

    fn atomo(&mut self) -> Result<No, ErroRegex> {
        let ch = self.espia().unwrap();
        self.i += 1;
        match ch {
            '.' => Ok(No::Qualquer),
            '^' => Ok(No::Inicio),
            '$' => Ok(No::Fim),
            '*' | '+' | '?' => erro("nada para repetir"),
            '{' => {
                // `{2}` sozinho repetiria nada; `{a` é só um caractere.
                self.i -= 1;
                if self.chaves().is_some() {
                    return erro("nada para repetir");
                }
                self.i += 1;
                Ok(No::Char('{'))
            }
            '[' => self.classe(),
            '(' => self.grupo(),
            ')' => erro("parêntese fechado sem abrir"),
            '\\' => self.escape_fora(),
            c => Ok(No::Char(c)),
        }
    }

    fn grupo(&mut self) -> Result<No, ErroRegex> {
        let mut captura = true;
        if self.espia() == Some('?') {
            self.i += 1;
            match self.espia() {
                Some(':') => {
                    self.i += 1;
                    captura = false;
                }
                Some('=') | Some('!') => {
                    let negado = self.espia() == Some('!');
                    self.i += 1;
                    let dentro = self.alternativa()?;
                    self.fecha()?;
                    return Ok(No::Adiante { dentro: Box::new(dentro), negado });
                }
                Some('<') => {
                    self.i += 1;
                    if matches!(self.espia(), Some('=') | Some('!')) {
                        return erro("lookbehind não é aceito aqui");
                    }
                    // Grupo com nome: o nome é lido e ignorado.
                    while let Some(c) = self.espia() {
                        self.i += 1;
                        if c == '>' {
                            break;
                        }
                        if !(c.is_alphanumeric() || c == '_' || c == '$') {
                            return erro("nome de grupo inválido");
                        }
                    }
                }
                _ => return erro("grupo inválido"),
            }
        }
        let indice = if captura {
            self.grupos += 1;
            Some(self.grupos)
        } else {
            None
        };
        let dentro = self.alternativa()?;
        self.fecha()?;
        Ok(No::Grupo { dentro: Box::new(dentro), captura: indice })
    }

    fn fecha(&mut self) -> Result<(), ErroRegex> {
        if self.espia() != Some(')') {
            return erro("parêntese aberto sem fechar");
        }
        self.i += 1;
        Ok(())
    }

    /// `\x` fora de classe.
    fn escape_fora(&mut self) -> Result<No, ErroRegex> {
        let Some(c) = self.espia() else { return erro("barra no fim da expressão") };
        self.i += 1;
        Ok(match c {
            'd' => No::Classe { itens: vec![Item::Digito(true)], negada: false },
            'D' => No::Classe { itens: vec![Item::Digito(true)], negada: true },
            'w' => No::Classe { itens: vec![Item::Palavra(true)], negada: false },
            'W' => No::Classe { itens: vec![Item::Palavra(true)], negada: true },
            's' => No::Classe { itens: vec![Item::Espaco(true)], negada: false },
            'S' => No::Classe { itens: vec![Item::Espaco(true)], negada: true },
            'b' => No::Borda(true),
            'B' => No::Borda(false),
            '1'..='9' => No::Retorno(c as usize - '0' as usize),
            _ => No::Char(self.escape_literal(c)?),
        })
    }

    /// O caractere que um escape comum representa (`\n`, `\x41`, `\.`...).
    fn escape_literal(&mut self, c: char) -> Result<char, ErroRegex> {
        let hexa = |a: &mut Analisador, n: usize| -> Option<char> {
            let s: String = a.c.get(a.i..a.i + n)?.iter().collect();
            let v = u32::from_str_radix(&s, 16).ok()?;
            a.i += n;
            char::from_u32(v)
        };
        Ok(match c {
            'n' => '\n',
            't' => '\t',
            'r' => '\r',
            'f' => '\u{c}',
            'v' => '\u{b}',
            '0' => '\0',
            // Sem os dígitos, `\x` e `\u` são a própria letra (JavaScript
            // sem a bandeira `u`).
            'x' => hexa(self, 2).unwrap_or('x'),
            'u' => hexa(self, 4).unwrap_or('u'),
            outro => outro,
        })
    }

    fn classe(&mut self) -> Result<No, ErroRegex> {
        let negada = if self.espia() == Some('^') {
            self.i += 1;
            true
        } else {
            false
        };
        let mut itens = Vec::new();
        loop {
            let Some(c) = self.espia() else { return erro("colchete aberto sem fechar") };
            self.i += 1;
            if c == ']' {
                break;
            }
            let inicio = if c == '\\' {
                let Some(e) = self.espia() else { return erro("barra no fim da expressão") };
                self.i += 1;
                match e {
                    'd' => {
                        itens.push(Item::Digito(true));
                        continue;
                    }
                    'D' => {
                        itens.push(Item::Digito(false));
                        continue;
                    }
                    'w' => {
                        itens.push(Item::Palavra(true));
                        continue;
                    }
                    'W' => {
                        itens.push(Item::Palavra(false));
                        continue;
                    }
                    's' => {
                        itens.push(Item::Espaco(true));
                        continue;
                    }
                    'S' => {
                        itens.push(Item::Espaco(false));
                        continue;
                    }
                    // Dentro de classe, `\b` é o backspace.
                    'b' => '\u{8}',
                    outro => self.escape_literal(outro)?,
                }
            } else {
                c
            };
            // `a-z` é faixa; `-` no começo ou no fim é o próprio hífen.
            if self.espia() == Some('-') && self.c.get(self.i + 1).is_some_and(|&n| n != ']') {
                self.i += 1;
                let mut fim = self.espia().unwrap();
                self.i += 1;
                if fim == '\\' {
                    let Some(e) = self.espia() else { return erro("barra no fim da expressão") };
                    self.i += 1;
                    fim = self.escape_literal(e)?;
                }
                if fim < inicio {
                    return erro("faixa fora de ordem na classe");
                }
                itens.push(Item::Range(inicio, fim));
            } else {
                itens.push(Item::Char(inicio));
            }
        }
        Ok(No::Classe { itens, negada })
    }
}

// ------------------------------------------------------------------ casamento

fn eh_palavra(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// O `\s` do JavaScript: os espaços Unicode mais o BOM.
fn eh_espaco(c: char) -> bool {
    c.is_whitespace() || c == '\u{feff}'
}

/// O `Canonicalize` do JavaScript com a bandeira `i` e sem `u`: a maiúscula do caractere, se for
/// um só caractere de 16 bits e não levar um não-ASCII para o ASCII (assim o K do Kelvin não casa
/// "k", e o "ß", cuja maiúscula é "SS", fica como está).
fn canonico(c: char) -> char {
    if c.is_ascii() {
        return c.to_ascii_uppercase();
    }
    let mut u = c.to_uppercase();
    match (u.next(), u.next()) {
        (Some(x), None) if !x.is_ascii() && (x as u32) < 0x1_0000 && (c as u32) < 0x1_0000 => x,
        _ => c,
    }
}

/// `(canônico, caractere)` de todo caractere de 16 bits cuja forma canônica é outra, por canônico:
/// o inverso do [`canonico`], para as classes (`[σ]` casa "Σ" e "ς"). Feita no primeiro uso.
fn tabela_canonica() -> &'static [(char, char)] {
    static T: std::sync::OnceLock<Vec<(char, char)>> = std::sync::OnceLock::new();
    T.get_or_init(|| {
        let mut t: Vec<(char, char)> =
            (0..0x1_0000u32).filter_map(char::from_u32).filter_map(|m| Some((canonico(m), m)).filter(|&(k, m)| k != m)).collect();
        t.sort_unstable();
        t
    })
}

fn quebra_de_linha(c: char) -> bool {
    matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}')
}

impl Item {
    fn casa(&self, c: char) -> bool {
        match *self {
            Item::Char(x) => c == x,
            Item::Range(a, b) => a <= c && c <= b,
            Item::Digito(sim) => c.is_ascii_digit() == sim,
            Item::Palavra(sim) => eh_palavra(c) == sim,
            Item::Espaco(sim) => eh_espaco(c) == sim,
            Item::SemCaixa(ref itens) => {
                // Os membros possíveis: todo caractere cuja forma canônica é a de `c`.
                let cc = canonico(c);
                let t = tabela_canonica();
                let i = t.partition_point(|&(k, _)| k < cc);
                let mesmos = t[i..].iter().take_while(|&&(k, _)| k == cc).map(|&(_, m)| m);
                let mut candidatos = (canonico(cc) == cc).then_some(cc).into_iter().chain(mesmos);
                candidatos.any(|m| itens.iter().any(|it| it.casa(m)))
            }
        }
    }
}

type Grupos = Vec<Option<(usize, usize)>>;

/// O programa que a máquina roda: a árvore achatada em instruções, com saltos.
#[derive(Clone, Debug)]
enum Instr {
    Char(char),
    Qualquer,
    Classe { itens: Vec<Item>, negada: bool },
    Inicio,
    Fim,
    Borda(bool),
    /// Começo e fim do grupo de captura `n`.
    AbreGrupo(usize),
    FechaGrupo(usize),
    Retorno(usize),
    /// Segue adiante; se falhar, tenta a partir do alvo (a próxima alternativa).
    Ramo(usize),
    Salta(usize),
    /// Repetição geral `r`: zera o contador, decide entre mais uma volta (`corpo`, logo depois) e a
    /// `saida`, marca onde a volta começou e, no fim da volta, confere que ela andou.
    RepZera(usize),
    RepCabeca { r: usize, min: usize, max: Option<usize>, guloso: bool, saida: usize },
    /// Entra numa volta da repetição `r` e zera os grupos `grupos.0..grupos.1` do corpo, como o
    /// JavaScript faz a cada volta (RepeatMatcher, passo 4).
    RepEntra { r: usize, grupos: (usize, usize) },
    RepVolta { r: usize, min: usize, cabeca: usize },
    /// Repetição gulosa de um caractere só (`.*`, `\d+`, `[a-z]{2,5}`): avança em laço e, no
    /// retrocesso, devolve um caractere por vez. Não tem grupo dentro nem casa o vazio.
    Simples { um: Box<Instr>, min: usize, max: Option<usize> },
    /// Lookahead: o corpo vem logo depois e termina em `Casou`; segue em `depois`.
    Adiante { negado: bool, depois: usize },
    Casou,
}

impl Instr {
    /// O caractere serve para `Char`, `Qualquer` ou `Classe`?
    fn casa_um(&self, c: char) -> bool {
        match self {
            Instr::Char(x) => c == *x,
            Instr::Qualquer => !quebra_de_linha(c),
            Instr::Classe { itens, negada } => itens.iter().any(|it| it.casa(c)) != *negada,
            _ => false,
        }
    }
}

struct Compilador {
    prog: Vec<Instr>,
    reps: usize,
    /// Bandeira `i`: caractere e classe viram classe com [`Item::SemCaixa`].
    sem_caixa: bool,
}

impl Compilador {
    fn poe(&mut self, i: Instr) -> usize {
        self.prog.push(i);
        self.prog.len() - 1
    }

    fn emite(&mut self, no: &No) {
        match no {
            No::Vazio => {}
            No::Char(c) if self.sem_caixa => _ = self.poe(Instr::Classe { itens: vec![Item::SemCaixa(vec![Item::Char(*c)])], negada: false }),
            No::Classe { itens, negada } if self.sem_caixa => _ = self.poe(Instr::Classe { itens: vec![Item::SemCaixa(itens.clone())], negada: *negada }),
            No::Char(c) => _ = self.poe(Instr::Char(*c)),
            No::Qualquer => _ = self.poe(Instr::Qualquer),
            No::Classe { itens, negada } => _ = self.poe(Instr::Classe { itens: itens.clone(), negada: *negada }),
            No::Inicio => _ = self.poe(Instr::Inicio),
            No::Fim => _ = self.poe(Instr::Fim),
            No::Borda(sim) => _ = self.poe(Instr::Borda(*sim)),
            No::Retorno(n) => _ = self.poe(Instr::Retorno(*n)),
            No::Grupo { dentro, captura: Some(n) } => {
                self.poe(Instr::AbreGrupo(*n));
                self.emite(dentro);
                self.poe(Instr::FechaGrupo(*n));
            }
            No::Grupo { dentro, captura: None } => self.emite(dentro),
            No::Seq(itens) => itens.iter().for_each(|n| self.emite(n)),
            No::Alt(ramos) => {
                let mut saltos = Vec::new();
                for (k, ramo) in ramos.iter().enumerate() {
                    if k + 1 == ramos.len() {
                        self.emite(ramo);
                        break;
                    }
                    let ramo_ = self.poe(Instr::Ramo(0));
                    self.emite(ramo);
                    saltos.push(self.poe(Instr::Salta(0)));
                    self.prog[ramo_] = Instr::Ramo(self.prog.len());
                }
                let fim = self.prog.len();
                for s in saltos {
                    self.prog[s] = Instr::Salta(fim);
                }
            }
            No::Repete { dentro, min, max, guloso } => {
                let (min, max) = (*min, *max);
                if *guloso && matches!(**dentro, No::Char(_) | No::Qualquer | No::Classe { .. }) {
                    let i = self.prog.len();
                    self.emite(dentro);
                    let um = Box::new(self.prog.pop().unwrap());
                    debug_assert_eq!(self.prog.len(), i);
                    self.poe(Instr::Simples { um, min, max });
                    return;
                }
                let r = self.reps;
                self.reps += 1;
                self.poe(Instr::RepZera(r));
                let cabeca = self.poe(Instr::RepCabeca { r, min, max, guloso: *guloso, saida: 0 });
                let entra = self.poe(Instr::RepEntra { r, grupos: (0, 0) });
                self.emite(dentro);
                // Os grupos do corpo têm números seguidos (a análise numera na ordem).
                let ns = self.prog[entra..].iter().filter_map(|i| if let Instr::AbreGrupo(n) = i { Some(*n) } else { None });
                let grupos = ns.fold(None, |f: Option<(usize, usize)>, n| Some(f.map_or((n, n + 1), |(a, b)| (a.min(n), b.max(n + 1)))));
                self.prog[entra] = Instr::RepEntra { r, grupos: grupos.unwrap_or((0, 0)) };
                self.poe(Instr::RepVolta { r, min, cabeca });
                let saida = self.prog.len();
                if let Instr::RepCabeca { saida: s, .. } = &mut self.prog[cabeca] {
                    *s = saida;
                }
            }
            No::Adiante { dentro, negado } => {
                let a = self.poe(Instr::Adiante { negado: *negado, depois: 0 });
                self.emite(dentro);
                self.poe(Instr::Casou);
                self.prog[a] = Instr::Adiante { negado: *negado, depois: self.prog.len() };
            }
        }
    }
}

/// O que fica na pilha de retrocesso: um ponto de retorno, ou o valor antigo de um registro, a
/// restaurar quando o retrocesso passar por ele.
///
/// Tudo em `u32` (16 bytes por entrada, em vez de 40): texto de mais de 4 bilhões de caracteres
/// não cabe na memória mesmo. O grupo vazio é `NENHUM` no começo.
enum Volta {
    Tenta { pc: u32, pos: u32 },
    /// De `Instr::Simples`: tenta de novo em `pos - 1`, sem descer de `minimo`.
    Recua { pc: u32, minimo: u32, pos: u32 },
    Grupo(u32, u32, u32),
    Abre(u32, u32),
    Conta(u32, u32),
    Entrou(u32, u32),
}

const NENHUM: u32 = u32::MAX;

impl Volta {
    fn grupo(n: usize, g: Option<(usize, usize)>) -> Volta {
        let (a, b) = g.map_or((NENHUM, 0), |(a, b)| (a as u32, b as u32));
        Volta::Grupo(n as u32, a, b)
    }

    fn tenta(pc: usize, pos: usize) -> Volta {
        Volta::Tenta { pc: pc as u32, pos: pos as u32 }
    }
}

/// Retrocesso com a pilha no heap: o texto longo não gasta a pilha do sistema (só um lookahead
/// dentro de outro aninha uma chamada, e isso é do tamanho da expressão, não do texto).
struct Maquina<'a> {
    prog: &'a [Instr],
    texto: &'a [char],
    passos: u64,
    /// Teto da pilha ([`Regex::teto_da_pilha`]).
    teto: usize,
    /// Bandeira `i`: o `\1` compara pela forma canônica.
    sem_caixa: bool,
    /// Até onde foi o `Instr::Simples` do começo do programa na última vez (o pulo de inícios).
    corrida_fim: usize,
    g: Grupos,
    /// Onde começou o grupo que está aberto.
    abre: Vec<usize>,
    /// Voltas feitas e posição do começo da volta atual, por repetição geral.
    conta: Vec<usize>,
    entrou: Vec<usize>,
    pilha: Vec<Volta>,
}

impl Maquina<'_> {
    /// Roda o programa a partir de `pc` e devolve onde ele chegou ao `Casou`. Na falha, tudo o
    /// que empilhou foi desfeito; no sucesso, o que está acima de onde a pilha estava fica.
    fn executa(&mut self, mut pc: usize, mut pos: usize) -> Result<Option<usize>, ErroRegex> {
        let base = self.pilha.len();
        let prog = self.prog;
        let t = self.texto;
        loop {
            // Conta um passo por nó da expressão visitado, como antes da máquina: a contabilidade
            // (cabeça e entrada da repetição, saltos, fim de grupo) não conta. Todo ciclo passa
            // por `RepVolta`, que conta.
            if !matches!(
                prog[pc],
                Instr::RepCabeca { .. } | Instr::RepEntra { .. } | Instr::Salta(_) | Instr::FechaGrupo(_) | Instr::Casou
            ) {
                self.passos += 1;
                if self.passos > LIMITE_DE_PASSOS {
                    return Err(ErroRegex::Demorada);
                }
            }
            let anda = match &prog[pc] {
                um @ (Instr::Char(_) | Instr::Qualquer | Instr::Classe { .. }) => {
                    if t.get(pos).is_some_and(|&c| um.casa_um(c)) {
                        pos += 1;
                        pc += 1;
                        true
                    } else {
                        false
                    }
                }
                Instr::Inicio => {
                    pc += 1;
                    pos == 0
                }
                Instr::Fim => {
                    pc += 1;
                    pos == t.len()
                }
                Instr::Borda(sim) => {
                    let antes = pos > 0 && eh_palavra(t[pos - 1]);
                    let depois = pos < t.len() && eh_palavra(t[pos]);
                    pc += 1;
                    (antes != depois) == *sim
                }
                Instr::AbreGrupo(n) => {
                    self.pilha.push(Volta::Abre(*n as u32, self.abre[*n] as u32));
                    self.abre[*n] = pos;
                    pc += 1;
                    true
                }
                Instr::FechaGrupo(n) => {
                    self.pilha.push(Volta::grupo(*n, self.g[*n]));
                    self.g[*n] = Some((self.abre[*n], pos));
                    pc += 1;
                    true
                }
                Instr::Retorno(n) => {
                    pc += 1;
                    // Grupo que não casou (ou que não existe) casa com o vazio, como no JavaScript.
                    match self.g.get(*n).copied().flatten() {
                        None => true,
                        Some((a, b)) => {
                            let len = b - a;
                            let ok = pos + len <= t.len()
                                && if self.sem_caixa {
                                    t[a..b].iter().zip(&t[pos..pos + len]).all(|(&x, &y)| canonico(x) == canonico(y))
                                } else {
                                    t[a..b] == t[pos..pos + len]
                                };
                            pos += len;
                            ok
                        }
                    }
                }
                Instr::Ramo(alvo) => {
                    self.pilha.push(Volta::tenta(*alvo, pos));
                    pc += 1;
                    true
                }
                Instr::Salta(alvo) => {
                    pc = *alvo;
                    true
                }
                Instr::RepZera(r) => {
                    self.pilha.push(Volta::Conta(*r as u32, self.conta[*r] as u32));
                    self.conta[*r] = 0;
                    pc += 1;
                    true
                }
                &Instr::RepCabeca { r, min, max, guloso, saida } => {
                    let feitas = self.conta[r];
                    let mais = max.is_none_or(|m| feitas < m);
                    let para = feitas >= min;
                    // Guloso: mais uma volta primeiro, parar fica de reserva. Preguiçoso: o contrário.
                    let (primeiro, reserva) = if guloso { (mais, para) } else { (para, mais) };
                    let (pc_primeiro, pc_reserva) = if guloso { (pc + 1, saida) } else { (saida, pc + 1) };
                    if primeiro {
                        if reserva {
                            self.pilha.push(Volta::tenta(pc_reserva, pos));
                        }
                        pc = pc_primeiro;
                        true
                    } else {
                        pc = pc_reserva;
                        reserva
                    }
                }
                &Instr::RepEntra { r, grupos: (de, ate) } => {
                    self.pilha.push(Volta::Entrou(r as u32, self.entrou[r] as u32));
                    self.entrou[r] = pos;
                    for n in de..ate {
                        if let Some(antes) = self.g[n].take() {
                            self.pilha.push(Volta::grupo(n, Some(antes)));
                        }
                    }
                    pc += 1;
                    true
                }
                &Instr::RepVolta { r, min, cabeca } => {
                    // A volta tem de andar: repetir o vazio para sempre não leva a lugar nenhum
                    // (a mesma regra do JavaScript).
                    if pos == self.entrou[r] && self.conta[r] >= min {
                        false
                    } else if self.pilha.len() > self.teto {
                        // Só a repetição faz a pilha crescer sem limite: o teto é conferido aqui.
                        return Err(ErroRegex::Demorada);
                    } else {
                        self.pilha.push(Volta::Conta(r as u32, self.conta[r] as u32));
                        self.conta[r] += 1;
                        pc = cabeca;
                        true
                    }
                }
                Instr::Simples { um, min, max } => {
                    let teto = max.map_or(t.len(), |m| t.len().min(pos.saturating_add(m)));
                    let mut fim = pos;
                    while fim < teto && um.casa_um(t[fim]) {
                        fim += 1;
                        self.passos += 1;
                    }
                    if self.passos > LIMITE_DE_PASSOS {
                        return Err(ErroRegex::Demorada);
                    }
                    let minimo = pos + min;
                    if pc == 0 {
                        self.corrida_fim = fim;
                    }
                    pc += 1;
                    if fim < minimo {
                        false
                    } else {
                        if fim > minimo {
                            self.pilha.push(Volta::Recua { pc: pc as u32, minimo: minimo as u32, pos: fim as u32 });
                        }
                        pos = fim;
                        true
                    }
                }
                &Instr::Adiante { negado, depois } => {
                    let marca = self.pilha.len();
                    let achou = self.executa(pc + 1, pos)?.is_some();
                    if achou && !negado {
                        // O lookahead não volta atrás (é atômico), mas os grupos que casou lá
                        // dentro ficam, e o que restaurá-los fica na pilha.
                        let mut k = marca;
                        for i in marca..self.pilha.len() {
                            if !matches!(self.pilha[i], Volta::Tenta { .. } | Volta::Recua { .. }) {
                                self.pilha.swap(i, k);
                                k += 1;
                            }
                        }
                        self.pilha.truncate(k);
                    } else if achou {
                        self.desfaz_ate(marca);
                    }
                    pc = depois;
                    achou != negado
                }
                Instr::Casou => return Ok(Some(pos)),
            };
            if anda {
                continue;
            }
            // Falhou: volta ao último ponto de retorno, desfazendo o que passou.
            loop {
                if self.pilha.len() == base {
                    return Ok(None);
                }
                match self.pilha.pop().unwrap() {
                    Volta::Tenta { pc: p, pos: q } => {
                        pc = p as usize;
                        pos = q as usize;
                        break;
                    }
                    Volta::Recua { pc: p, minimo, pos: q } => {
                        let q = q - 1;
                        if q > minimo {
                            self.pilha.push(Volta::Recua { pc: p, minimo, pos: q });
                        }
                        pc = p as usize;
                        pos = q as usize;
                        break;
                    }
                    v => self.desfaz(v),
                }
            }
        }
    }

    fn desfaz(&mut self, v: Volta) {
        match v {
            Volta::Grupo(n, a, b) => self.g[n as usize] = (a != NENHUM).then_some((a as usize, b as usize)),
            Volta::Abre(n, antes) => self.abre[n as usize] = antes as usize,
            Volta::Conta(r, antes) => self.conta[r as usize] = antes as usize,
            Volta::Entrou(r, antes) => self.entrou[r as usize] = antes as usize,
            Volta::Tenta { .. } | Volta::Recua { .. } => {}
        }
    }

    fn desfaz_ate(&mut self, marca: usize) {
        while self.pilha.len() > marca {
            let v = self.pilha.pop().unwrap();
            self.desfaz(v);
        }
    }
}

/// Junta em `out` os caracteres que todo casamento de `no` contém (só os certos: alternativa,
/// lookahead e repetição que pode ser zero ficam de fora).
fn exigidos(no: &No, out: &mut Vec<char>) {
    match no {
        No::Char(c) if !out.contains(c) => out.push(*c),
        No::Grupo { dentro, .. } => exigidos(dentro, out),
        No::Repete { dentro, min, .. } if *min > 0 => exigidos(dentro, out),
        No::Seq(itens) => itens.iter().for_each(|n| exigidos(n, out)),
        _ => {}
    }
}

// ---------------------------------------------------------------- público

impl Regex {
    /// Compila a expressão; erro de sintaxe onde o `new RegExp` lançaria.
    pub fn new(padrao: &str) -> Result<Regex, ErroRegex> {
        Self::compila(padrao, false)
    }

    /// Como a bandeira `i` do JavaScript: compara pela forma canônica ([`canonico`]), caractere a
    /// caractere. O texto vai como está (baixá-lo não é o mesmo: "Σ" no fim de palavra vira "ς").
    pub fn new_sem_caixa(padrao: &str) -> Result<Regex, ErroRegex> {
        Self::compila(padrao, true)
    }

    fn compila(padrao: &str, sem_caixa: bool) -> Result<Regex, ErroRegex> {
        let mut a = Analisador { c: padrao.chars().collect(), i: 0, grupos: 0 };
        let raiz = a.alternativa()?;
        if a.i < a.c.len() {
            return erro("parêntese fechado sem abrir");
        }
        let mut exige = Vec::new();
        exigidos(&raiz, &mut exige);
        if sem_caixa {
            exige.iter_mut().for_each(|c| *c = canonico(*c));
        }
        let mut c = Compilador { prog: Vec::new(), reps: 0, sem_caixa };
        c.emite(&raiz);
        c.prog.push(Instr::Casou);
        Ok(Regex { prog: c.prog, grupos: a.grupos, reps: c.reps, exige, sem_caixa })
    }

    /// Quantas entradas a pilha de retrocesso pode ter. Numa volta, cada instrução empilha no
    /// máximo uma entrada, e a entrada numa repetição mais uma por grupo que zera; o dobro disso
    /// por caractere de um texto de célula nunca é cortado (até o [`TETO_DA_PILHA`], que só uma
    /// expressão enorme alcança). Texto gerado por fórmula pode ter milhões de caracteres: o teto
    /// não cresce com ele, e a expressão vira [`ErroRegex::Demorada`] antes de pesar (16 bytes por
    /// entrada).
    fn teto_da_pilha(&self) -> usize {
        let por_caractere = self.prog.len() + self.reps * self.grupos;
        PISO_DA_PILHA.max(2 * TEXTO_DE_CELULA * por_caractere).min(TETO_DA_PILHA)
    }

    /// Quantos grupos de captura a expressão tem.
    pub fn grupos(&self) -> usize {
        self.grupos
    }

    /// O primeiro casamento a partir da posição `desde` (em caracteres).
    pub fn procura_em(&self, texto: &[char], desde: usize) -> Result<Option<Casamento>, ErroRegex> {
        let mut m = Maquina {
            prog: &self.prog,
            texto,
            passos: 0,
            teto: self.teto_da_pilha(),
            sem_caixa: self.sem_caixa,
            corrida_fim: 0,
            g: vec![None; self.grupos + 1],
            abre: vec![0; self.grupos + 1],
            conta: vec![0; self.reps],
            entrou: vec![0; self.reps],
            pilha: Vec::new(),
        };
        // Começa com `^` (sem multilinha): só a posição `desde` pode casar (e só se for 0).
        let ancorada = matches!(self.prog[0], Instr::Inicio);
        let ultimo = if ancorada { desde } else { texto.len() };
        // O casamento a partir de `desde` contém cada exigido, então a busca para no máximo no fim
        // dele: na troca global, o texto é varrido uma vez só. Ancorada ou em texto curto, uma
        // tentativa custa menos que a varredura.
        let resto = texto.get(desde..).unwrap_or_default();
        if !ancorada && resto.len() >= 64 {
            let falta = |c: &char| if self.sem_caixa { !resto.iter().any(|&t| canonico(t) == *c) } else { !resto.contains(c) };
            if self.exige.iter().any(falta) {
                return Ok(None);
            }
        }
        // Começa com `x*`/`x+` guloso sem teto: se falhou em `inicio`, falha em todo início
        // seguinte da mesma corrida de `x` (lá se tenta só uma parte dos fins que já se tentou, e o
        // resto da expressão não depende de onde começou). O JavaScript daria o mesmo "não casa".
        // shortcut: sem literal exigido e sem `x*` no começo (`.*?\d`, `(.*)\d`, `a.*\d`), a busca segue
        // quadrática e vira `Demorada` a partir de uns 2.300 caracteres sem casamento; melhorar se doer.
        let corrida = matches!(self.prog[0], Instr::Simples { max: None, .. });
        let mut inicio = desde;
        while inicio <= ultimo {
            // Quem falha desfaz o que fez: `g` volta vazio para o próximo início.
            if let Some(fim) = m.executa(0, inicio)? {
                return Ok(Some(Casamento { inicio, fim, grupos: m.g }));
            }
            if corrida {
                // O `Simples` andou de `inicio` até o fim da corrida.
                inicio = inicio.max(m.corrida_fim);
            }
            inicio += 1;
        }
        Ok(None)
    }

    /// O `exec` do JavaScript: o primeiro casamento no texto.
    pub fn procura(&self, texto: &str) -> Result<Option<Casamento>, ErroRegex> {
        let chars: Vec<char> = texto.chars().collect();
        self.procura_em(&chars, 0)
    }

    /// O `test` do JavaScript.
    pub fn casa(&self, texto: &str) -> Result<bool, ErroRegex> {
        Ok(self.procura(texto)?.is_some())
    }

    /// O `text.replace(new RegExp(padrao, 'g'), troca)` do JavaScript, com os
    /// `$1`, `$&`, `` $` ``, `$'` e `$$` na troca.
    pub fn troca_todos(&self, texto: &str, troca: &str) -> Result<String, ErroRegex> {
        let chars: Vec<char> = texto.chars().collect();
        let troca: Vec<char> = troca.chars().collect();
        let mut saida = String::with_capacity(texto.len());
        let mut pos = 0;
        let mut copiado = 0;
        while pos <= chars.len() {
            let Some(c) = self.procura_em(&chars, pos)? else { break };
            saida.extend(&chars[copiado..c.inicio]);
            self.expande(&troca, &chars, &c, &mut saida);
            copiado = c.fim;
            // Casamento vazio: anda um caractere, senão casaria ali para sempre.
            pos = if c.fim == c.inicio { c.fim + 1 } else { c.fim };
        }
        if copiado < chars.len() {
            saida.extend(&chars[copiado..]);
        }
        Ok(saida)
    }

    fn expande(&self, troca: &[char], texto: &[char], c: &Casamento, saida: &mut String) {
        let mut i = 0;
        while i < troca.len() {
            let ch = troca[i];
            if ch != '$' || i + 1 >= troca.len() {
                saida.push(ch);
                i += 1;
                continue;
            }
            match troca[i + 1] {
                '$' => {
                    saida.push('$');
                    i += 2;
                }
                '&' => {
                    saida.extend(&texto[c.inicio..c.fim]);
                    i += 2;
                }
                '`' => {
                    saida.extend(&texto[..c.inicio]);
                    i += 2;
                }
                '\'' => {
                    saida.extend(&texto[c.fim..]);
                    i += 2;
                }
                d if d.is_ascii_digit() => {
                    // `$12` é o grupo 12 se ele existir; senão `$1` seguido
                    // de "2". `$0` e grupo que não existe ficam como estão.
                    let um = d as usize - '0' as usize;
                    let dois = troca
                        .get(i + 2)
                        .filter(|x| x.is_ascii_digit())
                        .map(|x| um * 10 + (*x as usize - '0' as usize));
                    let (n, largura) = match dois {
                        Some(n) if (1..=self.grupos).contains(&n) => (n, 3),
                        _ => (um, 2),
                    };
                    if (1..=self.grupos).contains(&n) {
                        if let Some(Some((a, b))) = c.grupos.get(n) {
                            saida.extend(&texto[*a..*b]);
                        }
                        i += largura;
                    } else {
                        saida.push('$');
                        i += 1;
                    }
                }
                _ => {
                    saida.push('$');
                    i += 1;
                }
            }
        }
    }
}

/// O trecho de `texto` entre duas posições de caractere.
pub fn trecho(texto: &str, (a, b): (usize, usize)) -> String {
    texto.chars().skip(a).take(b - a).collect()
}

use crate::formula::ast::Node;
use crate::formula::evaluator::Evaluator;
use crate::funcoes::fn_helpers::{arity, err_na, err_value};
use crate::celulas::values::{to_text, Computed, Value};

/// `=REGEXCORRESP(texto; padrao)` / `=REGEXMATCH(text; pattern)`
pub fn fn_regexmatch(args: &[Node], ev: &Evaluator<'_>) -> Computed {
    if let Some(e) = arity(args, 2, 2) {
        return Computed::Scalar(Value::Error(e));
    }
    let texto_val = ev.eval(&args[0]);
    if let Value::Error(e) = texto_val {
        return Computed::Scalar(Value::Error(e));
    }
    let texto = to_text(&texto_val);

    let padrao_val = ev.eval(&args[1]);
    if let Value::Error(e) = padrao_val {
        return Computed::Scalar(Value::Error(e));
    }
    let padrao = to_text(&padrao_val);

    match Regex::new(&padrao) {
        Ok(re) => match re.casa(&texto) {
            Ok(b) => Computed::Scalar(Value::Bool(b)),
            Err(_) => err_value(),
        },
        Err(_) => err_value(),
    }
}

/// `=REGEXEXTRAIR(texto; padrao)` / `=REGEXEXTRACT(text; pattern)`
pub fn fn_regexextract(args: &[Node], ev: &Evaluator<'_>) -> Computed {
    if let Some(e) = arity(args, 2, 2) {
        return Computed::Scalar(Value::Error(e));
    }
    let texto_val = ev.eval(&args[0]);
    if let Value::Error(e) = texto_val {
        return Computed::Scalar(Value::Error(e));
    }
    let texto = to_text(&texto_val);

    let padrao_val = ev.eval(&args[1]);
    if let Value::Error(e) = padrao_val {
        return Computed::Scalar(Value::Error(e));
    }
    let padrao = to_text(&padrao_val);

    match Regex::new(&padrao) {
        Ok(re) => match re.procura(&texto) {
            Ok(Some(casamento)) => {
                let g = casamento.grupos.get(1).copied().flatten().unwrap_or((casamento.inicio, casamento.fim));
                Computed::Scalar(Value::Text(trecho(&texto, g)))
            }
            Ok(None) => err_na(),
            Err(_) => err_value(),
        },
        Err(_) => err_value(),
    }
}

/// `=REGEXSUBSTITUIR(texto; padrao; substituto)` / `=REGEXREPLACE(text; pattern; replacement)`
pub fn fn_regexreplace(args: &[Node], ev: &Evaluator<'_>) -> Computed {
    if let Some(e) = arity(args, 3, 3) {
        return Computed::Scalar(Value::Error(e));
    }
    let texto_val = ev.eval(&args[0]);
    if let Value::Error(e) = texto_val {
        return Computed::Scalar(Value::Error(e));
    }
    let texto = to_text(&texto_val);

    let padrao_val = ev.eval(&args[1]);
    if let Value::Error(e) = padrao_val {
        return Computed::Scalar(Value::Error(e));
    }
    let padrao = to_text(&padrao_val);

    let sub_val = ev.eval(&args[2]);
    if let Value::Error(e) = sub_val {
        return Computed::Scalar(Value::Error(e));
    }
    let sub = to_text(&sub_val);

    match Regex::new(&padrao) {
        Ok(re) => match re.troca_todos(&texto, &sub) {
            Ok(r) => Computed::Scalar(Value::Text(r)),
            Err(_) => err_value(),
        },
        Err(_) => err_value(),
    }
}



#[cfg(test)]
mod tests {
    use super::*;

    fn extrai(p: &str, t: &str) -> Option<String> {
        let r = Regex::new(p).unwrap();
        r.procura(t).unwrap().map(|c| {
            let g = c.grupos.get(1).copied().flatten().unwrap_or((c.inicio, c.fim));
            trecho(t, g)
        })
    }

    #[test]
    fn literais_classes_e_atalhos() {
        assert_eq!(extrai(r"\d+", "pedido 1234 ok"), Some("1234".into()));
        assert_eq!(extrai(r"[A-Z]{2}\d{3}", "placa: ab ABC1234"), Some("BC123".into()));
        assert_eq!(extrai(r"[^a-z ]+", "abc DEF ghi"), Some("DEF".into()));
        assert_eq!(extrai(r"\w+@\w+\.com", "fale com ana@exemplo.com hoje"), Some("ana@exemplo.com".into()));
        assert_eq!(extrai(r"a.c", "a\nc abc"), Some("abc".into()), "o ponto não pega quebra de linha");
        assert_eq!(extrai(r"\s+", "a \t b"), Some(" \t ".into()));
        assert_eq!(extrai(r"[a\-z]+", "x-a-z"), Some("-a-z".into()));
        assert_eq!(extrai(r"[-.]+", "x.-.y"), Some(".-.".into()));
    }

    #[test]
    fn grupo_de_captura_e_o_que_extrai() {
        assert_eq!(extrai(r"R\$ ?([\d.,]+)", "Total: R$ 1.250,50"), Some("1.250,50".into()));
        assert_eq!(extrai(r"(?:ab)+(c)", "ababc"), Some("c".into()));
        assert_eq!(extrai(r"(?<ano>\d{4})-\d\d", "em 2026-09"), Some("2026".into()));
    }

    #[test]
    fn ganancioso_e_preguicoso() {
        assert_eq!(extrai(r"<.+>", "<a><b>"), Some("<a><b>".into()));
        assert_eq!(extrai(r"<.+?>", "<a><b>"), Some("<a>".into()));
        assert_eq!(extrai(r"a{2,3}", "aaaa"), Some("aaa".into()));
        assert_eq!(extrai(r"a{2,}?", "aaaa"), Some("aa".into()));
        assert_eq!(extrai(r"x{a", "x{a"), Some("x{a".into()), "chave que não é quantificador é caractere");
    }

    #[test]
    fn ancoras_bordas_alternativa() {
        let r = Regex::new(r"^(sim|não)$").unwrap();
        assert!(r.casa("sim").unwrap());
        assert!(!r.casa("simm").unwrap());
        assert_eq!(extrai(r"\bgato\b", "gatos gato"), Some("gato".into()));
        assert_eq!(Regex::new(r"\bgato\b").unwrap().procura("gatos gato").unwrap().unwrap().inicio, 6);
        // Alternativa: vale a PRIMEIRA que casa, não a mais longa.
        assert_eq!(extrai(r"a|ab", "ab"), Some("a".into()));
    }

    #[test]
    fn retorno_e_lookahead() {
        assert_eq!(extrai(r"(\w)\1", "abccd"), Some("c".into()));
        assert_eq!(extrai(r"\d+(?= reais)", "10 dólares, 20 reais"), Some("20".into()));
        assert_eq!(extrai(r"\d+(?! reais)\b", "20 reais 30 dólares"), Some("30".into()));
    }

    #[test]
    fn erros_de_sintaxe() {
        for p in ["(", "a)", "[a", "*a", "a**", r"\", "a{3,1}", "(?<=a)b", "(?<!a)b", "{2}"] {
            assert!(matches!(Regex::new(p), Err(ErroRegex::Sintaxe(_))), "{p} deveria ser recusada");
        }
    }

    #[test]
    fn expressao_patologica_para_no_teto() {
        let r = Regex::new(r"(a+)+b$").unwrap();
        // Com um "b" no texto (sem nenhum, em texto de 64 caracteres ou mais, a resposta "não casa" sai sem procurar).
        assert_eq!(r.procura(&("b".to_string() + &"a".repeat(40))), Err(ErroRegex::Demorada));
        assert_eq!(r.procura(&"a".repeat(100)), Ok(None));
    }

    #[test]
    fn texto_longo_nao_estoura_a_pilha() {
        // Numa thread de 2 MiB (a pilha das threads de cálculo), em debug.
        let r = std::thread::Builder::new().stack_size(2 << 20).spawn(|| {
            let longo = "a".repeat(30_000);
            (Regex::new("(a*)*b$").unwrap().procura(&format!("b{longo}")), Regex::new("a*").unwrap().procura(&longo),
                Regex::new("a*").unwrap().procura(&"a".repeat(150)).map(|c| c.map(|c| c.fim)))
        }).unwrap().join().expect("não pode estourar a pilha");
        assert_eq!(r.0, Err(ErroRegex::Demorada));
        assert_eq!(r.1.map(|c| c.map(|c| c.fim)), Ok(Some(30_000)), "texto longo casa inteiro");
        assert_eq!(r.2, Ok(Some(150)), "texto curto continua casando");
        // Repetição geral (com grupo dentro) e preguiçosa em texto longo também, sem pilha do sistema.
        let r = std::thread::Builder::new().stack_size(256 << 10).spawn(|| {
            let longo = "ab".repeat(15_000);
            (Regex::new("^(ab)+$").unwrap().procura(&longo).map(|c| c.map(|c| c.grupos[1])),
                Regex::new("^(?:a|b)*?$").unwrap().casa(&longo))
        }).unwrap().join().expect("não pode estourar a pilha");
        assert_eq!(r.0, Ok(Some(Some((29_998, 30_000)))));
        assert_eq!(r.1, Ok(true));
    }

    #[test]
    fn grupos_no_retrocesso_e_no_lookahead() {
        // O lookahead positivo guarda o grupo que casou lá dentro; o negativo, não.
        assert_eq!(extrai(r"(?=(\d+))\d", "x42"), Some("42".into()));
        assert_eq!(extrai(r"(?!(a))\w", "ab").as_deref(), Some("b"));
        // Ramo que falhou não deixa grupo para trás.
        let c = Regex::new(r"(?:(a)x|ab)").unwrap().procura("ab").unwrap().unwrap();
        assert_eq!(c.grupos[1], None);
        // Contador por volta, inclusive aninhado.
        assert_eq!(extrai(r"((?:ab){2})+", "abababab!"), Some("abab".into()));
        assert_eq!(extrai(r"(?:a{2}b){2,3}?", "aabaabaab"), Some("aabaab".into()));
        assert_eq!(extrai(r"(a|ab)(c|bcd)(d*)", "abcd"), Some("a".into()));
        assert!(!Regex::new(r"^\d{3}$").unwrap().casa("1234").unwrap());
    }

    #[test]
    fn repeticao_do_vazio_nao_trava() {
        // Conferido no Node: /(a*)*b/.exec("aab") dá ["aab", "aa"].
        assert_eq!(extrai(r"(a*)*b", "aab"), Some("aa".into()));
        assert!(Regex::new(r"(?:)*x").unwrap().casa("x").unwrap());
    }

    #[test]
    fn troca_como_o_replace_global() {
        let r = Regex::new(r"(\d+)").unwrap();
        assert_eq!(r.troca_todos("a1 b22", "[$1]").unwrap(), "a[1] b[22]");
        assert_eq!(r.troca_todos("a1", "$$-$&-$`-$'").unwrap(), "a$-1-a-");
        assert_eq!(r.troca_todos("a1", "$2$0").unwrap(), "a$2$0", "grupo que não existe fica literal");
        // Casamento vazio anda um caractere, como o JavaScript.
        assert_eq!(Regex::new("x*").unwrap().troca_todos("abc", "-").unwrap(), "-a-b-c-");
        assert_eq!(Regex::new(r"\s+").unwrap().troca_todos("  a  b ", " ").unwrap(), " a b ");
        // `$12` com um grupo só é o grupo 1 seguido de "2".
        assert_eq!(r.troca_todos("x5", "$12").unwrap(), "x52");
    }

    #[test]
    fn entrada_da_pilha_tem_16_bytes() {
        // O teto da pilha conta com isso (16 MB no piso).
        assert_eq!(std::mem::size_of::<Volta>(), 16);
    }

    #[test]
    fn acentos_contam_como_um_caractere() {
        assert_eq!(extrai(r"ç(.)o", "ação"), Some("ã".into()));
        assert_eq!(extrai(r"a.ão", "ação"), Some("ação".into()));
        assert_eq!(Regex::new("ã").unwrap().troca_todos("ação e mão", "a").unwrap(), "açao e mao");
    }
}
