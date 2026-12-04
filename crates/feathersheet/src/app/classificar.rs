//! Janela "Classificar" (classificação personalizada do Excel): vários
//! níveis, cada um com coluna e ordem, "Meus dados têm cabeçalhos" e
//! "Diferenciar maiúsculas". A ordem é planejada no motor
//! (`ops::planejar_ordenacao_com`) e aplicada numa permutação só: um Ctrl+Z.
//! É uma janela com abas (#175, como a do WPS): Classificar | Filtrar (o Filtro avançado) | Intervalo
//! (até onde vai o AutoFiltro ou a tabela: a última linha com dados, N linhas antes dela, ou uma linha fixa).
use super::*;
use feathersheet_core::celulas::{refs::col_name, values::Value};
use feathersheet_core::operacoes::{filtro::{self, AlvoCor}, ops, ordenacao_ext::{self, ChaveOrdem, CriterioOrdem}};
use pelicano::checkbox; use pelicano::column; use pelicano::tooltip; use pelicano::TooltipPosition;

/// O Excel aceita até 64 níveis.
const MAX_NIVEIS: usize = 64;

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Nivel {
    pub coluna: u32,
    pub crescente: bool,
    /// Valor, cor (a escolhida em cima ou embaixo) ou lista, como no Excel.
    pub criterio: CriterioOrdem,
}

impl Nivel {
    fn valor(coluna: u32) -> Self { Nivel { coluna, crescente: true, criterio: CriterioOrdem::Valor } }
}

/// Linhas lidas para achar as cores de uma coluna (o mesmo teto do menu do filtro).
const AMOSTRA_CORES: u32 = 100_000;

/// As abas da janela Classificar e filtrar (#175).
pub(super) const ABA_CLASSIFICAR: u8 = 0;
pub(super) const ABA_FILTRAR: u8 = 1;
pub(super) const ABA_INTERVALO: u8 = 2;

#[derive(Debug, Clone)]
pub enum Evento {
    Abrir,
    /// Troca de aba; vinda do Filtro avançado, abre esta janela já na aba.
    Aba(u8),
    /// Aba Intervalo: 0 = última linha com dados, 1 = N linhas antes dela, 2 = linha fixa.
    FimModo(u8),
    FimNumero(String),
    Selecionar(usize),
    Adicionar,
    Excluir,
    Copiar,
    Mover(i32),
    /// Nível e rótulo da coluna escolhida na lista.
    Coluna(usize, String),
    Ordem(usize, String),
    /// "Classificar em": Valores, Cor da célula ou Cor da fonte.
    Criterio(usize, String),
    /// A cor do nível (`None` = sem preenchimento / automática).
    Cor(usize, Option<String>),
    Cabecalho(bool),
    Maiusculas(bool),
    AlternarOpcoes,
    Confirmar,
    Fechar,
}

#[derive(Debug, Clone)]
pub(super) struct Estado {
    pub area: Rect,
    pub cabecalho: bool,
    pub niveis: Vec<Nivel>,
    pub selecionado: usize,
    pub maiusculas: bool,
    pub opcoes: bool,
    pub erro: Option<String>,
    pub aba: u8,
    pub fim_modo: u8,
    pub fim_numero: String,
}

impl App {
    pub(super) fn evento_classificar(&mut self, evento: Evento) -> Task<Msg> {
        if let Evento::Abrir = evento {
            self.abrir_classificar();
            return Task::none();
        }
        match evento {
            Evento::Aba(ABA_FILTRAR) => {
                self.classificar = None;
                return self.update(Msg::FiltroAvancado(filtro_avancado_ui::Evento::Abrir));
            }
            Evento::Aba(aba) if self.classificar.is_none() => {
                self.filtro_avancado = None;
                self.abrir_classificar();
                if let Some(e) = &mut self.classificar { e.aba = aba; }
                return Task::none();
            }
            _ => {}
        }
        let rotulos = self.rotulos_classificar();
        let Some(e) = self.classificar.as_mut() else { return Task::none() };
        e.erro = None;
        match evento {
            Evento::Abrir => {}
            Evento::Aba(aba) => e.aba = aba,
            Evento::FimModo(m) => e.fim_modo = m,
            Evento::FimNumero(t) => e.fim_numero = t,
            Evento::Selecionar(i) => e.selecionado = i.min(e.niveis.len().saturating_sub(1)),
            Evento::Adicionar | Evento::Copiar if e.niveis.len() >= MAX_NIVEIS =>
                e.erro = Some(trf!("No máximo {MAX_NIVEIS} níveis.")),
            Evento::Adicionar => {
                // A próxima coluna ainda sem nível, como o Excel sugere.
                let usada = |c: u32| e.niveis.iter().any(|n| n.coluna == c);
                let coluna = (e.area.c0..=e.area.c1).find(|c| !usada(*c)).unwrap_or(e.area.c0);
                e.niveis.push(Nivel::valor(coluna));
                e.selecionado = e.niveis.len() - 1;
            }
            Evento::Copiar => {
                let copia = e.niveis[e.selecionado].clone();
                e.niveis.insert(e.selecionado + 1, copia);
                e.selecionado += 1;
            }
            Evento::Excluir => {
                if e.niveis.len() > 1 {
                    e.niveis.remove(e.selecionado);
                    e.selecionado = e.selecionado.min(e.niveis.len() - 1);
                }
            }
            Evento::Mover(d) => {
                let alvo = e.selecionado as i64 + i64::from(d);
                if alvo >= 0 && (alvo as usize) < e.niveis.len() {
                    e.niveis.swap(e.selecionado, alvo as usize);
                    e.selecionado = alvo as usize;
                }
            }
            Evento::Coluna(i, rotulo) => {
                if let (Some(n), Some(p)) = (e.niveis.get_mut(i), rotulos.iter().position(|r| *r == rotulo)) {
                    n.coluna = e.area.c0 + p as u32;
                }
                e.selecionado = i;
            }
            Evento::Ordem(i, rotulo) => {
                if let Some(n) = e.niveis.get_mut(i) {
                    match &mut n.criterio {
                        CriterioOrdem::Cor { em_cima, .. } => *em_cima = rotulo == tr!("Em cima"),
                        criterio => match listas_de_ordem().into_iter().find(|(r, _)| *r == rotulo) {
                            Some((_, itens)) => { *criterio = CriterioOrdem::Lista(itens); n.crescente = true; }
                            None => {
                                *criterio = CriterioOrdem::Valor;
                                n.crescente = ORDENS.iter().any(|par| par[0] == rotulo || tr!(par[0]) == rotulo);
                            }
                        },
                    }
                }
                e.selecionado = i;
            }
            Evento::Criterio(i, rotulo) => {
                if let Some(n) = e.niveis.get_mut(i) {
                    let alvo = [(tr!("Cor da célula"), AlvoCor::Fundo), (tr!("Cor da fonte"), AlvoCor::Fonte)]
                        .into_iter().find(|(r, _)| *r == rotulo).map(|(_, a)| a);
                    n.criterio = match alvo {
                        Some(alvo) => CriterioOrdem::Cor { alvo, cor: None, em_cima: true },
                        None => CriterioOrdem::Valor,
                    };
                }
                e.selecionado = i;
            }
            Evento::Cor(i, nova) => {
                if let Some(CriterioOrdem::Cor { cor, .. }) = e.niveis.get_mut(i).map(|n| &mut n.criterio) { *cor = nova; }
                e.selecionado = i;
            }
            Evento::Cabecalho(v) => e.cabecalho = v,
            Evento::Maiusculas(v) => e.maiusculas = v,
            Evento::AlternarOpcoes => e.opcoes = !e.opcoes,
            Evento::Fechar => self.classificar = None,
            Evento::Confirmar if e.aba == ABA_INTERVALO => self.aplicar_intervalo(),
            Evento::Confirmar => self.aplicar_classificar(),
        }
        Task::none()
    }

    /// A área é a seleção; com uma célula só, a região atual dos dados.
    fn abrir_classificar(&mut self) {
        self.edicao_menu = None;
        if !self.confirmar() { return; }
        let Some(aba) = self.workbook.aba(self.folha) else { return };
        if self.tem_varias_areas() {
            self.status = tr!("Classificar não funciona com várias áreas selecionadas").into();
            return;
        }
        let selecao = self.area_selecionada();
        let usada = aba.sheet.used_rect();
        let area = if selecao.r0 == selecao.r1 && selecao.c0 == selecao.c1 {
            if aba.sheet.is_empty() || selecao.r0 > usada.r1 || selecao.c0 > usada.c1 {
                self.status = tr!("Selecione os dados que deseja classificar").into();
                return;
            }
            ops::regiao_atual(&aba.sheet, selecao)
        } else {
            // Coluna inteira: só até o fim dos dados.
            Rect::new(selecao.r0, selecao.c0, selecao.r1.min(usada.r1), selecao.c1)
        };
        if area.r0 >= area.r1 {
            self.status = tr!("Selecione mais de uma linha para classificar").into();
            return;
        }
        // Cabeçalho provável: primeira linha só texto e a segunda com algum
        // número ou data (a mesma suposição do Excel).
        let texto = |r: u32, c: u32| matches!(self.workbook.valor(self.folha, r, c), Value::Text(_));
        let numero = |r: u32, c: u32| matches!(self.workbook.valor(self.folha, r, c), Value::Number(_));
        let cabecalho = (area.c0..=area.c1).all(|c| texto(area.r0, c))
            && (area.c0..=area.c1).any(|c| numero(area.r0 + 1, c));
        let coluna = self.coluna.clamp(area.c0, area.c1);
        self.classificar = Some(Estado {
            area, cabecalho, niveis: vec![Nivel::valor(coluna)],
            selecionado: 0, maiusculas: false, opcoes: false, erro: None,
            aba: ABA_CLASSIFICAR, fim_modo: 0, fim_numero: String::new(),
        });
    }

    /// Rótulo de cada coluna da área: o cabeçalho, ou "Coluna X".
    fn rotulos_classificar(&self) -> Vec<String> {
        let Some(e) = &self.classificar else { return Vec::new() };
        (e.area.c0..=e.area.c1).map(|c| {
            let titulo = feathersheet_core::celulas::values::to_text(
                &self.workbook.valor(self.folha, e.area.r0, c));
            if e.cabecalho && !titulo.trim().is_empty() { titulo }
            else { trf!("Coluna {}", col_name(c)) }
        }).collect()
    }

    /// Coluna numérica (ordem "menor/maior") ou de texto ("A a Z").
    fn coluna_numerica(&self, e: &Estado, coluna: u32) -> bool {
        let inicio = e.area.r0 + u32::from(e.cabecalho);
        (inicio..=e.area.r1.min(inicio + 200))
            .map(|r| self.workbook.valor(self.folha, r, coluna))
            .find(|v| !matches!(v, Value::Empty))
            .is_some_and(|v| matches!(v, Value::Number(_)))
    }

    /// As cores de preenchimento e de fonte que aparecem na coluna (abaixo do cabeçalho).
    fn cores_da_coluna(&self, e: &Estado, coluna: u32) -> (Vec<Option<String>>, Vec<Option<String>>) {
        let Some(aba) = self.workbook.aba(self.folha) else { return Default::default() };
        let inicio = e.area.r0 + u32::from(e.cabecalho);
        let fim = e.area.r1.min(inicio.saturating_add(AMOSTRA_CORES - 1));
        filtro::cores_da_coluna(inicio, fim, coluna, &|r, c| filtro::cores_da_celula(&aba.sheet, r, c))
    }

    fn aplicar_classificar(&mut self) {
        let Some(e) = self.classificar.clone() else { return };
        let Some(aba) = self.workbook.aba(self.folha) else { return };
        let max_row = aba.sheet.used_rect().r1;
        let plano = if e.niveis.iter().all(|n| n.criterio == CriterioOrdem::Valor) {
            let chaves: Vec<ops::SortKey> = e.niveis.iter()
                .map(|n| ops::SortKey { col: n.coluna, ascending: n.crescente }).collect();
            ops::planejar_ordenacao_com(e.area.clone(), &chaves, e.cabecalho,
                max_row, e.maiusculas, |r, c| self.workbook.valor(self.folha, r, c))
        } else {
            // Cor e lista: o motor da classificação estendida, com o valor calculado da pasta.
            let chaves: Vec<ChaveOrdem> = e.niveis.iter()
                .map(|n| ChaveOrdem { indice: n.coluna, ascendente: n.crescente, criterio: n.criterio.clone() }).collect();
            ordenacao_ext::planejar_por_linhas(e.area.clone(), &chaves, e.cabecalho, e.maiusculas, max_row,
                &|r, c| self.workbook.valor(self.folha, r, c), &|r, c| filtro::cores_da_celula(&aba.sheet, r, c))
        };
        self.classificar = None;
        self.cabecalho_dados = e.cabecalho;
        let area = e.area.clone();
        match plano {
            Some(plano) => {
                self.workbook.editar(self.folha, |sheet|
                    ops::aplicar_ordenacao(sheet, area.c0, area.c1, &plano));
                self.alterado = true;
                self.status = trf!("Dados classificados por {} nível(is)", e.niveis.len());
            }
            None => self.status = tr!("Os dados já estão nessa ordem").into(),
        }
        self.trocar_selecao(area.r0, area.c0);
        self.fim_selecao = (area.r1, area.c1);
    }

    /// O painel sozinho (testes).
    #[cfg(test)]
    fn view_classificar(&self) -> Element<'_, Msg> {
        self.dialogo_classificar().painel()
    }

    fn dialogo_classificar(&self) -> super::dialogo_interno::Dialogo<'_, Msg> {
        let e = self.classificar.as_ref().expect("janela aberta");
        let negrito = pelicano::Font { weight: 600, ..Default::default() };
        let ev = Msg::Classificar;
        let rotulos = self.rotulos_classificar();
        let botao_icone = |icone: &'static str, rotulo: &'static str, dica: &'static str, msg: Option<Msg>| tooltip(
            button(row![feather_ui::icones::icone(icone, 15.0), text(rotulo).size(12.5)]
                    .spacing(6).align(pelicano::Align::Center))
                .padding([6, 10]).style(estilo_botao_secundario).on_press_maybe(msg),
            dica,
            TooltipPosition::Bottom,
        ).padding([4, 8]).style(estilo_dica);
        let so_icone = |icone: &'static str, dica: &'static str, msg: Option<Msg>| tooltip(
            button(container(feather_ui::icones::icone(icone, 15.0))
                    .width(Length::FILL).height(Length::FILL).center())
                .width(Length::Fixed(30.0)).height(Length::Fixed(30.0)).padding(0)
                .style(estilo_botao_secundario).on_press_maybe(msg),
            dica,
            TooltipPosition::Bottom,
        ).padding([4, 8]).style(estilo_dica);
        let n = e.niveis.len();
        let barra = row![
            botao_icone("plus", tr!("Adicionar nível"), tr!("Mais uma coluna para desempatar"),
                (n < MAX_NIVEIS).then_some(ev(Evento::Adicionar))),
            botao_icone("trash", tr!("Excluir nível"), tr!("Remove o nível selecionado"),
                (n > 1).then_some(ev(Evento::Excluir))),
            botao_icone("copy", tr!("Copiar nível"), tr!("Duplica o nível selecionado"),
                (n < MAX_NIVEIS).then_some(ev(Evento::Copiar))),
            so_icone("chevron-up", tr!("Subir nível"), (e.selecionado > 0).then_some(ev(Evento::Mover(-1)))),
            so_icone("chevron-down", tr!("Descer nível"),
                (e.selecionado + 1 < n).then_some(ev(Evento::Mover(1)))),
            Space::new(Length::FILL, 0.0),
            checkbox(tr!("Meus dados têm cabeçalhos"), e.cabecalho)
                .on_toggle(|v| Msg::Classificar(Evento::Cabecalho(v))).size(12.5),
        ].spacing(6).align(pelicano::Align::Center);

        let cab = |t: &'static str, w: Length| container(text(t).size(11.5).font(negrito)
            .color(COR_TEXTO_MUTED())).width(w);
        let (w1, w2, w3, w4) = (Length::Fixed(118.0), Length::Fill(3),
            Length::Fill(2), Length::Fill(3));
        let mut linhas = column![
            container(row![cab("", w1), cab(tr!("Coluna"), w2), cab(tr!("Classificar em"), w3), cab(tr!("Ordem"), w4)]
                .spacing(8)).padding([6, 10]).width(Length::FILL)
                .style(|_| pelicano::Style {
                    background: Some(pelicano::Background::Color(COR_PAINEL_FAIXA())),
                    border: pelicano::Border { color: COR_BORDA_SUAVE(), width: 1.0, radius: [6.0; 4] },
                    ..Default::default()
                }),
        ].spacing(4);
        for (i, nivel) in e.niveis.iter().enumerate() {
            let rotulo = rotulos.get((nivel.coluna - e.area.c0) as usize).cloned().unwrap_or_default();
            let par = ORDENS[usize::from(self.coluna_numerica(e, nivel.coluna))];
            let listas = listas_de_ordem();
            let (ordem, ordens): (String, Vec<String>) = match &nivel.criterio {
                CriterioOrdem::Cor { em_cima, .. } => (
                    tr!(if *em_cima { "Em cima" } else { "Embaixo" }).to_string(),
                    vec![tr!("Em cima").to_string(), tr!("Embaixo").to_string()]),
                criterio => {
                    let atual = match criterio {
                        CriterioOrdem::Lista(itens) => listas.iter().find(|(_, l)| l == itens)
                            .map_or_else(|| itens.join(", "), |(r, _)| r.clone()),
                        _ => tr!(if nivel.crescente { par[0] } else { par[1] }).to_string(),
                    };
                    (atual, par.iter().map(|s| tr!(*s).to_string()).chain(listas.into_iter().map(|(r, _)| r)).collect())
                }
            };
            let em = match &nivel.criterio {
                CriterioOrdem::Cor { alvo: AlvoCor::Fundo, .. } => tr!("Cor da célula"),
                CriterioOrdem::Cor { alvo: AlvoCor::Fonte, .. } => tr!("Cor da fonte"),
                _ => tr!("Valores"),
            };
            let criterios = vec![tr!("Valores").to_string(), tr!("Cor da célula").to_string(), tr!("Cor da fonte").to_string()];
            let selecionado = i == e.selecionado;
            let linha = row![
                button(text(if i == 0 { tr!("Classificar por") } else { tr!("E depois por") }).size(12.5))
                    .width(w1).padding([6, 8]).style(estilo_botao_pequeno(selecionado))
                    .on_press(ev(Evento::Selecionar(i))),
                crate::compat::pick_list_vec(rotulos.clone(), Some(rotulo), move |r| Msg::Classificar(Evento::Coluna(i, r)))
                    .size(12.5).padding([4, 8]).width(w2),
                crate::compat::pick_list_vec(criterios, Some(em.to_string()), move |c| Msg::Classificar(Evento::Criterio(i, c)))
                    .size(12.5).padding([4, 8]).width(w3),
                crate::compat::pick_list_vec(ordens, Some(ordem), move |o| Msg::Classificar(Evento::Ordem(i, o)))
                    .size(12.5).padding([4, 8]).width(w4),
            ].spacing(8).align(pelicano::Align::Center);
            linhas = linhas.push(container(linha).padding([2, 10]));
            // Cor: as que aparecem na coluna, como amostras para escolher (a escolhida fica marcada).
            if let CriterioOrdem::Cor { alvo, cor, .. } = &nivel.criterio {
                let (fundos, fontes) = self.cores_da_coluna(e, nivel.coluna);
                let presentes = if *alvo == AlvoCor::Fundo { fundos } else { fontes };
                let mut amostras = row![Space::new(w1, 0.0), text(tr!("Cor:")).size(12).color(COR_TEXTO_MUTED())]
                    .spacing(6).align(pelicano::Align::Center);
                if presentes.iter().all(Option::is_none) {
                    amostras = amostras.push(text(tr!("A coluna não tem cores")).size(12).color(COR_TEXTO_MUTED()));
                }
                for c in presentes {
                    let marcada = filtro::mesma_cor(c.as_deref(), cor.as_deref());
                    amostras = amostras.push(button(super::tabelas::filtro_extra::amostra(*alvo, c.as_deref()))
                        .padding(3).style(estilo_botao_pequeno(marcada)).on_press(ev(Evento::Cor(i, c))));
                }
                linhas = linhas.push(container(amostras).padding([0, 10]));
            }
        }

        if e.aba == ABA_INTERVALO {
            return self.dialogo_intervalo(e);
        }
        let mut corpo = column![
            abas_classificar_filtrar(ABA_CLASSIFICAR),
            barra,
            container(rolagem(linhas)).max_height(260.0),
        ].spacing(14);
        let opcoes = button(row![
            text(tr!("Opções")).size(12.5),
            feather_ui::icones::icone(if e.opcoes { "chevron-up" } else { "chevron-down" }, 14.0),
        ].spacing(5).align(pelicano::Align::Center))
            .padding([5, 10]).style(estilo_botao_pequeno(e.opcoes)).on_press(ev(Evento::AlternarOpcoes));
        if e.opcoes {
            corpo = corpo.push(column![
                checkbox(tr!("Diferenciar maiúsculas e minúsculas"), e.maiusculas)
                    .on_toggle(|v| Msg::Classificar(Evento::Maiusculas(v))).size(12.5),
                tooltip(
                    row![feather_ui::icones::icone("info-circle", 14.0),
                        text(tr!("Orientação: de cima para baixo (da esquerda para a direita em breve)"))
                            .size(11.5).color(COR_TEXTO_MUTED())].spacing(6).align(pelicano::Align::Center),
                    tr!("Classificar colunas lado a lado ainda não está disponível"),
                    TooltipPosition::Bottom,
                ).padding([4, 8]).style(estilo_dica),
            ].spacing(8));
        }
        if let Some(erro) = &e.erro {
            corpo = corpo.push(row![
                feather_ui::icones::icone("info-circle", 15.0), text(erro.clone()).size(12).color(COR_ERRO()),
            ].spacing(6).align(pelicano::Align::Center));
        }
        self.dialogo(tr!("Classificar e filtrar"), corpo)
            .icone("sort-ascending")
            .subtitulo(trf!("Área {}:{}", cell_name(e.area.r0, e.area.c0), cell_name(e.area.r1, e.area.c1)))
            .largura(680.0)
            .ao_fechar(ev(Evento::Fechar))
            .rodape_esquerda(opcoes)
            .secundario(tr!("Cancelar"), Some(ev(Evento::Fechar)))
            .primario("OK", Some(ev(Evento::Confirmar)))
    }

    /// Aba Intervalo: até onde vai o AutoFiltro (ou a tabela) da área.
    fn dialogo_intervalo<'a>(&'a self, e: &'a Estado) -> super::dialogo_interno::Dialogo<'a, Msg> {
        let ev = Msg::Classificar;
        let opcao = |m: u8, rotulo: &str| pelicano::radio(rotulo.to_owned(), m, Some(e.fim_modo), move |v| ev(Evento::FimModo(v))).size(12.5);
        let numero = |dica: &'static str| text_input(dica, &e.fim_numero)
            .on_input(|t| Msg::Classificar(Evento::FimNumero(t))).on_submit(ev(Evento::Confirmar))
            .size(12.5).padding([5, 8]).width(Length::Fixed(90.0));
        let mut corpo = column![
            abas_classificar_filtrar(ABA_INTERVALO),
            text(tr!("O filtro vale até:")).size(12.5).color(COR_TEXTO_MUTED()),
            opcao(0, tr!("a última linha com dados")),
            row![opcao(1, tr!("linhas antes do fim (rodapé)")), if e.fim_modo == 1 { numero("3") } else { text_input("3", "").size(12.5).padding([5, 8]).width(Length::Fixed(90.0)) }]
                .spacing(10).align(pelicano::Align::Center),
            row![opcao(2, tr!("a linha")), if e.fim_modo == 2 { numero("120") } else { text_input("120", "").size(12.5).padding([5, 8]).width(Length::Fixed(90.0)) }]
                .spacing(10).align(pelicano::Align::Center),
            text(tr!("Vale para o AutoFiltro ou a tabela da área; sem nenhum, o AutoFiltro é ligado.")).size(11.5).color(COR_TEXTO_MUTED()),
        ].spacing(10);
        if let Some(erro) = &e.erro {
            corpo = corpo.push(row![
                feather_ui::icones::icone("info-circle", 15.0), text(erro.clone()).size(12).color(COR_ERRO()),
            ].spacing(6).align(pelicano::Align::Center));
        }
        self.dialogo(tr!("Classificar e filtrar"), corpo)
            .icone("filter")
            .subtitulo(trf!("Área {}:{}", cell_name(e.area.r0, e.area.c0), cell_name(e.area.r1, e.area.c1)))
            .largura(680.0)
            .ao_fechar(ev(Evento::Fechar))
            .secundario(tr!("Cancelar"), Some(ev(Evento::Fechar)))
            .primario("OK", Some(ev(Evento::Confirmar)))
    }

    /// OK na aba Intervalo: a última linha da área vira a escolhida (com cabeçalho e ao menos uma linha).
    /// shortcut: a escolha vale na hora do OK; dados que crescem depois pedem o OK de novo (ou uma Tabela).
    fn aplicar_intervalo(&mut self) {
        let Some(e) = self.classificar.clone() else { return };
        let falha = |app: &mut App, m: String| if let Some(e) = &mut app.classificar { e.erro = Some(m); };
        let Some(aba) = self.workbook.aba(self.folha) else { return };
        // A última linha com algum valor nas colunas da área.
        let s = &aba.sheet;
        let mut ultima = s.used_rect().r1.max(e.area.r0);
        while ultima > e.area.r0 && (e.area.c0..=e.area.c1).all(|c| s.get_raw(ultima, c).is_empty()) { ultima -= 1; }
        let n = e.fim_numero.trim().parse::<u32>().ok();
        let r1 = match (e.fim_modo, n) {
            (0, _) => Some(ultima),
            (1, Some(n)) => ultima.checked_sub(n),
            (2, Some(n)) if n >= 1 => Some(n - 1),
            _ => return falha(self, tr!("Digite um número inteiro.").into()),
        };
        let Some(r1) = r1.filter(|&r| r > e.area.r0) else {
            return falha(self, tr!("O intervalo precisa do cabeçalho e de ao menos uma linha.").into());
        };
        let nova = Rect::new(e.area.r0, e.area.c0, r1, e.area.c1);
        let alvo = tabelas::sob_qualquer(&self.workbook, self.folha, e.area.r0, e.area.c0);
        let resultado = match alvo {
            // Tabela de verdade: redimensiona guardando a primeira célula.
            Some(t) if t["soFiltro"] != true => {
                let id = t["id"].as_str().unwrap_or("").to_string();
                let comeco = tabelas::area_de(&t).map(|a| Rect::new(a.r0, a.c0, r1.max(a.r0 + 1), a.c1)).unwrap_or(nova.clone());
                tabelas::redimensionar(&mut self.workbook, self.folha, &id, comeco)
            }
            // AutoFiltro: desliga (sai dos critérios antes, se houver) e liga de novo na área nova.
            Some(_) => {
                let mut r = Ok(String::new());
                while r.is_ok() && tabelas::sob_qualquer(&self.workbook, self.folha, e.area.r0, e.area.c0).is_some() {
                    r = tabelas::alternar_auto_filtro(&mut self.workbook, self.folha, nova.clone(), e.area.r0, e.area.c0);
                }
                r.and_then(|_| tabelas::alternar_auto_filtro(&mut self.workbook, self.folha, nova.clone(), e.area.r0, e.area.c0)).map(|_| ())
            }
            None => tabelas::alternar_auto_filtro(&mut self.workbook, self.folha, nova.clone(), e.area.r0, e.area.c0).map(|_| ()),
        };
        match resultado {
            Ok(()) => {
                self.classificar = None;
                self.alterado = true;
                self.status = trf!("O filtro vai até a linha {}.", r1 + 1);
            }
            Err(m) => falha(self, m),
        }
    }

    pub(super) fn sobrepor_classificar<'a>(&'a self, base: Element<'a, Msg>) -> Element<'a, Msg> {
        if self.classificar.is_none() { return base; }
        self.dialogo_classificar().sobre(base)
    }
}

/// A barra de abas da janela Classificar e filtrar, também no topo do Filtro avançado.
pub(super) fn abas_classificar_filtrar<'a>(ativa: u8) -> Element<'a, Msg> {
    let mut abas = row![].spacing(4);
    for (aba, rotulo) in [(ABA_CLASSIFICAR, "Classificar"), (ABA_FILTRAR, "Filtrar"), (ABA_INTERVALO, "Intervalo do filtro")] {
        abas = abas.push(button(text(tr!(rotulo)).size(13)).style(estilo_botao_pequeno(aba == ativa))
            .padding([8, 14]).on_press(Msg::Classificar(Evento::Aba(aba))));
    }
    abas.into()
}

/// Rótulos da ordem: [crescente, decrescente] para texto e para número.
/// As listas da Ordem: as prontas e as da pessoa (Configurações ▸ Listas), com o rótulo da lista.
fn listas_de_ordem() -> Vec<(String, Vec<String>)> {
    // O rótulo são os itens na língua do app (o nome da lista pronta é em português).
    ordenacao_ext::listas_prontas().into_iter().map(|(_, itens)| (itens.join(", "), itens))
        .chain(ordenacao_ext::listas_do_usuario().into_iter().map(|itens| (itens.join(", "), itens)))
        .collect()
}

const ORDENS: [[&str; 2]; 2] = [
    ["A a Z", "Z a A"],
    ["Do menor para o maior", "Do maior para o menor"],
];

#[cfg(test)]
mod testes {
    #[test]
    fn popup_do_autofiltro_abre_o_intervalo_do_filtro() {
        let mut app = App::default();
        for (r, t) in ["Nome", "a", "b"].iter().enumerate() { app.workbook.escrever_celula(0, r as u32, 0, (*t).into()); }
        let _ = app.update(Msg::TabelaAcao(tabelas::Acao::AlternarAutoFiltro));
        let _ = app.update(Msg::Lote(vec![Msg::TabelaAcao(tabelas::Acao::Fechar), Msg::Classificar(Evento::Aba(ABA_INTERVALO))]));
        assert!(app.classificar.as_ref().is_some_and(|e| e.aba == ABA_INTERVALO));
    }

    use super::*;

    fn planilha() -> App {
        let mut app = App::default();
        let dados = [["Cidade", "Valor"], ["Rio", "1"], ["Belém", "5"], ["Rio", "9"], ["Belém", "2"]];
        for (r, linha) in dados.iter().enumerate() {
            for (c, t) in linha.iter().enumerate() {
                app.workbook.escrever_celula(0, r as u32, c as u32, (*t).into());
            }
        }
        app
    }

    #[test]
    fn aba_intervalo_deixa_o_rodape_fora_do_autofiltro_e_troca_com_o_filtro_avancado() {
        let mut app = planilha();
        app.workbook.escrever_celula(0, 5, 0, "Total".into());
        app.workbook.escrever_celula(0, 5, 1, "17".into());
        let _ = app.update(Msg::Selecionar(0, 0));
        let _ = app.update(Msg::Classificar(Evento::Abrir));
        let _ = app.update(Msg::Classificar(Evento::Aba(ABA_INTERVALO)));
        let _: Element<'_, Msg> = app.sobrepor_classificar(Space::new(0.0, 0.0).into());
        let _ = app.update(Msg::Classificar(Evento::FimModo(1)));
        let _ = app.update(Msg::Classificar(Evento::FimNumero("1".into())));
        let _ = app.update(Msg::Classificar(Evento::Confirmar));
        assert!(app.classificar.is_none(), "{:?}", app.classificar.as_ref().and_then(|e| e.erro.clone()));
        let t = tabelas::sob_qualquer(&app.workbook, 0, 0, 0).expect("AutoFiltro ligado");
        assert_eq!(tabelas::area_de(&t).map(|a| a.r1), Some(4), "a linha do Total (6) ficou de fora");
        // De novo, agora até a linha fixa 3: o AutoFiltro existente encolhe.
        let _ = app.update(Msg::Classificar(Evento::Abrir));
        let _ = app.update(Msg::Classificar(Evento::Aba(ABA_INTERVALO)));
        let _ = app.update(Msg::Classificar(Evento::FimModo(2)));
        let _ = app.update(Msg::Classificar(Evento::FimNumero("3".into())));
        let _ = app.update(Msg::Classificar(Evento::Confirmar));
        let t = tabelas::sob_qualquer(&app.workbook, 0, 0, 0).expect("AutoFiltro continua");
        assert_eq!(tabelas::area_de(&t).map(|a| a.r1), Some(2));
        // As abas trocam entre esta janela e o Filtro avançado.
        let _ = app.update(Msg::Classificar(Evento::Abrir));
        let _ = app.update(Msg::Classificar(Evento::Aba(ABA_FILTRAR)));
        assert!(app.classificar.is_none() && app.filtro_avancado.is_some());
        let _ = app.update(Msg::Classificar(Evento::Aba(ABA_INTERVALO)));
        assert!(app.filtro_avancado.is_none() && app.classificar.as_ref().is_some_and(|e| e.aba == ABA_INTERVALO));
    }

    #[test]
    fn abre_na_regiao_com_cabecalho_e_classifica_dois_niveis_num_desfazer() {
        let mut app = planilha();
        let _ = app.update(Msg::Selecionar(2, 0));
        let _ = app.update(Msg::Classificar(Evento::Abrir));
        let e = app.classificar.as_ref().expect("abriu");
        assert_eq!(e.area, Rect::new(0, 0, 4, 1));
        assert!(e.cabecalho);
        assert_eq!(app.rotulos_classificar(), ["Cidade", "Valor"]);
        let _ = app.update(Msg::Classificar(Evento::Adicionar));
        let _ = app.update(Msg::Classificar(Evento::Ordem(1, "Do maior para o menor".into())));
        let _: Element<'_, Msg> = app.view_classificar();
        let _ = app.update(Msg::Classificar(Evento::Confirmar));
        let valor = |app: &App, r| app.workbook.valor(0, r, 1);
        assert_eq!((1..=4).map(|r| valor(&app, r)).collect::<Vec<_>>(),
            [5., 2., 9., 1.].map(Value::Number));
        assert_eq!(app.workbook.valor(0, 0, 0), Value::Text("Cidade".into()));
        let _ = app.update(Msg::Desfazer);
        assert_eq!(valor(&app, 1), Value::Number(1.));
    }

    #[test]
    fn nivel_por_cor_e_por_lista_na_janela() {
        use feathersheet_core::celulas::estilo_parcial::{Campo, EstiloParcial};
        let mut app = App::default();
        for (r, t) in ["Dia", "qua", "seg", "dom", "sáb"].iter().enumerate() { app.workbook.escrever_celula(0, r as u32, 0, (*t).into()); }
        let mut verde = EstiloParcial::new();
        verde.insert("bg".into(), Campo::Texto("#00ff00".into()));
        app.workbook.editar(0, |s| s.set_style(&Rect::cell(3, 0), &verde));
        let coluna = |app: &App| (1..=4).map(|r| app.workbook.valor(0, r, 0)).collect::<Vec<_>>();
        let textos = |v: &[&str]| v.iter().map(|s| Value::Text((*s).into())).collect::<Vec<_>>();
        let _ = app.update(Msg::Classificar(Evento::Abrir));
        let _ = app.update(Msg::Classificar(Evento::Cabecalho(true)));
        // Cor da célula: o verde vai para cima.
        let _ = app.update(Msg::Classificar(Evento::Criterio(0, tr!("Cor da célula").into())));
        let _ = app.update(Msg::Classificar(Evento::Cor(0, Some("#00ff00".into()))));
        let _: Element<'_, Msg> = app.view_classificar();
        let _ = app.update(Msg::Classificar(Evento::Confirmar));
        assert_eq!(coluna(&app), textos(&["dom", "qua", "seg", "sáb"]), "{}", app.status);
        // Lista dos dias, por Ordem.
        let _ = app.update(Msg::Selecionar(1, 0));
        let _ = app.update(Msg::Classificar(Evento::Abrir));
        let _ = app.update(Msg::Classificar(Evento::Cabecalho(true)));
        let rotulo = listas_de_ordem().remove(0).0;
        let _ = app.update(Msg::Classificar(Evento::Ordem(0, rotulo)));
        let _: Element<'_, Msg> = app.view_classificar();
        let _ = app.update(Msg::Classificar(Evento::Confirmar));
        assert_eq!(coluna(&app), textos(&["dom", "seg", "qua", "sáb"]), "{}", app.status);
        let _ = app.update(Msg::Desfazer);
        assert_eq!(coluna(&app), textos(&["dom", "qua", "seg", "sáb"]), "um Ctrl+Z desfaz a classificação inteira");
    }

    #[test]
    fn niveis_copiar_mover_e_excluir_e_janela_nos_dois_temas() {
        let mut app = planilha();
        let _ = app.update(Msg::Classificar(Evento::Abrir));
        let _ = app.update(Msg::Classificar(Evento::Coluna(0, "Valor".into())));
        let _ = app.update(Msg::Classificar(Evento::Copiar));
        let _ = app.update(Msg::Classificar(Evento::Coluna(1, "Cidade".into())));
        let _ = app.update(Msg::Classificar(Evento::Mover(-1)));
        let e = app.classificar.as_ref().unwrap();
        assert_eq!(e.niveis.iter().map(|n| n.coluna).collect::<Vec<_>>(), [0, 1]);
        assert_eq!(e.selecionado, 0);
        let _ = app.update(Msg::Classificar(Evento::Excluir));
        assert_eq!(app.classificar.as_ref().unwrap().niveis.len(), 1);
        let _ = app.update(Msg::Classificar(Evento::AlternarOpcoes));
        for escuro in [false, true] {
            feather_ui::tema::definir_tema(escuro, 0);
            let _: Element<'_, Msg> = app.view_classificar();
        }
        let _ = app.update(Msg::Classificar(Evento::Fechar));
        assert!(app.classificar.is_none());
    }
}
