//! Interface com barra lateral (#177, ideia do fadi123go), ligada em Configurações ▸ Aparência ▸ Interface.
//! A faixa sai de cima (sobra altura para os dados): à esquerda, um trilho de ícones (Fórmula, Abas e os
//! menus clássicos) e, ao lado, o painel do ícone escolhido. Os comandos vêm do mesmo catálogo dos menus
//! (`menu_nativo`), em lista: ícone, nome, atalho e submenus que abrem no lugar. Nada muda no arquivo.
use super::*;
use pelicano::column; use pelicano::tooltip; use pelicano::TooltipPosition;
use super::dialogo_interno::dlg;

/// Largura do trilho de ícones (botão de 40 + margens), para a conta da borda arrastada.
const TRILHO: f32 = 52.0;
const LARGURA_MINIMA: f32 = 220.0;

/// Arrastar a borda do painel (cursor ↔): a posição x do ponteiro na área da barra + grade.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Borda { Inicio, Mover(f32), Fim }

/// O que o painel mostra: a barra fx, as abas da pasta ou um menu clássico (índice no catálogo).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AbaLateral { #[default] Formula, Abas, Menu(usize) }

/// O painel Abas (#179): grupos, a caixa do grupo de uma aba e as pastas abertas.
#[derive(Debug, Clone, PartialEq)]
pub enum EventoAbas { Recolher(String), PorLetra(bool), Editar(usize), Texto(String), Salvar(bool), Cancelar, Atualizar }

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

    /// Os eventos do painel Abas (#179).
    pub(super) fn evento_painel_abas(&mut self, e: EventoAbas) -> Task<Msg> {
        match e {
            EventoAbas::Recolher(g) => { if !self.abas_recolhidas.remove(&g) { self.abas_recolhidas.insert(g); } }
            EventoAbas::PorLetra(v) => self.abas_por_letra = v,
            EventoAbas::Editar(i) => {
                let atual = self.workbook.aba(i).and_then(|a| a.sheet.grupo.clone()).unwrap_or_default();
                self.grupo_editando = Some((i, atual));
            }
            EventoAbas::Texto(t) => if let Some((_, g)) = &mut self.grupo_editando { *g = t; },
            EventoAbas::Salvar(sem_grupo) => {
                if let Some((i, g)) = self.grupo_editando.take() {
                    // `Vendas / 2026 /` → `Vendas/2026`; vazio (ou "Sem grupo") tira do grupo.
                    let g = g.split('/').map(str::trim).filter(|p| !p.is_empty()).collect::<Vec<_>>().join("/");
                    let novo = (!sem_grupo && !g.is_empty()).then_some(g);
                    if let Some(a) = self.workbook.aba_mut(i) {
                        if a.sheet.grupo != novo { a.sheet.grupo = novo; self.alterado = true; }
                    }
                }
            }
            EventoAbas::Cancelar => self.grupo_editando = None,
            EventoAbas::Atualizar => self.ler_pastas_abertas(),
        }
        Task::none()
    }

    /// As pastas abertas no FeatherSheet desta máquina, com a memória de cada janela.
    pub(super) fn ler_pastas_abertas(&mut self) {
        self.pastas_abertas = super::vinculos::canal::abertos().into_iter()
            .map(|(c, pid)| (c, pid, super::vinculos::canal::memoria_do_processo(pid))).collect();
    }

    /// Clique no trilho: abre o painel nesse destino; no que já está aberto, recolhe o painel.
    pub(super) fn escolher_lateral(&mut self, alvo: AbaLateral) {
        if self.lateral_aberta && self.aba_lateral == alvo {
            self.lateral_aberta = false;
            return;
        }
        if alvo == AbaLateral::Abas { self.ler_pastas_abertas(); }
        self.aba_lateral = alvo;
        self.lateral_aberta = true;
    }

    /// O trilho de ícones e, aberto, o painel com a barra fx (`editor`) na aba Fórmula.
    pub(super) fn view_lateral<'a>(&'a self, editor: Element<'a, Msg>) -> Element<'a, Msg> {
        let mut icones = column![].spacing(4).align(pelicano::Align::Center);
        for (icone, dica, alvo) in trilho() {
            let ativo = self.lateral_aberta && self.aba_lateral == alvo;
            icones = icones.push(tooltip(
                button(feather_ui::icones::icone(icone, 19.0)).width(Length::Fixed(40.0)).height(Length::Fixed(40.0))
                    .padding(10).style(estilo_botao_grande(ativo)).on_press(Msg::Lateral(alvo)),
                dica.clone(),
                TooltipPosition::Right,
            ));
        }
        let trilho = container(icones).padding([8, 6]).width(Length::Fixed(TRILHO)).height(Length::FILL).style(estilo_barra_abas);
        if !self.lateral_aberta {
            return trilho.into();
        }
        let titulo = trilho_titulo(self.aba_lateral);
        let cabeca = row![
            text(titulo).size(15),
            Space::new(Length::FILL, 0.0),
            tooltip(button(feather_ui::icones::icone("layout-sidebar", 15.0)).padding([5, 7])
                .style(estilo_botao_pequeno(false)).on_press(Msg::Lateral(self.aba_lateral)),
                tr!("Recolher painel"), TooltipPosition::Bottom),
        ].align(pelicano::Align::Center);
        let conteudo: Element<'a, Msg> = match self.aba_lateral {
            AbaLateral::Formula => {
                let mut c = column![editor].spacing(10);
                if self.multilinha.is_none() {
                    c = c.push(button(row![feather_ui::icones::icone("arrows-vertical", 14.0), text(tr!("Expandir para editar")).size(12)]
                        .spacing(6).align(pelicano::Align::Center)).padding([6, 10]).style(estilo_botao_secundario).on_press(Msg::ExpandirFx));
                }
                // A fórmula por níveis: cada função aninhada numa linha, recuada.
                if self.multilinha.is_none() && self.edicao.starts_with('=') && self.edicao.contains('(') {
                    c = c.push(dlg::secao(tr!("Estrutura")));
                    c = c.push(container(scrollable(text(formula_indentada(&self.edicao)).size(12.5)).height(Length::FILL))
                        .padding([8, 10]).width(Length::FILL).height(Length::FILL).style(estilo_container_topo));
                } else {
                    c = c.push(Space::new(0.0, Length::FILL));
                }
                c.push(text(tr!("Alt+Enter quebra a linha dentro da fórmula; Enter confirma.")).size(11).color(COR_TEXTO_MUTED()))
                    .height(Length::FILL).into()
            }
            AbaLateral::Abas => self.painel_abas(),
            AbaLateral::Menu(i) => {
                let mut lista = column![].spacing(1);
                if let Some(menu) = menu_nativo::catalogo().menus.get(i) {
                    self.linhas_do_menu(&mut lista, &menu.itens, &mut vec![i], 0);
                }
                scrollable(lista).height(Length::FILL).into()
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

fn megabytes(b: u64) -> String { format!("{:.0} MB", b as f64 / 1_048_576.0) }

/// Linha fina entre seções do menu.
fn separador<'a>() -> Element<'a, Msg> {
    container(container(Space::new(Length::FILL, 1.0)).style(|_| pelicano::Style {
        background: Some(pelicano::Background::Color(COR_BORDA())), ..Default::default() })).padding([5, 8]).into()
}

impl App {
    /// Árvore das abas: grupos (com subgrupos pela `/`) na ordem da primeira aba de cada um.
    fn painel_abas(&self) -> Element<'_, Msg> {
        let ev = Msg::AbasPainel;
        let itens: Vec<(Vec<String>, usize)> = self.workbook.abas_visiveis().filter_map(|i| {
            let a = self.workbook.aba(i)?;
            let caminho = if self.abas_por_letra {
                vec![a.sheet.name.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default()]
            } else {
                a.sheet.grupo.as_deref().map(|g| g.split('/').map(str::to_owned).collect()).unwrap_or_default()
            };
            Some((caminho, i))
        }).collect();
        let mut lista = column![].spacing(2);
        self.ramo_de_abas(&mut lista, &itens, String::new(), 0);
        let botao = |icone: &'static str, rotulo: &'static str, msg: Msg| button(row![feather_ui::icones::icone(icone, 14.0), text(rotulo).size(12)]
            .spacing(6).align(pelicano::Align::Center)).padding([6, 9]).style(estilo_botao_secundario).on_press(msg);
        let mut c = column![
            scrollable(lista).height(Length::FILL),
            row![
                botao("plus", tr!("Nova aba"), Msg::AdicionarAba),
                botao("folder-open", tr!("Novo grupo"), ev(EventoAbas::Editar(self.folha))),
            ].spacing(6),
            pelicano::checkbox(tr!("Agrupar por letra"), self.abas_por_letra).on_toggle(move |v| ev(EventoAbas::PorLetra(v))).size(12.5),
        ].spacing(8).height(Length::FILL);
        // A caixa do grupo da aba (botão direito numa aba ou "Novo grupo"), com as informações dela.
        if let Some((i, texto)) = &self.grupo_editando {
            if let Some(a) = self.workbook.aba(*i) {
                let usado = a.sheet.used_rect();
                let info = if a.sheet.is_empty() { tr!("Aba vazia").to_string() } else {
                    trf!("Usado: {}:{} ({} linhas)", feathersheet_core::celulas::refs::cell_name(usado.r0, usado.c0),
                        feathersheet_core::celulas::refs::cell_name(usado.r1, usado.c1), usado.r1 - usado.r0 + 1)
                };
                c = c.push(container(column![
                    text(trf!("Grupo da aba {}", a.sheet.name)).size(12.5),
                    text_input(tr!("Vendas/2026 (a barra cria subgrupo)"), texto).on_input(move |t| ev(EventoAbas::Texto(t)))
                        .on_submit(ev(EventoAbas::Salvar(false))).size(12.5).padding([5, 8]),
                    row![
                        button(text(tr!("OK")).size(12)).padding([5, 10]).style(estilo_botao_primario).on_press(ev(EventoAbas::Salvar(false))),
                        button(text(tr!("Sem grupo")).size(12)).padding([5, 10]).style(estilo_botao_secundario).on_press(ev(EventoAbas::Salvar(true))),
                        button(text(tr!("Cancelar")).size(12)).padding([5, 10]).style(estilo_botao_secundario).on_press(ev(EventoAbas::Cancelar)),
                    ].spacing(6),
                    text(info).size(11).color(COR_TEXTO_MUTED()),
                ].spacing(6)).padding(8).style(estilo_container_topo));
            }
        }
        // As pastas abertas nesta máquina (uma por janela), com a memória de cada uma.
        let mut pastas = column![row![dlg::secao(tr!("Pastas abertas")), Space::new(Length::FILL, 0.0),
            button(feather_ui::icones::icone("refresh", 13.0)).padding([3, 5]).style(estilo_botao_pequeno(false)).on_press(ev(EventoAbas::Atualizar))]
            .align(pelicano::Align::Center)].spacing(2);
        if self.pastas_abertas.is_empty() {
            pastas = pastas.push(text(tr!("Nenhuma pasta salva aberta")).size(11.5).color(COR_TEXTO_MUTED()));
        }
        for (caminho, pid, memoria) in &self.pastas_abertas {
            let nome = std::path::Path::new(caminho).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| caminho.clone());
            let esta = *pid == std::process::id();
            pastas = pastas.push(row![
                feather_ui::icones::icone("table", 13.0),
                text(nome).size(12),
                Space::new(Length::FILL, 0.0),
                text(memoria.map(megabytes).unwrap_or_default()).size(11).color(COR_TEXTO_MUTED()),
                // Só a desta janela fecha daqui (com a pergunta de salvar); a de outra janela fecha lá.
                if esta { Element::from(tooltip(button(feather_ui::icones::icone("x", 12.0)).padding([3, 5]).style(estilo_botao_pequeno(false))
                    .on_press_maybe(self.janelas.principal.map(Msg::Fechar)), tr!("Fechar esta pasta"), TooltipPosition::Left)) }
                else { Space::new(Length::Fixed(22.0), 0.0).into() },
            ].spacing(6).align(pelicano::Align::Center));
        }
        c.push(pastas).into()
    }

    fn ramo_de_abas<'a>(&'a self, lista: &mut pelicano::widget::Column<'a, Msg>, itens: &[(Vec<String>, usize)], prefixo: String, nivel: u16) {
        let recuo = f32::from(nivel) * 14.0;
        let mut vistos: Vec<String> = Vec::new();
        for (caminho, i) in itens {
            match caminho.first() {
                None => {
                    let Some(a) = self.workbook.aba(*i) else { continue };
                    *lista = std::mem::replace(lista, column![]).push(pelicano::mouse_area(button(row![
                        Space::new(recuo, 0.0), feather_ui::icones::icone("table", 14.0), text(a.sheet.name.clone()).size(13)]
                        .spacing(8).align(pelicano::Align::Center))
                        .width(Length::FILL).padding([7, 8]).style(estilo_botao_pequeno(*i == self.folha))
                        .on_press(Msg::Aba(*i)))
                        .on_right_press(Msg::AbasPainel(EventoAbas::Editar(*i))));
                }
                Some(g) if !vistos.contains(g) => {
                    vistos.push(g.clone());
                    let chave = format!("{prefixo}/{g}");
                    let dentro: Vec<(Vec<String>, usize)> = itens.iter().filter(|(c, _)| c.first() == Some(g))
                        .map(|(c, i)| (c[1..].to_vec(), *i)).collect();
                    let aberto = !self.abas_recolhidas.contains(&chave);
                    *lista = std::mem::replace(lista, column![]).push(button(row![
                        Space::new(recuo, 0.0),
                        feather_ui::icones::icone(if aberto { "chevron-up" } else { "chevron-right" }, 13.0),
                        feather_ui::icones::icone("folder-open", 14.0),
                        text(format!("{g} ({})", dentro.len())).size(13),
                    ].spacing(7).align(pelicano::Align::Center))
                        .width(Length::FILL).padding([7, 8]).style(estilo_botao_pequeno(false))
                        .on_press(Msg::AbasPainel(EventoAbas::Recolher(chave.clone()))));
                    if aberto { self.ramo_de_abas(lista, &dentro, chave, nivel + 1); }
                }
                Some(_) => {}
            }
        }
    }

    /// Os itens de um menu em lista; submenu abre no lugar (recuado) com a seta. Item sem ação
    /// que o app saiba fazer fica de fora, como na pesquisa de comandos (nada de item morto).
    fn linhas_do_menu<'a>(&'a self, lista: &mut pelicano::widget::Column<'a, Msg>, itens: &'a [menu_nativo::Item], caminho: &mut Vec<usize>, nivel: u16) {
        let recuo = 6.0 + f32::from(nivel) * 16.0;
        for (j, item) in itens.iter().enumerate() {
            if item.separador || item.rotulo.trim().is_empty() {
                if nivel == 0 { *lista = std::mem::replace(lista, column![]).push(separador()); }
                continue;
            }
            let icone: Element<'a, Msg> = if item.icone.is_empty() { Space::new(16.0, 16.0).into() }
                else { feather_ui::icones::icone(menu_nativo::icone_tabler(&item.icone), 16.0).into() };
            caminho.push(j);
            if !item.filhos.is_empty() {
                let aberto = self.lateral_expandidos.contains(caminho);
                *lista = std::mem::replace(lista, column![]).push(button(row![
                    Space::new(recuo, 0.0), icone, text(crate::idioma::tr(&item.rotulo)).size(13),
                    Space::new(Length::FILL, 0.0),
                    feather_ui::icones::icone(if aberto { "chevron-up" } else { "chevron-right" }, 14.0),
                ].spacing(10).align(pelicano::Align::Center))
                    .width(Length::FILL).padding([7, 8]).style(estilo_botao_pequeno(false))
                    .on_press(Msg::LateralExpandir(caminho.clone())));
                if aberto { self.linhas_do_menu(lista, &item.filhos, caminho, nivel + 1); }
            } else if let Some(msg) = item.acao.as_ref().and_then(|a| self.evento_menu(a)) {
                *lista = std::mem::replace(lista, column![]).push(button(row![
                    Space::new(recuo, 0.0), icone, text(crate::idioma::tr(&item.rotulo)).size(13),
                    Space::new(Length::FILL, 0.0),
                    text(item.atalho.clone()).size(11).color(COR_TEXTO_MUTED()),
                ].spacing(10).align(pelicano::Align::Center))
                    .width(Length::FILL).padding([7, 8]).style(estilo_botao_pequeno(false))
                    .on_press(msg));
            }
            caminho.pop();
        }
    }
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

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn se_aninhado_fica_um_argumento_por_linha() {
        assert_eq!(formula_indentada("=SE(B2>2;\"a;b\";SE(B2>1;1;2))"),
            "=SE(\n    B2>2;\n    \"a;b\";\n    SE(\n        B2>1;\n        1;\n        2\n    )\n)");
    }

    #[test]
    fn interface_lateral_troca_a_faixa_pela_barra_e_volta() {
        let mut app = App::default();
        let _ = app.update(Msg::BarraLateral(true));
        assert!(app.config.barra_lateral);
        let _ = app.update(Msg::Lateral(AbaLateral::Menu(4)));
        assert_eq!((app.aba_lateral, app.lateral_aberta), (AbaLateral::Menu(4), true));
        let _ = app.update(Msg::LateralExpandir(vec![4, 2]));
        assert!(app.lateral_expandidos.contains(&vec![4, 2]));
        let _ = app.update(Msg::Lateral(AbaLateral::Menu(4)));
        assert!(!app.lateral_aberta, "o mesmo ícone recolhe o painel");
        for (icone, _, _) in trilho() { assert!(feather_ui::icones::existe(icone), "{icone}"); }
        // A borda arrastada muda a largura (com piso) e só durante o arrasto.
        let _ = app.update(Msg::LateralBorda(Borda::Mover(500.0)));
        assert_eq!(app.config.largura_lateral, 300.0, "sem arrasto, nada muda");
        let _ = app.update(Msg::LateralBorda(Borda::Inicio));
        let _ = app.update(Msg::LateralBorda(Borda::Mover(452.0)));
        assert_eq!(app.config.largura_lateral, 400.0);
        let _ = app.update(Msg::LateralBorda(Borda::Mover(10.0)));
        assert_eq!(app.config.largura_lateral, LARGURA_MINIMA);
        let _ = app.update(Msg::LateralBorda(Borda::Fim));
        assert!(!app.lateral_arrastando);
        let id = crate::compat::window::novo_id();
        app.janelas.principal = Some(id);
        let _ = app.view(id);
        let _ = app.update(Msg::ExpandirFx);
        assert!(app.multilinha.is_some() && app.editor_formula.ativo, "o fx abre em várias linhas");
        assert!(app.texto_celula_abas().starts_with("Planilha1"), "o nome da aba ativa no rodapé");
        let _ = app.view(id);
        // #179: grupo pela caixa (a barra cria subgrupo), árvore e "por letra".
        app.workbook.criar_aba("Fevereiro");
        let _ = app.update(Msg::AbasPainel(EventoAbas::Editar(1)));
        let _ = app.update(Msg::AbasPainel(EventoAbas::Texto(" Vendas / 2026 /".into())));
        let _ = app.update(Msg::AbasPainel(EventoAbas::Salvar(false)));
        assert_eq!(app.workbook.aba(1).unwrap().sheet.grupo.as_deref(), Some("Vendas/2026"));
        let _ = app.update(Msg::Lateral(AbaLateral::Abas));
        let _ = app.update(Msg::AbasPainel(EventoAbas::Recolher("/Vendas".into())));
        let _ = app.update(Msg::AbasPainel(EventoAbas::PorLetra(true)));
        let _ = app.view(id);
        let _ = app.update(Msg::AbasPainel(EventoAbas::Editar(1)));
        let _ = app.update(Msg::AbasPainel(EventoAbas::Salvar(true)));
        assert_eq!(app.workbook.aba(1).unwrap().sheet.grupo, None, "Sem grupo");
        let _ = app.update(Msg::LateralDireita(true));
        let _ = app.view(id);
        let _ = app.update(Msg::BarraLateral(false));
        assert!(!app.config.barra_lateral);
    }
}
