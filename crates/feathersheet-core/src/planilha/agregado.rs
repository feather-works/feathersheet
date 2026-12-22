//! Agregado por critério: uma passada pelas colunas serve a todas as
//! `SOMASES`/`CONT.SES`/`MÉDIASES` que leem as mesmas faixas.
//!
//! A aba Resumo da Planilha Pesada tem ~150 `SOMASES(Dados!I; Dados!C; $A2;
//! Dados!J; 1)`: só muda o critério (`$A2`). Cada uma varria 1 milhão de
//! linhas — ~25 ms, 4,4 s a aba inteira, mesmo com a faixa já lida de uma
//! vez ([`crate::planilha::faixa_lida`]). Aqui a varredura acontece **uma
//! vez por conjunto de faixas**: cada linha é posta no grupo da tupla dos
//! seus valores de critério, e o grupo acumula soma, contagem, máximo e
//! mínimo da faixa somada. Depois cada fórmula é uma consulta ao mapa.
//!
//! Só critério de **igualdade simples** usa o agregado (número diferente de
//! zero, ou texto sem operador e sem curinga) — é o que
//! [`crate::funcoes::fn_helpers::make_predicate`] trata como "igualdade", com
//! a mesma regra de comparação (texto sem ligar para maiúscula, número por
//! valor). Zero, `""` e a célula vazia como critério (ROB-8) também: casam
//! com mais de um tipo de célula (zero com vazia; vazia com zero, `""` e
//! FALSO), então viram a junção desses grupos ([`ChaveCriterio::alternativas`]).
//! Os outros critérios (`">10"`, `"<>x"`, `"a*"`, `">b"`) usam as chaves em ordem ([`Indice`]): o critério vira
//! um ou mais trechos da lista, e a árvore de somas de cada trecho dá o grupo sem passar por todos.
//!
//! O resultado não depende do caminho (agregado ou célula a célula, que atende os primeiros pedidos): a soma
//! de uma chave só é acumulada na ordem das linhas, e a que junta chaves é compensada nos dois.
//!
//! Frente de velocidade V2 do plano (`docs/planejamento/PLANO-MEMORIA-400MB.md`).

use std::collections::HashMap;
use std::sync::Arc;

use crate::celulas::values::Value;
use crate::funcoes::fn_helpers::{make_predicate, pivo_do_criterio, Pivo, Predicate};
use crate::planilha::data_table::Cru;

/// Fórmulas que varrem as faixas antes de o agregado ser montado: numa planilha com um `CONT.SE` só, montar
/// a cada edição custava mais que varrer.
pub(crate) const VARRER_ANTES: u32 = 3;
/// Conjuntos de faixas com pedidos contados (`CONT.SE(A$1:A{n};…)` tem um por linha).
pub(crate) const MAX_PEDIDOS: usize = 65_536;
/// Abaixo disto a varredura direta já é barata; não vale montar o mapa.
pub(crate) const MINIMO: u64 = 2_048;
/// Mais grupos que isto é uma coluna de valores quase únicos: o mapa
/// ficaria do tamanho da coluna sem servir a ninguém.
pub(crate) const MAX_GRUPOS: usize = 262_144;

/// O valor de um critério (ou de uma célula) na forma em que se compara.
#[derive(Clone, Debug, Hash, PartialEq, Eq)]
pub enum ChaveCriterio {
    /// Bits do `f64`, com `-0` normalizado para `0`.
    Numero(u64),
    /// Texto em minúsculas (a igualdade de critério ignora maiúsculas).
    /// `Arc` para a chave de uma célula custar um incremento, não uma cópia.
    Texto(Arc<str>),
    /// Célula vazia (só casa com critério zero, `""` ou vazio).
    Vazia,
    /// Texto vazio (`=""`).
    TextoVazio,
    /// O lógico FALSO.
    Falso,
    /// O lógico VERDADEIRO.
    Verdadeiro,
    /// Um erro, qualquer um (só `"<>x"` casa com ele).
    Erro,
}

fn bits(n: f64) -> u64 {
    if n == 0.0 { 0.0f64.to_bits() } else { n.to_bits() }
}

fn minusculas(s: &str) -> Arc<str> {
    if s.is_ascii() {
        Arc::from(s.to_ascii_lowercase())
    } else {
        Arc::from(s.chars().flat_map(char::to_lowercase).collect::<String>())
    }
}

/// Lê a chave de cada célula de critério e dá a cada chave distinta um
/// código pequeno (`u32`): o agregado agrupa por códigos, não por textos.
/// Quem monta o agregado implementa sobre o armazenamento da aba (`Sheet`),
/// lendo o texto pelo id do pool quando dá — a mesma string de 1 milhão de
/// linhas passa para minúscula uma vez, não um milhão. Com textos, eram
/// ~240 ns por linha (13,7 milhões de linhas: 3,3 s, 17/10/2026): um `Arc`
/// clonado e o texto inteiro hasheado de novo por critério.
pub(crate) struct LeitorChaves<'a> {
    /// Código por id de texto no pool, ou [`NAO_VISTO`].
    por_id: Vec<u32>,
    /// Os mesmos, separados para a célula lógica (`literal`).
    por_id_literal: Vec<u32>,
    por_numero: HashMap<u64, u32, std::hash::BuildHasherDefault<crate::celulas::mapa_chave::HasherChave>>,
    /// Texto como está na célula (sem passar para minúscula) → código.
    por_texto: crate::celulas::mapa_chave::MapaTexto<Box<str>, u32>,
    codigos: HashMap<ChaveCriterio, u32>,
    /// A chave de cada código.
    pub chaves: Vec<ChaveCriterio>,
    pub texto_do_pool: &'a dyn Fn(i32) -> &'a str,
    codigo_vazia: Option<u32>,
}

const NAO_VISTO: u32 = u32::MAX;

impl<'a> LeitorChaves<'a> {
    pub(crate) fn novo(texto_do_pool: &'a dyn Fn(i32) -> &'a str) -> Self {
        LeitorChaves {
            por_id: Vec::new(), por_id_literal: Vec::new(), por_numero: Default::default(),
            por_texto: Default::default(), codigos: HashMap::new(), chaves: Vec::new(), texto_do_pool,
            codigo_vazia: None,
        }
    }

    /// O código de uma chave.
    pub(crate) fn codigo(&mut self, chave: ChaveCriterio) -> u32 {
        if let Some(&c) = self.codigos.get(&chave) {
            return c;
        }
        let c = self.chaves.len() as u32;
        self.chaves.push(chave.clone());
        self.codigos.insert(chave, c);
        c
    }

    /// O código da célula vazia.
    pub(crate) fn vazia(&mut self) -> u32 {
        if let Some(c) = self.codigo_vazia { return c; }
        let c = self.codigo(ChaveCriterio::Vazia);
        self.codigo_vazia = Some(c);
        c
    }

    fn numero(&mut self, n: f64) -> Result<u32, ()> {
        if n.is_nan() {
            return Err(());
        }
        let b = bits(n);
        if let Some(&c) = self.por_numero.get(&b) {
            return Ok(c);
        }
        let c = self.codigo(ChaveCriterio::Numero(b));
        self.por_numero.insert(b, c);
        Ok(c)
    }

    /// O código de um valor cru (número ou id de texto no pool).
    /// `literal`: o cru veio da coluna de dados, onde `VERDADEIRO`/`FALSO`
    /// no pool são a célula lógica; o resultado de fórmula guarda lógico à
    /// parte, então ali é texto mesmo.
    pub(crate) fn do_cru(&mut self, cru: Cru, literal: bool) -> Result<u32, ()> {
        let id = match cru {
            Cru::Numero(n) => return self.numero(n),
            Cru::Texto(id) => id,
        };
        let Ok(at) = usize::try_from(id) else { return Ok(self.vazia()) };
        let ja = if literal { &self.por_id_literal } else { &self.por_id };
        if let Some(&c) = ja.get(at).filter(|&&c| c != NAO_VISTO) {
            return Ok(c);
        }
        let bruto = (self.texto_do_pool)(id);
        let texto = crate::planilha::data_table::sem_marca(bruto);
        let codigo = self.codigo(match bruto {
            _ if texto.is_empty() => ChaveCriterio::TextoVazio,
            "FALSO" if literal => ChaveCriterio::Falso,
            "VERDADEIRO" if literal => ChaveCriterio::Verdadeiro,
            _ => ChaveCriterio::Texto(minusculas(texto)),
        });
        let tabela = if literal { &mut self.por_id_literal } else { &mut self.por_id };
        if at >= tabela.len() {
            tabela.resize(at + 1, NAO_VISTO);
        }
        tabela[at] = codigo;
        Ok(codigo)
    }

    /// O código de uma célula já calculada (texto sem maiúsculas; `NaN` casa com qualquer número: `Err`),
    /// sem passar o texto para minúscula de novo a cada linha.
    pub(crate) fn da_celula(&mut self, v: &Value) -> Result<u32, ()> {
        Ok(match v {
            Value::Number(n) => return self.numero(*n),
            Value::Text(t) if !t.is_empty() => {
                if let Some(&c) = self.por_texto.get(t.as_str()) {
                    return Ok(c);
                }
                let c = self.codigo(ChaveCriterio::Texto(minusculas(t)));
                self.por_texto.insert(t.as_str().into(), c);
                c
            }
            Value::Text(_) => self.codigo(ChaveCriterio::TextoVazio),
            Value::Empty => self.vazia(),
            Value::Bool(false) => self.codigo(ChaveCriterio::Falso),
            Value::Bool(true) => self.codigo(ChaveCriterio::Verdadeiro),
            Value::Error(_) => self.codigo(ChaveCriterio::Erro),
        })
    }
}

impl ChaveCriterio {
    /// A chave de um critério, quando ele é indexável: número finito e
    /// diferente de zero (zero também casa com célula vazia), ou texto não
    /// vazio sem operador (`>`, `<`, `=`) nem curinga (`*`, `?`).
    pub fn do_criterio(v: &Value) -> Option<Self> {
        match v {
            Value::Number(n) if n.is_finite() && *n != 0.0 => Some(ChaveCriterio::Numero(bits(*n))),
            Value::Text(t) => {
                let aparado = t.trim();
                if aparado.is_empty() || t.contains('*') || t.contains('?')
                    || aparado.starts_with(['<', '>', '='])
                    // `"2"` casa também o número 2: fica com a varredura.
                    || crate::celulas::number::from_js_string(&aparado.replacen(',', ".", 1)).is_some() {
                    return None;
                }
                Some(ChaveCriterio::Texto(minusculas(t)))
            }
            _ => None,
        }
    }

    /// As chaves que casam com o critério, pela regra do
    /// [`crate::funcoes::fn_helpers::make_predicate`]: uma só para a igualdade
    /// simples; zero casa também com a vazia; `""` com a vazia; a célula vazia
    /// como critério casa com vazia, zero, `""` e FALSO (o `compare`).
    pub fn alternativas(v: &Value) -> Option<Vec<Self>> {
        use ChaveCriterio::*;
        match v {
            // Como o Excel: o critério 0 não casa com célula vazia (só o "" casa).
            Value::Number(n) if *n == 0.0 => Some(vec![Numero(bits(0.0))]),
            Value::Text(t) if t.is_empty() => Some(vec![TextoVazio, Vazia]),
            Value::Empty => Some(vec![Vazia, Numero(bits(0.0)), TextoVazio, Falso]),
            Value::Bool(true) => Some(vec![Verdadeiro]),
            Value::Bool(false) => Some(vec![Falso, Vazia]),
            _ => Self::do_criterio(v).map(|k| vec![k]),
        }
    }

    /// A ordem das chaves no [`Indice`]: números, textos (como o `compare`) e as outras.
    fn ordem(&self, outra: &Self) -> std::cmp::Ordering {
        use ChaveCriterio::*;
        let tipo = |k: &Self| match k { Numero(_) => 0, Texto(_) => 1, Vazia => 2, TextoVazio => 3, Falso => 4, Verdadeiro => 5, Erro => 6 };
        match (self, outra) {
            (Numero(a), Numero(b)) => f64::from_bits(*a).total_cmp(&f64::from_bits(*b)),
            (Texto(a), Texto(b)) => a.cmp(b),
            _ => tipo(self).cmp(&tipo(outra)),
        }
    }

    /// Se `casa` aceita uma célula com esta chave. `texto` é reaproveitado entre as chamadas.
    fn passa(&self, casa: &dyn Fn(&Value) -> bool, texto: &mut Value) -> bool {
        use ChaveCriterio::*;
        match self {
            Numero(b) => casa(&Value::Number(f64::from_bits(*b))),
            Texto(t) => {
                if let Value::Text(s) = texto { s.clear(); s.push_str(t); } else { *texto = Value::Text(t.to_string()); }
                casa(texto)
            }
            Vazia => casa(&Value::Empty),
            TextoVazio => casa(&Value::Text(String::new())),
            Falso => casa(&Value::Bool(false)),
            Verdadeiro => casa(&Value::Bool(true)),
            Erro => casa(&Value::erro(crate::celulas::values::ErrorCode::Na)),
        }
    }
}

/// Texto que muda de resposta em minúsculas: o sigma (final ou não) e o "İ", que vira duas letras.
fn minuscula_incerta(t: &str) -> bool {
    !t.is_ascii() && t.contains(['σ', 'ς', 'Σ', '\u{307}', 'İ'])
}

/// O que se acumulou das linhas de um grupo.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Grupo {
    /// Linhas cujos critérios casaram (o `CONT.SES`).
    pub linhas: u64,
    /// Dessas, quantas têm número na faixa agregada (o `MÉDIASES` divide por isto).
    pub numeros: u32,
    pub soma: f64,
    /// O que a `soma` perdeu nos arredondamentos (Neumaier). Ver [`Self::compensar`].
    resto: f64,
    pub maximo: f64,
    pub minimo: f64,
}

impl Grupo {
    fn somar(&mut self, n: f64) {
        let t = self.soma + n;
        self.resto += if self.soma.abs() >= n.abs() { (self.soma - t) + n } else { (n - t) + self.soma };
        self.soma = t;
    }

    fn juntar(&mut self, outro: &Grupo) {
        if outro.numeros > 0 {
            if self.numeros == 0 {
                (self.maximo, self.minimo) = (outro.maximo, outro.minimo);
            } else {
                self.maximo = self.maximo.max(outro.maximo);
                self.minimo = self.minimo.min(outro.minimo);
            }
        }
        self.linhas += outro.linhas;
        self.numeros += outro.numeros;
        self.somar(outro.soma);
        self.resto += outro.resto;
    }

    pub(crate) fn acrescentar(&mut self, numero: Option<f64>) {
        self.linhas += 1;
        if let Some(n) = numero {
            if self.numeros == 0 {
                self.maximo = n;
                self.minimo = n;
            } else {
                self.maximo = self.maximo.max(n);
                self.minimo = self.minimo.min(n);
            }
            self.numeros += 1;
            self.somar(n);
        }
    }

    /// Devolve à soma o que ela perdeu: o mesmo número em qualquer ordem de parcelas.
    pub(crate) fn compensar(mut self) -> Self {
        if (self.soma + self.resto).is_finite() { self.soma += self.resto; }
        self.resto = 0.0;
        self
    }
}

/// Os grupos com uma das colunas em ordem de valor, para o critério que não é igualdade.
#[derive(Debug)]
struct Indice {
    /// As chaves das outras colunas → o trecho de `chaves` com elas.
    blocos: HashMap<Vec<ChaveCriterio>, (usize, usize)>,
    /// A chave da coluna, em ordem dentro de cada bloco, e o grupo dela.
    chaves: Vec<ChaveCriterio>,
    grupos: Vec<Grupo>,
    /// Árvore de somas sobre pedaços de [`PEDACO`] grupos: folhas a partir da metade.
    arvore: Vec<Grupo>,
}

const PEDACO: usize = 16;

impl Indice {
    fn novo(grupos: &HashMap<Vec<ChaveCriterio>, Grupo>, coluna: usize) -> Self {
        let mut ordem: Vec<(&Vec<ChaveCriterio>, &Grupo)> = grupos.iter().collect();
        let outras = |t: &Vec<ChaveCriterio>| -> Vec<ChaveCriterio> {
            t.iter().enumerate().filter(|(i, _)| *i != coluna).map(|(_, k)| k.clone()).collect()
        };
        ordem.sort_unstable_by(|(a, _), (b, _)| {
            (0..a.len()).filter(|&i| i != coluna).map(|i| a[i].ordem(&b[i])).find(|o| o.is_ne())
                .unwrap_or_else(|| a[coluna].ordem(&b[coluna]))
        });
        let mesmo_bloco = |a: &[ChaveCriterio], b: &[ChaveCriterio]| (0..a.len()).all(|i| i == coluna || a[i] == b[i]);
        let mut blocos = HashMap::new();
        let mut inicio = 0;
        for trecho in ordem.chunk_by(|(a, _), (b, _)| mesmo_bloco(a, b)) {
            blocos.insert(outras(trecho[0].0), (inicio, inicio + trecho.len()));
            inicio += trecho.len();
        }
        let chaves = ordem.iter().map(|(t, _)| t[coluna].clone()).collect();
        let grupos: Vec<Grupo> = ordem.iter().map(|(_, g)| **g).collect();
        let folhas = grupos.len().div_ceil(PEDACO);
        let mut arvore = vec![Grupo::default(); 2 * folhas];
        for (i, pedaco) in grupos.chunks(PEDACO).enumerate() {
            for g in pedaco { arvore[folhas + i].juntar(g); }
        }
        for i in (1..folhas).rev() {
            let (a, b) = (arvore[2 * i], arvore[2 * i + 1]);
            arvore[i].juntar(&a);
            arvore[i].juntar(&b);
        }
        Indice { blocos, chaves, grupos, arvore }
    }

    /// A junção dos grupos de `a..e`.
    fn somar_trecho(&self, a: usize, e: usize, total: &mut Grupo) {
        let (p, q) = (a.div_ceil(PEDACO), e / PEDACO);
        if p >= q {
            self.grupos[a..e].iter().for_each(|g| total.juntar(g));
            return;
        }
        self.grupos[a..p * PEDACO].iter().chain(&self.grupos[q * PEDACO..e]).for_each(|g| total.juntar(g));
        let folhas = self.arvore.len() / 2;
        let (mut p, mut q) = (p + folhas, q + folhas);
        while p < q {
            if p % 2 == 1 { total.juntar(&self.arvore[p]); p += 1; }
            if q % 2 == 1 { q -= 1; total.juntar(&self.arvore[q]); }
            p /= 2;
            q /= 2;
        }
    }

    /// Os trechos do bloco `a..e` que casam com o critério: longe do pivô a resposta é a mesma para o tipo
    /// inteiro, e basta perguntar uma vez; perto dele, chave a chave.
    fn trechos(&self, (a, e): (usize, usize), c: &Condicao) -> Vec<(usize, usize)> {
        use ChaveCriterio::*;
        let ponto = |de: usize, ate: usize, antes: &dyn Fn(&ChaveCriterio) -> bool| de + self.chaves[de..ate].partition_point(antes);
        let textos = ponto(a, e, &|k| matches!(k, Numero(_)));
        let resto = ponto(textos, e, &|k| matches!(k, Texto(_)));
        let (n0, n1) = match c.pivo {
            Pivo::Numero(x, _) => {
                let folga = x.abs() * 4e-15;
                let n0 = ponto(a, textos, &|k| matches!(k, Numero(b) if f64::from_bits(*b) < x - folga));
                (n0, ponto(n0, textos, &|k| matches!(k, Numero(b) if f64::from_bits(*b) <= x + folga)))
            }
            _ => (textos, textos),
        };
        let (t0, t1) = match &c.pivo {
            Pivo::Numero(_, true) => (textos, resto),
            Pivo::Texto(x) => {
                let t0 = ponto(textos, resto, &|k| matches!(k, Texto(t) if **t < **x));
                (t0, ponto(t0, resto, &|k| matches!(k, Texto(t) if **t <= **x)))
            }
            Pivo::Prefixo(x) => {
                let t0 = ponto(textos, resto, &|k| matches!(k, Texto(t) if **t < **x));
                (t0, ponto(t0, resto, &|k| matches!(k, Texto(t) if t.starts_with(&**x))))
            }
            _ => (resto, resto),
        };
        let mut saida: Vec<(usize, usize)> = Vec::new();
        let mut texto = Value::Empty;
        let mut por = |i: usize, f: usize| {
            if i < f && self.chaves[i].passa(&c.casa, &mut texto) {
                match saida.last_mut() {
                    Some(u) if u.1 == i => u.1 = f,
                    _ => saida.push((i, f)),
                }
            }
        };
        por(a, n0);
        (n0..n1).for_each(|i| por(i, i + 1));
        por(n1, textos);
        por(textos, t0);
        (t0..t1).for_each(|i| por(i, i + 1));
        por(t1, resto);
        (resto..e).for_each(|i| por(i, i + 1));
        saida
    }
}

/// Um critério pronto para perguntar às chaves.
struct Condicao {
    casa: Predicate,
    pivo: Pivo,
}

/// Os grupos de um conjunto de faixas de critério (e de uma faixa agregada,
/// quando há).
#[derive(Debug, Default)]
pub struct Agregado {
    grupos: HashMap<Vec<ChaveCriterio>, Grupo>,
    /// Um por coluna de critério, montado na primeira vez que ela é consultada fora da igualdade.
    indices: Vec<std::sync::OnceLock<Indice>>,
    /// Há texto que muda de resposta em minúsculas ([`minuscula_incerta`]): fora da igualdade, varrer.
    incerto: bool,
    /// Posições lidas, e as da faixa que ficaram além da área usada (não lidas: são vazias).
    lidas: u64,
    fora: u64,
}

impl Agregado {
    /// O grupo da tupla de critérios; vazio (zeros) quando nenhuma linha casou.
    pub fn grupo(&self, chaves: &[ChaveCriterio]) -> Grupo {
        self.grupos.get(chaves).copied().unwrap_or_default()
    }

    /// A junção dos grupos que casam com todos os critérios de cada coluna (na ordem das faixas com que o
    /// agregado foi montado). `None`: varrer célula por célula sai melhor ou é o único jeito certo.
    pub fn consultar(&self, criterios: &[Vec<&Value>]) -> Option<Grupo> {
        let condicoes: Vec<Vec<Condicao>> = criterios.iter().map(|cs| cs.iter()
            .map(|c| Condicao { casa: make_predicate(c), pivo: pivo_do_criterio(c) }).collect()).collect();
        let mut texto = Value::Empty;
        let mut passa = |coluna: usize, k: &ChaveCriterio| condicoes[coluna].iter().all(|c| k.passa(&c.casa, &mut texto));
        // A coluna com um critério de igualdade tem poucas chaves possíveis: as dele que os outros aceitam.
        let mut simples = true;
        let iguais: Vec<Option<Vec<ChaveCriterio>>> = criterios.iter().enumerate().map(|(i, cs)| {
            let mut chaves = cs.iter().find_map(|c| ChaveCriterio::alternativas(c))?;
            if cs.len() > 1 {
                simples = false;
                chaves.retain(|k| passa(i, k));
            }
            Some(chaves)
        }).collect();
        simples &= iguais.iter().all(Option::is_some);
        if !simples && (self.incerto || criterios.iter().flatten().any(|c| matches!(c, Value::Text(t) if minuscula_incerta(t)))) {
            return None;
        }
        let mut total = Grupo::default();
        let combinacoes = iguais.iter().flatten().try_fold(1usize, |n, a| n.checked_mul(a.len()).filter(|&n| n <= 256))?;
        // A tupla de cada combinação das colunas de igualdade.
        let tuplas = (0..combinacoes).map(|mut i| iguais.iter().flatten().map(|a| {
            let k = a[i % a.len()].clone();
            i /= a.len();
            k
        }).collect::<Vec<_>>());
        let livres: Vec<usize> = (0..criterios.len()).filter(|&i| iguais[i].is_none()).collect();
        if livres.is_empty() {
            tuplas.for_each(|t| total.juntar(&self.grupo(&t)));
        } else {
            let coluna = livres.iter().copied().find(|&i| condicoes[i].iter().any(|c| matches!(c.pivo, Pivo::Numero(..)))).unwrap_or(livres[0]);
            let indice = self.indices.get(coluna)?.get_or_init(|| Indice::novo(&self.grupos, coluna));
            let mut somar = |bloco: (usize, usize)| {
                let mut trechos = vec![bloco];
                for c in &condicoes[coluna] {
                    trechos = trechos.into_iter().flat_map(|t| indice.trechos(t, c)).collect();
                }
                for (a, e) in trechos { indice.somar_trecho(a, e, &mut total); }
            };
            if livres.len() == 1 {
                tuplas.filter_map(|t| indice.blocos.get(&t)).for_each(|&b| somar(b));
            } else {
                if indice.blocos.len() as u64 * 8 > self.lidas {
                    return None;
                }
                let outras: Vec<usize> = (0..criterios.len()).filter(|&i| i != coluna).collect();
                for (t, &b) in &indice.blocos {
                    if t.iter().zip(&outras).all(|(k, &i)| match &iguais[i] { Some(a) => a.contains(k), None => passa(i, k) }) {
                        somar(b);
                    }
                }
            }
        }
        if self.fora > 0 && condicoes.iter().flatten().all(|c| (c.casa)(&Value::Empty)) {
            total.linhas += self.fora;
        }
        Some(total)
    }

    /// Anota as posições da faixa (`total`) que não foram lidas.
    pub(crate) fn com_total(mut self, total: u64, lidas: u64) -> Self {
        self.fora = total.saturating_sub(lidas);
        self.lidas = lidas;
        self
    }

    /// Uma faixa toda além da área usada: só vazias.
    pub(crate) fn so_vazias(total: u64, colunas: usize) -> Self {
        Agregado { indices: (0..colunas).map(|_| Default::default()).collect(), fora: total, ..Default::default() }
    }

    pub fn len(&self) -> usize {
        self.grupos.len()
    }

    pub fn is_empty(&self) -> bool {
        self.grupos.is_empty()
    }

    /// Monta o agregado lendo cada posição `(linha, coluna)` de
    /// `0..linhas × 0..colunas`: `chave(i, r_off, c_off)` dá o código
    /// ([`LeitorChaves`]) da faixa de critério `i` (`Err`: um `NaN`, desiste)
    /// e `numero(r_off, c_off)` o número da faixa agregada, se for número.
    /// `chaves` traduz os códigos de volta no fim. `None` quando um `NaN`
    /// aparece ou há grupos demais.
    pub(crate) fn montar(
        n_criterios: usize,
        tem_soma: bool,
        linhas: u32,
        colunas: u32,
        mut chave: impl FnMut(usize, u32, u32) -> Result<u32, ()>,
        mut numero: impl FnMut(u32, u32) -> Option<f64>,
        chaves: impl FnOnce() -> Vec<ChaveCriterio>,
    ) -> Option<Self> {
        // Até 4 critérios a tupla de códigos cabe num `u128`; acima, `Vec`.
        let mut curtos: HashMap<u128, Grupo, std::hash::BuildHasherDefault<crate::celulas::mapa_chave::HasherChave>> = Default::default();
        let mut longos: HashMap<Vec<u32>, Grupo> = HashMap::new();
        let curto = n_criterios <= 4;
        let mut corrida: Option<(u128, Grupo)> = None;
        let mut tupla: Vec<u32> = Vec::with_capacity(n_criterios);
        for r in 0..linhas {
            for c in 0..colunas {
                tupla.clear();
                for i in 0..n_criterios {
                    match chave(i, r, c) {
                        Ok(codigo) => tupla.push(codigo),
                        Err(()) => return None,
                    }
                }
                let valor = if tem_soma { numero(r, c) } else { None };
                let grupo = if curto {
                    let k = tupla.iter().fold(0u128, |k, &c| (k << 32) | c as u128);
                    // Linhas seguidas com a mesma chave (as vazias, sobretudo) somam
                    // fora do mapa, continuando o grupo que já estava lá: a soma fica
                    // na ordem das linhas, a mesma da varredura.
                    if corrida.as_ref().is_none_or(|(ck, _)| *ck != k) {
                        if let Some((ck, g)) = corrida.take() { curtos.insert(ck, g); }
                        if curtos.len() > MAX_GRUPOS { return None; }
                        corrida = Some((k, curtos.get(&k).copied().unwrap_or_default()));
                    }
                    &mut corrida.as_mut().expect("acabou de entrar").1
                } else {
                    if longos.len() >= MAX_GRUPOS && !longos.contains_key(&tupla) {
                        return None;
                    }
                    longos.entry(tupla.clone()).or_default()
                };
                grupo.acrescentar(valor);
            }
        }
        if let Some((ck, g)) = corrida { curtos.insert(ck, g); }
        let chaves = chaves();
        let incerto = chaves.iter().any(|k| matches!(k, ChaveCriterio::Texto(t) if minuscula_incerta(t)));
        let traduzir = |codigos: &mut dyn Iterator<Item = u32>| -> Vec<ChaveCriterio> {
            codigos.map(|c| chaves[c as usize].clone()).collect()
        };
        let mut grupos = HashMap::with_capacity(curtos.len() + longos.len());
        for (k, g) in curtos {
            let mut codigos = (0..n_criterios).rev().map(|i| (k >> (32 * i)) as u32);
            grupos.insert(traduzir(&mut codigos), g);
        }
        for (k, g) in longos {
            grupos.insert(traduzir(&mut k.into_iter()), g);
        }
        Some(Agregado { grupos, indices: (0..n_criterios).map(|_| Default::default()).collect(), incerto, lidas: linhas as u64 * colunas as u64, fora: 0 })
    }
}

/// Um retângulo sem o nome da aba, como chave.
pub(crate) type Area = (u32, u32, u32, u32);

/// Os agregados guardados de uma aba, válidos enquanto ela não muda.
#[derive(Default)]
pub(crate) struct Agregados {
    /// A geração da aba quando foram montados (ver `Sheet::geracao`).
    pub geracao: u64,
    /// `(faixa agregada, faixas de critério) → agregado`; `None`: não dá para agregar (não tentar de novo).
    pub mapa: HashMap<(Option<Area>, Vec<Area>), Option<Arc<Agregado>>>,
    /// Quantas fórmulas já varreram estas faixas ([`VARRER_ANTES`]).
    pub pedidos: HashMap<(Option<Area>, Vec<Area>), u32>,
    /// Grupos guardados em todos os agregados do mapa (para o teto [`LIMITE_GRUPOS`]).
    pub grupos: usize,
}

/// Teto de grupos guardados por aba (~200 MB): `CONT.SE($A$2:A2;A2)` arrastado em 30 mil
/// linhas monta uma tabela nova por linha, e sem teto passava de dezenas de GB.
pub(crate) const LIMITE_GRUPOS: usize = 2_000_000;

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn criterio_indexavel_e_o_de_igualdade_simples() {
        assert_eq!(ChaveCriterio::do_criterio(&Value::Number(2.0)), Some(ChaveCriterio::Numero(2.0f64.to_bits())));
        assert_eq!(ChaveCriterio::do_criterio(&Value::Number(0.0)), None);
        assert_eq!(ChaveCriterio::do_criterio(&Value::Number(f64::NAN)), None);
        assert_eq!(ChaveCriterio::do_criterio(&Value::Text("Sul".into())), Some(ChaveCriterio::Texto(Arc::from("sul"))));
        assert_eq!(ChaveCriterio::do_criterio(&Value::Text("ÁGUA".into())), Some(ChaveCriterio::Texto(Arc::from("água"))));
        assert_eq!(ChaveCriterio::do_criterio(&Value::Text(">10".into())), None);
        assert_eq!(ChaveCriterio::do_criterio(&Value::Text("a*".into())), None);
        assert_eq!(ChaveCriterio::do_criterio(&Value::Text("".into())), None);
        assert_eq!(ChaveCriterio::do_criterio(&Value::Bool(true)), None);
        assert_eq!(ChaveCriterio::do_criterio(&Value::Empty), None);
    }

    /// #142: SOMASES, CONT.SES, MÉDIASES e MÁXIMOSES com comparação de número (`">x"`) passam pelos grupos;
    /// sorteio contra a conta feita à mão linha a linha (número, texto, vazia, FALSO; limites iguais ao valor).
    #[test]
    fn comparacao_de_numero_pelos_grupos_bate_com_a_varredura() {
        use crate::planilha::sheet::Sheet;
        let mut semente = 0x2545_f491_4f6c_dd1du64;
        let mut sorteio = |n: u64| { semente ^= semente << 13; semente ^= semente >> 7; semente ^= semente << 17; semente % n };
        let linhas = 3000u32;
        let mut s = Sheet::new("Plan1");
        // (região, critério, valor): o critério é número, texto, vazio ou FALSO.
        let mut dados: Vec<(bool, Option<f64>, Option<f64>)> = Vec::new();
        for r in 0..linhas {
            let sul = sorteio(2) == 0;
            s.set_cell_raw(r, 0, if sul { "Sul" } else { "Norte" }.into(), None);
            let crit = match sorteio(10) {
                0 => { s.set_cell_raw(r, 1, "abc".into(), None); None }
                1 => None,
                2 => { s.set_cell_raw(r, 1, "FALSO".into(), None); None }
                _ => { let x = sorteio(20) as f64 - 5.0; s.set_cell_raw(r, 1, x.to_string(), None); Some(x) }
            };
            let valor = (sorteio(5) != 0).then(|| sorteio(1000) as f64);
            match valor { Some(v) => s.set_cell_raw(r, 2, v.to_string(), None), None => s.set_cell_raw(r, 2, "x".into(), None) }
            dados.push((sul, crit, valor));
        }
        let ops: [(&str, fn(f64, f64) -> bool); 4] = [(">", |y, x| y > x), (">=", |y, x| y >= x), ("<", |y, x| y < x), ("<=", |y, x| y <= x)];
        let mut celula = 0u32;
        for _ in 0..30 {
            let (op, casa) = ops[sorteio(4) as usize];
            let x = sorteio(24) as f64 - 7.0;
            let so_sul = sorteio(2) == 0;
            let linhas_que_casam: Vec<&(bool, Option<f64>, Option<f64>)> = dados.iter()
                .filter(|(sul, c, _)| (!so_sul || *sul) && c.is_some_and(|y| casa(y, x))).collect();
            let numeros: Vec<f64> = linhas_que_casam.iter().filter_map(|d| d.2).collect();
            let soma: f64 = numeros.iter().sum();
            let filtro = if so_sul { format!("A1:A{linhas};\"Sul\";") } else { String::new() };
            let crit = format!("B1:B{linhas};\"{op}{x}\"");
            let casos = [
                (format!("=SOMASES(C1:C{linhas};{filtro}{crit})"), Value::Number(soma)),
                (format!("=CONT.SES({filtro}{crit})"), Value::Number(linhas_que_casam.len() as f64)),
                (format!("=MÉDIASES(C1:C{linhas};{filtro}{crit})"),
                    if numeros.is_empty() { Value::Empty } else { Value::Number(soma / numeros.len() as f64) }),
                (format!("=MÁXIMOSES(C1:C{linhas};{filtro}{crit})"),
                    Value::Number(if numeros.is_empty() { 0.0 } else { numeros.iter().copied().fold(f64::MIN, f64::max) })),
            ];
            for (formula, esperado) in casos {
                s.set_cell_raw(celula, 10, formula.clone(), None);
                let obtido = s.get_value(celula, 10);
                match (&obtido, &esperado) {
                    (Value::Number(a), Value::Number(b)) => assert!((a - b).abs() <= 1e-9 * b.abs().max(1.0), "{formula}: {a} ≠ {b}"),
                    // MÉDIASES sem nenhum número: #DIV/0!.
                    (_, Value::Empty) => assert!(obtido.is_error(), "{formula}: {obtido:?}"),
                    _ => panic!("{formula}: {obtido:?}, esperado {esperado:?}"),
                }
                celula += 1;
            }
        }
    }

    #[test]
    fn agrupa_e_acumula() {
        // Critério 0: região; critério 1: ano; soma: valor.
        let regiao = ["Sul", "Norte", "sul", "Sul", "Norte", ""];
        let ano = [1.0, 1.0, 1.0, 2.0, 1.0, 1.0];
        let valor = [Value::Number(10.0), Value::Number(5.0), Value::Number(7.0), Value::Number(100.0), Value::Text("x".into()), Value::Number(1.0)];
        let sem_pool = |_: i32| "";
        let leitor = std::cell::RefCell::new(LeitorChaves::novo(&sem_pool));
        let ag = Agregado::montar(2, true, 6, 1,
            |i, r, _| leitor.borrow_mut().da_celula(&match i {
                0 => Value::Text(regiao[r as usize].into()),
                _ => Value::Number(ano[r as usize]),
            }),
            |r, _| match valor[r as usize] { Value::Number(n) => Some(n), _ => None },
            || std::mem::take(&mut leitor.borrow_mut().chaves),
        ).expect("monta");
        let sul1 = ag.grupo(&[ChaveCriterio::Texto(Arc::from("sul")), ChaveCriterio::Numero(1.0f64.to_bits())]);
        assert_eq!(sul1, Grupo { linhas: 2, numeros: 2, soma: 17.0, resto: 0.0, maximo: 10.0, minimo: 7.0 });
        let norte1 = ag.grupo(&[ChaveCriterio::Texto(Arc::from("norte")), ChaveCriterio::Numero(1.0f64.to_bits())]);
        assert_eq!(norte1, Grupo { linhas: 2, numeros: 1, soma: 5.0, resto: 0.0, maximo: 5.0, minimo: 5.0 });
        let nada = ag.grupo(&[ChaveCriterio::Texto(Arc::from("leste")), ChaveCriterio::Numero(1.0f64.to_bits())]);
        assert_eq!(nada, Grupo::default());
        // A linha com região vazia fica no grupo da vazia (critério zero ou "" a acha).
        assert_eq!(ag.len(), 4);
    }

    #[test]
    fn nan_desiste_do_agregado() {
        let sem_pool = |_: i32| "";
        let mut leitor = LeitorChaves::novo(&sem_pool);
        let ag = Agregado::montar(1, false, 3, 1,
            |_, r, _| leitor.da_celula(&if r == 1 { Value::Number(f64::NAN) } else { Value::Number(1.0) }),
            |_, _| None, Vec::new);
        assert!(ag.is_none());
    }

    #[test]
    fn leitor_de_chaves_reaproveita_por_id_e_respeita_logico() {
        let textos = ["Sul", "VERDADEIRO", ""];
        let texto = |id: i32| textos[id as usize];
        let mut leitor = LeitorChaves::novo(&texto);
        let mut chave = |cru, literal| leitor.do_cru(cru, literal);
        assert_eq!(chave(Cru::Texto(0), true), Ok(0));
        assert_eq!(chave(Cru::Texto(0), true), Ok(0), "mesmo código");
        assert_eq!(chave(Cru::Texto(1), true), Ok(1), "o lógico");
        assert_eq!(chave(Cru::Texto(1), false), Ok(2), "o texto");
        assert_eq!(chave(Cru::Texto(2), false), Ok(3), "texto vazio");
        assert_eq!(chave(Cru::Numero(-0.0), true), Ok(4));
        assert_eq!(chave(Cru::Numero(f64::NAN), true), Err(()));
        assert_eq!(leitor.chaves, vec![ChaveCriterio::Texto(Arc::from("sul")), ChaveCriterio::Verdadeiro,
            ChaveCriterio::Texto(Arc::from("verdadeiro")), ChaveCriterio::TextoVazio, ChaveCriterio::Numero(0)]);
        // "SUL" escrito de outro jeito numa célula calculada: o mesmo código.
        assert_eq!(leitor.da_celula(&Value::Text("SUL".into())), Ok(0));
    }
}
