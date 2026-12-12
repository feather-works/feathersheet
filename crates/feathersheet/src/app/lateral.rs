//! Interface com barra lateral (#177, ideia do fadi123go), ligada em Configurações ▸ Aparência ▸ Interface.
//! A faixa sai de cima (sobra altura para os dados): à esquerda, um trilho de ícones (Fórmula, Abas e os
//! menus clássicos) e, ao lado, o painel do ícone escolhido. Os comandos vêm do mesmo catálogo dos menus
//! (`menu_nativo`), em lista: ícone, nome, atalho e submenus que abrem no lugar. Nada muda no arquivo.
use super::*;
use pelicano::column; use pelicano::tooltip; use pelicano::TooltipPosition;

/// Largura do trilho de ícones (botão de 40 + margens), para a conta da borda arrastada.
pub(super) const TRILHO: f32 = 68.0;
const LARGURA_MINIMA: f32 = 220.0;

/// Arrastar a borda do painel (cursor ↔): a posição x do ponteiro na área da barra + grade.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Borda { Inicio, Mover(f32), Fim }

/// O que o painel mostra: a fórmula da célula com as funções, as abas da pasta ou um menu clássico (índice no catálogo).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AbaLateral { Formula, Abas, Menu(usize), Contexto(AbaFaixa) }

/// O painel Abas (#179): grupos recolhidos, a aba com as ações abertas e o grupo em edição.
#[derive(Debug, Default)]
pub struct EstadoAbas {
    recolhidos: std::collections::HashSet<String>,
    acoes: Option<usize>,
    /// (nome antigo, `None` = grupo novo; texto digitado).
    editando: Option<(Option<String>, String)>,
    /// shortcut: grupo ainda sem aba vive só nesta sessão (o `.fshz` guarda o grupo em cada aba); gravar na pasta se pedirem.
    vazios: Vec<String>,
    /// Grupo à espera do "Excluir com as abas" confirmado.
    pub(super) excluir_com_abas: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum EventoAbas { Recolher(String), Acoes(usize), Grupo(usize, Option<String>), Editar(Option<String>), Texto(String), Salvar, Cancelar, Excluir(String), NovaAba(String), ExcluirComAbas(String), ConfirmarExcluirComAbas, CancelarExcluirComAbas }

impl Default for AbaLateral {
    fn default() -> Self { AbaLateral::Menu(0) }
}

/// Ícone do trilho de cada menu do catálogo, pelo título em português.
fn icone_do_menu(titulo: &str) -> &'static str {
    match titulo {
        "Arquivo" => "file-plus", "Editar" => "pencil", "Exibir" => "eye", "Inserir" => "plus",
        "Formatar" => "brush", "Dados" => "filter", "Macros" => "code", "Ferramentas" => "wand",
        "Ajuda" => "help", _ => "layout-grid",
    }
}

/// O trilho: ícone, dica e destino.
fn trilho() -> Vec<(&'static str, String, AbaLateral)> {
    let mut v = vec![
        ("math-function", tr!("Fórmula").to_string(), AbaLateral::Formula),
        ("table", tr!("Abas").to_string(), AbaLateral::Abas),
    ];
    for (i, m) in menu_nativo::catalogo().menus.iter().enumerate() {
        v.push((icone_do_menu(&m.titulo), crate::idioma::tr(&m.titulo).to_string(), AbaLateral::Menu(i)));
    }
    v
}

impl App {
    /// As abas de contexto da faixa que valem agora (tabela, dinâmica, minigráfico, forma): no trilho, depois dos menus.
    pub(super) fn contextos_laterais(&self) -> Vec<(&'static str, &'static str, AbaFaixa)> {
        let mut v = Vec::new();
        if tabelas::sob_celula(&self.workbook, self.folha, self.linha, self.coluna).is_some() { v.push(("format-table", tr!("Design da Tabela"), AbaFaixa::Tabela)); }
        if self.dinamica_na_faixa() { v.push(("pivot-table", tr!("Tabela Dinâmica"), AbaFaixa::Dinamica)); }
        if self.minigrafico_na_celula().is_some() { v.push(("chart-line", tr!("Minigráfico"), AbaFaixa::Minigrafico)); }
        if self.tem_forma_selecionada() { v.push(("shapes", tr!("Editar forma"), AbaFaixa::EditarForma)); }
        v
    }

    /// Os eventos do painel Abas (#179).
    pub(super) fn evento_painel_abas(&mut self, e: EventoAbas) -> Task<Msg> {
        let est = &mut self.abas_painel;
        match e {
            EventoAbas::Recolher(g) => { if !est.recolhidos.remove(&g) { est.recolhidos.insert(g); } }
            EventoAbas::Acoes(i) => {
                est.acoes = (est.acoes != Some(i) || self.folha != i).then_some(i);
                if self.folha != i { return self.update(Msg::Aba(i)); }
            }
            EventoAbas::Grupo(i, g) => {
                est.vazios.retain(|v| Some(v) != g.as_ref());
                if let Some(a) = self.workbook.aba_mut(i) {
                    if a.sheet.grupo != g { a.sheet.grupo = g; self.alterado = true; }
                }
            }
            EventoAbas::Editar(g) => { est.editando = Some((g.clone(), g.unwrap_or_default())); return Task::focus("feathersheet.grupo-abas"); }
            EventoAbas::Texto(t) => if let Some((_, v)) = &mut est.editando { *v = t; },
            EventoAbas::Cancelar => est.editando = None,
            EventoAbas::Salvar => {
                let Some((antigo, novo)) = est.editando.take() else { return Task::none() };
                let novo = novo.trim().to_owned();
                if novo.is_empty() || antigo.as_ref() == Some(&novo) { return Task::none(); }
                match antigo {
                    None => if !est.vazios.contains(&novo) { est.vazios.push(novo) },
                    Some(antigo) => {
                        for v in est.vazios.iter_mut().filter(|v| **v == antigo) { v.clone_from(&novo); }
                        if est.recolhidos.remove(&antigo) { est.recolhidos.insert(novo.clone()); }
                        self.trocar_grupo(&antigo, Some(&novo));
                    }
                }
            }
            EventoAbas::NovaAba(g) => {
                est.editando = None;
                est.vazios.retain(|v| *v != g);
                let tarefa = self.update(Msg::AdicionarAba);
                if let Some(a) = self.workbook.aba_mut(self.folha) { a.sheet.grupo = Some(g); }
                return tarefa;
            }
            EventoAbas::Excluir(g) => {
                est.editando = None;
                est.vazios.retain(|v| *v != g);
                self.trocar_grupo(&g, None);
            }
            EventoAbas::ExcluirComAbas(g) => {
                if self.editor_formula.ativo { self.status = tr!("Termine de editar a fórmula antes de excluir a aba.").into(); return Task::none(); }
                self.abas_painel.excluir_com_abas = Some(g);
            }
            EventoAbas::CancelarExcluirComAbas => est.excluir_com_abas = None,
            EventoAbas::ConfirmarExcluirComAbas => {
                let Some(g) = est.excluir_com_abas.take() else { return Task::none() };
                est.editando = None;
                est.vazios.retain(|v| *v != g);
                // De trás para a frente, para os índices que faltam não mudarem; reaproveita o "Excluir aba" confirmado.
                for i in (0..self.workbook.len()).rev() {
                    if self.workbook.aba(i).is_some_and(|a| a.sheet.grupo.as_deref() == Some(g.as_str())) {
                        self.folha = i;
                        let _ = self.update(Msg::RemoverAbaConfirmada);
                    }
                }
                // Sobrou aba do grupo (a última visível não sai): ela fica solta.
                self.trocar_grupo(&g, None);
                self.status = tr!("Grupo excluído").into();
            }
        }
        Task::none()
    }

    /// Renomeia o grupo nas abas dele; `None` desfaz o grupo e as abas ficam soltas.
    fn trocar_grupo(&mut self, antigo: &str, novo: Option<&str>) {
        for i in 0..self.workbook.len() {
            if let Some(a) = self.workbook.aba_mut(i).filter(|a| a.sheet.grupo.as_deref() == Some(antigo)) {
                a.sheet.grupo = novo.map(str::to_owned);
                self.alterado = true;
            }
        }
    }

    /// A largura acompanha o ponteiro; ao soltar, fica gravada nas preferências.
    pub(super) fn arrastar_borda_lateral(&mut self, b: Borda) {
        match b {
            Borda::Inicio => self.lateral_arrastando = true,
            Borda::Mover(x) if self.lateral_arrastando => {
                let janela = self.tamanho_principal.width.max(800.0);
                let largura = if self.config.lateral_direita { janela - x - TRILHO } else { x - TRILHO };
                self.config.largura_lateral = largura.clamp(LARGURA_MINIMA, (janela * 0.6).max(LARGURA_MINIMA));
            }
            Borda::Mover(_) => {}
            Borda::Fim => {
                if std::mem::take(&mut self.lateral_arrastando) { self.config.gravar(); }
            }
        }
    }

    /// Clique no trilho: abre o painel nesse destino; no que já está aberto, recolhe o painel.
    pub(super) fn escolher_lateral(&mut self, alvo: AbaLateral) {
        if self.lateral_aberta && self.aba_lateral == alvo {
            self.lateral_aberta = false;
            return;
        }
        self.aba_lateral = alvo;
        self.lateral_aberta = true;
    }

    /// Largura ocupada pela barra lateral (trilho, painel e borda) e se ela fica à esquerda do corpo: o mouse
    /// chega em coordenadas da janela, e o que se desenha no corpo (menu da aba) conta a partir dele.
    pub(super) fn largura_da_lateral(&self) -> (f32, bool) {
        if !self.config.barra_lateral || self.faixa_micro() { return (0.0, false); }
        let painel = if self.lateral_aberta { self.config.largura_lateral.max(LARGURA_MINIMA) + 6.0 } else { 0.0 };
        (TRILHO + painel, !self.config.lateral_direita)
    }

    /// O trilho de ícones e, aberto, o painel do ícone escolhido.
    pub(super) fn view_lateral(&self) -> Element<'_, Msg> {
        // Ícone com o nome embaixo (quem chega não sabe qual ícone é qual); o ativo fica destacado.
        let item = |icone: &'static str, nome: String, ativo: bool, msg: Msg| -> Element<'_, Msg> {
            let cor = if ativo { COR_AZUL_ACENTO() } else { COR_TEXTO_MUTED() };
            button(column![
                feather_ui::icones::icone(icone, 18.0).color(cor),
                text(nome).size(9.5).color(cor),
            ].spacing(2).align(pelicano::Align::Center).width(Length::FILL))
                .width(Length::Fixed(60.0)).padding([5, 0]).style(estilo_botao_grande(ativo)).on_press(msg).into()
        };
        // O Menu (abrir, recentes, salvar) em primeiro, como o botão Menu da faixa.
        let mut icones = column![self.com_dica_trilho(item("menu-2", tr!("Menu").to_string(), self.menu_aberto, Msg::Menu), None)]
            .spacing(4).align(pelicano::Align::Center);
        for (icone, dica, alvo) in trilho() {
            let menu = if let AbaLateral::Menu(i) = alvo { Some(i) } else { None };
            icones = icones.push(self.com_dica_trilho(
                item(icone, dica, !self.menu_aberto && self.lateral_aberta && self.aba_lateral == alvo, Msg::Lateral(alvo)), menu));
        }
        // Abas de contexto (como as coloridas da faixa do Excel): aparecem só com o objeto selecionado.
        let contextos = self.contextos_laterais();
        if !contextos.is_empty() {
            icones = icones.push(container(Space::new(Length::Fixed(40.0), 1.0)).style(|_| pelicano::Style {
                background: Some(pelicano::Background::Color(COR_BORDA())), ..Default::default() }));
        }
        for (icone, nome, aba) in contextos {
            let alvo = AbaLateral::Contexto(aba);
            icones = icones.push(item(icone, nome.to_string(), !self.menu_aberto && self.lateral_aberta && self.aba_lateral == alvo, Msg::Lateral(alvo)));
        }
        let trilho = container(icones).padding([8, 4]).width(Length::Fixed(TRILHO)).height(Length::FILL).style(estilo_barra_abas);
        if !self.lateral_aberta {
            return trilho.into();
        }
        let contexto = match self.aba_lateral {
            AbaLateral::Contexto(aba) => self.contextos_laterais().into_iter().find(|(_, _, a)| *a == aba),
            _ => None,
        };
        let titulo = contexto.map_or_else(|| trilho_titulo(self.aba_lateral), |(_, n, _)| n.to_string());
        let icone_titulo = contexto.map(|(i, _, _)| i).or_else(|| self::trilho().into_iter().find(|(_, _, a)| *a == self.aba_lateral).map(|(i, _, _)| i)).unwrap_or("layout-grid");
        let cabeca = row![
            feather_ui::icones::icone(icone_titulo, 17.0).color(COR_AZUL_ACENTO()),
            text(titulo).size(16).font(super::menu_principal::negrito()),
            Space::new(Length::FILL, 0.0),
            tooltip(button(feather_ui::icones::icone("layout-sidebar", 15.0)).padding([5, 7])
                .style(estilo_botao_pequeno(false)).on_press(Msg::Lateral(self.aba_lateral)),
                tr!("Recolher painel"), TooltipPosition::Bottom),
        ].spacing(8).align(pelicano::Align::Center);
        let conteudo: Element<'_, Msg> = match self.aba_lateral {
            AbaLateral::Formula => self.painel_formula(),
            // Os grupos da aba de contexto da faixa, um embaixo do outro (os largos rolam de lado).
            AbaLateral::Contexto(aba) if contexto.is_some() => {
                let mut c = column![].spacing(10);
                for grupo in self.montar_grupos_de(aba) {
                    c = c.push(scrollable(grupo).direction(pelicano::Direction::Horizontal).width(Length::FILL));
                }
                scrollable(container(c).padding(pelicano::Padding { top: 0.0, right: 12.0, bottom: 0.0, left: 0.0 })).height(Length::FILL).into()
            }
            AbaLateral::Contexto(_) => text(tr!("Selecione uma tabela, tabela dinâmica, minigráfico ou forma.")).size(12).color(COR_TEXTO_MUTED()).into(),
            AbaLateral::Abas => self.painel_abas(),
            AbaLateral::Menu(i) => {
                let lista = menu_nativo::catalogo().menus.get(i)
                    .map_or_else(|| column![].into(), |menu| self.cartoes_do_menu(i, &menu.itens));
                // Folga à direita: o exemplo e o atalho não encostam na barra de rolagem.
                scrollable(container(lista).padding(pelicano::Padding { top: 0.0, right: 12.0, bottom: 0.0, left: 0.0 })).height(Length::FILL).into()
            }
        };
        let painel = container(column![cabeca, conteudo].spacing(12).height(Length::FILL))
            .width(Length::Fixed(self.config.largura_lateral.max(LARGURA_MINIMA))).height(Length::FILL).padding([12, 12])
            .style(estilo_painel_faixa);
        // Faixa de 6 px na borda de dentro: arrastar muda a largura (cursor ↔).
        let borda = pelicano::mouse_area(container(Space::new(Length::Fixed(6.0), Length::FILL)).style(|_| pelicano::Style {
                background: Some(pelicano::Background::Color(COR_BORDA())), ..Default::default() }))
            .cursor_icon(crate::compat::mouse::Interaction::EwResize)
            .on_press(Msg::LateralBorda(Borda::Inicio));
        if self.config.lateral_direita { row![borda, painel, trilho] } else { row![trilho, painel, borda] }
            .height(Length::FILL).into()
    }
}

fn trilho_titulo(alvo: AbaLateral) -> String {
    trilho().into_iter().find(|(_, _, a)| *a == alvo).map(|(_, t, _)| t).unwrap_or_default()
}


/// O item "Todas as funções": o submenu que o tem vira o catálogo na barra lateral.
fn abre_catalogo(item: &menu_nativo::Item) -> bool {
    item.acao.as_ref().is_some_and(|a| a.id == "openFunctions")
}

/// O cartão do catálogo de funções (menu, item) no primeiro menu que o tem (Inserir ▸ Função).
pub(super) fn cartao_do_catalogo() -> Option<Vec<usize>> {
    menu_nativo::catalogo().menus.iter().enumerate().find_map(|(i, m)|
        m.itens.iter().position(|it| it.filhos.iter().any(abre_catalogo)).map(|j| vec![i, j]))
}

/// Cartão do painel de menu: borda arredondada, título opcional em cima.
fn cartao<'a>(titulo: Option<Element<'a, Msg>>, corpo: Element<'a, Msg>) -> Element<'a, Msg> {
    let mut c = column![].spacing(6);
    if let Some(t) = titulo { c = c.push(t); }
    container(c.push(corpo)).padding([8, 8]).width(Length::FILL).style(|_| pelicano::Style {
        background: Some(pelicano::Background::Color(COR_PAINEL())),
        border: pelicano::Border { color: COR_BORDA(), width: 1.0, radius: [8.0; 4] },
        ..Default::default()
    }).into()
}

/// Linha fina entre seções do menu.
fn separador<'a>() -> Element<'a, Msg> {
    container(container(Space::new(Length::FILL, 1.0)).style(|_| pelicano::Style {
        background: Some(pelicano::Background::Color(COR_BORDA())), ..Default::default() })).padding([5, 8]).into()
}

impl App {
    /// Zoom vira um slider; Congelar, duas linhas de botões (Linhas e Colunas) com o estado atual marcado.
    fn cartao_especial<'a>(&'a self, filhos: &'a [menu_nativo::Item]) -> Option<Element<'a, Msg>> {
        let ids: Vec<&str> = filhos.iter().filter_map(|f| f.acao.as_ref().map(|a| a.id.as_str())).collect();
        if !ids.is_empty() && ids.iter().all(|id| *id == "setZoom") {
            let z = self.config.zoom;
            return Some(row![
                // Passo de 5%; a preferência é gravada no pulso seguinte, não a cada passo do arrasto.
                pelicano::slider(25.0..=400.0, f32::from(z), |v| Msg::ZoomArrastar(((v / 5.0).round() * 5.0) as u16)).step(5.0).width(Length::FILL),
                text(format!("{z}%")).size(12).width(Length::Fixed(40.0)),
                button(text("100%").size(11)).padding([4, 7]).style(estilo_botao_secundario).on_press(Msg::Zoom(100)),
            ].spacing(8).align(pelicano::Align::Center).into());
        }
        // Alinhamento: uma fileira de ícones (como a faixa), o atual marcado; o nome fica na dica.
        if ids.contains(&"setAlign") {
            let estilo = self.faixa_estilo();
            let mut r = row![].spacing(2).align(pelicano::Align::Center);
            for (j, f) in filhos.iter().enumerate() {
                let Some(acao) = f.acao.as_ref() else { r = r.push(Space::new(8.0, 0.0)); continue };
                let Some(msg) = self.evento_menu(acao) else { continue };
                let arg = acao.args.first().map(|a| a.to_string().trim_matches('"').to_owned()).unwrap_or_default();
                let (icone, ativo) = match (acao.id.as_str(), arg.as_str()) {
                    ("setAlign", "left") => ("align-left", estilo.align == feathersheet_core::celulas::style::Align::Left),
                    ("setAlign", "center") => ("align-center", estilo.align == feathersheet_core::celulas::style::Align::Center),
                    ("setAlign", "right") => ("align-right", estilo.align == feathersheet_core::celulas::style::Align::Right),
                    ("setVAlign", "top") => ("align-top", estilo.valign == feathersheet_core::celulas::style::VAlign::Top),
                    ("setVAlign", "middle") => ("align-middle", estilo.valign == feathersheet_core::celulas::style::VAlign::Middle),
                    ("setVAlign", "bottom") => ("align-bottom", estilo.valign == feathersheet_core::celulas::style::VAlign::Bottom),
                    ("indent", "1") => ("indent-increase", false),
                    ("indent", "-1") => ("indent-decrease", false),
                    _ => continue,
                };
                let nome = crate::idioma::tr(&f.rotulo).to_string();
                let m = msg.clone();
                let b = button(feather_ui::icones::icone(icone, 16.0)).padding([6, 7]).style(estilo_botao_grande(ativo)).on_press(msg);
                r = r.push(self.com_dica_em(tooltip(b, nome.clone(), TooltipPosition::Bottom).into(), &nome, &format!("{nome} {j}"), Some(&m)));
            }
            return Some(r.into());
        }
        // Tamanho da fonte: slider de 6 a 72 com o tamanho atual; o arrasto inteiro é um Ctrl+Z só.
        if !ids.is_empty() && ids.iter().all(|id| *id == "setFontSize") {
            let atual = self.faixa_estilo().font_size.unwrap_or(f32::from(self.config.tamanho_fonte_grade)).round() as u16;
            // A família em cima (as fixas e as instaladas no computador), como a caixa Fonte da faixa.
            let largura = self.config.largura_lateral.max(LARGURA_MINIMA) - 52.0;
            return Some(column![
                self.faixa_caixa_fonte(largura),
                row![
                    pelicano::slider(6.0..=72.0, f32::from(atual), |v| Msg::FonteArrastar(v.round() as u16)).step(1.0).width(Length::FILL),
                    text(format!("{atual}")).size(12).width(Length::Fixed(28.0)),
                ].spacing(8).align(pelicano::Align::Center),
            ].spacing(6).into());
        }
        // Cor do texto / de preenchimento: amostras lado a lado, o nome na dica; o X tira a cor.
        if !ids.is_empty() && ids.iter().all(|id| *id == "corTexto" || *id == "corFundo") {
            let grupo = if ids[0] == "corTexto" { "cor-texto" } else { "cor-fundo" };
            let mut r = row![].spacing(5).align(pelicano::Align::Center);
            for (nome, hex) in super::edicao_formatacao::CORES_RAPIDAS {
                r = r.push(tooltip(button(ponto(super::cores_aba::cor_css(hex), 15.0)).padding(3).style(estilo_botao_pequeno(false))
                    .on_press(Msg::FaixaOpcao(grupo, nome)), tr!(nome), TooltipPosition::Bottom));
            }
            r = r.push(tooltip(button(feather_ui::icones::icone("x", 12.0)).padding(4).style(estilo_botao_pequeno(false))
                .on_press(Msg::FaixaOpcao(grupo, "Sem cor")), tr!("Sem cor"), TooltipPosition::Bottom));
            return Some(r.into());
        }
        if !ids.is_empty() && ids.iter().all(|id| id.starts_with("freeze")) {
            let (linhas, colunas) = self.congelamento_atual();
            // Códigos de `Msg::CongelarAplicar`: os mesmos que `evento_menu` dá às ações do menu.
            let linha = |rotulo: &'static str, atual: u32, codigos: [u8; 4]| -> Element<'a, Msg> {
                let mut r = row![text(tr!(rotulo)).size(12).width(Length::Fixed(58.0))].spacing(4).align(pelicano::Align::Center);
                for (k, (nome, codigo)) in ["0", "1", "2", tr!("Atual")].into_iter().zip(codigos).enumerate() {
                    let ativo = match k { 0 => atual == 0, 1 => atual == 1, 2 => atual == 2, _ => atual > 2 };
                    let b = button(text(nome).size(11.5).align_x(pelicano::Align::Center).width(Length::FILL))
                        .width(Length::FILL).padding([5, 4]).on_press(Msg::CongelarAplicar(codigo));
                    r = r.push(if ativo { b.style(estilo_botao_grande(true)) } else { b.style(estilo_botao_secundario) });
                }
                r.into()
            };
            return Some(column![
                linha("Linhas", linhas, [4, 1, 5, 8]),
                linha("Colunas", colunas, [6, 2, 7, 9]),
            ].spacing(6).into());
        }
        None
    }

    /// Bordas: as prontas numa fileira de ícones (os da faixa, o nome na dica); desenhar e apagar seguem em lista.
    fn cartao_bordas<'a>(&'a self, filhos: &'a [menu_nativo::Item], caminho: &[usize]) -> Option<Element<'a, Msg>> {
        let prontas = filhos.iter().take_while(|f| f.acao.as_ref().is_some_and(|a| a.id == "setBorders")).count();
        if prontas == 0 { return None; }
        let mut icones = row![].spacing(2).align(pelicano::Align::Center);
        for f in &filhos[..prontas] {
            let Some(msg) = f.acao.as_ref().and_then(|a| self.evento_menu(a)) else { continue };
            let nome = crate::idioma::tr(&f.rotulo).to_string();
            let desenho = if let Msg::FaixaOpcao(_, opcao) = &msg { *opcao } else { "Todas" };
            icones = icones.push(tooltip(button(super::menu_bordas::icone_borda(desenho, 18.0)).padding(3)
                .style(estilo_botao_pequeno(false)).on_press(msg), nome, TooltipPosition::Bottom));
        }
        let mut resto = column![].spacing(1);
        self.linhas_do_menu(&mut resto, &filhos[prontas..], &mut caminho.to_vec(), 1);
        Some(column![icones, resto].spacing(6).into())
    }

    /// O cartão Função: o catálogo da faixa (Inserir ▸ Função) aberto no painel. Categoria, busca e a lista
    /// inteira à mostra; clicar num nome escreve a função na célula, como na faixa.
    fn catalogo_de_funcoes(&self) -> Element<'_, Msg> {
        use super::faixa_nativa::CATEGORIAS;
        let largura = self.config.largura_lateral.max(LARGURA_MINIMA) - 52.0;
        let indice = self.categoria_funcoes.min(CATEGORIAS.len() - 1);
        let nomes = &self.catalogos_funcoes[indice];
        // O catálogo tem o nome em inglês e o apelido em português: na lista, um nome por função, o do idioma.
        let mut vistos: Vec<String> = nomes.iter().map(|n| crate::idioma::nome_funcao(n)).collect();
        vistos.sort_by_key(|n| n.to_lowercase());
        vistos.dedup();
        let mut lista = column![].spacing(1);
        for nome in vistos {
            lista = lista.push(button(text(nome.clone()).size(12.5)).width(Length::FILL).padding([4, 8])
                .style(estilo_botao_pequeno(false)).on_press(Msg::InserirFuncao(nome.clone())));
        }
        column![
            self.faixa_lista(tr!("Categoria"), "categoria", CATEGORIAS.as_slice(), Some(CATEGORIAS[indice]), largura),
            feather_ui::componentes::lista_pesquisavel(nomes, tr!("Buscar função…"), Msg::InserirFuncao, largura),
            scrollable(lista).height(Length::Fixed(240.0)),
        ].spacing(6).into()
    }

    /// Poucas opções curtas (Tema, Mesclar, Quebra de texto): botões lado a lado, como num seletor.
    fn opcoes_lado_a_lado<'a>(&'a self, filhos: &'a [menu_nativo::Item], caminho: &[usize]) -> Option<Element<'a, Msg>> {
        let acoes: Vec<_> = filhos.iter().filter(|f| !f.separador && !f.rotulo.trim().is_empty())
            .map(|f| (f, f.acao.as_ref().and_then(|a| self.evento_menu(a)))).collect();
        let curtas = !acoes.is_empty() && acoes.len() <= 4 && acoes.iter().all(|(f, m)| m.is_some() && f.filhos.is_empty()
            && f.atalho.is_empty() && crate::idioma::tr(&f.rotulo).chars().count() <= 14);
        if !curtas { return None; }
        let mut linha = row![].spacing(4);
        for (f, m) in acoes {
            let nome = crate::idioma::tr(&f.rotulo).to_string();
            let copia = m.clone();
            linha = linha.push(self.com_dica_em(button(text(nome.clone()).size(12).align_x(pelicano::Align::Center).width(Length::FILL))
                .width(Length::FILL).padding([5, 6]).style(estilo_botao_secundario).on_press_maybe(m).into(), &nome, &format!("{nome} {caminho:?}"), copia.as_ref()));
        }
        Some(linha.into())
    }

    /// O painel de um menu (como o painel de tarefas do Office): os primeiros comandos com atalho viram botões
    /// grandes (Ações rápidas), cada submenu vira um cartão com título e seta para recolher, e os itens soltos
    /// entre eles ficam num cartão sem título.
    pub(super) fn cartoes_do_menu<'a>(&'a self, i: usize, itens: &'a [menu_nativo::Item]) -> Element<'a, Msg> {
        let mut painel = column![].spacing(10);
        let comando = |it: &'a menu_nativo::Item| it.acao.as_ref().and_then(|a| self.evento_menu(a));
        // Ações rápidas: do começo do menu, os comandos com atalho e ícone (até 4), pulando separadores.
        let mut inicio = 0;
        let mut rapidas = row![].spacing(6);
        let mut n = 0;
        for (j, it) in itens.iter().enumerate() {
            if it.separador || it.rotulo.trim().is_empty() { inicio = j + 1; continue; }
            let Some(msg) = (n < 4 && it.filhos.is_empty() && !it.atalho.is_empty() && !it.icone.is_empty()).then(|| comando(it)).flatten() else { break };
            let nome = crate::idioma::tr(&it.rotulo).to_string();
            let m = msg.clone();
            rapidas = rapidas.push(self.com_dica(button(column![
                feather_ui::icones::icone(menu_nativo::icone_tabler(&it.icone), 18.0),
                text(nome.clone()).size(11),
                text(it.atalho.clone()).size(9).color(COR_TEXTO_MUTED()),
            ].spacing(3).align(pelicano::Align::Center).width(Length::FILL))
                .width(Length::FILL).padding([7, 2]).style(estilo_botao_secundario).on_press(msg).into(), &nome, Some(&m)));
            n += 1;
            inicio = j + 1;
        }
        if n > 0 {
            painel = painel.push(cartao(Some(row![feather_ui::icones::icone("bolt", 14.0), text(tr!("Ações rápidas")).size(12.5).font(super::menu_principal::negrito())]
                .spacing(7).align(pelicano::Align::Center).into()), rapidas.into()));
        }
        // O resto: submenu = cartão com título; itens soltos seguidos = um cartão sem título (renderizados juntos,
        // para o espaço do ícone valer para o grupo todo).
        let soltos = |de: usize, ate: usize| -> Option<Element<'a, Msg>> {
            let grupo = &itens[de..ate];
            grupo.iter().any(|it| it.filhos.is_empty() && comando(it).is_some()).then(|| {
                let mut c = column![].spacing(1);
                self.linhas_do_menu(&mut c, grupo, &mut vec![i, de], 1);
                cartao(None, c.into())
            })
        };
        let mut de = inicio;
        for (j, it) in itens.iter().enumerate().skip(inicio) {
            if it.filhos.is_empty() { continue; }
            if let Some(c) = soltos(de, j) { painel = painel.push(c); }
            de = j + 1;
            let caminho = vec![i, j];
            // Nos cartões o conjunto guarda os recolhidos (começam abertos).
            let recolhido = self.lateral_expandidos.contains(&caminho);
            let icone: Element<'a, Msg> = if it.icone.is_empty() { Space::new(0.0, 0.0).into() }
                else { feather_ui::icones::icone(menu_nativo::icone_tabler(&it.icone), 14.0).into() };
            let titulo = button(row![icone, text(crate::idioma::tr(&it.rotulo).to_string()).size(12.5).font(super::menu_principal::negrito()),
                Space::new(Length::FILL, 0.0),
                feather_ui::icones::icone(if recolhido { "chevron-right" } else { "chevron-down" }, 13.0)]
                .spacing(7).align(pelicano::Align::Center))
                .width(Length::FILL).padding([2, 0]).style(estilo_botao_pequeno(false)).on_press(Msg::LateralExpandir(caminho.clone()));
            let corpo: Element<'a, Msg> = if recolhido { Space::new(0.0, 0.0).into() }
                else if it.filhos.iter().any(abre_catalogo) { self.catalogo_de_funcoes() }
                else if let Some(bordas) = self.cartao_bordas(&it.filhos, &caminho) { bordas }
                else if let Some(especial) = self.cartao_especial(&it.filhos) { especial }
                else if let Some(lado) = self.opcoes_lado_a_lado(&it.filhos, &caminho) { lado }
                else {
                    let mut c = column![].spacing(1);
                    self.linhas_do_menu(&mut c, &it.filhos, &mut caminho.clone(), 1);
                    c.into()
                };
            painel = painel.push(cartao(Some(titulo.into()), corpo));
        }
        if let Some(c) = soltos(de, itens.len()) { painel = painel.push(c); }
        painel.into()
    }

    /// Os itens de um menu em lista; submenu abre no lugar (recuado) com a seta. Item sem ação
    /// que o app saiba fazer fica de fora, como na pesquisa de comandos (nada de item morto).
    fn linhas_do_menu<'a>(&'a self, lista: &mut pelicano::widget::Column<'a, Msg>, itens: &'a [menu_nativo::Item], caminho: &mut Vec<usize>, nivel: u16) {
        let push = |lista: &mut pelicano::widget::Column<'a, Msg>, e: Element<'a, Msg>| *lista = std::mem::replace(lista, column![]).push(e);
        // Nível 1 é o conteúdo das seções (alinhado com o título); daí para dentro, recuado.
        let recuo = f32::from(nivel.saturating_sub(1)) * 14.0;
        // Espaço do ícone só quando algum vizinho tem ícone: sem isso a lista inteira ficava empurrada.
        let com_icone = itens.iter().any(|i| !i.icone.is_empty());
        for (j, item) in itens.iter().enumerate() {
            if item.separador || item.rotulo.trim().is_empty() {
                if nivel == 0 { push(lista, separador()); }
                continue;
            }
            let inicio = || {
                let mut r = row![].spacing(8).align(pelicano::Align::Center);
                if recuo > 0.0 { r = r.push(Space::new(recuo, 0.0)); }
                if !item.icone.is_empty() { r = r.push(feather_ui::icones::icone(menu_nativo::icone_tabler(&item.icone), 15.0)); }
                else if com_icone { r = r.push(Space::new(15.0, 15.0)); }
                r
            };
            caminho.push(j);
            if !item.filhos.is_empty() {
                let aberto = self.lateral_expandidos.contains(caminho);
                push(lista, button(inicio().push(text(crate::idioma::tr(&item.rotulo)).size(13))
                    .push(Space::new(Length::FILL, 0.0))
                    .push(feather_ui::icones::icone(if aberto { "chevron-up" } else { "chevron-right" }, 13.0)))
                    .width(Length::FILL).padding([5, 8]).style(estilo_botao_pequeno(false))
                    .on_press(Msg::LateralExpandir(caminho.clone())).into());
                if aberto { self.linhas_do_menu(lista, &item.filhos, caminho, nivel + 1); }
            } else if let Some(msg) = item.acao.as_ref().and_then(|a| self.evento_menu(a)) {
                let rotulo = crate::idioma::tr(&item.rotulo);
                let (nome, exemplo) = rotulo.split_once("  ").map_or((rotulo.trim(), ""), |(n, e)| (n.trim(), e.trim()));
                let direita = if item.atalho.is_empty() { exemplo.to_owned() } else { item.atalho.clone() };
                let m = msg.clone();
                push(lista, self.com_dica_em(button(inicio().push(text(nome.to_owned()).size(13))
                    .push(Space::new(Length::FILL, 0.0))
                    .push(text(direita).size(11).color(COR_TEXTO_MUTED())))
                    .width(Length::FILL).padding([5, 8]).style(estilo_botao_pequeno(false))
                    .on_press(msg).into(), nome, &format!("{nome} {caminho:?}"), Some(&m)));
            }
            caminho.pop();
        }
    }
}

/// Título de cartão: ícone e nome em negrito.
fn titulo_cartao<'a>(icone: &'static str, nome: String) -> Element<'a, Msg> {
    row![feather_ui::icones::icone(icone, 14.0), text(nome).size(12.5).font(super::menu_principal::negrito())]
        .spacing(7).align(pelicano::Align::Center).into()
}

/// Bolinha da cor da aba (sem cor: só o contorno).
fn ponto<'a>(cor: Option<pelicano::Color>, tamanho: f32) -> Element<'a, Msg> {
    container(Space::new(Length::Fixed(tamanho), Length::Fixed(tamanho))).style(move |_| pelicano::Style {
        background: cor.map(pelicano::Background::Color),
        border: pelicano::Border { color: cor.unwrap_or(COR_TEXTO_MUTED()), width: 1.0, radius: [tamanho / 2.0; 4] },
        ..Default::default()
    }).into()
}

/// `=SE(A>1;"x";SE(B;1;2))` → uma linha por argumento, recuada pelo nível dos parênteses. Só para ler.
pub(super) fn formula_indentada(f: &str) -> String {
    let (mut saida, mut nivel, mut aspas) = (String::new(), 0usize, false);
    let quebra = |s: &mut String, n: usize| { s.push('\n'); s.push_str(&"    ".repeat(n)); };
    for c in f.chars() {
        if c == '"' { aspas = !aspas; }
        if aspas { saida.push(c); continue; }
        match c {
            '(' => { saida.push(c); nivel += 1; quebra(&mut saida, nivel); }
            ')' => { nivel = nivel.saturating_sub(1); quebra(&mut saida, nivel); saida.push(c); }
            ';' | ',' if nivel > 0 => { saida.push(c); quebra(&mut saida, nivel); }
            ' ' if saida.ends_with(' ') || saida.ends_with('\n') => {}
            _ => saida.push(c),
        }
    }
    saida
}

impl App {
    /// Painel Fórmula (desenho do fadi123go na #177): a fórmula da célula já aberta em várias linhas para editar, com
    /// setas que confirmam e vão à célula vizinha e ✕ que cancela; embaixo, a estrutura por níveis e o catálogo de funções.
    fn painel_formula(&self) -> Element<'_, Msg> {
        // O editor é do painel, mas o texto é o da célula: digitar no fx ou trocar de célula chega aqui.
        // set_text no desenho só quando difere; digitando no painel os dois já são iguais e o cursor fica onde está.
        if self.painel_fx.text() != self.edicao { self.painel_fx.set_text(&self.edicao); }
        let celula = feathersheet_core::celulas::refs::cell_name(self.linha, self.coluna);
        let seta = |icone: &'static str, dica: &'static str, msg: Msg| -> Element<'_, Msg> {
            // Traço simples: "arrow-down" na faixa é o desenho colorido do Preencher.
            tooltip(button(feather_ui::icones::icone_traco(icone, 14.0)).padding([4, 6]).style(estilo_botao_pequeno(false)).on_press(msg),
                dica, TooltipPosition::Bottom).into()
        };
        let cabeca = row![
            text(celula.clone()).size(13).font(super::menu_principal::negrito()),
            Space::new(Length::FILL, 0.0),
            seta("arrow-left", tr!("Confirmar e ir para a esquerda"), Msg::PainelFxConfirmar(0, -1)),
            seta("arrow-down", tr!("Confirmar e descer"), Msg::PainelFxConfirmar(1, 0)),
            seta("arrow-up", tr!("Confirmar e subir"), Msg::PainelFxConfirmar(-1, 0)),
            seta("arrow-right", tr!("Confirmar e ir para a direita"), Msg::PainelFxConfirmar(0, 1)),
            seta("x", tr!("Cancelar (Esc)"), Msg::Cancelar),
        ].spacing(2).align(pelicano::Align::Center);
        let (dr, dc) = self.passo_enter(false);
        let editor = container(pelicano::text_editor(&self.painel_fx)
            .on_change(Msg::PainelFxMudou)
            .on_key(move |tecla, mods| {
                use crate::compat::keyboard::key::Named; use crate::compat::keyboard::Key;
                use crate::compat::keyboard::Modificadores as _;
                match tecla {
                    // Alt+Enter: o editor quebra a linha sozinho.
                    Key::Named(Named::Enter) if !mods.alt() => Some(Msg::PainelFxConfirmar(dr, dc)),
                    Key::Named(Named::Escape) => Some(Msg::Cancelar),
                    _ => None,
                }
            })
            .size(13.5).padding(6)).width(Length::FILL).height(Length::Fixed(170.0)).style(estilo_container_topo);
        let mut c = column![
            cartao(Some(titulo_cartao("math-function", trf!("Fórmula de {}", celula))), column![
                cabeca, editor,
                text(tr!("Alt+Enter: nova linha  •  Enter: confirmar  •  Esc: cancelar")).size(11).color(COR_TEXTO_MUTED()),
            ].spacing(6).into()),
        ].spacing(10);
        // A estrutura por níveis só quando há função aninhada para ler.
        if self.edicao.starts_with('=') && self.edicao.contains('(') {
            c = c.push(cartao(Some(titulo_cartao("list-details", tr!("Estrutura").to_string())),
                container(text(formula_indentada(&self.edicao)).size(12.5)).padding([8, 10]).width(Length::FILL).style(estilo_container_topo).into()));
        }
        c = c.push(cartao(Some(titulo_cartao("search", tr!("Funções").to_string())), self.catalogo_de_funcoes()));
        scrollable(container(c).padding(pelicano::Padding { top: 0.0, right: 12.0, bottom: 0.0, left: 0.0 })).height(Length::FILL).into()
    }

    /// Painel Abas: as abas soltas num cartão e cada grupo no seu, com seta para recolher; a seta da aba (ou botão direito)
    /// abre as ações da aba ali mesmo.
    fn painel_abas(&self) -> Element<'_, Msg> {
        let ev = Msg::AbasPainel;
        let est = &self.abas_painel;
        let visiveis: Vec<usize> = self.workbook.abas_visiveis().collect();
        let grupo_de = |i: usize| self.workbook.aba(i).and_then(|a| a.sheet.grupo.clone());
        let mut grupos: Vec<String> = Vec::new();
        for g in visiveis.iter().filter_map(|&i| grupo_de(i)).chain(est.vazios.iter().cloned()) {
            if !grupos.contains(&g) { grupos.push(g); }
        }
        let mut c = column![].spacing(10);
        let soltas: Vec<usize> = visiveis.iter().copied().filter(|&i| grupo_de(i).is_none()).collect();
        if !soltas.is_empty() { c = c.push(cartao(None, self.linhas_de_abas(&soltas, &grupos))); }
        for g in &grupos {
            let dentro: Vec<usize> = visiveis.iter().copied().filter(|&i| grupo_de(i).as_ref() == Some(g)).collect();
            if matches!(&est.editando, Some((Some(v), _)) if v == g) {
                c = c.push(cartao(Some(titulo_cartao("folder", tr!("Renomear grupo").to_string())), self.caixa_grupo(Some(g))));
                continue;
            }
            let recolhido = est.recolhidos.contains(g);
            let titulo = row![
                button(row![
                    feather_ui::icones::icone(if recolhido { "folder" } else { "folder-open" }, 14.0),
                    text(g.clone()).size(12.5).font(super::menu_principal::negrito()),
                    text(dentro.len().to_string()).size(11).color(COR_TEXTO_MUTED()),
                    Space::new(Length::FILL, 0.0),
                    feather_ui::icones::icone(if recolhido { "chevron-right" } else { "chevron-down" }, 13.0),
                ].spacing(7).align(pelicano::Align::Center)).width(Length::FILL).padding([2, 0])
                    .style(estilo_botao_pequeno(false)).on_press(ev(EventoAbas::Recolher(g.clone()))),
                tooltip(button(feather_ui::icones::icone("pencil", 13.0)).padding([3, 5]).style(estilo_botao_pequeno(false))
                    .on_press(ev(EventoAbas::Editar(Some(g.clone())))), tr!("Renomear ou excluir o grupo"), TooltipPosition::Left),
            ].spacing(4).align(pelicano::Align::Center);
            let titulo = pelicano::mouse_area(titulo).on_right_press(ev(EventoAbas::Editar(Some(g.clone()))));
            let corpo: Element<'_, Msg> = if recolhido { Space::new(0.0, 0.0).into() }
                else if dentro.is_empty() { text(tr!("Grupo vazio: abra as ações de uma aba para trazê-la.")).size(11.5).color(COR_TEXTO_MUTED()).into() }
                else { self.linhas_de_abas(&dentro, &grupos) };
            c = c.push(cartao(Some(titulo.into()), corpo));
        }
        if matches!(est.editando, Some((None, _))) {
            c = c.push(cartao(Some(titulo_cartao("plus", tr!("Novo grupo").to_string())), self.caixa_grupo(None)));
        }
        let botao = |icone: &'static str, rotulo: &'static str, msg: Msg| button(row![feather_ui::icones::icone(icone, 14.0), text(rotulo).size(12)]
            .spacing(6).align(pelicano::Align::Center)).width(Length::FILL).padding([7, 9]).style(estilo_botao_secundario).on_press(msg);
        column![
            scrollable(container(c).padding(pelicano::Padding { top: 0.0, right: 12.0, bottom: 0.0, left: 0.0 })).height(Length::FILL),
            row![botao("plus", tr!("Nova aba"), Msg::AdicionarAba), botao("plus", tr!("Novo grupo"), ev(EventoAbas::Editar(None)))].spacing(6),
        ].spacing(10).height(Length::FILL).into()
    }

    /// Nome do grupo (novo ou o atual) com OK, Cancelar e, num grupo que já existe, Excluir (as abas ficam).
    fn caixa_grupo(&self, antigo: Option<&String>) -> Element<'_, Msg> {
        let ev = Msg::AbasPainel;
        let texto = self.abas_painel.editando.as_ref().map_or("", |(_, t)| t.as_str());
        let mut botoes = row![
            button(text(tr!("OK")).size(12)).padding([5, 12]).style(estilo_botao_primario).on_press(ev(EventoAbas::Salvar)),
            button(text(tr!("Cancelar")).size(12)).padding([5, 10]).style(estilo_botao_secundario).on_press(ev(EventoAbas::Cancelar)),
        ].spacing(6).align(pelicano::Align::Center);
        if let Some(g) = antigo {
            botoes = botoes.push(Space::new(Length::FILL, 0.0)).push(tooltip(
                button(feather_ui::icones::icone("plus", 13.0)).padding([5, 7]).style(estilo_botao_pequeno(false))
                    .on_press(ev(EventoAbas::NovaAba(g.clone()))),
                tr!("Nova aba no grupo"), TooltipPosition::Bottom)).push(tooltip(
                button(row![feather_ui::icones::icone("trash", 13.0), text(tr!("Excluir")).size(12)].spacing(5).align(pelicano::Align::Center))
                    .padding([5, 9]).style(estilo_botao_pequeno(false)).on_press(ev(EventoAbas::Excluir(g.clone()))),
                tr!("Excluir o grupo; as abas ficam"), TooltipPosition::Bottom));
        }
        let mut c = column![
            text_input(tr!("Nome do grupo"), texto).id("feathersheet.grupo-abas").on_input(move |t| ev(EventoAbas::Texto(t)))
                .on_submit(ev(EventoAbas::Salvar)).size(12.5).padding([6, 8]),
            botoes,
        ].spacing(8);
        if let Some(g) = antigo {
            c = c.push(button(row![feather_ui::icones::icone("trash", 13.0), text(tr!("Excluir o grupo com as abas")).size(12)].spacing(5).align(pelicano::Align::Center))
                .width(Length::FILL).padding([5, 9]).style(estilo_botao_pequeno(false)).on_press(ev(EventoAbas::ExcluirComAbas(g.clone()))));
        }
        c.into()
    }

    /// Uma linha por aba (bolinha da cor e o nome; a ativa marcada) e, na ativa com a seta aberta, as ações dela.
    fn linhas_de_abas<'a>(&'a self, abas: &[usize], grupos: &[String]) -> Element<'a, Msg> {
        let ev = Msg::AbasPainel;
        let mut lista = column![].spacing(2);
        for &i in abas {
            let Some(a) = self.workbook.aba(i) else { continue };
            let ativa = i == self.folha;
            let cor = a.sheet.tab_color.as_deref().and_then(super::cores_aba::cor_css);
            let nome = button(row![ponto(cor, 9.0), text(a.sheet.name.clone()).size(13)].spacing(9).align(pelicano::Align::Center))
                .width(Length::FILL).padding([6, 8]).style(estilo_botao_pequeno(ativa)).on_press(Msg::Aba(i));
            let aberta = ativa && self.abas_painel.acoes == Some(i);
            lista = lista.push(row![
                pelicano::mouse_area(nome).on_right_press(ev(EventoAbas::Acoes(i))),
                tooltip(button(feather_ui::icones::icone(if aberta { "chevron-up" } else { "chevron-down" }, 13.0)).padding([6, 6]).style(estilo_botao_pequeno(aberta))
                    .on_press(ev(EventoAbas::Acoes(i))), tr!("Ações da aba"), TooltipPosition::Left),
            ].spacing(2).align(pelicano::Align::Center));
            if aberta { lista = lista.push(self.acoes_da_aba(i, a.sheet.grupo.as_ref(), a.sheet.tab_color.as_deref(), grupos)); }
        }
        lista.into()
    }

    /// As ações da aba ativa: renomear, duplicar, ocultar e excluir; a cor; e o grupo dela.
    fn acoes_da_aba<'a>(&'a self, i: usize, grupo: Option<&String>, cor_atual: Option<&str>, grupos: &[String]) -> Element<'a, Msg> {
        let ev = Msg::AbasPainel;
        let acao = |icone: &'static str, rotulo: &'static str, msg: Option<Msg>| button(row![feather_ui::icones::icone(icone, 14.0), text(rotulo).size(12)]
            .spacing(6).align(pelicano::Align::Center)).width(Length::FILL).padding([6, 8]).style(estilo_botao_secundario).on_press_maybe(msg);
        let varias = self.workbook.abas_visiveis().count() > 1;
        let mut cores = row![].spacing(5).align(pelicano::Align::Center);
        for (nome, hex) in super::cores_aba::PALETA {
            let marcada = cor_atual == Some(*hex);
            cores = cores.push(tooltip(button(ponto(super::cores_aba::cor_css(hex), if marcada { 16.0 } else { 13.0 }))
                .padding(2).style(estilo_botao_pequeno(marcada)).on_press(Msg::PintarAba(Some(*hex))), tr!(*nome), TooltipPosition::Bottom));
        }
        cores = cores.push(tooltip(button(feather_ui::icones::icone("x", 12.0)).padding(3).style(estilo_botao_pequeno(cor_atual.is_none()))
            .on_press(Msg::PintarAba(None)), tr!("Sem cor"), TooltipPosition::Bottom));
        // O grupo: "Sem grupo" e os que existem, três por linha, o atual marcado.
        let opcoes: Vec<(String, Option<String>)> = std::iter::once((tr!("Sem grupo").to_string(), None))
            .chain(grupos.iter().map(|g| (g.clone(), Some(g.clone())))).collect();
        let mut chips = column![].spacing(4);
        for par in opcoes.chunks(3) {
            let mut r = row![].spacing(4);
            for (rotulo, g) in par {
                let marcado = grupo == g.as_ref();
                r = r.push(button(text(rotulo.clone()).size(11.5).align_x(pelicano::Align::Center).width(Length::FILL))
                    .width(Length::FILL).padding([4, 6]).style(estilo_botao_grande(marcado))
                    .on_press(ev(EventoAbas::Grupo(i, g.clone()))));
            }
            for _ in par.len()..3 { r = r.push(Space::new(Length::FILL, 0.0)); }
            chips = chips.push(r);
        }
        let rotulo = |t: &'static str| text(t).size(11).color(COR_TEXTO_MUTED());
        container(column![
            row![acao("pencil", tr!("Renomear"), Some(Msg::EditarNomeAba)), acao("copy", tr!("Duplicar"), Some(Msg::DuplicarAba))].spacing(4),
            row![acao("eye-off", tr!("Ocultar"), varias.then_some(Msg::OcultarAba(i))), acao("trash", tr!("Excluir"), varias.then_some(Msg::RemoverAba))].spacing(4),
            row![acao("file-export", tr!("Copiar para…"), Some(Msg::CopiarAba(super::copiar_aba::Evento::Escolher(false, false)))),
                acao("file-export", tr!("Mover para…"), varias.then_some(Msg::CopiarAba(super::copiar_aba::Evento::Escolher(false, true))))].spacing(4),
            rotulo(tr!("Cor")), cores,
            rotulo(tr!("Grupo")), chips,
        ].spacing(6)).padding([8, 8]).width(Length::FILL).style(estilo_container_topo).into()
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn interface_lateral_troca_a_faixa_pela_barra_e_volta() {
        let mut app = App::default();
        let _ = app.update(Msg::BarraLateral(true));
        assert!(app.config.barra_lateral);
        let _ = app.update(Msg::Lateral(AbaLateral::Menu(4)));
        assert_eq!((app.aba_lateral, app.lateral_aberta), (AbaLateral::Menu(4), true));
        let _ = app.update(Msg::LateralExpandir(vec![4, 2]));
        assert!(app.lateral_expandidos.contains(&vec![4, 2]));
        // O slider de zoom muda já e grava só no pulso seguinte.
        let _ = app.update(Msg::ZoomArrastar(150));
        assert!(app.config.zoom == 150 && app.zoom_por_gravar);
        let _ = app.update(Msg::MonitorPulso);
        assert!(!app.zoom_por_gravar);
        let _ = app.update(Msg::Lateral(AbaLateral::Menu(4)));
        assert!(!app.lateral_aberta, "o mesmo ícone recolhe o painel");
        for (icone, _, _) in trilho() { assert!(feather_ui::icones::existe(icone), "{icone}"); }
        for icone in ["align-left", "align-center", "align-right", "align-top", "align-middle", "align-bottom", "indent-increase", "indent-decrease"] {
            assert!(feather_ui::icones::existe(icone), "{icone}");
        }
        // Slider da fonte: três passos seguidos viram um Ctrl+Z só.
        let _ = app.update(Msg::FonteArrastar(14));
        let _ = app.update(Msg::FonteArrastar(18));
        let _ = app.update(Msg::FonteArrastar(20));
        assert_eq!(app.faixa_estilo().font_size, Some(20.0));
        let _ = app.update(Msg::Desfazer);
        assert_eq!(app.faixa_estilo().font_size, None, "um Ctrl+Z volta ao tamanho de antes do arrasto");
        // Todas as funções (ou Shift+F3): sem faixa, abre o cartão Função do Inserir, que é o catálogo.
        let caminho = cartao_do_catalogo().expect("Inserir ▸ Função tem Todas as funções");
        app.lateral_expandidos.insert(caminho.clone());
        let _ = app.update(Msg::MostrarCatalogoFuncoes);
        assert_eq!((app.aba_lateral, app.lateral_aberta), (AbaLateral::Menu(caminho[0]), true));
        assert!(!app.lateral_expandidos.contains(&caminho), "o cartão abre desenrolado");
        let _ = app.view_lateral();
        // A borda arrastada muda a largura (com piso) e só durante o arrasto.
        let _ = app.update(Msg::LateralBorda(Borda::Mover(500.0)));
        assert_eq!(app.config.largura_lateral, 300.0, "sem arrasto, nada muda");
        let _ = app.update(Msg::LateralBorda(Borda::Inicio));
        let _ = app.update(Msg::LateralBorda(Borda::Mover(400.0 + TRILHO)));
        assert_eq!(app.config.largura_lateral, 400.0);
        let _ = app.update(Msg::LateralBorda(Borda::Mover(10.0)));
        assert_eq!(app.config.largura_lateral, LARGURA_MINIMA);
        let _ = app.update(Msg::LateralBorda(Borda::Fim));
        assert!(!app.lateral_arrastando);
        let id = crate::compat::window::novo_id();
        app.janelas.principal = Some(id);
        let _ = app.view(id);
        assert!(app.texto_celula_abas().starts_with("A1"), "as abas voltaram ao rodapé");
        let _ = app.view(id);
        let _ = app.update(Msg::LateralDireita(true));
        let _ = app.view(id);
        let _ = app.update(Msg::BarraLateral(false));
        assert!(!app.config.barra_lateral);
    }

    #[test]
    fn painel_formula_edita_a_celula_e_as_setas_confirmam_andando() {
        let mut app = App::default();
        let _ = app.update(Msg::Lateral(AbaLateral::Formula));
        app.painel_fx.set_text("=SOMA(\n  1;\n  2)");
        let _ = app.update(Msg::PainelFxMudou);
        assert!(app.editor_formula.ativo, "digitar no painel começa a edição da célula");
        let _ = app.update(Msg::PainelFxConfirmar(0, 1));
        assert_eq!(app.workbook.aba(0).unwrap().sheet.get_raw(0, 0), "=SOMA(\n  1;\n  2)");
        assert_eq!((app.linha, app.coluna), (0, 1), "a seta → confirma e vai para a direita");
        // A célula nova está vazia: o painel acompanha.
        let _ = app.view_lateral();
        assert_eq!(app.painel_fx.text(), app.edicao);
    }

    #[test]
    fn tabela_selecionada_poe_o_design_da_tabela_no_trilho() {
        let mut app = App::default();
        let _ = app.update(Msg::BarraLateral(true));
        assert!(app.contextos_laterais().is_empty(), "sem objeto, sem aba de contexto");
        let _ = app.update(Msg::Lateral(AbaLateral::Contexto(AbaFaixa::Tabela)));
        let _ = app.view_lateral();
        for (r, v) in ["Nome", "Ana", "Bia"].iter().enumerate() { app.workbook.escrever_celula(0, r as u32, 0, (*v).into()); }
        app.fim_selecao = (2, 0);
        let _ = app.update(Msg::TabelaAbrir);
        let _ = app.update(Msg::TabelaConfirmar);
        assert!(app.contextos_laterais().iter().any(|(_, _, a)| *a == AbaFaixa::Tabela), "{}", app.status);
        let _ = app.view_lateral();
        for (icone, _, _) in app.contextos_laterais() { assert!(feather_ui::icones::existe(icone), "{icone}"); }
        for icone in ["format-table", "pivot-table", "chart-line", "shapes"] { assert!(feather_ui::icones::existe(icone), "{icone}"); }
    }

    #[test]
    fn se_aninhado_fica_um_argumento_por_linha() {
        assert_eq!(formula_indentada("=SE(B2>2;\"a;b\";SE(B2>1;1;2))"),
            "=SE(\n    B2>2;\n    \"a;b\";\n    SE(\n        B2>1;\n        1;\n        2\n    )\n)");
    }

    #[test]
    fn painel_abas_cria_renomeia_e_desfaz_grupos() {
        let mut app = App::default();
        app.workbook.criar_aba("Fevereiro");
        let ev = |e| Msg::AbasPainel(e);
        // Grupo novo nasce vazio; a aba entra pelas ações dela.
        let _ = app.update(ev(EventoAbas::Editar(None)));
        let _ = app.update(ev(EventoAbas::Texto(" Vendas ".into())));
        let _ = app.update(ev(EventoAbas::Salvar));
        assert_eq!(app.abas_painel.vazios, ["Vendas"]);
        assert!(app.workbook.aba(1).unwrap().sheet.grupo.is_none(), "o grupo novo começa vazio");
        let _ = app.update(ev(EventoAbas::Acoes(1)));
        assert_eq!((app.folha, app.abas_painel.acoes), (1, Some(1)), "a seta vai à aba e abre as ações");
        let _ = app.update(ev(EventoAbas::Grupo(1, Some("Vendas".into()))));
        assert_eq!(app.workbook.aba(1).unwrap().sheet.grupo.as_deref(), Some("Vendas"));
        assert!(app.abas_painel.vazios.is_empty());
        let _ = app.update(ev(EventoAbas::Editar(Some("Vendas".into()))));
        let _ = app.update(ev(EventoAbas::Texto("Receitas".into())));
        let _ = app.update(ev(EventoAbas::Salvar));
        assert_eq!(app.workbook.aba(1).unwrap().sheet.grupo.as_deref(), Some("Receitas"));
        let _ = app.update(Msg::Lateral(AbaLateral::Abas));
        let _ = app.update(ev(EventoAbas::Recolher("Receitas".into())));
        let _ = app.view_lateral();
        let _ = app.update(ev(EventoAbas::NovaAba("Receitas".into())));
        assert_eq!((app.workbook.len(), app.workbook.aba(app.folha).unwrap().sheet.grupo.as_deref()), (3, Some("Receitas")), "a aba nova nasce no grupo");
        let _ = app.update(ev(EventoAbas::Excluir("Receitas".into())));
        assert!(app.workbook.aba(1).unwrap().sheet.grupo.is_none(), "excluir o grupo deixa as abas soltas");
        for i in [1, 2] { app.workbook.aba_mut(i).unwrap().sheet.grupo = Some("Fim".into()); }
        let _ = app.update(ev(EventoAbas::ExcluirComAbas("Fim".into())));
        let _ = app.update(ev(EventoAbas::CancelarExcluirComAbas));
        assert_eq!(app.workbook.len(), 3, "cancelar não apaga nada");
        let _ = app.update(ev(EventoAbas::ExcluirComAbas("Fim".into())));
        let _ = app.sobrepor_excluir_aba(text("").into());
        let _ = app.update(ev(EventoAbas::ConfirmarExcluirComAbas));
        assert_eq!((app.workbook.len(), app.folha), (1, 0), "as duas abas do grupo saíram");
        let _ = app.update(Msg::Lateral(AbaLateral::Formula));
        let _ = app.view_lateral();
        for icone in ["chevron-up", "chevron-down", "folder", "folder-open", "plus", "pencil", "copy", "eye-off", "trash", "x", "search", "arrow-left", "arrow-right", "arrow-up", "arrow-down", "list-details", "file-export"] {
            assert!(feather_ui::icones::existe(icone), "{icone}");
        }
    }
}
