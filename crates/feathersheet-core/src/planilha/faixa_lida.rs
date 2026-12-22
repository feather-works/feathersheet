//! Faixa lida de uma vez, para as funções de critério (`SOMASES`,
//! `CONT.SES`, `MÉDIASES`…) não perguntarem célula por célula.
//!
//! Antes, cada `SOMASES` de 1 milhão de linhas fazia 3 milhões de perguntas
//! `get_value` — cada uma resolvendo o nome da aba, procurando em mapas e
//! clonando o valor —, e a aba Resumo, com ~150 delas, levava 84 s (release)
//! travando a janela. Agora cada coluna é lida uma vez e fica guardada até a
//! aba mudar ([`Faixas::geracao`]).

use std::collections::HashMap;
use std::sync::Arc;

use crate::celulas::values::Value;

/// Abaixo disto ler célula por célula já é barato. Pequeno de propósito:
/// a lista de 200 produtos de um `PROCX` é lida por um milhão de linhas.
pub(crate) const MINIMO: u64 = 128;
/// Uma faixa maior que isto não é guardada (memória).
pub(crate) const MAXIMO: u64 = 4_000_000;
/// Soma das células guardadas numa aba; passou, esvazia tudo.
pub(crate) const TOTAL: usize = 12_000_000;

/// Os valores de um retângulo, linha a linha. Fora do retângulo guardado
/// (além da última linha/coluna usada da aba) a célula é vazia.
#[derive(Debug)]
pub struct FaixaLida {
    r0: u32,
    c0: u32,
    linhas: u32,
    colunas: u32,
    /// Os valores são os `linhas × colunas` primeiros da base.
    base: Arc<Base>,
    /// Posição do primeiro valor igual a cada chave, para a busca exata
    /// (`PROCX`, `PROCV` e `CORRESP` exatos) não varrer a lista a cada uma do milhão de linhas
    /// que a consultam. Montado na busca de número [`VARRER_ANTES_DO_INDICE`] + 1: um PROCV só não paga o
    /// índice a cada edição da aba (texto de 200 mil linhas: 21 → 108 ms). `None` quando a faixa não
    /// é um vetor ou tem `NaN` (que casa com qualquer número).
    indice_exato: std::sync::OnceLock<Option<IndiceExato>>,
    buscas_exatas: std::sync::atomic::AtomicU32,
    /// Os números e os textos, cada tipo em ordem de valor, quando a faixa está em ordem (busca binária dos
    /// aproximados); `None` no tipo fora de ordem. Ver [`Self::posicao_ordenada`].
    ordenada: std::sync::OnceLock<Option<[Option<Ordenada>; 2]>>,
    /// Os números em ordem crescente (PERCENTIL, MED, MAIOR, MENOR), montados uma vez:
    /// `PERCENTIL($B$2:$B$50001;0,9)` em 50 mil linhas ordenava a faixa 50 mil vezes.
    /// `None` quando a faixa tem erro (quem chama lê de novo e devolve o erro).
    ordenados: std::sync::OnceLock<Option<std::sync::Arc<Vec<f64>>>>,
}

/// As células lidas a partir de um canto, divididas entre as faixas que começam ali com as mesmas colunas:
/// `A$1:A2`, `A$1:A3`… (o acumulado de cada linha) copiavam a coluna inteira uma vez por fórmula.
#[derive(Debug, Default)]
pub(crate) struct Base {
    pub valores: Vec<Value>,
    parciais: std::sync::OnceLock<Parciais>,
}

impl Base {
    pub(crate) fn nova(valores: Vec<Value>) -> Arc<Self> {
        Arc::new(Base { valores, parciais: Default::default() })
    }
}

/// O que SOMA, MÉDIA, CONT.NÚM, MÁXIMO e MÍNIMO acumulam, na ordem das células.
#[derive(Clone, Copy, Debug)]
pub struct Parcial {
    pub soma: f64,
    pub numeros: usize,
    pub maximo: f64,
    pub minimo: f64,
}

impl Parcial {
    fn nova() -> Self {
        Parcial { soma: std::iter::empty::<f64>().sum(), numeros: 0, maximo: f64::NEG_INFINITY, minimo: f64::INFINITY }
    }

    fn acrescentar(&mut self, valores: &[Value]) {
        for v in valores {
            if let Value::Number(n) = v {
                self.soma += n;
                self.numeros += 1;
                if *n > self.maximo { self.maximo = *n; }
                if *n < self.minimo { self.minimo = *n; }
            }
        }
    }
}

/// O parcial antes de cada pedaço de [`MARCO`] células da base, e onde está o primeiro erro.
#[derive(Debug)]
struct Parciais {
    marcos: Vec<Parcial>,
    erro: Option<usize>,
}

const MARCO: usize = 64;

static VAZIO: Value = Value::Empty;

/// Buscas exatas que varrem antes de montar o índice: montar custa umas poucas varreduras.
pub(crate) const VARRER_ANTES_DO_INDICE: u32 = 8;

/// Textos pela chave sem maiúsculas; números distintos em ordem, cada um com a primeira posição
/// (em ordem e não num mapa: 0,1+0,2 casa com 0,3, a igualdade de 15 dígitos do `compare`).
#[derive(Debug)]
struct IndiceExato {
    /// A primeira e a última posição de cada texto.
    textos: HashMap<String, (u32, u32)>,
    /// Número, primeira e última posição.
    numeros: Vec<(f64, u32, u32)>,
}

/// As posições de um tipo de valor em ordem crescente de valor: a ordem da faixa quando ela cresce, a
/// inversa quando decresce (`crescente` falso: aí as posições diminuem).
#[derive(Debug)]
struct Ordenada {
    posicoes: Vec<u32>,
    crescente: bool,
}

/// O texto como o `compare` o compara (sem maiúsculas).
fn chave_texto(t: &str) -> String {
    if t.is_ascii() { t.to_ascii_lowercase() } else { t.to_lowercase() }
}

impl FaixaLida {
    #[cfg(test)]
    pub(crate) fn nova(r0: u32, c0: u32, linhas: u32, colunas: u32, valores: Vec<Value>) -> Self {
        debug_assert_eq!(valores.len() as u64, linhas as u64 * colunas as u64);
        Self::da_base(r0, c0, linhas, colunas, Base::nova(valores))
    }

    pub(crate) fn da_base(r0: u32, c0: u32, linhas: u32, colunas: u32, base: Arc<Base>) -> Self {
        debug_assert!(base.valores.len() as u64 >= linhas as u64 * colunas as u64);
        FaixaLida { r0, c0, linhas, colunas, base, indice_exato: std::sync::OnceLock::new(), buscas_exatas: Default::default(),
            ordenada: std::sync::OnceLock::new(), ordenados: std::sync::OnceLock::new() }
    }

    fn valores(&self) -> &[Value] {
        &self.base.valores[..self.linhas as usize * self.colunas as usize]
    }

    /// Os números da faixa acumulados na ordem das células, ou o primeiro erro dela. Continua do marco mais
    /// próximo: a soma é, bit a bit, a de percorrer tudo.
    pub fn parcial(&self) -> Result<Parcial, crate::celulas::values::CellError> {
        let p = self.base.parciais.get_or_init(|| {
            let mut atual = Parcial::nova();
            let mut marcos = Vec::with_capacity(self.base.valores.len() / MARCO + 1);
            for pedaco in self.base.valores.chunks(MARCO) {
                marcos.push(atual);
                atual.acrescentar(pedaco);
            }
            marcos.push(atual);
            Parciais { marcos, erro: self.base.valores.iter().position(|v| matches!(v, Value::Error(_))) }
        });
        let valores = self.valores();
        if let Some(Value::Error(e)) = p.erro.and_then(|i| valores.get(i)) {
            return Err(e.clone());
        }
        let marco = valores.len() / MARCO;
        let mut parcial = p.marcos[marco];
        parcial.acrescentar(&valores[marco * MARCO..]);
        Ok(parcial)
    }

    /// Os números da faixa (texto, lógico e vazio de fora, como um intervalo numa função
    /// estatística) em ordem crescente; `None` se há erro na faixa.
    pub fn numeros_ordenados(&self) -> Option<std::sync::Arc<Vec<f64>>> {
        self.ordenados.get_or_init(|| {
            let mut v = Vec::new();
            for valor in self.valores() {
                match valor {
                    Value::Number(n) => v.push(*n),
                    Value::Error(_) => return None,
                    _ => {}
                }
            }
            v.sort_by(f64::total_cmp);
            Some(std::sync::Arc::new(v))
        }).clone()
    }

    /// A posição (no vetor: linha ou coluna, a partir de zero) do primeiro (do último, `do_fim`)
    /// valor igual a `procurado`, pela regra da busca exata
    /// ([`crate::funcoes::fn_extra::posicao_xmatch`] modo 0: mesmo tipo e `compare` igual). `None` de fora: a
    /// busca não é indexável (procurado vazio, zero, lógico, não finito; faixa com
    /// `NaN`), varrer como sempre. `Some(None)`: não há.
    pub fn posicao_exata(&self, procurado: &Value, do_fim: bool) -> Option<Option<u32>> {
        match procurado {
            Value::Number(y) if y.is_finite() && *y != 0.0 => {}
            Value::Text(t) if !t.is_empty() => {}
            _ => return None,
        }
        if self.indice_exato.get().is_none()
            && self.buscas_exatas.fetch_add(1, std::sync::atomic::Ordering::Relaxed) < VARRER_ANTES_DO_INDICE {
            return None;
        }
        let indice = self.indice_exato.get_or_init(|| {
            if self.linhas != 1 && self.colunas != 1 {
                return None;
            }
            let (mut textos, mut numeros) = (HashMap::new(), Vec::new());
            for (i, v) in self.valores().iter().enumerate() {
                match v {
                    Value::Number(x) if x.is_nan() => return None,
                    Value::Number(x) => numeros.push((*x, i as u32, i as u32)),
                    Value::Text(t) => textos.entry(chave_texto(t)).or_insert((i as u32, i as u32)).1 = i as u32,
                    _ => {}
                }
            }
            // Estável: entre números iguais fica primeiro a primeira posição; o que sai deixa a dele como a última.
            numeros.sort_by(|a, b| a.0.total_cmp(&b.0));
            numeros.dedup_by(|depois, antes| {
                let mesmo = antes.0.total_cmp(&depois.0).is_eq();
                if mesmo { antes.2 = depois.2; }
                mesmo
            });
            Some(IndiceExato { textos, numeros })
        }).as_ref()?;
        Some(match procurado {
            Value::Number(y) => {
                // Quem casa pelos 15 dígitos está a menos de |y|·1,1e-15 de y; a janela tem folga.
                let folga = y.abs() * 4e-15;
                let inicio = indice.numeros.partition_point(|&(x, _, _)| x < y - folga);
                let iguais = indice.numeros[inicio..].iter().take_while(|&&(x, _, _)| x <= y + folga)
                    .filter(|&&(x, _, _)| crate::celulas::values::iguais_15_digitos(x, *y));
                if do_fim { iguais.map(|&(_, _, u)| u).max() } else { iguais.map(|&(_, p, _)| p).min() }
            }
            Value::Text(t) => indice.textos.get(&chave_texto(t)).map(|&(p, u)| if do_fim { u } else { p }),
            _ => unreachable!(),
        })
    }

    /// A posição dos aproximados (modos -1 "igual ou o maior menor" e 1 "igual ou o menor maior" do
    /// [`crate::funcoes::fn_extra::posicao_xmatch`], do começo ou do fim: `do_fim`) nos `n` primeiros, por busca
    /// binária. PROCV, PROCH, CORRESP, PROCX e CORRESPX. Só quando os valores do tipo do procurado estão em
    /// ordem, crescente ou decrescente, pelo `compare` (vizinhos diferentes fora da tolerância de 15 dígitos,
    /// iguais idênticos); aí dá o mesmo que a varredura: o primeiro (o último, do fim) igual, ou do bloco do
    /// maior menor (menor maior). `None`: varrer.
    pub fn posicao_ordenada(&self, alvo: &Value, n: usize, modo: i64, do_fim: bool) -> Option<Option<u32>> {
        use crate::celulas::values::compare;
        use std::cmp::Ordering::{Equal, Greater, Less};
        let tipo = match alvo {
            Value::Number(y) if !y.is_nan() => 0,
            Value::Text(_) => 1,
            _ => return None,
        };
        if !matches!(modo, -1 | 1) {
            return None;
        }
        let listas = self.ordenada.get_or_init(|| {
            if self.linhas != 1 && self.colunas != 1 {
                return None;
            }
            // Por tipo: as posições e se ainda pode crescer / decrescer.
            let mut listas: [Option<(Vec<u32>, bool, bool)>; 2] = [Some((Vec::new(), true, true)), Some((Vec::new(), true, true))];
            let mut ultimo: [Option<&Value>; 2] = [None, None];
            for (i, v) in self.valores().iter().enumerate() {
                let k = match v {
                    Value::Number(_) => 0,
                    Value::Text(_) => 1,
                    _ => continue,
                };
                let Some((posicoes, sobe, desce)) = &mut listas[k] else { continue };
                let passo = match (ultimo[k], v) {
                    (_, Value::Number(x)) if x.is_nan() => None,
                    (None, _) => Some(Equal),
                    (Some(Value::Number(a)), Value::Number(b)) if a == b => Some(Equal),
                    // Números iguais só pela tolerância não entram: o bloco de iguais tem de ser idêntico.
                    (Some(u @ Value::Number(_)), _) => compare(u, v).ok().filter(|o| o.is_ne()),
                    (Some(u), _) => compare(u, v).ok(),
                };
                match passo {
                    Some(Less) => *desce = false,
                    Some(Greater) => *sobe = false,
                    Some(Equal) => {}
                    None => (*sobe, *desce) = (false, false),
                }
                if *sobe || *desce {
                    posicoes.push(i as u32);
                    ultimo[k] = Some(v);
                } else {
                    listas[k] = None;
                }
            }
            Some(listas.map(|l| l.map(|(mut posicoes, sobe, _)| {
                if !sobe {
                    posicoes.reverse();
                }
                Ordenada { posicoes, crescente: sobe }
            })))
        }).as_ref()?;
        let Ordenada { posicoes, crescente } = listas[tipo].as_ref()?;
        // Só as `n` primeiras posições: o começo da lista crescente, o fim da decrescente.
        let s = if *crescente {
            &posicoes[..posicoes.partition_point(|&p| (p as usize) < n)]
        } else {
            &posicoes[posicoes.partition_point(|&p| p as usize >= n)..]
        };
        let ordem = |i: usize, de: &Value| compare(&self.valores()[s[i] as usize], de).unwrap_or(Equal);
        let ponto = |pred: &dyn Fn(usize) -> bool| {
            let (mut baixo, mut alto) = (0, s.len());
            while baixo < alto {
                let meio = (baixo + alto) / 2;
                if pred(meio) { baixo = meio + 1 } else { alto = meio }
            }
            baixo
        };
        // O bloco [a, e) da lista com o valor de `de`; a posição que a varredura acharia primeiro nele.
        let bloco = |de: &Value| (ponto(&|i| ordem(i, de) == Less), ponto(&|i| ordem(i, de) != Greater));
        let escolher = |(a, e): (usize, usize)| Some(Some(if *crescente != do_fim { s[a] } else { s[e - 1] }));
        let (a, e) = bloco(alvo);
        if a < e {
            return escolher((a, e));
        }
        match modo {
            -1 if a > 0 => escolher(bloco(&self.valores()[s[a - 1] as usize])),
            1 if a < s.len() => escolher(bloco(&self.valores()[s[a] as usize])),
            _ => Some(None),
        }
    }

    /// Cada valor não vazio, com a linha e a coluna dele na aba.
    pub fn para_cada(&self, visit: &mut dyn FnMut(&Value, u32, u32)) {
        if self.colunas == 0 {
            return;
        }
        for (i, v) in self.valores().iter().enumerate() {
            if !matches!(v, Value::Empty) {
                let (r, c) = (i / self.colunas as usize, i % self.colunas as usize);
                visit(v, self.r0 + r as u32, self.c0 + c as u32);
            }
        }
    }

    /// O valor da célula (`row`, `col`) da aba — não da faixa.
    #[inline]
    pub fn valor(&self, row: u32, col: u32) -> &Value {
        let (Some(r), Some(c)) = (row.checked_sub(self.r0), col.checked_sub(self.c0)) else {
            return &VAZIO;
        };
        if r >= self.linhas || c >= self.colunas {
            return &VAZIO;
        }
        &self.base.valores[r as usize * self.colunas as usize + c as usize]
    }
}

/// As faixas guardadas de uma aba.
#[derive(Default)]
pub(crate) struct Faixas {
    /// A geração da aba quando estas faixas foram lidas.
    pub geracao: u64,
    pub celulas: usize,
    pub mapa: HashMap<(u32, u32, u32, u32), Arc<FaixaLida>>,
    /// A maior leitura feita de cada canto `(linha, coluna, colunas)`.
    pub bases: HashMap<(u32, u32, u32), Arc<Base>>,
}

impl Faixas {
    pub(crate) fn esvaziar(&mut self) {
        self.mapa = Default::default();
        self.bases = Default::default();
        self.celulas = 0;
    }
}

/// O que uma faixa sobre base já lida conta no [`TOTAL`].
pub(crate) const PESO_DA_VISTA: usize = 8;

#[cfg(test)]
mod testes {
    use super::*;
    use crate::celulas::values::{CellError, ErrorCode};
    use crate::celulas::values::compare;
    use crate::funcoes::fn_extra::mesmo_tipo;

    /// O índice responde o mesmo que a varredura da busca exata (o
    /// primeiro do mesmo tipo e igual pelo `compare`), ou se recusa.
    #[test]
    fn indice_exato_igual_a_varredura() {
        let t = |s: &str| Value::Text(s.into());
        let n = Value::Number;
        let lista = vec![
            t("P1"), t("p1"), n(10.0), t("10"), Value::Empty, Value::Error(CellError::new(ErrorCode::Na)),
            Value::Bool(true), t("ÁGUA"), t("água"), n(10.0), n(0.30000000000000004), n(-0.0), t(""),
            n(1.0), t("verdadeiro"), n(f64::INFINITY), n(0.1 + 0.2 + 1e-17), n(-7.5), n(1e300), n(5e-324), t("ΟΔΟΣ"),
        ];
        let procurados = vec![
            t("p1"), t("P1"), n(10.0), t("10"), t("Água"), n(0.3), n(0.30000000000000004), n(1.0),
            Value::Bool(true), t("VERDADEIRO"), t("nada"), n(99.0), n(f64::INFINITY),
            n(0.1 + 0.2), n(-7.500000000000001), n(1e300 * (1.0 + 1e-15)), n(5e-324), t("οδοσ"), t("οδος"), n(-1.0),
            // Fora do índice (zero e vazio casam entre si; NaN com qualquer número).
            n(0.0), n(-0.0), t(""), Value::Empty, n(f64::NAN),
        ];
        for (linhas, colunas) in [(lista.len() as u32, 1), (1, lista.len() as u32)] {
            let faixa = FaixaLida::nova(0, 0, linhas, colunas, lista.clone());
            // As primeiras buscas varrem (o índice só sai depois delas).
            for _ in 0..VARRER_ANTES_DO_INDICE {
                assert_eq!(faixa.posicao_exata(&n(10.0), false), None);
            }
            for p in &procurados {
                let varrido = lista.iter().position(|v| mesmo_tipo(v, p) && compare(v, p).is_ok_and(|c| c.is_eq())).map(|i| i as u32);
                match faixa.posicao_exata(p, false) {
                    Some(achado) => assert_eq!(achado, varrido, "procurando {p:?}"),
                    None => assert!(matches!(p, Value::Empty | Value::Bool(_))
                        || matches!(p, Value::Number(x) if *x == 0.0 || !x.is_finite())
                        || matches!(p, Value::Text(s) if s.is_empty()), "recusou {p:?}"),
                }
            }
        }
        // Lista com NaN: casa com qualquer número, o índice se recusa.
        let com_nan = FaixaLida::nova(0, 0, 2, 1, vec![n(f64::NAN), n(1.0)]);
        for _ in 0..VARRER_ANTES_DO_INDICE { com_nan.posicao_exata(&n(1.0), false); }
        assert_eq!(com_nan.posicao_exata(&n(1.0), true), None);
        // Área de duas dimensões: sem índice.
        let area = FaixaLida::nova(0, 0, 2, 2, vec![n(1.0), n(2.0), n(3.0), n(4.0)]);
        assert_eq!(area.posicao_exata(&n(2.0), false), None);
    }

    /// A busca binária dos aproximados dá o mesmo que a varredura (`posicao_xmatch` modos -1 e 1, do
    /// começo e do fim): listas crescentes e decrescentes com repetidos, maiúsculas, vazios, erros e lógicos
    /// no meio, números quase iguais, e listas fora de ordem (aí ela se recusa).
    #[test]
    fn ordenada_igual_a_varredura() {
        use crate::funcoes::fn_extra::posicao_xmatch;
        let mut semente = 7u64;
        let mut sorteio = |m: u64| { semente = semente.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); (semente >> 33) % m };
        let textos = ["", "a", "A", "b", "B", "banana", "Banana", "c", "ç", "zz"];
        let (mut respondidas, mut recusadas) = (0, 0);
        for caso in 0..400 {
            let tamanho = 1 + sorteio(40) as usize;
            let mut numero = -5.0;
            let mut texto = 0usize;
            let mut lista: Vec<Value> = (0..tamanho).map(|_| match sorteio(10) {
                0 => Value::Empty,
                1 => Value::Error(CellError::new(ErrorCode::Na)),
                2 => Value::Bool(sorteio(2) == 0),
                3 | 4 => { texto = (texto + sorteio(2) as usize).min(textos.len() - 1); Value::Text(textos[texto].into()) }
                // Fora de ordem de vez em quando (caso ímpar), para a recusa.
                _ if caso % 2 == 1 && sorteio(8) == 0 => Value::Number(sorteio(20) as f64 - 10.0),
                _ => { numero += [0.0, 0.0, 1.0, 2.5, 1e-15][sorteio(5) as usize]; Value::Number(numero) }
            }).collect();
            // Metade decrescente.
            if caso % 4 >= 2 {
                lista.reverse();
            }
            let faixa = FaixaLida::nova(0, 0, tamanho as u32, 1, lista.clone());
            let procurados: Vec<Value> = (0..12).map(|_| Value::Number(sorteio(40) as f64 / 2.0 - 8.0))
                .chain(textos.iter().map(|t| Value::Text((*t).into())))
                .chain([Value::Text("bb".into()), Value::Number(-5.0 + 1e-16), Value::Number(f64::INFINITY)]).collect();
            for alvo in &procurados {
                for n in [tamanho, tamanho / 2] {
                    for (modo, pesquisa) in [(-1, 1), (1, 1), (-1, -1), (1, -1)] {
                        let Some(binaria) = faixa.posicao_ordenada(alvo, n, modo, pesquisa < 0) else { recusadas += 1; continue };
                        respondidas += 1;
                        let varrida = posicao_xmatch(n, |i| std::borrow::Cow::Borrowed(&lista[i]), alvo, modo, pesquisa).ok().map(|i| i as u32);
                        assert_eq!(binaria, varrida, "caso {caso}, {alvo:?}, modo {modo}, pesquisa {pesquisa}, em {n} de {lista:?}");
                    }
                }
            }
        }
        // A busca binária respondeu de fato, e se recusou nas listas fora de ordem.
        assert!(respondidas > 12000 && recusadas > 1000, "{respondidas} respondidas, {recusadas} recusadas");
    }

    /// O índice exato dá o mesmo que a varredura (`posicao_xmatch` modo 0) do começo e do fim: o primeiro e o
    /// último igual, com repetidos, maiúsculas, números iguais só pelos 15 dígitos, vazios, erros e lógicos.
    #[test]
    fn exata_do_fim_igual_a_varredura() {
        use crate::funcoes::fn_extra::posicao_xmatch;
        let mut semente = 11u64;
        let mut sorteio = |m: u64| { semente = semente.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); (semente >> 33) % m };
        let textos = ["a", "A", "b", "Banana", "BANANA", "ç", "Ç", "zz"];
        let numeros = [1.0, 2.0, 0.3, 0.1 + 0.2, -7.0, 1e300, 0.0];
        let mut respondidas = 0;
        for caso in 0..300 {
            let tamanho = 1 + sorteio(40) as usize;
            let lista: Vec<Value> = (0..tamanho).map(|_| match sorteio(8) {
                0 => Value::Empty,
                1 => Value::Error(CellError::new(ErrorCode::Na)),
                2 => Value::Bool(sorteio(2) == 0),
                3 | 4 => Value::Text(textos[sorteio(textos.len() as u64) as usize].into()),
                _ => Value::Number(numeros[sorteio(numeros.len() as u64) as usize]),
            }).collect();
            let faixa = FaixaLida::nova(0, 0, 1, tamanho as u32, lista.clone());
            let procurados: Vec<Value> = textos.iter().map(|t| Value::Text((*t).into()))
                .chain(numeros.iter().map(|&x| Value::Number(x))).chain([Value::Number(99.0), Value::Text("nada".into())]).collect();
            for _ in 0..VARRER_ANTES_DO_INDICE {
                faixa.posicao_exata(&procurados[0], false);
            }
            for alvo in &procurados {
                for pesquisa in [1, -1] {
                    let Some(indice) = faixa.posicao_exata(alvo, pesquisa < 0) else { continue };
                    respondidas += 1;
                    let varrida = posicao_xmatch(tamanho, |i| std::borrow::Cow::Borrowed(&lista[i]), alvo, 0, pesquisa).ok().map(|i| i as u32);
                    assert_eq!(indice, varrida, "caso {caso}, {alvo:?}, pesquisa {pesquisa}, em {lista:?}");
                }
            }
        }
        assert!(respondidas > 5000, "{respondidas} respondidas");
    }
}
