//! Diálogos internos do FeatherSheet sobre o componente comum
//! `feather_ui::dialogo`: posição logo abaixo da faixa, teto pela janela.
use super::*;
pub(super) use feather_ui::dialogo::{self as dlg, Dialogo};

impl App {
    /// Modo micro (#68) valendo: ligado e com a faixa recolhida (expandir volta às abas).
    pub(super) fn faixa_micro(&self) -> bool {
        self.config.faixa_micro && self.config.faixa_recolhida
    }

    /// Fim da barra de título e da linha das abas (que some no modo micro).
    pub(super) fn topo_abaixo_abas(&self) -> f32 {
        43.0 + if self.faixa_micro() { 0.0 } else { 52.0 }
    }

    /// Canto de cima à esquerda da grade na janela, para o que abre sobre ela a partir de um
    /// clique nela (que chega em coordenadas da grade). Com a barra lateral (#194) a grade começa
    /// depois dela e logo abaixo da barra fx, que ali fica na linha do alto, sem as guias.
    pub(super) fn origem_da_grade(&self) -> (f32, f32) {
        let (lateral, a_esquerda) = self.largura_da_lateral();
        if lateral > 0.0 {
            return (if a_esquerda { lateral } else { 0.0 }, self.topo_abaixo_abas() - 52.0 + 54.0);
        }
        (0.0, self.topo_abaixo_abas()
            + if self.config.faixa_recolhida { 0.0 } else { faixa_nativa::ALTURA_FAIXA_NATIVA }
            + if self.mostrar_fx { 54.0 } else { 0.0 })
    }

    /// O passo da seleção depois do Enter (Configurações ▸ Planilha, #196); `contrario` é o Shift+Enter.
    pub(super) fn passo_enter(&self, contrario: bool) -> (i32, i32) {
        let (dr, dc) = match self.config.direcao_enter { 1 => (0, 1), 2 => (-1, 0), 3 => (0, -1), _ => (1, 0) };
        if contrario { (-dr, -dc) } else { (dr, dc) }
    }

    /// Onde o diálogo começa: logo abaixo da faixa (ou das abas, se recolhida).
    pub(super) fn topo_dialogo(&self) -> f32 {
        self.topo_abaixo_abas()
            + if self.config.faixa_recolhida { 0.0 } else { faixa_nativa::ALTURA_FAIXA_NATIVA }
            + 8.0
    }

    /// O teto do diálogo não modal que abre 14 px abaixo do alto da grade: até a barra de status.
    pub(super) fn teto_sobre_a_grade(&self) -> f32 {
        if self.tamanho_principal.height <= 0.0 { return 300.0; }
        (self.tamanho_principal.height - self.origem_da_grade().1 - 44.0 - 28.0).max(160.0)
    }

    /// Diálogo já posicionado e limitado ao tamanho da janela principal.
    pub(super) fn dialogo<'a>(
        &self,
        titulo: impl Into<String>,
        corpo: impl Into<Element<'a, Msg>>,
    ) -> Dialogo<'a, Msg> {
        let mut d = Dialogo::new(titulo, corpo).topo(self.topo_dialogo());
        // Antes do primeiro desenho o tamanho ainda é zero: fica o teto padrão.
        if self.tamanho_principal.height > 0.0 {
            d = d.altura_janela(self.tamanho_principal.height);
        }
        if self.tamanho_principal.width > 0.0 {
            d = d.largura_janela(self.tamanho_principal.width);
        }
        d
    }

    /// `FEATHERSHEET_CAPTURAR_DIALOGO=nomes|nomes_novo|erro|estatisticas|puxar_ate|crescer|perfil|link|…`:
    /// abre o diálogo para a foto do modo de captura.
    pub(super) fn preparar_captura_dialogo(&mut self, nome: &str) {
        let _ = match nome {
            "nomes" => self.update(Msg::NomesAbrir(false)),
            "aviso_xlsx" => {
                self.aviso_xlsx = Some(vec!["CONT.ÚNICO".into(), "IMPORTARJSON".into()]);
                Task::none()
            }
            "nomes_novo" => self.update(Msg::NomesAbrir(true)),
            "botao_ia" => {
                let msg = Msg::Formulas(formulas_ui::Evento::CalcularAgora);
                self.botao_ia = Some((format!("{msg:?}"), std::time::Instant::now()));
                self.update(Msg::AbaFaixa(AbaFaixa::Formulas))
            }
            "acoes_ia" => {
                let aba = self.workbook.aba(self.folha).map(|a| a.sheet.name.clone()).unwrap_or_default();
                for (nome, area) in [("sheet_escrever", Rect::new(1, 1, 3, 3)), ("sheet_formatar", Rect::new(0, 0, 0, 5)), ("sheet_estrutura", Rect::new(4, 0, 6, 0))] {
                    self.anotar_acao_ia(nome, &serde_json::Value::Null, Some((aba.clone(), area)));
                }
                self.anotar_acao_ia("sheet_salvar", &serde_json::Value::Null, None);
                (self.alteracoes_painel, self.alteracoes_da_ia) = (Some(false), true);
                Task::none()
            }
            "mais_abas" => {
                (self.ponteiro_x, self.ponteiro_y) = (450.0, 70.0);
                self.update(Msg::AlternarMenuEdicao("abas"))
            }
            "criar_tabela" => {
                let _ = self.update(Msg::TabelaAbrir);
                let _ = self.update(Msg::TabelaNome("Vendas 2026".into()));
                self.update(Msg::TabelaConfirmar)
            }
            // A IA acabou de escrever em B3:D6 (#9).
            "marca_ia" => {
                self.marca_ia = Some((self.folha, Rect::new(2, 1, 5, 3), std::time::Instant::now()));
                Task::none()
            }
            // #195: tabela em A1:B3, "x" digitado em C2 (ela cresce e mostra o raio); ou o
            // "Puxar tabela até" aberto no canto dela.
            "tabela_expandida" | "puxar_tabela" => {
                for (r, (a, b)) in [("Produto", "Valor"), ("Café", "12"), ("Pão", "8")].iter().enumerate() {
                    self.workbook.escrever_celula(self.folha, r as u32, 0, (*a).into());
                    self.workbook.escrever_celula(self.folha, r as u32, 1, (*b).into());
                }
                let _ = self.update(Msg::Selecionar(0, 0));
                let _ = self.update(Msg::TabelaAbrir);
                let _ = self.update(Msg::TabelaConfirmar);
                if nome == "puxar_tabela" {
                    let _ = self.update(Msg::Selecionar(2, 1));
                    self.update(Msg::InserirVarias(inserir_varias::Evento::PuxarAte))
                } else {
                    let _ = self.update(Msg::Selecionar(1, 2));
                    let _ = self.update(Msg::Editar("x".into()));
                    let _ = self.update(Msg::Confirmar);
                    self.update(Msg::Selecionar(2, 2))
                }
            }
            // Três nomes de exemplo, o segundo escolhido.
            "nomes_exemplo" => {
                let aba = self.nome_aba.clone();
                self.workbook.definir_nome("Receitas", Rect::na_aba(1, 1, 12, 1, aba.clone()));
                self.workbook.definir_nome("Taxa", Rect::na_aba(0, 4, 0, 4, aba.clone()));
                self.workbook.definir_nome("Despesas", Rect::na_aba(1, 2, 12, 2, aba.clone()));
                // Um de valor (o Taxa vira conta) e um que vale só nesta aba.
                self.workbook.definir_nome_formula("Taxa", "=0,1", None);
                self.workbook.definir_nome_formula("Meta", "=Receitas*1,2", Some(&aba));
                let _ = self.update(Msg::NomesAbrir(false));
                self.update(Msg::NomesEvento(nomes_ui::Evento::Selecionar("Taxa".into())))
            }
            "erro" => {
                self.erro_explicando = Some((self.folha, self.linha, self.coluna));
                Task::none()
            }
            "estatisticas" => self.update(Msg::EstatisticasAbrir),
            "puxar_ate" => self.update(Msg::InserirVarias(inserir_varias::Evento::PuxarAte)),
            "crescer" => self.update(Msg::InserirVarias(inserir_varias::Evento::Crescer(false))),
            "gravar_macro" => self.update(Msg::GravarMacro(gravador_macro::Evento::Abrir)),
            // Gravando, com o rodapé "● Gravando Macro1 · Parar".
            "gravando" => {
                let _ = self.update(Msg::GravarMacro(gravador_macro::Evento::Abrir));
                self.update(Msg::GravarMacro(gravador_macro::Evento::Comecar))
            }
            "perfil" => self.update(Msg::PerfilColunaAbrir),
            "link" => self.update(Msg::LinkEditar),
            "opiniao" => self.update(Msg::OpiniaoAbrir),
            "cenarios" => self.update(Msg::Cenarios(cenarios_ui::Evento::Abrir)),
            "ir_para" => self.update(Msg::IrParaJanela(ir_para::Evento::Abrir)),
            "colar_especial" => {
                let _ = self.update(Msg::Copiar);
                self.update(Msg::ColarEspecialJanela(colar_especial::Evento::Abrir))
            }
            "classificar" => self.update(Msg::Classificar(classificar::Evento::Abrir)),
            // Um exemplo com cores (vermelho, amarelo, verde) e um nível por cor da célula abaixo do de valor.
            "classificar_cor" => {
                let dados = [("Tarefa", "Prazo", None), ("Relatório", "12/12/2026", Some("#f4cccc")),
                    ("Orçamento", "08/12/2026", Some("#fff2cc")), ("Contrato", "15/12/2026", Some("#d9ead3")),
                    ("Pagamento", "05/12/2026", Some("#f4cccc"))];
                for (r, (a, b, cor)) in dados.into_iter().enumerate() {
                    self.workbook.escrever_celula(self.folha, r as u32, 0, a.into());
                    self.workbook.escrever_celula(self.folha, r as u32, 1, b.into());
                    if let Some(cor) = cor {
                        let mut e = feathersheet_core::celulas::estilo_parcial::EstiloParcial::new();
                        e.insert("bg".into(), feathersheet_core::celulas::estilo_parcial::Campo::Texto(cor.into()));
                        self.workbook.editar(self.folha, |s| s.set_style(&feathersheet_core::celulas::refs::Rect::cell(r as u32, 0), &e));
                    }
                }
                let _ = self.update(Msg::Classificar(classificar::Evento::Abrir));
                let _ = self.update(Msg::Classificar(classificar::Evento::Criterio(0, tr!("Cor da célula").into())));
                let _ = self.update(Msg::Classificar(classificar::Evento::Cor(0, Some("#f4cccc".into()))));
                let _ = self.update(Msg::Classificar(classificar::Evento::Adicionar));
                self.update(Msg::Classificar(classificar::Evento::Coluna(1, "Prazo".into())))
            }
            "classificar_intervalo" => {
                let _ = self.update(Msg::Classificar(classificar::Evento::Abrir));
                self.update(Msg::Classificar(classificar::Evento::Aba(classificar::ABA_INTERVALO)))
            }
            "atingir_meta" => self.update(Msg::AtingirMeta(atingir_meta::Evento::Abrir)),
            "tabela_dados" => self.update(Msg::TabelaDados(tabela_dados::Evento::Abrir)),
            "avaliar" => self.update(Msg::Avaliar(avaliar_ui::Evento::Abrir)),
            "celulas" => self.update(Msg::Celulas(celulas_dialogo::Evento::Abrir(true))),
            "dimensao" => self.update(Msg::Dimensao(dimensao_dialogo::Evento::Abrir(true))),
            "protecao" => self.update(Msg::Protecao(protecao_ui::Evento::Abrir)),
            // A senha de um .xlsx, já digitada uma vez errada.
            "senha" => {
                let _ = self.update(Msg::SenhaArquivo(senha_abrir::Evento::Pedir("Relatório 2026.xlsx".into(), true)));
                self.update(Msg::SenhaArquivo(senha_abrir::Evento::Texto("senha12".into())))
            }
            // Revisão › Criptografar com senha, com a confirmação diferente.
            "criptografar" => {
                let _ = self.update(Msg::SenhaArquivo(senha_abrir::Evento::Definir));
                let _ = self.update(Msg::SenhaArquivo(senha_abrir::Evento::Texto("segredo".into())));
                let _ = self.update(Msg::SenhaArquivo(senha_abrir::Evento::Confirmar("segred".into())));
                self.update(Msg::SenhaArquivo(senha_abrir::Evento::Abrir))
            }
            "subtotal" => self.update(Msg::Topicos(topicos_ui::Evento::SubtotalAbrir)),
            "consolidar" => self.update(Msg::Consolidar(consolidar_ui::Evento::Abrir)),
            "filtro_avancado" => self.update(Msg::FiltroAvancado(filtro_avancado_ui::Evento::Abrir)),
            "novo_estilo" => self.update(Msg::NovoEstilo(estilo_novo::Evento::Abrir)),
            // Série… e Validação de dados (abas, alerta, balão, círculos).
            "serie" | "serie_data" => self.preparar_captura_serie(nome),
            n if n.starts_with("validacao") => self.preparar_captura_validacao(n),
            "macro" => {
                self.macro_mensagens.push(tr!("Relatório gerado com 12 linhas.").into());
                Task::none()
            }
            _ => Task::none(),
        };
    }
}
