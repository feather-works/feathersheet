//! Ponte nativa entre as células e o motor de consultas do FeatherSheet.
//!
//! Tradução de `src/core/sheet-query.ts`. Os intervalos declarados (inclusive
//! colunas inteiras) são limitados à área realmente usada antes de alocar.
//! Os resultados são escritos como Value tipado, nunca como fórmula acidental.
//! O código é independente de Iced/Tauri e reutilizável numa futura WASM.

use crate::celulas::number::to_js_string;
use crate::celulas::refs::{Rect, MAX_COLS, MAX_ROWS};
use crate::celulas::values::Value;
use crate::consulta::query::Tabela;
use crate::planilha::sheet::Sheet;
use crate::planilha::workbook::Workbook;

fn titulo(valor: &Value) -> String {
    match valor {
        Value::Empty => String::new(),
        Value::Text(s) => s.clone(),
        Value::Number(n) => to_js_string(*n),
        Value::Bool(v) => if *v { "VERDADEIRO" } else { "FALSO" }.into(),
        Value::Error(e) => e.to_string(),
    }
}

fn linha_vazia(linha: &[Value]) -> bool {
    linha.iter().all(|v| matches!(v, Value::Empty)
        || matches!(v, Value::Text(t) if t.is_empty()))
}

/// Lê somente células existentes dentro do retângulo. A validação de
/// orçamento considera a INTERSEÇÃO com a área usada, nunca o intervalo
/// declarado inteiro. Isso evita ler 10 milhões de linhas ao selecionar A:A.
/// Usa Workbook::valor para avaliar fórmulas e referências entre abas.
pub fn ler_intervalo(
    workbook: &Workbook,
    indice: usize,
    area: Rect,
    tem_cabecalho: bool,
    max_celulas: u64,
) -> Result<Tabela, String> {
    ler_intervalo_vigiado(workbook, indice, area, tem_cabecalho, max_celulas, &mut || Ok(()))
}

/// [`ler_intervalo`] chamando `vigia` a cada linha: quem chama confere ali o limite de
/// memória (o motor não sabe medir a RAM) e um `Err` interrompe a leitura.
pub fn ler_intervalo_vigiado(
    workbook: &Workbook,
    indice: usize,
    area: Rect,
    tem_cabecalho: bool,
    max_celulas: u64,
    vigia: &mut dyn FnMut() -> Result<(), String>,
) -> Result<Tabela, String> {
    let aba = workbook.aba(indice).ok_or_else(|| crate::tr!("A aba de origem não existe"))?;
    let vazio = || Tabela { cabecalho: Vec::new(), linhas: Vec::new() };
    if aba.sheet.is_empty() { return Ok(vazio()); }
    let retangulo = area.normalized();
    if retangulo.r0 >= MAX_ROWS || retangulo.c0 >= MAX_COLS {
        return Ok(vazio());
    }
    let usado = aba.sheet.used_rect();
    let r0 = retangulo.r0;
    let c0 = retangulo.c0;
    let r1 = retangulo.r1.min(usado.r1).min(MAX_ROWS - 1);
    let c1 = retangulo.c1.min(usado.c1).min(MAX_COLS - 1);
    if r1 < r0 || c1 < c0 { return Ok(vazio()); }

    let altura = u64::from(r1 - r0) + 1;
    let largura = u64::from(c1 - c0) + 1;
    let total = altura.saturating_mul(largura);
    if total > max_celulas {
        return Err(crate::trf!("Intervalo efetivo de {total} células: FeatherQuery aceita até {max_celulas} por fonte. Reduza a seleção."
        ));
    }
    let mut cabecalho = Vec::with_capacity(largura as usize);
    for col in c0..=c1 {
        let bruto = if tem_cabecalho { workbook.valor(indice, r0, col) }
            else { Value::Empty };
        let nome = titulo(&bruto);
        cabecalho.push(if nome.is_empty() {
            format!("Coluna {}", col - c0 + 1)
        } else { nome });
    }
    let mut linhas = Vec::new();
    let primeira = if tem_cabecalho { r0.saturating_add(1) } else { r0 };
    if primeira <= r1 {
        for r in primeira..=r1 {
            vigia()?;
            let linha: Vec<Value> = (c0..=c1).map(|c| workbook.valor(indice, r, c)).collect();
            if !linha_vazia(&linha) { linhas.push(linha); }
        }
    }
    Ok(Tabela { cabecalho, linhas })
}

/// #172: colunas de uma aba copiadas como o app as guarda (blocos de números e ids de
/// texto), para o FeatherQuery gravar um resultado que só escolhe, ordena e renomeia
/// colunas sem montar uma tabela célula a célula: 1 milhão de linhas × 13 colunas
/// custava 6,7 s e 2 GB, o mesmo que abrir é 0,8 s e 150 MB.
pub struct CopiaDeColunas {
    pool: crate::celulas::pool::StringPool,
    colunas: Vec<ColunaCopiada>,
    /// Linhas de dados (sem o cabeçalho).
    pub linhas: u32,
}

struct ColunaCopiada {
    nome: String,
    num: Option<crate::planilha::column_store::ChunkedFloatColumn>,
    txt: Option<crate::planilha::column_store::ChunkedInt32Column>,
    /// Coluna de fórmula: os números calculados num bloco só (valores e máscara, como a carga do `.fshz`).
    numeros: Option<(Vec<f64>, Vec<u8>)>,
    /// O que não está nos blocos: fórmulas que não dão número, erros e avulsas.
    avulsas: Vec<(u32, Value)>,
}

/// Prepara a cópia de `colunas` ((coluna da aba, nome no cabeçalho), na ordem de saída).
/// `None` quando a área não é a aba de cima a baixo (cabeçalho na linha 1 e nada depois
/// da última linha): aí as colunas inteiras levariam o que está fora da área.
pub fn preparar_copia(workbook: &Workbook, indice: usize, area: &Rect, colunas: &[(u32, String)]) -> Option<CopiaDeColunas> {
    let aba = &workbook.aba(indice)?.sheet;
    let a = area.normalized();
    let usado = aba.used_rect();
    if a.r0 != 0 || a.r1 < usado.r1 || aba.is_empty() { return None; }
    // A área pode ir até o fim da grade (fonte de arquivo): conta até a última linha usada.
    let a = Rect::new(a.r0, a.c0, usado.r1, a.c1);
    let com_formula: std::collections::HashSet<u32> = aba.formulas.columns_in_use().iter().map(|u| u.col).collect();
    let mut avulsas_por_coluna: std::collections::HashMap<u32, Vec<(u32, Value)>> = Default::default();
    for &k in aba.cells.keys() {
        let (r, c) = Sheet::key_to_coord(k);
        if r >= 1 && r <= a.r1 && colunas.iter().any(|(x, _)| *x == c) && !com_formula.contains(&c) {
            avulsas_por_coluna.entry(c).or_default().push((r, workbook.valor(indice, r, c)));
        }
    }
    let colunas = colunas.iter().map(|(c, nome)| {
        if com_formula.contains(c) {
            // Coluna com fórmula: o valor calculado de cada linha (o `valor` lê o já calculado);
            // os números vão num bloco só, o resto avulso.
            let n = a.r1 as usize + 1;
            let (mut valores, mut mascara, mut avulsas) = (vec![0.0; n], vec![0u8; n.div_ceil(8)], Vec::new());
            for r in 1..=a.r1 {
                match workbook.valor(indice, r, *c) {
                    Value::Number(x) => { valores[r as usize] = x; mascara[r as usize >> 3] |= 1 << (r & 7); }
                    Value::Empty => {}
                    v => avulsas.push((r, v)),
                }
            }
            return ColunaCopiada { nome: nome.clone(), num: None, txt: None, numeros: Some((valores, mascara)), avulsas };
        }
        let (num, txt) = aba.data.clonar_coluna(*c);
        ColunaCopiada { nome: nome.clone(), num, txt, numeros: None, avulsas: avulsas_por_coluna.remove(c).unwrap_or_default() }
    }).collect();
    Some(CopiaDeColunas { pool: aba.pool.clone(), colunas, linhas: a.r1 })
}

impl CopiaDeColunas {
    /// Grava as colunas em `destino` a partir de A1, com o cabeçalho. O destino tem de estar
    /// vazio (aba nova): os ids de texto são os do pool copiado.
    pub fn gravar(self, destino: &mut Sheet) -> Result<Rect, String> {
        if !destino.is_empty() {
            return Err(crate::tr!("A aba de destino não está vazia").into());
        }
        if self.colunas.len() as u64 > u64::from(MAX_COLS) {
            return Err(crate::tr!("Resultado FeatherQuery excede os limites da planilha ou de memória").into());
        }
        destino.pool = self.pool;
        let largura = self.colunas.len() as u32;
        for (j, col) in self.colunas.into_iter().enumerate() {
            let j = j as u32;
            if col.num.is_some() || col.txt.is_some() { destino.instalar_coluna(j, col.num, col.txt); }
            if let Some((valores, mascara)) = &col.numeros { destino.carregar_coluna_numeros(j, valores, mascara); }
            for (r, v) in col.avulsas { destino.set_cell_valor(r, j, v); }
            destino.set_cell_valor(0, j, Value::Text(col.nome));
        }
        destino.terminar_carga();
        Ok(Rect::new(0, 0, self.linhas, largura.saturating_sub(1)))
    }
}

/// #172: executa a consulta sobre a área (cabeçalho na primeira linha) e grava o resultado em
/// `destino`, vazio, a partir de A1, sem ter a fonte inteira na memória: as etapas do começo
/// que andam linha a linha (filtrar, tipo, substituir, coluna nova…) recebem uma linha por
/// vez e cada linha pronta vai direto para a aba. Da primeira etapa que precisa da tabela
/// toda (ordenar, agrupar…) em diante, só o que sobrou até ali vira tabela. `vigia` recebe
/// as linhas lidas até agora (progresso e limite de memória; `Err` interrompe).
pub fn executar_para_aba(
    workbook: &Workbook,
    indice: usize,
    area: &Rect,
    passos: &[crate::consulta::query::Passo],
    fontes: &std::collections::HashMap<String, Tabela>,
    destino: &mut Sheet,
    vigia: &mut dyn FnMut(u64) -> Result<(), String>,
) -> Result<Rect, String> {
    let a = area.normalized();
    let aba = workbook.aba(indice).ok_or_else(|| crate::tr!("A aba de origem não existe"))?;
    let r1 = a.r1.min(aba.sheet.used_rect().r1).min(MAX_ROWS - 1);
    let c1 = a.c1.min(MAX_COLS - 1);
    let cabecalho = cabecalho_da_area(workbook, indice, &a)?;
    let mut r = a.r0;
    let mut fonte = |filtros: &[crate::consulta::query::TesteDeLinha], lidas: Option<&[bool]>| -> Result<Option<(Option<Vec<Value>>, u64)>, String> {
        r += 1;
        if r > r1 { return Ok(None); }
        Ok(Some((linha_da_aba(workbook, indice, r, a.c0, c1, filtros, lidas), u64::from(r - a.r0))))
    };
    executar_linhas_para_aba(cabecalho, &mut fonte, passos, fontes, destino, vigia)
}

/// Os nomes das colunas da área, pela primeira linha (como o [`ler_intervalo`] dá).
pub fn cabecalho_da_area(workbook: &Workbook, indice: usize, area: &Rect) -> Result<Vec<String>, String> {
    let a = area.normalized();
    Ok(ler_intervalo(workbook, indice, Rect::new(a.r0, a.c0, a.r0, a.c1.min(MAX_COLS - 1)), true, u64::MAX)?.cabecalho)
}

/// A linha `r` (colunas `c0..=c1`) se passa nos `filtros` (que olham só as colunas deles antes
/// de a linha ser lida inteira) e não é vazia; `None` se não.
/// `lidas`: só essas colunas são lidas (as outras vêm vazias); a linha só é vazia se for vazia inteira.
pub fn linha_da_aba(workbook: &Workbook, indice: usize, r: u32, c0: u32, c1: u32, filtros: &[crate::consulta::query::TesteDeLinha],
    lidas: Option<&[bool]>) -> Option<Vec<Value>> {
    let celula = |c: usize| if c as u64 <= u64::from(c1 - c0) { workbook.valor(indice, r, c0 + c as u32) } else { Value::Empty };
    if !filtros.iter().all(|f| f(&celula)) { return None; }
    let le = |c: u32| lidas.is_none_or(|m| m.get((c - c0) as usize).copied().unwrap_or(false));
    let linha: Vec<Value> = (c0..=c1).map(|c| if le(c) { workbook.valor(indice, r, c) } else { Value::Empty }).collect();
    if !linha_vazia(&linha) { return Some(linha); }
    // Vazia nas colunas lidas: só conta como vazia se não houver nada nas outras.
    (lidas.is_some() && (c0..=c1).any(|c| !le(c) && !matches!(workbook.valor(indice, r, c), Value::Empty))).then_some(linha)
}

/// As colunas da fonte que as etapas usam, quando dá para saber: filtros do começo seguidos de
/// Agrupar ou Escolher colunas (as outras somem nessa etapa), como o Power Query, que lê só as
/// colunas que a consulta usa. `None`: todas.
pub fn colunas_usadas(passos: &[crate::consulta::query::Passo], largura: usize) -> Option<Vec<bool>> {
    use crate::consulta::query::Passo;
    let mut usadas = vec![false; largura];
    let mut marcar = |c: usize| if let Some(u) = usadas.get_mut(c) { *u = true };
    for passo in passos {
        match passo {
            Passo::Filtrar { col, .. } | Passo::FiltrarValores { col, .. } => marcar(*col),
            Passo::FiltrarVarias { condicoes, .. } => condicoes.iter().for_each(|(c, _)| marcar(*c)),
            Passo::Agrupar { por, agregar } => {
                por.iter().for_each(|c| marcar(*c));
                agregar.iter().for_each(|a| marcar(a.col));
                return Some(usadas);
            }
            Passo::Colunas { manter } => { manter.iter().for_each(|c| marcar(*c)); return Some(usadas); }
            _ => return None,
        }
    }
    None
}

/// O [`executar_para_aba`] sobre qualquer fonte de linhas (uma aba, um CSV lido aos pedaços…).
/// `fonte(filtros, colunas lidas)` devolve a próxima linha (`None` dentro: filtrada ou vazia) com quantas linhas
/// da fonte já foram lidas; `None` no fim.
/// Células que o Classificar guarda na memória antes de gravar um bloco no disco (~200 MB).
const CELULAS_NA_MEMORIA_AO_ORDENAR: usize = 4_000_000;

pub fn executar_linhas_para_aba(
    cabecalho: Vec<String>,
    fonte: &mut dyn FnMut(&[crate::consulta::query::TesteDeLinha], Option<&[bool]>) -> Result<Option<(Option<Vec<Value>>, u64)>, String>,
    passos: &[crate::consulta::query::Passo],
    fontes: &std::collections::HashMap<String, Tabela>,
    destino: &mut Sheet,
    vigia: &mut dyn FnMut(u64) -> Result<(), String>,
) -> Result<Rect, String> {
    use crate::consulta::query::{executar_query_em_fluxo, executar_query_limitado, passo_por_linha, teste_de_filtro, AgrupamentoEmFluxo, Passo};
    if !destino.is_empty() {
        return Err(crate::tr!("A aba de destino não está vazia").into());
    }
    let por_linha = passos.iter().take_while(|p| passo_por_linha(p)).count();
    // Os filtros do começo olham as colunas da fonte: a linha só é lida inteira se passa neles
    // (as etapas rodam de novo depois, sobre a linha lida; o resultado é o mesmo).
    let filtros: Vec<_> = passos.iter().map_while(teste_de_filtro).collect();
    let lidas = colunas_usadas(passos, cabecalho.len());
    let mut erro_vigia = None;
    let mut proxima = || -> Option<Vec<Value>> {
        loop {
            match fonte(&filtros, lidas.as_deref()) {
                Ok(None) => return None,
                Err(e) => { erro_vigia = Some(e); return None; }
                Ok(Some((linha, lidas))) => {
                    if let Err(e) = vigia(lidas) { erro_vigia = Some(e); return None; }
                    if linha.is_some() { return linha; }
                }
            }
        }
    };
    let mut saida = 0u32;
    let mut largura = cabecalho.len() as u32;
    let cabecalho_final;
    if por_linha == passos.len() {
        let (cab, _) = executar_query_em_fluxo(cabecalho, passos, &mut proxima, |linha| {
            if saida + 1 >= MAX_ROWS {
                return Err(crate::trf!("O resultado passa de {} linhas, o limite de uma aba: filtre ou agrupe antes de carregar, ou use Fechar e Carregar Para… ▸ Apenas conexão.", MAX_ROWS - 1));
            }
            saida += 1;
            for (c, v) in linha.iter().enumerate() {
                if !v.is_empty() { destino.set_cell_valor(saida, c as u32, v.clone()); }
            }
            Ok(())
        }, usize::MAX)?;
        cabecalho_final = cab;
    } else {
        // O cabeçalho que chega à primeira etapa global (as de linha rodadas sem linha nenhuma).
        let cab_global = executar_query_limitado(Tabela { cabecalho: cabecalho.clone(), linhas: Vec::new() },
            &passos[..por_linha], fontes, u64::MAX)?.cabecalho;
        // Classificar seguido só de etapas de linha: ordena em blocos no disco (bilhões de linhas
        // sem a tabela inteira na memória) e as etapas de depois rodam na saída da junção.
        if let Passo::Ordenar { por } = &passos[por_linha] {
            let depois = &passos[por_linha + 1..];
            if depois.iter().all(passo_por_linha) {
                use crate::consulta::ordenar_em_disco::OrdenacaoEmDisco;
                // Classificar + Manter primeiras: só os N do topo (o Limite roda depois do mesmo jeito).
                let mut ordenacao = match depois.first() {
                    Some(Passo::Limite { quantas }) if crate::consulta::query::linhas_do_limite(*quantas) <= 1_000_000 =>
                        OrdenacaoEmDisco::com_limite(por.clone(), crate::consulta::query::linhas_do_limite(*quantas)),
                    _ => OrdenacaoEmDisco::nova(por.clone(), CELULAS_NA_MEMORIA_AO_ORDENAR),
                };
                let mut falha = None;
                let (cab, _) = executar_query_em_fluxo(cabecalho, &passos[..por_linha], &mut proxima, |linha| {
                    ordenacao.somar(linha.to_vec()).map_err(|e| { falha = Some(e.clone()); e })
                }, usize::MAX)?;
                if let Some(e) = erro_vigia.take().or(falha) { return Err(e); }
                let mut ordenadas = ordenacao.terminar()?;
                let (cab, _) = executar_query_em_fluxo(cab, depois, &mut || ordenadas.next(), |linha| {
                    if saida + 1 >= MAX_ROWS {
                        return Err(crate::trf!("O resultado passa de {} linhas, o limite de uma aba: filtre ou agrupe antes de carregar, ou use Fechar e Carregar Para… ▸ Apenas conexão.", MAX_ROWS - 1));
                    }
                    saida += 1;
                    for (c, v) in linha.iter().enumerate() {
                        if !v.is_empty() { destino.set_cell_valor(saida, c as u32, v.clone()); }
                    }
                    Ok(())
                }, usize::MAX)?;
                largura = largura.max(cab.len() as u32).min(MAX_COLS);
                for (c, nome) in cab.iter().enumerate() { destino.set_cell_valor(0, c as u32, Value::Text(nome.clone())); }
                destino.terminar_carga();
                return Ok(Rect::new(0, 0, saida, (cab.len() as u32).max(1).min(largura) - 1));
            }
        }
        let (tabela, resto) = match AgrupamentoEmFluxo::novo(&cab_global, &passos[por_linha]) {
            // Agrupar: cada linha vai para o acumulador do grupo; nada de tabela da fonte.
            Some(mut grupos) => {
                executar_query_em_fluxo(cabecalho, &passos[..por_linha], &mut proxima, |linha| {
                    grupos.somar(linha);
                    Ok(())
                }, usize::MAX)?;
                (grupos.tabela(), &passos[por_linha + 1..])
            }
            // Outra etapa global: o que sai das etapas de linha vira a tabela.
            None => {
                let mut linhas = Vec::new();
                let (cab, _) = executar_query_em_fluxo(cabecalho, &passos[..por_linha], &mut proxima, |linha| {
                    linhas.push(linha.to_vec());
                    Ok(())
                }, usize::MAX)?;
                (Tabela { cabecalho: cab, linhas }, &passos[por_linha..])
            }
        };
        if let Some(e) = erro_vigia.take() { return Err(e); }
        let tabela = executar_query_limitado(tabela, resto, fontes, u64::MAX)?;
        if tabela.linhas.len() as u64 >= u64::from(MAX_ROWS) {
            return Err(crate::trf!("O resultado passa de {} linhas, o limite de uma aba: filtre ou agrupe antes de carregar, ou use Fechar e Carregar Para… ▸ Apenas conexão.", MAX_ROWS - 1));
        }
        if tabela.cabecalho.len() as u64 > u64::from(MAX_COLS) {
            return Err(crate::tr!("Resultado FeatherQuery excede os limites da planilha ou de memória").into());
        }
        for linha in tabela.linhas {
            saida += 1;
            for (c, v) in linha.into_iter().enumerate() {
                if !v.is_empty() { destino.set_cell_valor(saida, c as u32, v); }
            }
        }
        cabecalho_final = tabela.cabecalho;
    }
    if let Some(e) = erro_vigia { return Err(e); }
    largura = largura.max(cabecalho_final.len() as u32).min(MAX_COLS);
    for (c, nome) in cabecalho_final.iter().enumerate() {
        destino.set_cell_valor(0, c as u32, Value::Text(nome.clone()));
    }
    destino.terminar_carga();
    Ok(Rect::new(0, 0, saida, (cabecalho_final.len() as u32).max(1).min(largura) - 1))
}

/// Planeja dimensões ANTES de apagar o resultado anterior. Números em u64
/// evitam overflow de linha/coluna; o destino tem que caber na grade real.
pub fn area_saida(
    linha0: u32,
    coluna0: u32,
    tabela: &Tabela,
    com_cabecalho: bool,
    max_celulas: u64,
) -> Result<Rect, String> {
    let largura = tabela.linhas.iter().map(Vec::len)
        .max().unwrap_or(0).max(tabela.cabecalho.len()).max(1) as u64;
    let altura = tabela.linhas.len() as u64 + u64::from(com_cabecalho);
    if altura == 0 {
        return Err(crate::tr!("A consulta não possui registros nem cabeçalho para gravar").into());
    }
    if largura.saturating_mul(altura) > max_celulas
        || u64::from(coluna0) + largura > u64::from(MAX_COLS)
        || u64::from(linha0) + altura > u64::from(MAX_ROWS)
    {
        return Err(crate::tr!("Resultado FeatherQuery excede os limites da planilha ou de memória").into());
    }
    Ok(Rect::new(linha0, coluna0,
        (u64::from(linha0) + altura - 1) as u32,
        (u64::from(coluna0) + largura - 1) as u32))
}

/// Escreve o resultado tipado, limpa o retângulo anterior e devolve o novo.
/// Nunca converte Value::Text("=...") em fórmula. A validação ocorre ANTES
/// de qualquer alteração, inclusive da limpeza do resultado anterior.
pub fn escrever_tabela(
    sheet: &mut Sheet,
    linha0: u32,
    coluna0: u32,
    tabela: &Tabela,
    com_cabecalho: bool,
    area_anterior: Option<Rect>,
    max_celulas: u64,
) -> Result<Rect, String> {
    let nova = area_saida(linha0, coluna0, tabela, com_cabecalho, max_celulas)?;
    if let Some(antiga) = &area_anterior {
        let area = antiga.normalized();
        if area.r1 >= MAX_ROWS || area.c1 >= MAX_COLS
            || area.area() > max_celulas
        {
            return Err(crate::tr!("Área anterior inválida ou acima do orçamento FeatherQuery").into());
        }
    }

    if let Some(antiga) = area_anterior {
        sheet.limpar_area(&antiga);
    }
    let mut r = linha0;
    if com_cabecalho {
        for (c, nome) in tabela.cabecalho.iter().enumerate() {
            sheet.set_cell_valor(r, coluna0 + c as u32, Value::Text(nome.clone()));
        }
        r += 1;
    }
    for linha in &tabela.linhas {
        for (c, valor) in linha.iter().enumerate() {
            if !valor.is_empty() {
                sheet.set_cell_valor(r, coluna0 + c as u32, valor.clone());
            }
        }
        r += 1;
    }
    Ok(nova)
}

#[cfg(test)]
mod testes {
    use super::*;

    /// Atualizar consulta salva grande (#172): apagado o resultado antigo, a aba fica vazia de
    /// novo e recebe o novo (`receber_valores_de` exige aba vazia).
    #[test]
    fn limpar_area_deixa_a_aba_vazia_para_o_resultado_novo() {
        let mut aba = Sheet::new("R");
        aba.set_cell_valor(0, 0, Value::Text("N".into()));
        for r in 1..=5000u32 { aba.set_cell_valor(r, 0, Value::Number(f64::from(r))); aba.set_cell_valor(r, 1, Value::Text(format!("t{r}"))); }
        aba.limpar_area(&Rect::new(0, 0, 5000, 1));
        assert!(aba.is_empty());
        assert!(aba.receber_valores_de(Sheet::new("x")).is_ok());
    }

    #[test]
    fn coluna_inteira_recorta_area_usada_e_ignora_linhas_vazias() {
        let mut wb = Workbook::new();
        wb.escrever_celula(0, 0, 0, "Produto".into());
        wb.escrever_celula(0, 1, 0, "Café".into());
        wb.escrever_celula(0, 3, 0, "Chá".into());
        // Sem o recorte a área passaria de 10 milhões e seria recusada.
        let tabela = ler_intervalo(&wb, 0,
            Rect::new(0, 0, MAX_ROWS - 1, 0), true, 12).unwrap();
        assert_eq!(tabela.cabecalho, vec!["Produto"]);
        assert_eq!(tabela.linhas.len(), 2);
        assert_eq!(tabela.linhas[0], vec![Value::Text("Café".into())]);
        assert_eq!(tabela.linhas[1], vec![Value::Text("Chá".into())]);
    }

    #[test]
    fn leitura_sem_cabecalho_e_limite_real_de_celulas() {
        let mut wb = Workbook::new();
        wb.escrever_celula(0, 0, 1, "10".into());
        wb.escrever_celula(0, 1, 1, "=B1*2".into());
        let tabela = ler_intervalo(&wb, 0, Rect::new(0, 0, MAX_ROWS - 1, 1), false, 4).unwrap();
        assert_eq!(tabela.cabecalho, vec!["Coluna 1", "Coluna 2"]);
        assert_eq!(tabela.linhas.len(), 2);
        assert_eq!(tabela.linhas[1][1], Value::Number(20.0));
        assert!(ler_intervalo(&wb, 0,
            Rect::new(0, 0, MAX_ROWS - 1, 1), false, 3).is_err());
    }

    /// #172: a vigia de quem chama (o limite de memória do app) interrompe a leitura no meio.
    #[test]
    fn vigia_interrompe_a_leitura() {
        let mut wb = Workbook::new();
        wb.escrever_celula(0, 0, 0, "N".into());
        for r in 1..=10 { wb.escrever_celula(0, r, 0, r.to_string()); }
        let mut vistas = 0;
        let erro = ler_intervalo_vigiado(&wb, 0, Rect::new(0, 0, 10, 0), true, u64::MAX, &mut || {
            vistas += 1;
            if vistas > 3 { Err("limite".into()) } else { Ok(()) }
        });
        assert_eq!(erro.unwrap_err(), "limite");
        assert_eq!(vistas, 4);
    }

    /// #172: a cópia coluna a coluna dá os mesmos valores que a leitura célula a célula.
    #[test]
    fn copia_de_colunas_igual_a_leitura() {
        let mut wb = Workbook::new();
        for (r, linha) in [["Nome", "Qtd", "Dobro", "Ok"], ["Café", "3", "=B2*2", "VERDADEIRO"],
                           ["", "", "", ""], ["Chá", "7,5", "=B4*2", "FALSO"]].iter().enumerate() {
            for (c, v) in linha.iter().enumerate() {
                if !v.is_empty() { wb.escrever_celula(0, r as u32, c as u32, (*v).into()); }
            }
        }
        wb.calcular_em_paralelo();
        let area = wb.aba(0).unwrap().sheet.used_rect();
        let copia = preparar_copia(&wb, 0, &area, &[(2, "D".into()), (0, "Produto".into()), (3, "Ok".into())]).unwrap();
        let mut destino = Sheet::new("Saída");
        let saida = copia.gravar(&mut destino).unwrap();
        assert_eq!(saida, Rect::new(0, 0, 3, 2));
        let v = |r, c| destino.get_value(r, c);
        assert_eq!((v(0, 0), v(0, 1)), (Value::Text("D".into()), Value::Text("Produto".into())));
        assert_eq!((v(1, 0), v(1, 1), v(1, 2)), (Value::Number(6.0), Value::Text("Café".into()), Value::Bool(true)));
        assert_eq!((v(3, 0), v(3, 1), v(3, 2)), (Value::Number(15.0), Value::Text("Chá".into()), Value::Bool(false)));
        assert!(destino.formulas.columns_in_use().is_empty(), "o resultado é só valor");
        // Área que não começa na linha 1 não serve para a cópia.
        assert!(preparar_copia(&wb, 0, &Rect::new(1, 0, 3, 3), &[(0, "N".into())]).is_none());
        // Área até o fim da grade: o resultado vai só até a última linha usada.
        let copia = preparar_copia(&wb, 0, &Rect::new(0, 0, MAX_ROWS - 1, 3), &[(0, "N".into())]).unwrap();
        assert_eq!(copia.linhas, 3);
    }

    /// #172: rodar linha a linha direto na aba dá o mesmo que ler a tabela inteira, executar e
    /// gravar; com e sem etapa global, e o Agrupar em fluxo com todas as contas e valores misturados.
    #[test]
    fn executar_para_aba_igual_ao_caminho_da_tabela() {
        use crate::consulta::query::{executar_query_limitado, Agregacao, Agregado, ChaveOrdenacao, Passo};
        let mut wb = Workbook::new();
        let dados = [["Grupo", "Valor", "Obs"], ["A", "10", "x"], ["B", "3", ""], ["A", "", "y"],
            ["A", "VERDADEIRO", "x"], ["B", "7,5", "z"], ["C", "abc", ""], ["A", "200", "w"], ["", "", "só obs"]];
        for (r, linha) in dados.iter().enumerate() {
            for (c, v) in linha.iter().enumerate() {
                if !v.is_empty() { wb.escrever_celula(0, r as u32, c as u32, (*v).into()); }
            }
        }
        let area = wb.aba(0).unwrap().sheet.used_rect();
        let todas = [Agregacao::Soma, Agregacao::Contagem, Agregacao::ContarValores, Agregacao::Media,
            Agregacao::Maximo, Agregacao::Minimo, Agregacao::Mediana, Agregacao::Distintos,
            Agregacao::Primeiro, Agregacao::Ultimo];
        let agregar: Vec<Agregado> = todas.iter().map(|&como| Agregado { col: 1, como, nome: None })
            .chain([Agregado { col: 2, como: Agregacao::Distintos, nome: Some("Obs distintas".into()) }]).collect();
        let casos: Vec<Vec<Passo>> = vec![
            vec![Passo::Filtrar { col: 0, criterio: Value::Text("A".into()) }],
            vec![Passo::Agrupar { por: vec![0], agregar: agregar.clone() }],
            vec![Passo::Filtrar { col: 2, criterio: Value::Text("<>z".into()) },
                 Passo::Agrupar { por: vec![0], agregar },
                 Passo::Ordenar { por: vec![ChaveOrdenacao { col: 1, desc: Some(true) }] }],
            vec![Passo::Ordenar { por: vec![ChaveOrdenacao { col: 1, desc: None }] }],
            // Só as colunas usadas são lidas: a linha com só "Obs" ainda conta.
            vec![Passo::Agrupar { por: vec![0], agregar: vec![Agregado { col: 1, como: Agregacao::Contagem, nome: None }] }],
            vec![Passo::Filtrar { col: 1, criterio: Value::Text("<>abc".into()) }, Passo::Colunas { manter: vec![0] }],
            // Classificar seguido de etapas de linha: o caminho da ordenação com disco.
            vec![Passo::Filtrar { col: 2, criterio: Value::Text("<>z".into()) },
                 Passo::Ordenar { por: vec![ChaveOrdenacao { col: 1, desc: Some(true) }, ChaveOrdenacao { col: 0, desc: None }] },
                 Passo::Colunas { manter: vec![1, 0] }],
            // Classificar + Manter primeiras: os N do topo, sem ordenar tudo.
            vec![Passo::Ordenar { por: vec![ChaveOrdenacao { col: 1, desc: Some(true) }] }, Passo::Limite { quantas: 3.0 }],
        ];
        for passos in casos {
            let tabela = ler_intervalo(&wb, 0, area.clone(), true, u64::MAX).unwrap();
            let esperado = executar_query_limitado(tabela, &passos, &Default::default(), u64::MAX).unwrap();
            let mut esperada = Sheet::new("E");
            escrever_tabela(&mut esperada, 0, 0, &esperado, true, None, u64::MAX).unwrap();
            let mut obtida = Sheet::new("O");
            let mut lidas = 0;
            let saida = executar_para_aba(&wb, 0, &area, &passos, &Default::default(), &mut obtida, &mut |n| { lidas = n; Ok(()) }).unwrap();
            assert_eq!(saida.r1 as usize, esperado.linhas.len(), "{passos:?}");
            assert_eq!(lidas, 8, "a vigia vê todas as linhas lidas");
            for r in 0..=saida.r1 {
                for c in 0..=saida.c1.max(esperado.cabecalho.len() as u32 - 1) {
                    assert_eq!(obtida.get_value(r, c), esperada.get_value(r, c), "{passos:?} em ({r},{c})");
                }
            }
        }
        // A vigia interrompe.
        let mut obtida = Sheet::new("O");
        let erro = executar_para_aba(&wb, 0, &area, &[], &Default::default(), &mut obtida, &mut |n| if n > 2 { Err("limite".into()) } else { Ok(()) });
        assert_eq!(erro.unwrap_err(), "limite");
    }

    #[test]
    fn grava_texto_parecido_com_formula_sem_executar() {
        let mut wb = Workbook::new();
        let t = Tabela {
            cabecalho: vec!["Expressão".into()],
            linhas: vec![vec![Value::Text("=1+1".into())]],
        };
        let r = wb.editar(0, |sheet| {
            escrever_tabela(sheet, 0, 0, &t, true, None, 10).unwrap();
        });
        assert!(r.is_some());
        assert_eq!(wb.valor(0, 1, 0), Value::Text("=1+1".into()));
        assert_eq!(wb.valor(0, 0, 0), Value::Text("Expressão".into()));
    }

    #[test]
    fn atualizar_apaga_restos_e_rejeita_limite_sem_editar() {
        let mut wb = Workbook::new();
        let primeiro = Tabela {
            cabecalho: vec!["N".into()],
            linhas: vec![vec![Value::Number(1.0)], vec![Value::Number(2.0)]],
        };
        let area = wb.aba(0).unwrap().sheet.used_rect();
        let _ = area;
        wb.editar(0, |s| {
            escrever_tabela(s, 0, 0, &primeiro, true, None, 10).unwrap();
        });
        let segundo = Tabela {
            cabecalho: vec!["N".into()],
            linhas: vec![vec![Value::Number(3.0)]],
        };
        wb.editar(0, |s| {
            let old = Rect::new(0, 0, 2, 0);
            assert!(escrever_tabela(s, 0, 0, &segundo, true, Some(old.clone()), 1).is_err());
            escrever_tabela(s, 0, 0, &segundo, true, Some(old), 10).unwrap();
        });
        assert_eq!(wb.valor(0, 1, 0), Value::Number(3.0));
        assert_eq!(wb.valor(0, 2, 0), Value::Empty);
    }
}
