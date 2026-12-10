//! "Inserir linhas acima/abaixo…" e "Inserir colunas à esquerda/direita…": uma caixa pede quantas
//! (ideia do fadi123go na #164). Vem preenchida com o tamanho da seleção, como o Excel insere.
//! A mesma caixa serve ao botão direito no "+" da grade limitada (cresce N, #180) e na alça de
//! preencher ("Puxar até", pede a célula de destino, #181).
use super::*;

const ID_CAMPO: &str = "feathersheet.inserir-varias";
const MAXIMO: u32 = 10_000;

#[derive(Debug, Clone)]
pub enum Evento {
    Abrir(Estrutura, bool),
    /// Botão direito no "+" do fim da grade limitada: a grade cresce N linhas (`true`) ou colunas (#180).
    Crescer(bool),
    /// Botão direito na alça de preencher: pede a célula até onde puxar (#181).
    PuxarAte,
    Lado(bool), Valor(String), Aplicar, Fechar,
}

#[derive(Debug, Clone)]
pub(super) struct Estado { pub acao: Estrutura, pub depois: bool, pub valor: String, pub erro: bool, pub modo: Modo }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Modo { Inserir, Crescer, PuxarAte }

fn ler(texto: &str) -> Option<u32> {
    texto.trim().parse::<u32>().ok().filter(|n| (1..=MAXIMO).contains(n))
}

impl App {
    pub(super) fn evento_inserir_varias(&mut self, evento: Evento) -> Task<Msg> {
        match evento {
            Evento::Abrir(acao, depois) => {
                if !self.confirmar() { return Task::none(); }
                let a = self.area_selecionada();
                let n = if acao == Estrutura::InserirColuna { a.c1 - a.c0 + 1 } else { a.r1 - a.r0 + 1 };
                self.contexto = None;
                self.inserir_varias = Some(Estado { acao, depois, valor: n.min(MAXIMO).to_string(), erro: false, modo: Modo::Inserir });
                return Task::focus(ID_CAMPO);
            }
            Evento::Crescer(linha) => {
                let acao = if linha { Estrutura::InserirLinha } else { Estrutura::InserirColuna };
                self.inserir_varias = Some(Estado { acao, depois: true, valor: "1".into(), erro: false, modo: Modo::Crescer });
                return Task::focus(ID_CAMPO);
            }
            Evento::PuxarAte => {
                if !self.confirmar() { return Task::none(); }
                let a = self.area_selecionada();
                let valor = endereco_area(&Rect::new(a.r1, a.c1, a.r1, a.c1));
                self.inserir_varias = Some(Estado { acao: Estrutura::InserirLinha, depois: true, valor, erro: false, modo: Modo::PuxarAte });
                return Task::focus(ID_CAMPO);
            }
            Evento::Lado(d) => if let Some(e) = &mut self.inserir_varias { e.depois = d; },
            Evento::Valor(v) => if let Some(e) = &mut self.inserir_varias { e.valor = v; e.erro = false; },
            Evento::Aplicar => if let Some(e) = self.inserir_varias.clone() {
                if e.modo == Modo::PuxarAte {
                    match feathersheet_core::celulas::refs::parse_cell_ref(e.valor.trim()) {
                        Some((r, c)) => {
                            self.inserir_varias = None;
                            // No canto da tabela, puxa a tabela (como a alça dela no Excel, #195).
                            if let Some((id, area)) = self.tabela_no_canto() {
                                let nova = Rect::new(area.r0, area.c0, r.max(area.r0), c.max(area.c0));
                                match tabelas::redimensionar(&mut self.workbook, self.folha, &id, nova) {
                                    Ok(()) => {
                                        self.alterado = true;
                                        self.status = tr!("Intervalo alterado sem apagar células.").into();
                                    }
                                    Err(erro) => self.status = erro,
                                }
                                return Task::none();
                            }
                            let destino = feathersheet_core::operacoes::fill::fill_target(&self.area_selecionada(), r, c);
                            return self.update(Msg::PreencherAlca(destino));
                        }
                        None => if let Some(e) = &mut self.inserir_varias { e.erro = true; },
                    }
                    return Task::none();
                }
                match ler(&e.valor) {
                    Some(n) if e.modo == Modo::Crescer => {
                        self.inserir_varias = None;
                        self.crescer_grade(e.acao == Estrutura::InserirLinha, n);
                    }
                    Some(n) => { self.inserir_varias = None; self.inserir_menu_n(e.acao, e.depois, n); }
                    None => if let Some(e) = &mut self.inserir_varias { e.erro = true; },
                }
            },
            Evento::Fechar => self.inserir_varias = None,
        }
        Task::none()
    }

    pub(super) fn sobrepor_inserir_varias<'a>(&'a self, base: Element<'a, Msg>) -> Element<'a, Msg> {
        let Some(s) = &self.inserir_varias else { return base };
        if s.modo == Modo::PuxarAte { return self.sobrepor_puxar_ate(s, base); }
        let coluna = s.acao == Estrutura::InserirColuna;
        let (titulo, antes, depois) = if coluna {
            (tr!("Inserir colunas"), tr!("À esquerda"), tr!("À direita"))
        } else { (tr!("Inserir linhas"), tr!("Acima"), tr!("Abaixo")) };
        use super::configuracoes_ui::opcao;
        let lado = row![
            opcao(antes, if coluna { "arrow-left" } else { "arrow-up" }, !s.depois, Msg::InserirVarias(Evento::Lado(false))),
            opcao(depois, if coluna { "arrow-right" } else { "arrow-down" }, s.depois, Msg::InserirVarias(Evento::Lado(true))),
        ].spacing(3);
        let campo = text_input("", &s.valor).id(ID_CAMPO)
            .on_input(|v| Msg::InserirVarias(Evento::Valor(v)))
            .on_submit(Msg::InserirVarias(Evento::Aplicar))
            .padding(9).width(Length::Fixed(120.0));
        let mut painel = pelicano::column![
            row![text(tr!("Quantas")).size(13), campo].spacing(12).align(pelicano::Align::Center),
        ].spacing(10);
        if s.modo == Modo::Inserir { painel = painel.push(lado); }
        if s.erro {
            painel = painel.push(text(trf!("Digite um número inteiro de 1 a {MAXIMO}.")).size(12).color(COR_ERRO()));
        }
        self.dialogo(titulo, painel)
            .icone(if coluna { "arrows-horizontal" } else { "arrows-vertical" })
            .largura(380.0)
            .ao_fechar(Msg::InserirVarias(Evento::Fechar))
            .secundario(tr!("Cancelar"), Some(Msg::InserirVarias(Evento::Fechar)))
            .primario("OK", Some(Msg::InserirVarias(Evento::Aplicar)))
            .sobre(base)
    }
}

impl App {
    /// Grade limitada: `n` linhas (`linha`) ou colunas visíveis a mais, a partir da borda de agora.
    /// Grade limitada (#164): rolar para baixo cresce a grade até o pé da tela, como clicar no "+" (antes a
    /// roda parava na última linha e o resto da tela ficava vazio). Subir não encolhe.
    /// Só cresce com o fim da grade (sem contar a seleção) na tela: rolar lá embaixo depois de Ctrl+G A5000
    /// deixava a grade com 5 mil linhas para sempre.
    pub(super) fn crescer_grade_ate_o_pe(&mut self) {
        let (r, c) = self.ponta_da_selecao_para_a_grade();
        let Some((lr, _)) = self.limite_da_grade(self.folha, r, c) else { return };
        let zoom = (f32::from(self.config.zoom) / 100.0).max(0.1);
        let altura = self.eixos_grade.borrow().tamanho_canvas.map_or(800.0, |t| t.height) / zoom;
        let na_tela = (altura / crate::grade::ALTURA_PADRAO).ceil() as u32;
        let fim_sem_selecao = self.limite_da_grade(self.folha, 0, 0).map_or(lr, |l| l.0);
        if self.linha_inicio > fim_sem_selecao.saturating_add(na_tela) { return; }
        let alvo = self.linha_inicio.saturating_add(na_tela);
        if alvo > lr { self.crescer_grade(true, alvo - lr); }
    }

    pub(super) fn crescer_grade(&mut self, linha: bool, n: u32) {
        let (r, c) = self.ponta_da_selecao_para_a_grade();
        let (Some((mut lr, mut lc)), Some(aba)) = (self.limite_da_grade(self.folha, r, c), self.workbook.aba(self.folha))
            else { return };
        // O limite vem da ponta da seleção sem coluna/linha inteira: os dois eixos cabem no extra.
        // Linha/coluna oculta não aparece nem conta: anda até a próxima visível.
        let s = &aba.sheet;
        for _ in 0..n {
            if linha {
                if lr >= MAX_ROWS - 1 { break; }
                lr += 1;
                while lr < MAX_ROWS - 1 && s.linha_oculta(lr) { lr += 1; }
            } else {
                if lc >= MAX_COLS - 1 { break; }
                lc += 1;
                while lc < MAX_COLS - 1 && s.coluna_oculta(lc) { lc += 1; }
            }
        }
        self.grade_extra.insert(aba.id, (lr, lc));
    }

    /// Grade limitada: depois de excluir `n` colunas (ou linhas), a borda volta `n` a partir de `antes` (o limite
    /// de antes da exclusão), mesmo abaixo do tamanho inicial; a célula ativa que ficou fora volta para a borda.
    pub(super) fn encolher_grade(&mut self, antes: Option<(u32, u32)>, coluna: bool, n: u32) {
        let (Some((lr, lc)), Some(aba)) = (antes, self.workbook.aba(self.folha)) else { return };
        let (lr, lc) = if coluna { (lr, lc.saturating_sub(n)) } else { (lr.saturating_sub(n), lc) };
        self.grade_extra.insert(aba.id, (lr, lc));
        let (r, c) = if coluna { (self.linha, self.coluna.min(lc)) } else { (self.linha.min(lr), self.coluna) };
        if (r, c) != (self.linha, self.coluna) { self.trocar_selecao(r, c); }
    }

    /// A seleção termina no canto de baixo à direita de uma tabela: o "Puxar até" vira
    /// "Puxar tabela até" e redimensiona a tabela em vez de preencher (#195).
    fn tabela_no_canto(&self) -> Option<(String, Rect)> {
        let a = self.area_selecionada();
        let t = tabelas::sob_celula(&self.workbook, self.folha, a.r1, a.c1)?;
        let area = tabelas::area_de(&t)?;
        (area.r1 == a.r1 && area.c1 == a.c1).then(|| (t["id"].as_str().unwrap_or("").to_owned(), area))
    }

    fn sobrepor_puxar_ate<'a>(&'a self, s: &'a Estado, base: Element<'a, Msg>) -> Element<'a, Msg> {
        let campo = text_input("A100", &s.valor).id(ID_CAMPO)
            .on_input(|v| Msg::InserirVarias(Evento::Valor(v)))
            .on_submit(Msg::InserirVarias(Evento::Aplicar))
            .padding(9).width(Length::Fixed(120.0));
        let mut painel = pelicano::column![
            row![text(tr!("Até a célula")).size(13), campo].spacing(12).align(pelicano::Align::Center),
        ].spacing(10);
        if s.erro {
            painel = painel.push(text(tr!("Digite uma célula, como A100.")).size(12).color(COR_ERRO()));
        }
        let titulo = if self.tabela_no_canto().is_some() { tr!("Puxar tabela até") } else { tr!("Puxar até") };
        self.dialogo(titulo, painel)
            .icone("arrows-vertical")
            .largura(380.0)
            .ao_fechar(Msg::InserirVarias(Evento::Fechar))
            .secundario(tr!("Cancelar"), Some(Msg::InserirVarias(Evento::Fechar)))
            .primario("OK", Some(Msg::InserirVarias(Evento::Aplicar)))
            .sobre(base)
    }
}

#[cfg(test)]
mod testes {
    #[test]
    fn puxar_ate_preenche_ate_a_celula_digitada() {
        let mut app = App::default();
        app.workbook.escrever_celula(0, 0, 0, "=ROW()*2".into());
        let _ = app.update(Msg::Selecionar(0, 0));
        let _ = app.update(Msg::InserirVarias(Evento::PuxarAte));
        let _ = app.update(Msg::InserirVarias(Evento::Valor("xyz".into())));
        let _ = app.update(Msg::InserirVarias(Evento::Aplicar));
        assert!(app.inserir_varias.as_ref().is_some_and(|e| e.erro), "célula inválida é recusada");
        let _ = app.update(Msg::InserirVarias(Evento::Valor("a5".into())));
        let _ = app.update(Msg::InserirVarias(Evento::Aplicar));
        assert!(app.inserir_varias.is_none());
        let sheet = &app.workbook.aba(0).unwrap().sheet;
        assert!(!sheet.get_raw(4, 0).is_empty(), "a fórmula desceu até A5");
        assert!(sheet.get_raw(5, 0).is_empty());
    }

    use super::*;

    #[test]
    fn insere_quantas_linhas_pedir_abaixo_da_celula() {
        let mut app = App::default();
        let _ = app.update(Msg::Selecionar(2, 0));
        app.workbook.escrever_celula(0, 3, 0, "depois".into());
        let _ = app.update(Msg::InserirVarias(Evento::Abrir(Estrutura::InserirLinha, true)));
        assert_eq!(app.inserir_varias.as_ref().map(|e| e.valor.as_str()), Some("1"), "vem com o tamanho da seleção");
        let _ = app.update(Msg::InserirVarias(Evento::Valor("0".into())));
        let _ = app.update(Msg::InserirVarias(Evento::Aplicar));
        assert!(app.inserir_varias.as_ref().is_some_and(|e| e.erro), "zero é recusado");
        let _ = app.update(Msg::InserirVarias(Evento::Valor("5".into())));
        let _ = app.update(Msg::InserirVarias(Evento::Aplicar));
        assert!(app.inserir_varias.is_none());
        let sheet = &app.workbook.aba(0).unwrap().sheet;
        assert_eq!(sheet.get_raw(8, 0), "depois", "cinco linhas entraram abaixo da linha 3");
        assert_eq!(sheet.get_raw(3, 0), "");
    }

    #[test]
    fn abaixo_de_um_bloco_entra_depois_dele_todo() {
        let mut app = App::default();
        app.workbook.escrever_celula(0, 7, 0, "depois".into());
        let _ = app.update(Msg::SelecionarLinha(4));
        let _ = app.update(Msg::EstenderLinha(6));
        app.inserir_menu_n(Estrutura::InserirLinha, true, 3);
        // Linhas 5–7 selecionadas (ativa na 5): as três entram abaixo da 7, não no meio do bloco.
        assert_eq!(app.workbook.aba(0).unwrap().sheet.get_raw(10, 0), "depois");
    }
}
