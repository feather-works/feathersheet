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

/// O que o painel mostra: um menu clássico (índice no catálogo).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AbaLateral { Menu(usize) }

impl Default for AbaLateral {
    fn default() -> Self { AbaLateral::Menu(0) }
}

/// Ícone do trilho de cada menu do catálogo, pelo título em português.
fn icone_do_menu(titulo: &str) -> &'static str {
    match titulo {
        "Arquivo" => "file-plus", "Editar" => "pencil", "Ver" => "eye", "Inserir" => "plus",
        "Formatar" => "brush", "Dados" => "filter", "Macros" => "code", "Ferramentas" => "wand",
        "Ajuda" => "help", _ => "layout-grid",
    }
}

/// O trilho: ícone, dica e destino.
fn trilho() -> Vec<(&'static str, String, AbaLateral)> {
    let mut v = Vec::new();
    for (i, m) in menu_nativo::catalogo().menus.iter().enumerate() {
        v.push((icone_do_menu(&m.titulo), crate::idioma::tr(&m.titulo).to_string(), AbaLateral::Menu(i)));
    }
    v
}

impl App {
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
            let AbaLateral::Menu(i) = alvo;
            icones = icones.push(self.com_dica_trilho(
                item(icone, dica, !self.menu_aberto && self.lateral_aberta && self.aba_lateral == alvo, Msg::Lateral(alvo)), Some(i)));
        }
        let trilho = container(icones).padding([8, 4]).width(Length::Fixed(TRILHO)).height(Length::FILL).style(estilo_barra_abas);
        if !self.lateral_aberta {
            return trilho.into();
        }
        let titulo = trilho_titulo(self.aba_lateral);
        let icone_titulo = self::trilho().into_iter().find(|(_, _, a)| *a == self.aba_lateral).map_or("layout-grid", |(i, _, _)| i);
        let cabeca = row![
            feather_ui::icones::icone(icone_titulo, 17.0).color(COR_AZUL_ACENTO()),
            text(titulo).size(16).font(super::menu_principal::negrito()),
            Space::new(Length::FILL, 0.0),
            tooltip(button(feather_ui::icones::icone("layout-sidebar", 15.0)).padding([5, 7])
                .style(estilo_botao_pequeno(false)).on_press(Msg::Lateral(self.aba_lateral)),
                tr!("Recolher painel"), TooltipPosition::Bottom),
        ].spacing(8).align(pelicano::Align::Center);
        let conteudo: Element<'_, Msg> = match self.aba_lateral {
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
            return Some(row![
                pelicano::slider(6.0..=72.0, f32::from(atual), |v| Msg::FonteArrastar(v.round() as u16)).step(1.0).width(Length::FILL),
                text(format!("{atual}")).size(12).width(Length::Fixed(28.0)),
            ].spacing(8).align(pelicano::Align::Center).into());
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
}
