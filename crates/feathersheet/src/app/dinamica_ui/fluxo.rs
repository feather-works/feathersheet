//! Fluxo de criação igual ao do TypeScript: primeiro só origem e destino;
//! depois o painel lateral "Campos da Tabela Dinâmica", que atualiza a grade
//! a cada mudança. Opções avançadas ficam recolhidas.
use super::*;
use feather_ui::icones::icone;
use pelicano::column;
use crate::app::menu_contexto::{self, ItemMenu};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Fase { Origem, Campos }

const LARGURA_PAINEL: f32 = 370.0;

fn item<'a>(nome: &'static str, rotulo: String, tam: f32) -> Element<'a, Msg> {
    row![icone(nome, 14.0), text(rotulo).size(tam)].spacing(6).align(pelicano::Align::Center).into()
}

impl App {
    /// Mudanças que devem refletir de imediato na grade (fase Campos).
    pub(super) fn evento_atualiza_ao_vivo(evento: &Evento) -> bool {
        matches!(evento,
            Evento::Preset(_) | Evento::Mover(..) | Evento::DuplicarValor(_) | Evento::RemoverValor(_)
            | Evento::OperacaoValor(_) | Evento::OrigemAplicar | Evento::Linha(_) | Evento::Coluna(_)
            | Evento::Valor(_) | Evento::Operacao(_) | Evento::Agrupar | Evento::Layout
            | Evento::RepetirRotulos | Evento::Subtotais | Evento::Tema | Evento::FiltroValor(_)
            | Evento::FiltroModo | Evento::LimparFiltro | Evento::AdicionarCalculado
            | Evento::RemoverCalculado(_) | Evento::Recolher(_) | Evento::RecolherTodos(_) | Evento::RecolherNivel(_)
            | Evento::Campo(_) | Evento::Remover(..) | Evento::RemoverFiltro(_)
            | Evento::ArrastoSoltar | Evento::MoverPara(..) | Evento::Reordenar(..)
            | Evento::FiltroTudo | Evento::FiltroCancelar | Evento::LayoutEscolher(_)
            | Evento::AgruparEscolher(_) | Evento::TemaEscolher(_)
            | Evento::OperacaoEscolher(..) | Evento::MostrarComo(..) | Evento::Ordenar(..)
            | Evento::AgruparCampo(..) | Evento::FaixaTexto(..) | Evento::TotaisGerais { .. }
            | Evento::AtualizarSozinha(_) | Evento::AgruparItens(_) | Evento::RenomearGrupo(..)
            | Evento::AdicionarItem | Evento::RemoverItem(_))
    }

    /// Recalcula a dinâmica aberta no painel sem fechá-lo.
    pub(super) fn atualizar_ao_vivo(&mut self) {
        let Some(e) = self.dinamica.clone() else { return };
        if e.fase != Fase::Campos || e.editando.is_none() { return; }
        let id = e.editando.clone().unwrap_or_default();
        let destino = (0..self.workbook.len()).find(|&i| self.workbook.aba(i)
            .and_then(|a| a.sheet.dn.as_deref())
            .and_then(|txt| serde_json::from_str::<Vec<serde_json::Value>>(txt).ok())
            .is_some_and(|d| d.iter().any(|p| p["id"] == id.as_str())));
        let Some(destino) = destino else { return };
        match self.aplicar_estado_na_dinamica(destino, &e) {
            Ok(()) => {
                // Lista de grupos recolhíveis acompanha o novo resultado. Pelo
                // id, não pela célula ativa: a seleção pode estar fora da tabela.
                let meta = self.workbook.aba(destino).and_then(|a| a.sheet.dn.as_deref())
                    .and_then(|txt| serde_json::from_str::<Vec<serde_json::Value>>(txt).ok())
                    .and_then(|d| d.into_iter().find(|p| p["id"] == id.as_str()));
                if let Some(meta) = meta {
                    if let Ok(novo) = edicao::ler_estado(self, destino, &meta) {
                        if let Some(atual) = self.dinamica.as_mut() { atual.grupos = novo.grupos; }
                    }
                }
            }
            Err(erro) => self.status = erro,
        }
    }

    /// Primeiro passo: confirmar origem e destino.
    pub(super) fn view_dinamica_origem<'a>(&'a self, e: &'a Estado) -> Element<'a, Msg> {
        let aba = self.workbook.aba(e.folha_origem).map(|a| a.sheet.name.as_str()).unwrap_or("");
        let destino = |rotulo: &'static str, ativo: bool, nova: bool| -> Element<'a, Msg> {
            button(item(if ativo { "checkbox" } else { "square" }, rotulo.into(), 12.0))
                .style(estilo_botao_pequeno(ativo))
                .on_press(Msg::Dinamica(Evento::DestinoNova(nova))).into()
        };
        let invalido = !e.origem_texto.trim().is_empty() && !origem::texto_valido(&self.workbook, &e.origem_texto, e.folha_origem);
        let erro: Element<'a, Msg> = if invalido {
            text(tr!("Origem inválida. Use, por exemplo, A1:D100, Dados!A1:D100 ou o nome de uma tabela.")).size(11).color(COR_TEXTO_MUTED()).into()
        } else { Space::new(0.0, 0).into() };
        let painel = column![
            row![
                icone("pivot-table", 22.0),
                text(tr!("Criar Tabela Dinâmica")).size(18),
                Space::new(Length::FILL, 0.0),
                button(icone("x", 16.0)).on_press(Msg::Dinamica(Evento::Fechar))
                    .style(estilo_botao_secundario),
            ].align(pelicano::Align::Center).spacing(9),
            text(tr!("Selecione a fonte dos dados. Em seguida escolha os campos no painel lateral."))
                .size(12).color(COR_TEXTO_MUTED()),
            text(trf!("Intervalo de Dados (Tabela Origem) — {aba}")).size(12),
            text_input("A1:D100", &e.origem_texto)
                .on_input(|v| Msg::Dinamica(Evento::OrigemTexto(v)))
                .on_submit(Msg::Dinamica(Evento::Criar))
                .padding(7),
            erro,
            self.view_sugestoes(e),
            text(tr!("Destino")).size(12),
            row![
                destino(tr!("Nova Aba"), e.nova_aba, true),
                destino(tr!("Aba Atual (ao lado da seleção)"), !e.nova_aba, false),
            ].spacing(8),
            row![
                text(tr!("A origem permanece intacta.")).size(11).color(COR_TEXTO_MUTED()),
                Space::new(Length::FILL, 0.0),
                button(tr!("Cancelar")).on_press(Msg::Dinamica(Evento::Fechar)).style(estilo_botao_secundario),
                button("OK").on_press(Msg::Dinamica(Evento::Criar)).style(estilo_botao_primario),
            ].spacing(8).align(pelicano::Align::Center),
        ].spacing(11);
        container(painel).padding(20).width(Length::Fixed(480.0)).style(estilo_painel_faixa).into()
    }

    /// Inserir ▸ Dinâmicas recomendadas: um botão por resumo sugerido; o clique cria a dinâmica.
    fn view_sugestoes<'a>(&'a self, e: &'a Estado) -> Element<'a, Msg> {
        let Some(lista) = &e.sugestoes else { return Space::new(0.0, 0.0).into() };
        let nome = |i: usize| e.nomes.get(i).cloned().unwrap_or_else(|| trf!("Coluna {}", i + 1));
        let mut col = column![text(tr!("Dinâmicas recomendadas")).size(12)].spacing(5);
        if lista.is_empty() {
            col = col.push(text(tr!("Sem sugestão para estes dados: é preciso uma coluna de texto que se repete (como Região) e, de preferência, uma de números.")).size(11).color(COR_TEXTO_MUTED()));
        }
        for (i, s) in lista.iter().enumerate() {
            let linhas = s.linhas.iter().map(|&c| nome(c)).collect::<Vec<_>>().join(", ");
            let rotulo = match (s.contagem, s.colunas.first()) {
                (true, _) => trf!("Contagem por {linhas}"),
                (false, Some(&c)) => trf!("Soma de {} por {linhas} e {}", nome(s.valor), nome(c)),
                (false, None) => trf!("Soma de {} por {linhas}", nome(s.valor)),
            };
            col = col.push(button(item("pivot-table", rotulo, 12.0)).width(Length::FILL)
                .style(estilo_botao_pequeno(false)).on_press(Msg::Dinamica(Evento::Sugestao(i))));
        }
        col.into()
    }

    /// Painel "Campos da Tabela Dinâmica".
    pub(super) fn view_dinamica_campos<'a>(&'a self, e: &'a Estado) -> Element<'a, Msg> {
        let c0 = e.origem.c0 as usize;
        let real = e.nomes.len().saturating_sub(e.calculados.len());
        let rotulo = |c: usize| e.nomes.get(c.saturating_sub(c0))
            .cloned().unwrap_or_else(|| trf!("Coluna {}", c + 1));
        let arrastando = e.ui.arrasto.as_ref().is_some_and(|a| a.movido);

        // ---- Lista de campos, com busca
        let busca = feather_ui::ajuda::normalizar(&e.ui.busca_campo);
        let mut campos = column(Vec::<pelicano::Element<_>>::new()).spacing(1);
        let mut algum = false;
        for (i, nome) in e.nomes.iter().enumerate() {
            if !busca.is_empty() && !feather_ui::ajuda::normalizar(nome).contains(&busca) { continue; }
            algum = true;
            let col = c0 + i;
            let marcado = e.linhas.contains(&col) || e.colunas.contains(&col)
                || e.valores.iter().any(|v| v.coluna == col)
                || e.filtros.iter().any(|f| f.coluna == col);
            let filtrado = e.filtros.iter().any(|f| f.coluna == col
                && !(f.excluir && f.valores.is_empty()));
            let caixa = button(icone(if marcado { "checkbox" } else { "square" }, 15.0))
                .padding([3, 4]).style(estilo_botao_pequeno(false))
                .on_press(Msg::Dinamica(Evento::Campo(i)));
            // O nome é a alça de arrastar; clique sem arrastar marca/desmarca.
            let nome = pelicano::mouse_area(
                container(text(nome.clone()).size(12)).padding([5, 4]).width(Length::FILL))
                .on_press(Msg::Dinamica(Evento::ArrastoInicio(col, None)))
                .cursor_icon(pelicano::CursorIcon::Grab);
            let mut linha = row![caixa, nome].spacing(2).align(pelicano::Align::Center);
            if i < real {
                linha = linha.push(button(icone("filter", 13.0)).padding([3, 5])
                    .style(estilo_botao_pequeno(filtrado))
                    .on_press(Msg::Dinamica(Evento::FiltroCampo(i))));
            }
            campos = campos.push(linha);
        }
        if !algum {
            campos = campos.push(text(tr!("Nenhum campo com esse nome")).size(11).color(COR_TEXTO_MUTED()));
        }
        let lista = pelicano::mouse_area(
            // Margem à direita: o ícone de filtro ficava atrás da barra de rolagem.
            container(scrollable(container(campos).padding(pelicano::Padding { right: 12.0, ..Default::default() }))
                .height(Length::Fixed(196.0)))
                .padding(4).width(Length::FILL)
                .style(|_| pelicano::Style {
                    background: Some(pelicano::Background::Color(COR_PAINEL())),
                    border: pelicano::Border { color: COR_BORDA_SUAVE(), width: 1.0, radius: [8.0; 4] },
                    ..Default::default()
                }))
            .on_enter(Msg::Dinamica(Evento::ArrastoSobre(Some(AreaDinamica::Lista))))
            .on_exit(Msg::Dinamica(Evento::ArrastoSair(AreaDinamica::Lista)));

        // ---- As quatro áreas
        let area = |titulo: String, area: AreaDinamica, itens: Vec<(usize, String)>| -> Element<'a, Msg> {
            let destacada = arrastando && e.ui.sob == Some(area);
            let mut col = column![text(titulo).size(10.5).color(COR_TEXTO_MUTED())].spacing(3);
            if itens.is_empty() {
                col = col.push(text(if arrastando { tr!("Solte aqui") } else { tr!("Arraste campos aqui") })
                    .size(11).color(COR_TEXTO_MUTED()));
            }
            let total = itens.len();
            // Onde o campo arrastado vai entrar: uma linha azul.
            let marca = || -> Element<'a, Msg> {
                container(Space::new(Length::FILL, Length::Fixed(2.0))).style(|_| pelicano::Style {
                    background: Some(pelicano::Background::Color(COR_AZUL_ACENTO())),
                    ..Default::default()
                }).into()
            };
            let sob_item = if arrastando { e.ui.sob_item.filter(|(a, _)| *a == area) } else { None };
            for (i, (coluna, texto)) in itens.into_iter().enumerate() {
                if sob_item == Some((area, i)) { col = col.push(marca()); }
                let menu_aberto = e.ui.menu_item == Some((area, i));
                let chip = row![
                    // Uma linha só: "Soma de Acumulado" quebrava em duas.
                    pelicano::mouse_area(container(text(texto).size(11.5)
                        .no_wrap())
                        .padding([4, 6]).width(Length::FILL).clip(true))
                        .on_press(Msg::Dinamica(Evento::ArrastoInicio(coluna, Some((area, i)))))
                        // Como no Excel: o botão direito no campo abre o menu dele.
                        .on_right_press_at(move |p| Msg::Dinamica(Evento::MenuItemEm(area, i, p)))
                        .cursor_icon(pelicano::CursorIcon::Grab),
                    // O menu abre onde a setinha está: guarda o ponto do mouse
                    // só enquanto ele passa sobre ela.
                    pelicano::mouse_area(button(icone("chevron-down", 12.0)).padding([3, 4])
                        .style(estilo_botao_pequeno(menu_aberto))
                        .on_press(Msg::Dinamica(Evento::MenuItem(Some((area, i))))))
                        .on_move(|p| Msg::Dinamica(Evento::PonteiroMenu(p))),
                ].spacing(0).align(pelicano::Align::Center);
                let caixa_chip = container(chip).style(|_| pelicano::Style {
                    background: Some(pelicano::Background::Color(COR_PAINEL())),
                    border: pelicano::Border { color: COR_BORDA_SUAVE(), width: 1.0, radius: [6.0; 4] },
                    ..Default::default()
                });
                // Só durante o arrasto: passar o mouse à toa não gera mensagem.
                let campo: Element<'a, Msg> = if arrastando {
                    pelicano::mouse_area(caixa_chip)
                        .on_enter(Msg::Dinamica(Evento::ArrastoSobreItem(Some((area, i)))))
                        .on_exit(Msg::Dinamica(Evento::ArrastoSobreItem(None)))
                        .into()
                } else { caixa_chip.into() };
                col = col.push(campo);
            }
            if arrastando && total > 0 && e.ui.sob == Some(area) && sob_item.is_none() { col = col.push(marca()); }
            let caixa = container(scrollable(col).height(Length::Fixed(112.0)))
                .padding(6).width(Length::FILL)
                .style(move |_| pelicano::Style {
                    background: Some(pelicano::Background::Color(
                        if destacada { COR_AZUL_FUNDO() } else { COR_PAINEL_FAIXA() })),
                    border: pelicano::Border {
                        color: if destacada { COR_AZUL_ACENTO() } else { COR_BORDA_SUAVE() },
                        width: if destacada { 1.5 } else { 1.0 }, radius: [8.0; 4],
                    },
                    ..Default::default()
                });
            pelicano::mouse_area(caixa)
                .on_enter(Msg::Dinamica(Evento::ArrastoSobre(Some(area))))
                .on_exit(Msg::Dinamica(Evento::ArrastoSair(area)))
                .into()
        };
        let filtros = e.filtros.iter().map(|f| (f.coluna, rotulo(f.coluna))).collect();
        let colunas = e.colunas.iter().map(|&c| (c, rotulo(c))).collect();
        let linhas = e.linhas.iter().map(|&c| (c, rotulo(c))).collect();
        let valores = e.valores.iter()
            .map(|v| (v.coluna, trf!("{} de {}", nome_operacao(v.op), rotulo(v.coluna)))).collect();
        let grade = column![
            row![area(tr!("Filtros").to_uppercase(), AreaDinamica::Filtros, filtros),
                area(tr!("Colunas").to_uppercase(), AreaDinamica::Colunas, colunas)].spacing(8),
            row![area(tr!("Linhas").to_uppercase(), AreaDinamica::Linhas, linhas),
                area(tr!("Valores").to_uppercase(), AreaDinamica::Valores, valores)].spacing(8),
        ].spacing(8);

        let opcoes: Element<'a, Msg> = if e.avancado { self.controles_avancados(e) }
            else { Space::new(0.0, 0).into() };
        let corpo = column![
            row![
                icone("search", 15.0),
                text_input(tr!("Buscar campo"), &e.ui.busca_campo)
                    .on_input(|v| Msg::Dinamica(Evento::BuscaCampo(v)))
                    .padding(5).size(12),
            ].spacing(6).align(pelicano::Align::Center),
            lista,
            text(tr!("Arraste os campos entre as áreas")).size(11).color(COR_TEXTO_MUTED()),
            grade,
            match e.ui.config_campo {
                Some((area, i)) => self.view_config_campo(e, area, i),
                None => Space::new(0.0, 0).into(),
            },
            pelicano::horizontal_rule(1.0),
            button(item(if e.avancado { "chevron-down" } else { "chevron-right" }, tr!("Origem e campos calculados").into(), 12.5))
                .style(estilo_botao_pequeno(false)).padding([4, 2])
                .on_press(Msg::Dinamica(Evento::AlternarAvancado)),
            opcoes,
        ].spacing(10);
        let painel = column![
            row![
                icone("pivot-table", 20.0),
                text(tr!("Campos da Tabela Dinâmica")).size(15),
                Space::new(Length::FILL, 0.0),
                button(icone("x", 16.0)).on_press(Msg::Dinamica(Evento::Fechar)).style(estilo_botao_secundario),
            ].align(pelicano::Align::Center).spacing(8),
            scrollable(container(corpo).padding(pelicano::Padding { right: 10.0, ..Default::default() }))
                .height(Length::FILL),
            // Como o pé do painel do Excel: adiar e aplicar de uma vez.
            row![
                button(item(if e.ui.adiar { "checkbox" } else { "square" }, tr!("Adiar atualização").into(), 12.0))
                    .style(estilo_botao_pequeno(e.ui.adiar)).on_press(Msg::Dinamica(Evento::Adiar)),
                Space::new(Length::FILL, 0.0),
                button(text(tr!("Atualizar")).size(12)).style(estilo_botao_primario)
                    .on_press_maybe(e.ui.pendente.then_some(Msg::Dinamica(Evento::AtualizarPainel))),
            ].align(pelicano::Align::Center).spacing(8),
        ].spacing(10);
        let topo = self.topo_abaixo_abas() + if self.config.faixa_recolhida { 0.0 }
            else { super::super::faixa_nativa::ALTURA_FAIXA_NATIVA };
        let altura = (self.tamanho_principal.height - topo - 40.0).max(260.0);
        // O botão direito no painel fica no painel: sem isto atravessava
        // e abria o menu da célula da grade embaixo.
        pelicano::mouse_area(container(painel).padding(12).width(Length::Fixed(LARGURA_PAINEL))
            .height(Length::Fixed(altura)).style(estilo_painel_faixa))
            .on_right_press(Msg::Dinamica(Evento::MenuItem(None)))
            .into()
    }

    /// O menu ▾ de um campo numa área, no componente dos menus de contexto:
    /// "Mover para ›" (cima, baixo, outras áreas), configurar, remover.
    pub(super) fn menu_do_item(e: &Estado, area: AreaDinamica, i: usize) -> Vec<ItemMenu> {
        let ev = |evento: Evento| Msg::Dinamica(evento);
        let total = match area {
            AreaDinamica::Linhas => e.linhas.len(),
            AreaDinamica::Colunas => e.colunas.len(),
            AreaDinamica::Valores => e.valores.len(),
            AreaDinamica::Filtros => e.filtros.len(),
            AreaDinamica::Lista => 0,
        };
        let mut mover = vec![
            ItemMenu::talvez(tr!("Para cima"), "arrow-up",
                (i > 0).then(|| ev(Evento::Reordenar(area, i, -1))), tr!("Já é o primeiro da área")),
            ItemMenu::talvez(tr!("Para baixo"), "arrow-down",
                (i + 1 < total).then(|| ev(Evento::Reordenar(area, i, 1))), tr!("Já é o último da área")),
            ItemMenu::Separador,
        ];
        let calculado = e.coluna_em(area, i).is_some_and(|c|
            c >= e.origem.c0 as usize + e.nomes.len().saturating_sub(e.calculados.len()));
        // Campo calculado só soma: as outras áreas não aparecem para ele.
        for (destino, nome, ic) in [(AreaDinamica::Filtros, tr!("Filtros"), "filter"),
            (AreaDinamica::Colunas, tr!("Colunas"), "columns"), (AreaDinamica::Linhas, tr!("Linhas"), "table"),
            (AreaDinamica::Valores, tr!("Valores"), "sum")] {
            if destino == area || (calculado && destino != AreaDinamica::Valores) { continue; }
            mover.push(ItemMenu::acao(nome, ic, ev(Evento::MoverPara(area, i, destino))));
        }
        let mut itens = vec![ItemMenu::sub(tr!("Mover para"), "arrow-right", mover)];
        match area {
            AreaDinamica::Valores => {
                let atual = e.valores.get(i).map(|v| v.op);
                // As contas direto no submenu, marcada a de agora.
                let contas = config_campo::OPERACOES.iter().map(|&op| ItemMenu::acao(nome_operacao(op),
                    if Some(op) == atual { "check" } else { "circle" }, ev(Evento::OperacaoEscolher(i, op)))).collect();
                itens.push(ItemMenu::sub(tr!("Resumir por"), "sum", contas));
                itens.push(ItemMenu::acao(tr!("Mostrar valores como…"), "percentage",
                    ev(Evento::ConfigurarCampo(Some((area, i))))));
                itens.push(ItemMenu::acao(tr!("Duplicar com outra conta"), "plus", ev(Evento::DuplicarValor(i))));
            }
            AreaDinamica::Linhas | AreaDinamica::Colunas => {
                itens.push(ItemMenu::acao(tr!("Classificar e agrupar…"), "sort-ascending",
                    ev(Evento::ConfigurarCampo(Some((area, i))))));
            }
            AreaDinamica::Filtros => if let Some(col) = e.coluna_em(area, i) {
                itens.push(ItemMenu::acao(tr!("Escolher itens…"), "filter",
                    ev(Evento::FiltroCampo(col - e.origem.c0 as usize))));
            },
            _ => {}
        }
        let remover = match area {
            AreaDinamica::Filtros => e.coluna_em(area, i).map(Evento::RemoverFiltro),
            AreaDinamica::Valores => Some(Evento::RemoverValor(i)),
            AreaDinamica::Linhas => Some(Evento::Remover(EixoDinamica::Linhas, i)),
            AreaDinamica::Colunas => Some(Evento::Remover(EixoDinamica::Colunas, i)),
            AreaDinamica::Lista => None,
        };
        itens.push(ItemMenu::Separador);
        itens.push(ItemMenu::talvez(tr!("Remover campo"), "trash", remover.map(ev), tr!("Nada a remover")));
        itens
    }

    /// Lista flutuante de itens de um campo (o filtro), ao lado do painel.
    fn view_filtro_campo<'a>(&'a self, e: &'a Estado, col: usize) -> Element<'a, Msg> {
        let nome = e.nomes.get(col.saturating_sub(e.origem.c0 as usize)).cloned().unwrap_or_default();
        let filtro = e.filtros.iter().find(|f| f.coluna == col);
        let visivel = |chave: &String| filtro.is_none_or(|f|
            if f.excluir { !f.valores.contains(chave) } else { f.valores.contains(chave) });
        let tudo = e.valores_filtro.iter().all(|(chave, _)| visivel(chave));
        let busca = feather_ui::ajuda::normalizar(&e.ui.filtro_busca);
        let mut itens = column![
            button(item(if tudo { "checkbox" } else { "square" }, tr!("(Selecionar tudo)").into(), 12.0))
                .width(Length::FILL).style(estilo_botao_pequeno(false))
                .on_press(Msg::Dinamica(Evento::FiltroTudo)),
        ].spacing(1);
        for (chave, rotulo) in &e.valores_filtro {
            if !busca.is_empty() && !feather_ui::ajuda::normalizar(rotulo).contains(&busca) { continue; }
            itens = itens.push(button(item(if visivel(chave) { "checkbox" } else { "square" }, rotulo.clone(), 12.0))
                .width(Length::FILL).style(estilo_botao_pequeno(false))
                .on_press(Msg::Dinamica(Evento::FiltroValor(chave.clone()))));
        }
        let aviso: Element<'a, Msg> = if e.filtro_cortado {
            text(tr!("Lista parcial: mostra os primeiros valores da coluna.")).size(10.5)
                .color(COR_TEXTO_MUTED()).into()
        } else { Space::new(0.0, 0).into() };
        let cartao = column![
            row![icone("filter", 16.0), text(trf!("Filtrar: {nome}")).size(13.5)]
                .spacing(7).align(pelicano::Align::Center),
            row![
                icone("search", 14.0),
                text_input(tr!("Buscar"), &e.ui.filtro_busca)
                    .on_input(|v| Msg::Dinamica(Evento::FiltroBusca(v))).padding(5).size(12),
            ].spacing(6).align(pelicano::Align::Center),
            scrollable(itens).height(Length::Fixed(260.0)),
            aviso,
            row![
                Space::new(Length::FILL, 0.0),
                button(text(tr!("Cancelar")).size(12)).style(estilo_botao_secundario)
                    .on_press(Msg::Dinamica(Evento::FiltroCancelar)),
                button(text("OK").size(12)).style(estilo_botao_primario)
                    .on_press(Msg::Dinamica(Evento::FiltroOk)),
            ].spacing(8),
        ].spacing(9);
        pelicano::mouse_area(container(cartao).padding(12).width(Length::Fixed(260.0)).style(estilo_popup_menu))
            .on_right_press(Msg::Dinamica(Evento::MenuItem(None)))
            .into()
    }
    pub(in crate::app) fn sobrepor_dinamica<'a>(&'a self, base: Element<'a, Msg>) -> Element<'a, Msg> {
        // Sem o painel de campos aberto, os cartões das segmentações.
        let Some(e) = &self.dinamica else { return self.sobrepor_segmentacoes(base); };
        if e.fase == Fase::Origem {
            let fora = pelicano::mouse_area(Space::new(Length::FILL, Length::FILL))
                .on_press(Msg::Dinamica(Evento::Fechar));
            let janela = container(self.view_dinamica_origem(e))
                .center()
                .width(Length::FILL).height(Length::FILL);
            return stack![base, fora, janela].height(Length::FILL).into();
        }
        // Painel lateral à direita: a grade continua visível e clicável.
        let topo = self.topo_abaixo_abas() + if self.config.faixa_recolhida { 0.0 }
            else { super::super::faixa_nativa::ALTURA_FAIXA_NATIVA };
        let x = (self.tamanho_principal.width - LARGURA_PAINEL - 8.0).max(0.0);
        let mut camadas = stack![
            base,
            column![
                Space::new(0.0, Length::Fixed(topo + 4.0)),
                row![Space::new(Length::Fixed(x), 0.0), self.view_dinamica_campos(e)],
            ],
        ].height(Length::FILL);
        if let Some(col) = e.campo_filtro {
            // Pelo funil da grade: logo abaixo dele, como o filtro das tabelas.
            // Pelo painel: ao lado do painel.
            let (fx, fy) = match e.ui.filtro_ancora {
                Some((ax, ay)) => {
                    let (esquerda_grade, topo_grade) = self.origem_da_grade();
                    let largura = 260.0;
                    ((esquerda_grade + ax).clamp(8.0, (self.tamanho_principal.width - largura - 8.0).max(8.0)),
                        (topo_grade + ay + 2.0).min((self.tamanho_principal.height - 420.0).max(8.0)))
                }
                None => ((x - 268.0).max(0.0), topo + 60.0),
            };
            // Clique fora da lista fecha (#161). Fica com o que foi marcado: a tabela já
            // mostrou cada marcação na hora, e desfazer ao clicar fora pareceria defeito.
            camadas = camadas.push(pelicano::mouse_area(Space::new(Length::FILL, Length::FILL))
                .on_press(Msg::Dinamica(Evento::FiltroOk)));
            camadas = camadas.push(column![
                Space::new(0.0, Length::Fixed(fy)),
                row![Space::new(Length::Fixed(fx), 0.0), self.view_filtro_campo(e, col)],
            ]);
        }
        // O campo "na mão" segue o mouse enquanto é arrastado.
        if let Some(a) = e.ui.arrasto.as_ref().filter(|a| a.movido) {
            let nome = e.nomes.get(a.coluna.saturating_sub(e.origem.c0 as usize)).cloned().unwrap_or_default();
            camadas = camadas.push(column![
                Space::new(0.0, Length::Fixed((a.pos.y + 8.0).max(0.0))),
                row![
                    Space::new(Length::Fixed((a.pos.x + 12.0).max(0.0)), 0.0),
                    container(item("grip-vertical", nome, 12.0)).padding([5, 9]).style(estilo_popup_menu),
                ],
            ]);
        }
        // O menu ▾ de um campo flutua junto da setinha, com os submenus ao lado.
        if let Some((area, i)) = e.ui.menu_item {
            let p = e.ui.ponteiro_menu;
            return menu_contexto::sobrepor(camadas.into(), &Self::menu_do_item(e, area, i), e.ui.submenu,
                |s| Msg::Dinamica(Evento::MenuSub(s)), Msg::Dinamica(Evento::MenuItem(None)),
                (p.x - menu_contexto::LARGURA + 12.0, p.y + 12.0), self.tamanho_principal);
        }
        camadas.into()
    }
}

