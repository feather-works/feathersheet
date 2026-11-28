//! Atalhos de entrada do Excel: Ctrl+Enter (o texto digitado vai para a
//! seleção inteira) e Alt+↓ (escolher da lista os valores já digitados
//! na coluna).
use super::*;
use feathersheet_core::{celulas::values::Value, operacoes::fill::shift_formula};

/// Ctrl+Enter acima disto pede confirmação implícita pelo status: cada
/// célula é uma escrita e uma entrada do desfazer da transação.
const TETO_CTRL_ENTER: u64 = 1_000_000;
/// Alt+↓ lê no máximo isto de linhas acima e abaixo da célula ativa.
const TETO_LISTA_COLUNA: u32 = 100_000;
/// A AutoConclusão roda a cada tecla: olha menos linhas que o Alt+↓.
const TETO_AUTOCONCLUSAO: u32 = 10_000;

/// A linha que separa grupos e o "voltar" da lista de dois níveis (#176).
const SEPARADOR: &str = "────────";
fn voltar() -> String { format!("← {}", tr!("Voltar")) }

impl App {
    /// Escreve o conteúdo do editor em todas as células da seleção, num
    /// único Ctrl+Z. Fórmula tem as referências relativas deslocadas a
    /// partir da célula ativa, como o Excel faz. Devolve `false` quando a
    /// seleção é uma célula só (o chamador segue com o Enter comum).
    pub(super) fn preencher_selecao_com_edicao(&mut self) -> bool {
        if !self.editor_formula.ativo { return false; }
        let (folha, linha, coluna) = self.editor_formula.origem
            .unwrap_or((self.folha, self.linha, self.coluna));
        let areas = self.areas_selecionadas();
        let uma_celula = areas.len() == 1 && areas[0].r0 == areas[0].r1 && areas[0].c0 == areas[0].c1;
        if folha != self.folha || uma_celula { return false; }
        let celulas: u64 = areas.iter().map(|a|
            u64::from(a.r1 - a.r0 + 1) * u64::from(a.c1 - a.c0 + 1)).sum();
        if celulas > TETO_CTRL_ENTER {
            self.status = trf!(
                "Ctrl+Enter vale para até {} células; selecione uma área menor.",
                TETO_CTRL_ENTER);
            return true;
        }
        let texto = self.formula_para_gravar(&self.edicao, "");
        let formula = texto.starts_with('=');
        // Linhas que o filtro escondeu ficam como estão, como no Excel (e como o Delete).
        let puladas: std::collections::HashSet<u32> = self.workbook.aba(folha).map(|aba| {
            let pular = super::tabelas::puladas_pelo_filtro(&aba.sheet);
            areas.iter().flat_map(|a| a.r0..=a.r1).filter(|&r| pular(r)).collect()
        }).unwrap_or_default();
        self.editor_formula.encerrar();
        self.edicao_inline = None;
        self.multilinha = None;
        self.workbook.editar(folha, |sheet| {
            sheet.abrir_transacao();
            for area in &areas {
                for r in (area.r0..=area.r1).filter(|r| !puladas.contains(r)) {
                    for c in area.c0..=area.c1 {
                        let bruto = if formula {
                            shift_formula(&texto, r as i32 - linha as i32, c as i32 - coluna as i32)
                        } else { texto.clone() };
                        sheet.set_cell(r, c, &bruto);
                    }
                }
            }
            sheet.fechar_transacao();
        });
        self.alterado = true;
        self.edicao = self.workbook.aba(folha)
            .map(|a| feathersheet_core::celulas::locale::apresentar_formula(
                &a.sheet.get_raw(self.linha, self.coluna), &self.regionalizacao()))
            .unwrap_or_default();
        self.status = trf!("{celulas} célula(s) preenchida(s) com Ctrl+Enter.");
        true
    }

    /// Alt+↓: valores distintos do bloco contínuo da coluna (acima e abaixo
    /// da célula ativa, até a primeira célula vazia), em ordem alfabética.
    /// Com validação de lista na célula, a lista dela tem preferência.
    pub(super) fn abrir_lista_da_coluna(&mut self) {
        if !self.confirmar() { return; }
        self.lista_busca.clear(); self.lista_grupo = None; self.lista_propria = false;
        let mut vistos = self.valores_do_bloco(TETO_LISTA_COLUNA, false);
        vistos.retain(|t| !t.trim().is_empty());
        if vistos.is_empty() {
            self.status = tr!("Não há valores acima ou abaixo nesta coluna para escolher.").into();
            return;
        }
        // Sem diferenciar maiúsculas na ordem, como a lista do Excel.
        let mut itens: Vec<String> = vistos.into_iter().collect();
        itens.sort_by_key(|t| t.to_lowercase());
        // A grade copia a lista a cada quadro; o Excel também corta a lista.
        itens.truncate(10_000);
        self.lista_coluna = Some(itens);
        self.lista_aberta = true;
        self.marcar_valor_atual_na_lista();
    }

    /// Valores do bloco contínuo da coluna da célula ativa (acima e abaixo, até a primeira
    /// vazia), sem ela. `so_texto`: deixa de fora número, data e lógico.
    fn valores_do_bloco(&self, teto: u32, so_texto: bool) -> std::collections::BTreeSet<String> {
        let (aba, linha, coluna) = (self.folha, self.linha, self.coluna);
        // `None` para no vazio; `Some(None)` é célula que não entra (número, quando só texto).
        let texto = |r: u32| -> Option<Option<String>> {
            match self.workbook.valor(aba, r, coluna) {
                Value::Empty => None,
                Value::Text(t) => Some(Some(t)),
                _ if so_texto => Some(None),
                v => Some(Some(feathersheet_core::celulas::values::to_text(&v))),
            }
        };
        let mut vistos = std::collections::BTreeSet::new();
        let mut r = linha;
        while r > 0 && linha - r < teto {
            let Some(t) = texto(r - 1) else { break };
            vistos.extend(t);
            r -= 1;
        }
        let mut r = linha;
        while r + 1 < MAX_ROWS && r - linha < teto {
            let Some(t) = texto(r + 1) else { break };
            vistos.extend(t);
            r += 1;
        }
        vistos
    }

    /// AutoConclusão do Excel: o texto da mesma coluna que começa com o que foi digitado,
    /// quando só um começa assim (sem diferenciar maiúsculas). Número e fórmula não completam.
    pub(super) fn completar_valor(&self, digitado: &str) -> Option<String> {
        let d = digitado.trim_start();
        if d.is_empty() || d.starts_with(['=', '+', '-', '@']) || d.replace(',', ".").parse::<f64>().is_ok() {
            return None;
        }
        let d = d.to_lowercase();
        let mut achados = self.valores_do_bloco(TETO_AUTOCONCLUSAO, true).into_iter()
            .filter(|t| t.chars().count() > d.chars().count() && t.to_lowercase().starts_with(&d));
        let primeiro = achados.next()?;
        let unico = achados.all(|t| t.to_lowercase() == primeiro.to_lowercase());
        unico.then_some(primeiro)
    }

    /// Itens da lista suspensa da célula ativa: a validação manda; sem ela,
    /// os valores da coluna (Alt+↓).
    fn opcoes_lista_inteira(&self) -> Vec<String> {
        crate::grade::lista_suspensa::opcoes_validacao(&self.workbook, self.folha, self.linha, self.coluna)
            .or_else(|| self.lista_coluna.clone()).unwrap_or_default()
    }

    /// Os itens à vista: os da busca, se algo foi digitado, ou os nomes/itens de "Várias listas".
    pub(super) fn opcoes_lista_ativa(&self) -> Vec<String> {
        if self.lista_busca.is_empty() && !self.lista_propria { self.opcoes_lista_inteira() } else { self.lista_filtrada.clone() }
    }

    /// "Várias listas" (#176) da célula ativa: cada grupo (nome, separador?, itens).
    fn grupos_da_celula(&self) -> Option<Vec<(String, bool, Vec<String>)>> {
        use feathersheet_core::operacoes::validation::Regra;
        let aba = self.workbook.aba(self.folha)?;
        let regras = validacao_ui::carregar_regras(aba.sheet.va.as_deref()).ok()?;
        let regra = regras.iter().rev().find(|v| v.ranges.iter().any(|r| r.contains(self.linha, self.coluna)))?;
        let Regra::Listas { grupos } = &regra.regra else { return None };
        Some(self.workbook.grupos_da_lista(self.folha, self.linha, self.coluna, grupos).into_iter()
            .map(|(g, itens)| (g.nome.clone(), g.separador, itens)).collect())
    }

    /// Passa às abas as "Várias listas" da validação já decodificadas, para a CATEGORIA() (o motor não lê
    /// JSON). Só refaz a aba cujo `va` mudou; sem "listas" no texto, nem decodifica.
    pub(super) fn sincronizar_listas_nomeadas(&mut self) {
        use std::hash::{Hash, Hasher};
        use feathersheet_core::operacoes::validation::Regra;
        for i in 0..self.workbook.len() {
            let Some(aba) = self.workbook.aba(i) else { continue };
            let va = aba.sheet.va.as_deref().unwrap_or("");
            if !va.contains("\"listas\"") && aba.sheet.listas_nomeadas.is_empty() { continue; }
            let mut h = std::collections::hash_map::DefaultHasher::new();
            va.hash(&mut h);
            let h = h.finish();
            if self.listas_vistas.get(i) == Some(&h) { continue; }
            let novas = validacao_ui::carregar_regras(Some(va)).unwrap_or_default().into_iter()
                .filter_map(|v| match v.regra { Regra::Listas { grupos } => Some((v.ranges, grupos)), _ => None }).collect();
            if let Some(a) = self.workbook.aba_mut(i) { a.sheet.listas_nomeadas = novas; }
            if self.listas_vistas.len() <= i { self.listas_vistas.resize(i + 1, 0); }
            self.listas_vistas[i] = h;
        }
    }

    /// Monta a lista de dois níveis: os nomes (separador como linha) ou "← Voltar" e os itens do grupo.
    pub(super) fn montar_lista_navegavel(&mut self) {
        let Some(grupos) = self.grupos_da_celula() else { self.lista_propria = false; return };
        self.lista_propria = true;
        self.lista_filtrada = match self.lista_grupo.and_then(|i| grupos.get(i)) {
            Some((_, _, itens)) => std::iter::once(voltar()).chain(itens.iter().cloned()).collect(),
            None => grupos.iter().map(|(nome, sep, _)| if *sep { SEPARADOR.to_string() } else { format!("{nome} ›") }).collect(),
        };
        self.lista_destaque = 0;
        self.lista_pagina = 0;
    }

    /// Escolha numa lista de dois níveis: um nome abre o grupo, "Voltar" volta, o separador não faz nada.
    /// `true` quando a escolha foi só de navegação (nada a escrever na célula).
    pub(super) fn navegar_lista(&mut self, valor: &str) -> bool {
        if !self.lista_propria || !self.lista_busca.is_empty() { return false; }
        if valor == SEPARADOR { return true; }
        if valor == voltar() { self.lista_grupo = None; self.montar_lista_navegavel(); return true; }
        if self.lista_grupo.is_some() { return false; }
        let Some(grupos) = self.grupos_da_celula() else { return false };
        match grupos.iter().position(|(nome, sep, _)| !sep && format!("{nome} ›") == valor) {
            Some(i) => { self.lista_grupo = Some(i); self.montar_lista_navegavel(); true }
            None => false,
        }
    }

    /// Refaz os itens da busca (uma vez por tecla).
    pub(super) fn filtrar_lista(&mut self) {
        self.lista_filtrada = crate::grade::lista_suspensa::filtrar(self.opcoes_lista_inteira(), &self.lista_busca);
    }

    /// Ao abrir, marca e mostra o valor que já está na célula (como o Excel).
    pub(super) fn marcar_valor_atual_na_lista(&mut self) {
        self.montar_lista_navegavel();
        let opcoes = self.opcoes_lista_ativa();
        let atual = self.workbook.aba(self.folha)
            .map(|a| a.sheet.get_raw(self.linha, self.coluna)).unwrap_or_default();
        self.lista_destaque = opcoes.iter().position(|o| *o == atual).unwrap_or(0);
        self.lista_pagina = crate::grade::lista_suspensa::rolar_ate(0, self.lista_destaque, opcoes.len());
    }

    /// Teclas com a lista aberta: ↑/↓, PageUp/PageDown, Home/End andam;
    /// Enter ou Tab escolhem; Esc fecha. `None` deixa a tecla para a grade.
    pub(super) fn tecla_na_lista(&mut self, key: &keyboard::Key) -> Option<Task<Msg>> {
        use crate::grade::lista_suspensa::{rolar_ate, VISIVEIS};
        use keyboard::key::Named;
        // Letra digitada ou Backspace: a busca no topo da lista filtra os itens (#176).
        let busca = match key {
            keyboard::Key::Character(c) => { self.lista_busca.push_str(c); true }
            keyboard::Key::Named(Named::Space) => { self.lista_busca.push(' '); true }
            keyboard::Key::Named(Named::Backspace) => { self.lista_busca.pop(); true }
            _ => false,
        };
        if busca {
            if self.lista_busca.is_empty() { self.montar_lista_navegavel(); } else { self.filtrar_lista(); }
            self.lista_destaque = 0;
            self.lista_pagina = 0;
            return Some(Task::none());
        }
        let keyboard::Key::Named(tecla) = key else { return None };
        let opcoes = self.opcoes_lista_ativa();
        if opcoes.is_empty() { return None; }
        let ultimo = opcoes.len() - 1;
        let d = self.lista_destaque.min(ultimo);
        let novo = match tecla {
            Named::ArrowDown => (d + 1).min(ultimo),
            Named::ArrowUp => d.saturating_sub(1),
            Named::PageDown => (d + VISIVEIS - 1).min(ultimo),
            Named::PageUp => d.saturating_sub(VISIVEIS - 1),
            Named::Home => 0,
            Named::End => ultimo,
            Named::Enter | Named::Tab => {
                return Some(self.update(Msg::ValidacaoListaEscolher(opcoes[d].clone())));
            }
            Named::Escape => {
                self.lista_busca.clear(); self.lista_grupo = None; self.lista_propria = false;
                self.lista_aberta = false;
                self.lista_coluna = None;
                return Some(Task::none());
            }
            _ => return None,
        };
        self.lista_destaque = novo;
        self.lista_pagina = rolar_ate(self.lista_pagina, novo, opcoes.len());
        Some(Task::none())
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn varias_listas_abrem_por_nome_voltam_e_dao_a_categoria() {
        use feathersheet_core::operacoes::validation::{GrupoLista, QuandoValidacao, Regra, Validacao};
        let mut app = App::default();
        let grupos = vec![
            GrupoLista { nome: "Pregos".into(), fonte: "Prego 2cm; Prego 5cm".into(), separador: false },
            GrupoLista { separador: true, ..Default::default() },
            GrupoLista { nome: "Martelos".into(), fonte: "Martelo".into(), separador: false },
        ];
        let regra = Validacao { ranges: vec![feathersheet_core::celulas::refs::Rect::cell(0, 0)],
            regra: Regra::Listas { grupos }, quando: QuandoValidacao::Recusar, mensagem: None, mensagens: Default::default() };
        app.workbook.editar(0, |s| s.va = Some(serde_json::to_string(&vec![regra]).unwrap()));
        let _ = app.update(Msg::ValidacaoListaAlternar);
        assert_eq!(app.opcoes_lista_ativa(), ["Pregos ›", SEPARADOR, "Martelos ›"], "primeiro os nomes");
        let _ = app.update(Msg::ValidacaoListaEscolher(SEPARADOR.into()));
        assert!(app.lista_aberta, "o separador não escolhe nada");
        let _ = app.update(Msg::ValidacaoListaEscolher("Pregos ›".into()));
        assert_eq!(app.opcoes_lista_ativa(), [voltar(), "Prego 2cm".into(), "Prego 5cm".into()]);
        let _ = app.update(Msg::ValidacaoListaEscolher(voltar()));
        assert_eq!(app.opcoes_lista_ativa().len(), 3, "voltou aos nomes");
        let _ = app.update(Msg::ValidacaoListaEscolher("Pregos ›".into()));
        let _ = app.update(Msg::ValidacaoListaEscolher("Prego 5cm".into()));
        assert!(!app.lista_aberta);
        assert_eq!(app.workbook.aba(0).unwrap().sheet.get_raw(0, 0), "Prego 5cm");
        app.workbook.escrever_celula(0, 0, 1, "=CATEGORIA(A1)".into());
        let _ = app.update(Msg::Selecionar(0, 1));
        assert_eq!(app.workbook.valor(0, 0, 1), Value::Text("Pregos".into()));
        // A busca procura em todas as listas, e apagar a busca volta aos nomes.
        let _ = app.update(Msg::Selecionar(0, 0));
        let _ = app.update(Msg::ValidacaoListaAlternar);
        app.tecla_na_lista(&keyboard::Key::Character("mar".into()));
        assert_eq!(app.opcoes_lista_ativa(), ["Martelo"]);
        for _ in 0..3 { app.tecla_na_lista(&keyboard::Key::Named(keyboard::key::Named::Backspace)); }
        assert_eq!(app.opcoes_lista_ativa().len(), 3);
    }

    #[test]
    fn digitar_com_a_lista_aberta_filtra_os_itens() {
        use feathersheet_core::operacoes::validation::{QuandoValidacao, Regra, Validacao};
        let mut app = App::default();
        let valores = ["Prego 2cm", "Parafuso", "Prego 5cm", "Martelo"].map(String::from).to_vec();
        let regra = Validacao { ranges: vec![feathersheet_core::celulas::refs::Rect::cell(0, 0)],
            regra: Regra::Lista { valores }, quando: QuandoValidacao::Recusar, mensagem: None, mensagens: Default::default() };
        app.workbook.editar(0, |s| s.va = Some(serde_json::to_string(&vec![regra]).unwrap()));
        // As teclas vêm pelo mesmo caminho do teclado de verdade (Msg::Teclado na janela principal).
        let id = crate::compat::window::novo_id();
        app.janelas.principal = Some(id);
        let tecla = |app: &mut App, k: keyboard::Key| { let _ = app.update(Msg::Teclado(id, k, keyboard::Modifiers::default())); };
        let _ = app.update(Msg::ValidacaoListaAlternar);
        for c in ["p", "R", "é"] { tecla(&mut app, keyboard::Key::Character(c.into())); }
        assert_eq!(app.opcoes_lista_ativa(), ["Prego 2cm", "Prego 5cm"], "sem maiúsculas nem acentos");
        assert_eq!(app.workbook.aba(0).unwrap().sheet.get_raw(0, 0), "", "digitar com a lista aberta não escreve na célula");
        tecla(&mut app, keyboard::Key::Named(keyboard::key::Named::ArrowDown));
        tecla(&mut app, keyboard::Key::Named(keyboard::key::Named::Enter));
        assert_eq!(app.workbook.aba(0).unwrap().sheet.get_raw(0, 0), "Prego 5cm");
        assert!(app.lista_busca.is_empty(), "escolher limpa a busca");
        let _ = app.update(Msg::ValidacaoListaAlternar);
        for _ in 0..3 { app.tecla_na_lista(&keyboard::Key::Character("x".into())); }
        app.tecla_na_lista(&keyboard::Key::Named(keyboard::key::Named::Backspace));
        assert_eq!(app.lista_busca, "xx");
        assert!(app.opcoes_lista_ativa().is_empty());
    }

    #[test]
    fn lista_suspensa_anda_rola_e_escolhe_pelo_teclado() {
        use feathersheet_core::operacoes::validation::{QuandoValidacao, Regra, Validacao};
        let mut app = App::default();
        let valores: Vec<String> = (1..=12).map(|i| format!("Item {i}")).collect();
        let regra = Validacao { ranges: vec![feathersheet_core::celulas::refs::Rect::cell(0, 0)],
            regra: Regra::Lista { valores }, quando: QuandoValidacao::Recusar, mensagem: None, mensagens: Default::default() };
        let json = serde_json::to_string(&vec![regra]).unwrap();
        app.workbook.editar(0, |s| s.va = Some(json));
        app.workbook.escrever_celula(0, 0, 0, "Item 3".into());
        let _ = app.update(Msg::ValidacaoListaAlternar);
        assert!(app.lista_aberta);
        assert_eq!(app.lista_destaque, 2, "abre marcando o valor atual");
        let tecla = |n| keyboard::Key::Named(n);
        for _ in 0..7 { app.tecla_na_lista(&tecla(keyboard::key::Named::ArrowDown)); }
        assert_eq!((app.lista_destaque, app.lista_pagina), (9, 2), "rola para manter o item à vista");
        app.tecla_na_lista(&tecla(keyboard::key::Named::Enter));
        assert!(!app.lista_aberta);
        assert_eq!(app.workbook.aba(0).unwrap().sheet.get_raw(0, 0), "Item 10");
        let _ = app.update(Msg::ValidacaoListaAlternar);
        app.tecla_na_lista(&tecla(keyboard::key::Named::Escape));
        assert!(!app.lista_aberta);
    }

    #[test]
    fn ctrl_enter_preenche_a_selecao_e_desloca_a_formula() {
        let mut app = App::default();
        let _ = app.update(Msg::IrPara("B1:C2".into()));
        app.editor_formula.ativo = true;
        app.editor_formula.origem = Some((0, 0, 1));
        app.edicao = "=A1*2".into();
        assert!(app.preencher_selecao_com_edicao());
        let bruto = |r, c| app.workbook.aba(0).unwrap().sheet.get_raw(r, c);
        assert_eq!(bruto(0, 1), "=A1*2");
        assert_eq!(bruto(1, 2), "=B2*2");
        let _ = app.update(Msg::Desfazer);
        assert_eq!(app.workbook.aba(0).unwrap().sheet.get_raw(1, 2), "");
    }

    #[test]
    fn ctrl_enter_numa_celula_so_segue_o_enter_comum() {
        let mut app = App::default();
        app.editor_formula.ativo = true;
        app.editor_formula.origem = Some((0, 0, 0));
        app.edicao = "x".into();
        assert!(!app.preencher_selecao_com_edicao());
    }

    #[test]
    fn alt_seta_lista_valores_distintos_do_bloco_da_coluna() {
        let mut app = App::default();
        for (r, t) in ["Rio", "são paulo", "Rio", "", "Fora"].iter().enumerate() {
            if !t.is_empty() { app.workbook.escrever_celula(0, r as u32, 0, (*t).into()); }
        }
        app.trocar_selecao(3, 0);
        app.abrir_lista_da_coluna();
        assert_eq!(app.lista_coluna, Some(vec![
            "Fora".to_string(), "Rio".to_string(), "são paulo".to_string()]));
        assert!(app.lista_aberta);
    }

    #[test]
    fn autoconclusao_completa_pelo_texto_unico_da_coluna() {
        let mut app = App::default();
        for (r, t) in ["Supermercado", "Padaria", "Salário", "Saldo", "123"].iter().enumerate() {
            app.workbook.escrever_celula(0, r as u32, 0, (*t).into());
        }
        app.trocar_selecao(5, 0);
        assert_eq!(app.completar_valor("sup").as_deref(), Some("Supermercado"));
        assert_eq!(app.completar_valor("Sal"), None, "duas começam assim");
        assert_eq!(app.completar_valor("Salá").as_deref(), Some("Salário"));
        assert_eq!(app.completar_valor("12"), None, "número não completa");
        assert_eq!(app.completar_valor("=Sup"), None);
        assert_eq!(app.completar_valor("Supermercado"), None, "já está inteiro");
        // Digitar direto e Enter: grava o valor completo.
        let _ = app.update(Msg::Digitar("S".into()));
        let _ = app.update(Msg::Editar("Su".into()));
        assert_eq!(app.sugestao_valor.as_ref().map(|(_, c)| c.as_str()), Some("Supermercado"));
        let _ = app.update(Msg::EnviarEditor);
        assert_eq!(app.workbook.aba(0).unwrap().sheet.get_raw(5, 0), "Supermercado");
        // Apagar tira a sugestão: Enter grava o que foi digitado.
        let _ = app.update(Msg::Digitar("P".into()));
        let _ = app.update(Msg::Editar("Pa".into()));
        let _ = app.update(Msg::Editar("P".into()));
        assert!(app.sugestao_valor.is_none());
        let _ = app.update(Msg::EnviarEditor);
        assert_eq!(app.workbook.aba(0).unwrap().sheet.get_raw(6, 0), "P");
        // Esc descarta a sugestão: não volta numa edição seguinte.
        let _ = app.update(Msg::Digitar("Pad".into()));
        assert!(app.sugestao_valor.is_some());
        let _ = app.update(Msg::Cancelar);
        assert!(app.sugestao_valor.is_none());
    }
}
