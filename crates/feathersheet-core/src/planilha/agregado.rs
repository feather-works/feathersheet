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
//! Comparação com número (`">10"`, `"<=5"`, #142) também: a fórmula passa pelos grupos e junta os de chave
//! numérica que casam ([`Agregado::grupo_filtrado`]). `"<>x"`, `"a*"`, `">b"` e lógico continuam no caminho
//! célula por célula.
//!
//! Frente de velocidade V2 do plano (`docs/planejamento/PLANO-MEMORIA-400MB.md`).

use std::collections::HashMap;
use std::sync::Arc;

use crate::celulas::values::Value;
use crate::planilha::data_table::Cru;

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
    /// O lógico FALSO (só o critério vazio casa com ele).
    Falso,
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
    /// Código por id de texto no pool: [`NAO_VISTO`], [`NAO_CASA`] ou o código.
    por_id: Vec<u32>,
    /// Os mesmos, separados para a célula lógica (`literal`), que não casa.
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
const NAO_CASA: u32 = u32::MAX - 1;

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

    fn numero(&mut self, n: f64) -> Result<Option<u32>, ()> {
        if n.is_nan() {
            return Err(());
        }
        let b = bits(n);
        if let Some(&c) = self.por_numero.get(&b) {
            return Ok(Some(c));
        }
        let c = self.codigo(ChaveCriterio::Numero(b));
        self.por_numero.insert(b, c);
        Ok(Some(c))
    }

    /// O código de um valor cru (número ou id de texto no pool).
    /// `literal`: o cru veio da coluna de dados, onde `VERDADEIRO`/`FALSO`
    /// no pool são a célula lógica (não casa com critério indexável); o
    /// resultado de fórmula guarda lógico à parte, então ali é texto mesmo.
    pub(crate) fn do_cru(&mut self, cru: Cru, literal: bool) -> Result<Option<u32>, ()> {
        let id = match cru {
            Cru::Numero(n) => return self.numero(n),
            Cru::Texto(id) => id,
        };
        let Ok(at) = usize::try_from(id) else { return Ok(None) };
        let ja = if literal { &self.por_id_literal } else { &self.por_id };
        match ja.get(at).copied() {
            Some(NAO_CASA) => return Ok(None),
            Some(c) if c != NAO_VISTO => return Ok(Some(c)),
            _ => {}
        }
        let bruto = (self.texto_do_pool)(id);
        let texto = crate::planilha::data_table::sem_marca(bruto);
        let codigo = if texto.is_empty() {
            self.codigo(ChaveCriterio::TextoVazio)
        } else if literal && bruto == "FALSO" {
            self.codigo(ChaveCriterio::Falso)
        } else if literal && bruto == "VERDADEIRO" {
            NAO_CASA
        } else {
            self.codigo(ChaveCriterio::Texto(minusculas(texto)))
        };
        let tabela = if literal { &mut self.por_id_literal } else { &mut self.por_id };
        if at >= tabela.len() {
            tabela.resize(at + 1, NAO_VISTO);
        }
        tabela[at] = codigo;
        Ok((codigo != NAO_CASA).then_some(codigo))
    }

    /// O código de uma célula já calculada (número, ou texto não vazio sem maiúsculas; vazia, lógico e
    /// erro não casam; `NaN` casa com qualquer número: `Err`), sem passar o texto para minúscula de
    /// novo a cada linha.
    pub(crate) fn da_celula(&mut self, v: &Value) -> Result<Option<u32>, ()> {
        match v {
            Value::Number(n) => self.numero(*n),
            Value::Text(t) if !t.is_empty() => {
                if let Some(&c) = self.por_texto.get(t.as_str()) {
                    return Ok(Some(c));
                }
                let c = self.codigo(ChaveCriterio::Texto(minusculas(t)));
                self.por_texto.insert(t.as_str().into(), c);
                Ok(Some(c))
            }
            Value::Text(_) => Ok(Some(self.codigo(ChaveCriterio::TextoVazio))),
            Value::Empty => Ok(Some(self.vazia())),
            Value::Bool(false) => Ok(Some(self.codigo(ChaveCriterio::Falso))),
            _ => Ok(None),
        }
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
            _ => Self::do_criterio(v).map(|k| vec![k]),
        }
    }
}

/// O que se acumulou das linhas de um grupo.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Grupo {
    /// Linhas cujos critérios casaram (o `CONT.SES`).
    pub linhas: u32,
    /// Dessas, quantas têm número na faixa agregada (o `MÉDIASES` divide por isto).
    pub numeros: u32,
    pub soma: f64,
    pub maximo: f64,
    pub minimo: f64,
}

impl Grupo {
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
        self.soma += outro.soma;
    }

    fn acrescentar(&mut self, numero: Option<f64>) {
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
            self.soma += n;
        }
    }
}

/// Os grupos de um conjunto de faixas de critério (e de uma faixa agregada,
/// quando há).
#[derive(Debug, Default)]
pub struct Agregado {
    grupos: HashMap<Vec<ChaveCriterio>, Grupo>,
    /// Posições da faixa que ficaram além da área usada (não lidas: são vazias).
    fora: u64,
}

impl Agregado {
    /// O grupo da tupla de critérios; vazio (zeros) quando nenhuma linha casou.
    pub fn grupo(&self, chaves: &[ChaveCriterio]) -> Grupo {
        self.grupos.get(chaves).copied().unwrap_or_default()
    }

    /// A junção dos grupos de cada combinação das alternativas
    /// ([`ChaveCriterio::alternativas`]); as posições além da área usada entram
    /// na contagem quando todo critério aceita a vazia. `None`: combinações demais.
    pub fn grupo_de(&self, alternativas: &[Vec<ChaveCriterio>]) -> Option<Grupo> {
        let combinacoes = alternativas.iter().try_fold(1usize, |n, a| n.checked_mul(a.len()).filter(|&n| n <= 256))?;
        let mut total = Grupo::default();
        let mut tupla = Vec::with_capacity(alternativas.len());
        for mut i in 0..combinacoes {
            tupla.clear();
            for a in alternativas {
                tupla.push(a[i % a.len()].clone());
                i /= a.len();
            }
            total.juntar(&self.grupo(&tupla));
        }
        if alternativas.iter().all(|a| a.contains(&ChaveCriterio::Vazia)) {
            total.linhas = total.linhas.saturating_add(u32::try_from(self.fora).unwrap_or(u32::MAX));
        }
        Some(total)
    }

    /// A junção dos grupos cuja tupla `casa` aceita, passando por todos (um por combinação distinta de
    /// valores). As posições além da área usada ficam de fora: serve a critério que não casa com vazia.
    // shortcut: passa por todos os grupos a cada fórmula; com coluna de valores quase únicos (até MAX_GRUPOS)
    // custa perto da varredura. Ordenar as chaves numéricas e somar por prefixo, se aparecer esse caso.
    pub fn grupo_filtrado(&self, casa: impl Fn(&[ChaveCriterio]) -> bool) -> Grupo {
        // A ordem do mapa muda a cada execução: soma compensada (Neumaier) para o resultado não mudar no último bit.
        let (mut total, mut soma, mut erro) = (Grupo::default(), 0.0f64, 0.0f64);
        for (tupla, g) in &self.grupos {
            if !casa(tupla) { continue; }
            total.juntar(g);
            let t = soma + g.soma;
            erro += if soma.abs() >= g.soma.abs() { (soma - t) + g.soma } else { (g.soma - t) + soma };
            soma = t;
        }
        total.soma = soma + erro;
        total
    }

    /// Anota as posições da faixa (`total`) que não foram lidas.
    pub(crate) fn com_total(mut self, total: u64, lidas: u64) -> Self {
        self.fora = total.saturating_sub(lidas);
        self
    }

    /// Uma faixa toda além da área usada: só vazias.
    pub(crate) fn so_vazias(total: u64) -> Self {
        Agregado { grupos: HashMap::new(), fora: total }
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
        mut chave: impl FnMut(usize, u32, u32) -> Result<Option<u32>, ()>,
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
            'posicao: for c in 0..colunas {
                tupla.clear();
                for i in 0..n_criterios {
                    match chave(i, r, c) {
                        Ok(Some(codigo)) => tupla.push(codigo),
                        Ok(None) => continue 'posicao,
                        Err(()) => return None,
                    }
                }
                let valor = if tem_soma { numero(r, c) } else { None };
                let grupo = if curto {
                    let k = tupla.iter().fold(0u128, |k, &c| (k << 32) | c as u128);
                    // Linhas seguidas com a mesma chave (as vazias, sobretudo) somam
                    // num grupo local e vão ao mapa uma vez.
                    match &mut corrida {
                        Some((ck, g)) if *ck == k => { g.acrescentar(valor); continue 'posicao; }
                        _ => {}
                    }
                    if let Some((ck, g)) = corrida.replace((k, Grupo::default())) {
                        if curtos.len() >= MAX_GRUPOS && !curtos.contains_key(&ck) {
                            return None;
                        }
                        curtos.entry(ck).or_default().juntar(&g);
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
        if let Some((ck, g)) = corrida {
            if curtos.len() >= MAX_GRUPOS && !curtos.contains_key(&ck) {
                return None;
            }
            curtos.entry(ck).or_default().juntar(&g);
        }
        let chaves = chaves();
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
        Some(Agregado { grupos, fora: 0 })
    }
}

/// Um retângulo sem o nome da aba, como chave.
pub(crate) type Area = (u32, u32, u32, u32);

/// Os agregados guardados de uma aba, válidos enquanto ela não muda.
#[derive(Default)]
pub(crate) struct Agregados {
    /// A geração da aba quando foram montados (ver `Sheet::geracao`).
    pub geracao: u64,
    /// `(faixa agregada, faixas de critério) → agregado`.
    pub mapa: HashMap<(Option<Area>, Vec<Area>), Arc<Agregado>>,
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
        assert_eq!(sul1, Grupo { linhas: 2, numeros: 2, soma: 17.0, maximo: 10.0, minimo: 7.0 });
        let norte1 = ag.grupo(&[ChaveCriterio::Texto(Arc::from("norte")), ChaveCriterio::Numero(1.0f64.to_bits())]);
        assert_eq!(norte1, Grupo { linhas: 2, numeros: 1, soma: 5.0, maximo: 5.0, minimo: 5.0 });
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
        let mut chave = |cru, literal| leitor.do_cru(cru, literal).map(|c| c.map(|c| c as usize));
        assert_eq!(chave(Cru::Texto(0), true), Ok(Some(0)));
        assert_eq!(chave(Cru::Texto(0), true), Ok(Some(0)), "mesmo código");
        assert_eq!(chave(Cru::Texto(1), true), Ok(None));
        assert_eq!(chave(Cru::Texto(1), false), Ok(Some(1)));
        assert_eq!(chave(Cru::Texto(2), false), Ok(Some(2)), "texto vazio");
        assert_eq!(chave(Cru::Numero(-0.0), true), Ok(Some(3)));
        assert_eq!(chave(Cru::Numero(f64::NAN), true), Err(()));
        assert_eq!(leitor.chaves, vec![ChaveCriterio::Texto(Arc::from("sul")),
            ChaveCriterio::Texto(Arc::from("verdadeiro")), ChaveCriterio::TextoVazio, ChaveCriterio::Numero(0)]);
        // "SUL" escrito de outro jeito numa célula calculada: o mesmo código.
        assert_eq!(leitor.da_celula(&Value::Text("SUL".into())), Ok(Some(0)));
    }
}
