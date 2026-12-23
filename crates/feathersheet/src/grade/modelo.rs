//! Estrutura da grade e helpers leves, separados da rotina de desenho Canvas.
//! Nunca armazena ou materializa conteúdo de células.
use feathersheet_core::{celulas::refs::Rect, formula::ref_drag::Caixa, planilha::workbook::Workbook};
use crate::condicional::Estado as EstadoCondicional;
use std::cell::RefCell;
use super::{LARGURA_PADRAO, ALTURA_PADRAO};

/// Metadados visuais adicionais do painel Formatar Células. Continuam no
/// EstiloParcial e no .fshz mesmo antes da migração integral do modelo Style.
#[derive(Default)]
pub(super) struct AjustesTexto {
    pub(super) vertical: bool,
    pub(super) reduzir: bool,
    /// Quebrar texto automaticamente (faixa "Quebrar", `wrapText` do .xlsx).
    pub(super) quebrar: bool,
    pub(super) recuo: f32,
    pub(super) sobrescrito: bool,
    pub(super) subscrito: bool,
    /// Sublinhado duplo (Página Inicial > Sublinhado ▾): dois traços.
    pub(super) sublinhado_duplo: bool,
}
pub(super) fn ajustes_texto(estilo: Option<&feathersheet_core::celulas::estilo_parcial::EstiloParcial>) -> AjustesTexto {
    use feathersheet_core::celulas::estilo_parcial::Campo;
    let Some(estilo)=estilo else {return AjustesTexto::default()};
    let ativo=|chave:&str| matches!(estilo.get(chave),Some(Campo::Logico(true)));
    let recuo=match estilo.get("indent") {
        Some(Campo::Numero(v)) => (*v as f32).clamp(0.,50.),
        _ => 0.,
    };
    AjustesTexto {
        vertical: ativo("textVertical"),
        reduzir: ativo("shrinkToFit"),
        quebrar: ativo("wrap"),
        recuo,
        sobrescrito: ativo("superscript"),
        subscrito: ativo("subscript"),
        sublinhado_duplo: ativo(feathersheet_core::operacoes::sublinhado::CHAVE_DUPLO),
    }
}

/// Cache do desenho das células da grade (ver `Grade::draw`).
#[derive(Default)]
pub struct CacheGrade {
    /// Sem efeito no pelicano (ele só repinta o que mudou); `clear()` continua valendo.
    pub desenho: crate::compat::CacheCanvas,
    /// Ícone do mouse que a grade escolheu neste quadro: a camada da lista, por
    /// cima, repete ele (no pelicano o canvas de cima decide o ícone).
    pub cursor: std::cell::Cell<pelicano::CursorIcon>,
    /// Células (aba, linha, coluna) que este quadro desenhou como "…": o app calcula
    /// exatamente essas no pulso seguinte (`App::calcular_visiveis`), sem adivinhar a área visível.
    pub pendentes: std::cell::RefCell<Vec<(usize, u32, u32)>>,
}

pub struct Grade<'a> {
    pub workbook: &'a Workbook,
    pub cache: &'a CacheGrade,
    /// Índices esparsos de dimensão, partilhados por desenho e hit-test.
    pub(crate) eixos: &'a RefCell<super::EstadoEixos>,
    pub condicional: &'a RefCell<EstadoCondicional>,
    pub aba: usize,
    pub linha_inicio: u32,
    pub coluna_inicio: u32,
    /// Primeiras linhas/colunas fixadas por aba sem copiar células.
    pub congelar_linhas: u32,
    pub congelar_colunas: u32,
    /// A faixa de tipos sob o cabeçalho congelado de uma tabela (#182).
    pub banda_tipos: Option<crate::app::tipos_coluna::Banda>,
    /// Célula onde a tabela acabou de crescer sozinha: o botão de raio desfaz (#195).
    pub expansao: Option<(u32, u32)>,
    pub selecionada: (u32, u32),
    pub area: Rect,
    pub escuro: bool,
    /// Letras e números (cabeçalhos) no tema escuro da interface; as células seguem `escuro`.
    pub cabecalho_escuro: bool,
    pub linhas_grade: bool,
    /// Falso: célula com valor zero fica em branco (`showZeros="0"` do Excel, por aba).
    pub mostrar_zeros: bool,
    /// Exibe os textos brutos (inclusive =fórmulas), sem alterar o Workbook.
    pub mostrar_formulas: bool,
    /// Preferências do usuário só para células sem fonte/tamanho explícitos.
    pub fonte_padrao: &'a str,
    pub tamanho_fonte_padrao: u16,
    /// Realça linha e coluna da célula ativa, sem alterar dados ou estilos.
    pub realce_eixos: bool,
    /// Grade limitada (#164): última linha e coluna desenhadas como células; o resto é fundo.
    pub limite: Option<(u32, u32)>,
    pub zoom: f32,
    /// Ctrl+roda aplica zoom no corpo da grade, sem deslocar as linhas.
    pub ctrl_pressionado: bool,
    pub rascunho: Option<&'a str>,
    pub refs_formula: Vec<Caixa>,
    /// Dropdown de validação da célula ativa (não faz parte dos dados salvos).
    pub lista_aberta: bool,
    /// Primeiro item à vista na lista suspensa (rolagem).
    pub lista_pagina: usize,
    /// Item marcado pelo teclado na lista suspensa.
    pub lista_destaque: usize,
    /// Valores da coluna pedidos com Alt+↓ (usados quando não há validação).
    pub opcoes_coluna: Option<&'a [String]>,
    /// O que foi digitado com a lista aberta: filtra os itens (#176).
    pub lista_busca: &'a str,
    /// Os itens que passam pela busca (válidos só com `lista_busca` preenchida).
    pub lista_filtrada: &'a [String],
    /// A lista à vista é a `lista_filtrada` mesmo sem busca ("Várias listas", #176).
    pub lista_propria: bool,
    /// Áreas anteriores da seleção múltipla (Ctrl+clique).
    pub areas_extras: &'a [Rect],
    /// Área de impressão e quebras da aba ativa (só visual, em memória).
    pub impressao: Option<super::ImpressaoVisual>,
    /// Área do Ctrl+C nesta aba: contorno tracejado.
    pub copiada: Option<Rect>,
    /// Onde a IA acabou de mexer pelo MCP, nesta aba: contorno roxo com a etiqueta (#9).
    pub marca_ia: Option<Rect>,
    /// Setas de Fórmulas → Rastrear precedentes/dependentes da aba ativa.
    pub setas: &'a [crate::app::SetaRastreio],
    /// Balões de comentário à mostra (mouse, Mostrar todos, editor aberto).
    pub comentarios: super::VisaoComentarios,
    /// Células de "Circular dados inválidos" na aba ativa.
    pub circulos_validacao: &'a [(u32, u32)],
}

pub(crate) fn largura(w: &Workbook, aba: usize, coluna: u32) -> f32 {
    w.aba(aba).map_or(LARGURA_PADRAO, |a| if a.sheet.coluna_oculta(coluna) { 0.0 } else {
        a.sheet.col_widths.get(&coluna).map(|&v| v as f32).unwrap_or_else(|| super::largura_padrao_da(&a.sheet))
    })
}
/// Distância, em pixels lógicos, da borda esquerda da coluna A até a
/// coluna `coluna`, com as larguras reais da aba. Botões e formas usam esta
/// régua, a mesma da grade.
pub(crate) fn inicio_x(w: &Workbook, aba: usize, coluna: u32) -> f32 {
    w.aba(aba).map_or(coluna as f32 * LARGURA_PADRAO, |a| inicio_x_da(&a.sheet, coluna))
}

/// [`inicio_x`] direto na aba (para quem só tem o `Sheet`).
pub(crate) fn inicio_x_da(sheet: &feathersheet_core::planilha::sheet::Sheet, coluna: u32) -> f32 {
    let padrao = super::largura_padrao_da(sheet);
    // Colunas ocultas até o fim não somam largura.
    let fim = sheet.colunas_ocultas_desde.map_or(coluna, |n| coluna.min(n));
    (0..fim.min(feathersheet_core::MAX_COLS))
        .map(|c| sheet.col_widths.get(&c).map(|&v| v as f32).unwrap_or(padrao)).sum()
}

/// Como [`inicio_x`], para linhas: a altura padrão vezes as linhas, corrigida
/// só pelas linhas de altura própria (sem varrer um milhão de linhas).
pub(crate) fn inicio_y(w: &Workbook, aba: usize, linha: u32) -> f32 {
    w.aba(aba).map_or(linha as f32 * ALTURA_PADRAO, |a| inicio_y_da(&a.sheet, linha))
}

/// [`inicio_y`] direto na aba.
pub(crate) fn inicio_y_da(sheet: &feathersheet_core::planilha::sheet::Sheet, linha: u32) -> f32 {
    // Linhas ocultas até o fim não somam altura.
    let linha = sheet.linhas_ocultas_desde.map_or(linha, |n| linha.min(n));
    let proprias = alturas_proprias::antes_de(sheet, linha).unwrap_or_else(|| sheet.row_heights.iter()
        .filter(|(r, _)| **r < linha).map(|(_, h)| *h as f32 - ALTURA_PADRAO).sum());
    linha as f32 * ALTURA_PADRAO + proprias
}

/// Soma acumulada das alturas próprias, montada uma vez por quadro. Somar o mapa inteiro a cada
/// objeto e mesclada desenhados pesava o scroll numa aba com 92 mil linhas de altura própria
/// (#136). As alturas só mudam dentro do `update`: lá a conta é direta, e cada `update` invalida
/// a tabela ([`marcar_update`]).
pub(crate) mod alturas_proprias {
    use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
    use std::sync::Mutex;
    use feathersheet_core::planilha::sheet::Sheet;

    static GERACAO: AtomicU64 = AtomicU64::new(0);
    static DENTRO_DO_UPDATE: AtomicUsize = AtomicUsize::new(0);
    /// (aba, geração, impressão digital das alturas, [(linha, soma das diferenças até ela, inclusive)] em ordem).
    static TABELA: Mutex<Option<(usize, u64, u64, Vec<(u32, f32)>)>> = Mutex::new(None);

    /// Entrar (`true`) e sair (`false`) do `update`: a geração muda nas duas pontas.
    pub(crate) fn marcar_update(entrando: bool) {
        if entrando { DENTRO_DO_UPDATE.fetch_add(1, Ordering::SeqCst); } else { DENTRO_DO_UPDATE.fetch_sub(1, Ordering::SeqCst); }
        GERACAO.fetch_add(1, Ordering::SeqCst);
    }

    /// Soma misturada de (linha, altura), sem ordem: passar pelo mapa custa bem menos que
    /// juntar e ordenar, e a maioria das mensagens (mover o mouse) não mexe em altura.
    fn digital(sheet: &Sheet) -> u64 {
        sheet.row_heights.iter().fold(sheet.row_heights.len() as u64, |acc, (&r, &h)| {
            let mut z = ((r as u64) << 32 | h as u64).wrapping_add(0x9E37_79B9_7F4A_7C15);
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            acc.wrapping_add(z ^ (z >> 31))
        })
    }

    /// `None`: conta direta (poucas alturas, ou no meio de um `update`).
    pub(crate) fn antes_de(sheet: &Sheet, linha: u32) -> Option<f32> {
        if sheet.row_heights.len() < 256 || DENTRO_DO_UPDATE.load(Ordering::SeqCst) > 0 { return None; }
        let aba = sheet as *const Sheet as usize;
        let geracao = GERACAO.load(Ordering::SeqCst);
        let mut tabela = TABELA.lock().ok()?;
        if tabela.as_ref().is_none_or(|(a, g, ..)| (*a, *g) != (aba, geracao)) {
            let d = digital(sheet);
            match tabela.as_mut() {
                Some(t) if t.0 == aba && t.2 == d => t.1 = geracao,
                _ => {
                    let mut v: Vec<(u32, f32)> = sheet.row_heights.iter().map(|(&r, &h)| (r, h as f32 - super::ALTURA_PADRAO)).collect();
                    v.sort_unstable_by_key(|(r, _)| *r);
                    let mut soma = 0.0;
                    for item in &mut v { soma += item.1; item.1 = soma; }
                    *tabela = Some((aba, geracao, d, v));
                }
            }
        }
        let v = &tabela.as_ref()?.3;
        let i = v.partition_point(|(r, _)| *r < linha);
        Some(if i == 0 { 0.0 } else { v[i - 1].1 })
    }
}

pub(crate) fn altura(w: &Workbook, aba: usize, linha: u32) -> f32 {
    match w.aba(aba) {
        Some(a) if a.sheet.linhas_ocultas_desde.is_some_and(|n| linha >= n) => 0.0,
        a => a.and_then(|a| a.sheet.row_heights.get(&linha).copied())
            .map(|v| v as f32).unwrap_or(ALTURA_PADRAO),
    }
}
