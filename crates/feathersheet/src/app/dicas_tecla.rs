//! Dicas de tecla, como no Excel (KeyTips): Alt e solta mostra uma letra em cada aba da faixa (ou em cada
//! ícone do trilho, na barra lateral); a letra abre a aba e mostra letras nos botões dela; a letra do botão
//! executa o comando. Esc volta um nível. As letras dos comandos saem dos nomes, sem repetir na mesma aba
//! (única: a inicial; repetida: duas letras), e ficam guardadas ao entrar no nível, junto com o comando.
use super::*;
use std::cell::RefCell;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Nivel { Abas, Comandos }

#[derive(Default)]
pub struct Dicas {
    pub nivel: Option<Nivel>,
    pub digitado: String,
    /// Letra, chave e comando de cada botão da aba aberta. A chave separa botões de mesmo nome (o "A → Z"
    /// de "Classificar intervalo" e o de "Classificar página"); na faixa, é o próprio nome.
    pub comandos: Vec<(String, String, Msg)>,
    /// Ligada só enquanto `entrar_comandos` monta a faixa para saber os botões: nome, chave e comando.
    pub coleta: RefCell<Option<Vec<(String, String, Msg)>>>,
    /// Alt apertado sem outra tecla junto: ao soltar, liga as dicas.
    pub alt_sozinho: bool,
}

/// Letras das abas: as do Excel em português (em inglês, as do Excel em inglês).
fn letra_da_aba(aba: AbaFaixa, ingles: bool) -> &'static str {
    use AbaFaixa::*;
    match (aba, ingles) {
        (Inicio, false) => "C", (Inicio, true) => "H",
        (Inserir, false) => "T", (Inserir, true) => "N",
        (Desenhar, _) => "J",
        (Layout, _) => "P",
        (Formulas, false) => "U", (Formulas, true) => "M",
        (Dados, false) => "S", (Dados, true) => "A",
        (Revisao, _) => "R",
        (Exibir, false) => "K", (Exibir, true) => "W",
        (Macros, _) => "L",
        (Ferramentas, _) => "E",
        (Tabela, _) => "JT",
        (Dinamica, _) => "JD",
        (Minigrafico, _) => "JM",
        (EditarForma, _) => "JF",
    }
}

/// Só letras, sem acento, em maiúsculas.
fn letras(nome: &str) -> Vec<char> {
    nome.chars().filter_map(|c| {
        let c = match c.to_lowercase().next()? {
            'á' | 'à' | 'â' | 'ã' => 'a', 'é' | 'ê' => 'e', 'í' => 'i', 'ó' | 'ô' | 'õ' => 'o', 'ú' | 'ü' => 'u', 'ç' => 'c',
            c => c,
        };
        c.is_ascii_alphanumeric().then(|| c.to_ascii_uppercase())
    }).collect()
}

/// Uma dica por nome, sem que uma seja começo de outra: inicial única fica sozinha; inicial repetida ganha
/// uma segunda letra do nome (ou um número).
pub(super) fn atribuir(nomes: &[String]) -> Vec<String> {
    let iniciais: Vec<Option<char>> = nomes.iter().map(|n| letras(n).first().copied()).collect();
    let conta = |c: char| iniciais.iter().filter(|i| **i == Some(c)).count();
    let mut usadas: Vec<String> = Vec::new();
    let mut saida = Vec::with_capacity(nomes.len());
    for (n, ini) in nomes.iter().zip(&iniciais) {
        let Some(ini) = *ini else { saida.push(String::new()); continue };
        let dica = if conta(ini) == 1 { ini.to_string() } else {
            let resto = letras(n);
            // Iniciais das outras palavras primeiro (Formatar Células → FC), depois as letras do nome.
            let palavras: Vec<char> = n.split_whitespace().skip(1).filter_map(|p| letras(p).first().copied()).collect();
            palavras.into_iter().chain(resto.into_iter().skip(1)).chain('1'..='9')
                .map(|c| format!("{ini}{c}")).find(|d| !usadas.contains(d)).unwrap_or_default()
        };
        usadas.push(dica.clone());
        saida.push(dica);
    }
    saida
}

/// O selo da letra: quadradinho escuro, letra branca, como o do Excel.
fn selo<'a>(letra: &str) -> Element<'a, Msg> {
    container(text(letra.to_owned()).size(10.5).font(super::menu_principal::negrito()).color(pelicano::Color::WHITE))
        .padding([1, 4]).style(|_| pelicano::Style {
            background: Some(pelicano::Background::Color(pelicano::Color::rgb8(45, 45, 48))),
            border: pelicano::Border { color: pelicano::Color::rgb8(200, 200, 200), width: 1.0, radius: [3.0; 4] },
            ..Default::default()
        }).into()
}

/// O elemento com o selo embaixo, no meio (sem mudar o tamanho dele).
fn sobrepor<'a>(el: Element<'a, Msg>, letra: &str) -> Element<'a, Msg> {
    stack![el, container(selo(letra)).width(Length::FILL).height(Length::FILL)
        .align_x(pelicano::Align::Center).align_y(pelicano::Align::End)].fit_base().into()
}

/// O contorno roxo do botão que a IA acionou, a mesma cor da marca na grade.
fn contornar_ia(el: Element<'_, Msg>) -> Element<'_, Msg> {
    stack![el, container(Space::new(Length::FILL, Length::FILL)).width(Length::FILL).height(Length::FILL).style(|_| pelicano::Style {
        border: pelicano::Border { color: crate::grade::ROXO_IA, width: 2.0, radius: [5.0; 4] },
        ..Default::default()
    })].fit_base().into()
}

impl App {
    fn ingles(&self) -> bool { self.config.idioma != "pt-BR" }

    /// As abas da faixa que aparecem agora (as contextuais só quando valem), com a letra de cada uma.
    fn abas_com_letra(&self) -> Vec<(AbaFaixa, &'static str)> {
        use AbaFaixa::*;
        let mut v = vec![Inicio, Inserir, Desenhar, Layout, Formulas, Dados, Revisao, Exibir, Macros, Ferramentas];
        if tabelas::sob_celula(&self.workbook, self.folha, self.linha, self.coluna).is_some() { v.push(Tabela); }
        if self.dinamica_na_faixa() { v.push(Dinamica); }
        if self.minigrafico_na_celula().is_some() { v.push(Minigrafico); }
        if self.tem_forma_selecionada() { v.push(EditarForma); }
        v.into_iter().map(|a| (a, letra_da_aba(a, self.ingles()))).collect()
    }

    /// Letra do botão Menu (Arquivo no Excel).
    fn letra_do_menu(&self) -> &'static str { if self.ingles() { "F" } else { "A" } }

    /// Na barra lateral: Menu e os menus do trilho, com letras pelos nomes.
    fn trilho_com_letra(&self) -> Vec<(Option<usize>, String)> {
        let mut nomes = vec![tr!("Menu").to_string()];
        nomes.extend(menu_nativo::catalogo().menus.iter().map(|m| crate::idioma::tr(&m.titulo).to_string()));
        let letras = atribuir(&nomes);
        letras.into_iter().enumerate().map(|(i, l)| (i.checked_sub(1), l)).collect()
    }

    /// A IA acabou de acionar o botão desta mensagem?
    pub(super) fn acionado_pela_ia(&self, msg: Option<&Msg>) -> bool {
        self.botao_ia.as_ref().zip(msg).is_some_and(|((m, _), msg)| *m == format!("{msg:?}"))
    }

    /// Botão de comando com selo (no nível dos comandos) ou só anotado (enquanto se monta a lista).
    pub(super) fn com_dica<'a>(&self, el: Element<'a, Msg>, nome: &str, msg: Option<&Msg>) -> Element<'a, Msg> {
        self.com_dica_em(el, nome, nome, msg)
    }

    /// Como `com_dica`, com uma chave própria para botões de mesmo nome em lugares diferentes.
    pub(super) fn com_dica_em<'a>(&self, el: Element<'a, Msg>, nome: &str, chave: &str, msg: Option<&Msg>) -> Element<'a, Msg> {
        if let Some(coleta) = self.dicas.coleta.borrow_mut().as_mut() {
            if let Some(m) = msg { coleta.push((nome.to_owned(), chave.to_owned(), m.clone())); }
            return el;
        }
        let el = if self.acionado_pela_ia(msg) { contornar_ia(el) } else { el };
        if self.dicas.nivel != Some(Nivel::Comandos) { return el; }
        match self.dicas.comandos.iter().find(|(l, c, _)| c == chave && l.starts_with(&self.dicas.digitado)) {
            Some((letra, _, _)) => sobrepor(el, letra),
            None => el,
        }
    }

    /// A aba da faixa com o selo (no nível das abas).
    pub(super) fn com_dica_aba<'a>(&self, el: Element<'a, Msg>, aba: AbaFaixa) -> Element<'a, Msg> {
        if self.dicas.nivel != Some(Nivel::Abas) { return el; }
        let letra = letra_da_aba(aba, self.ingles());
        if letra.starts_with(&self.dicas.digitado) { sobrepor(el, letra) } else { el }
    }

    /// O botão Menu com o selo (no nível das abas).
    pub(super) fn com_dica_menu<'a>(&self, el: Element<'a, Msg>) -> Element<'a, Msg> {
        if self.dicas.nivel != Some(Nivel::Abas) || !self.dicas.digitado.is_empty() { return el; }
        sobrepor(el, self.letra_do_menu())
    }

    /// Ícone do trilho com o selo (`None` = Menu).
    pub(super) fn com_dica_trilho<'a>(&self, el: Element<'a, Msg>, menu: Option<usize>) -> Element<'a, Msg> {
        if self.dicas.nivel != Some(Nivel::Abas) { return el; }
        match self.trilho_com_letra().into_iter().find(|(m, _)| *m == menu) {
            Some((_, l)) if l.starts_with(&self.dicas.digitado) => sobrepor(el, &l),
            _ => el,
        }
    }

    fn lateral_ativa(&self) -> bool { self.config.barra_lateral && !self.faixa_micro() }

    /// Monta a aba aberta (ou o painel da barra lateral) só para anotar os botões e dar letra a cada um.
    fn entrar_comandos(&mut self) {
        *self.dicas.coleta.borrow_mut() = Some(Vec::new());
        if self.lateral_ativa() {
            if let lateral::AbaLateral::Menu(i) = self.aba_lateral {
                if let Some(menu) = menu_nativo::catalogo().menus.get(i) { let _ = self.cartoes_do_menu(i, &menu.itens); }
            }
        } else { let _ = self.montar_grupos_faixa(); }
        let mut vistos: Vec<(String, String, Msg)> = Vec::new();
        for (n, c, m) in self.dicas.coleta.borrow_mut().take().unwrap_or_default() {
            if !n.trim().is_empty() && !vistos.iter().any(|(_, v, _)| *v == c) { vistos.push((n, c, m)); }
        }
        let nomes: Vec<String> = vistos.iter().map(|(n, _, _)| n.clone()).collect();
        self.dicas.comandos = atribuir(&nomes).into_iter().zip(vistos)
            .filter(|(l, _)| !l.is_empty()).map(|(l, (_, c, m))| (l, c, m)).collect();
        self.dicas.nivel = Some(Nivel::Comandos);
        self.dicas.digitado.clear();
    }

    pub(super) fn fechar_dicas(&mut self) {
        self.dicas.nivel = None;
        self.dicas.digitado.clear();
        self.dicas.comandos.clear();
    }

    /// Alt solto sem outra tecla: liga (ou desliga) as dicas.
    pub(super) fn alt_solto(&mut self) {
        if !std::mem::take(&mut self.dicas.alt_sozinho) { return; }
        if self.dicas.nivel.is_some() { self.fechar_dicas(); return; }
        if self.faixa_micro() && !self.config.barra_lateral { return; }
        self.dicas.nivel = Some(Nivel::Abas);
        self.dicas.digitado.clear();
    }

    /// Tecla com as dicas ligadas: `Some` quando as dicas a consumiram.
    pub(super) fn tecla_dicas(&mut self, key: &keyboard::Key, mods: keyboard::Modifiers) -> Option<Task<Msg>> {
        let nivel = self.dicas.nivel?;
        use keyboard::key::Named;
        match key {
            keyboard::Key::Named(Named::Alt | Named::Shift | Named::Control) => return None,
            keyboard::Key::Named(Named::Escape) => {
                if nivel == Nivel::Comandos { self.dicas.nivel = Some(Nivel::Abas); self.dicas.digitado.clear(); }
                else { self.fechar_dicas(); }
                return Some(Task::none());
            }
            keyboard::Key::Named(Named::Backspace) if !self.dicas.digitado.is_empty() => {
                self.dicas.digitado.pop();
                return Some(Task::none());
            }
            keyboard::Key::Character(c) if !mods.control() && !mods.alt() && !mods.logo() => {
                let tentativa = format!("{}{}", self.dicas.digitado, letras(c).into_iter().collect::<String>());
                return Some(self.digitar_dica(nivel, tentativa));
            }
            _ => { self.fechar_dicas(); return None; }
        }
    }

    fn digitar_dica(&mut self, nivel: Nivel, tentativa: String) -> Task<Msg> {
        match nivel {
            Nivel::Abas if self.lateral_ativa() => {
                let trilho = self.trilho_com_letra();
                if let Some((menu, _)) = trilho.iter().find(|(_, l)| *l == tentativa) {
                    return match *menu {
                        None => { self.fechar_dicas(); self.update(Msg::Menu) }
                        Some(i) => {
                            if !(self.lateral_aberta && self.aba_lateral == lateral::AbaLateral::Menu(i)) {
                                let _ = self.update(Msg::Lateral(lateral::AbaLateral::Menu(i)));
                            }
                            self.entrar_comandos();
                            Task::none()
                        }
                    };
                }
                if trilho.iter().any(|(_, l)| l.starts_with(&tentativa)) { self.dicas.digitado = tentativa; }
            }
            Nivel::Abas => {
                if tentativa == self.letra_do_menu() { self.fechar_dicas(); return self.update(Msg::Menu); }
                let abas = self.abas_com_letra();
                if let Some((aba, _)) = abas.iter().find(|(_, l)| *l == tentativa) {
                    if self.faixa_ativa != *aba || self.config.faixa_recolhida { let _ = self.update(Msg::AbaFaixa(*aba)); }
                    self.entrar_comandos();
                    return Task::none();
                }
                if abas.iter().any(|(_, l)| l.starts_with(&tentativa)) { self.dicas.digitado = tentativa; }
            }
            Nivel::Comandos => {
                if let Some((_, _, msg)) = self.dicas.comandos.iter().find(|(l, _, _)| *l == tentativa) {
                    let msg = msg.clone();
                    self.fechar_dicas();
                    return self.update(msg);
                }
                if self.dicas.comandos.iter().any(|(l, _, _)| l.starts_with(&tentativa)) { self.dicas.digitado = tentativa; }
            }
        }
        Task::none()
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn letras_nao_se_repetem_nem_comecam_outra() {
        let nomes: Vec<String> = ["Colar", "Copiar", "Recortar", "Negrito", "Formatar Células", "Formatar como Tabela", "Ítálico", "Classificar"]
            .iter().map(|s| s.to_string()).collect();
        let d = atribuir(&nomes);
        assert_eq!(d[3], "N", "inicial única fica sozinha");
        assert_eq!(d[4], "FC");
        assert_eq!(d[6], "I", "sem acento");
        for (i, a) in d.iter().enumerate() {
            for (j, b) in d.iter().enumerate() {
                if i != j { assert!(!b.starts_with(a.as_str()), "{a} é começo de {b}"); }
            }
        }
    }

    #[test]
    fn alt_mostra_as_abas_letra_abre_e_executa() {
        let mut app = App::default();
        app.config.idioma = "pt-BR".into();
        app.dicas.alt_sozinho = true;
        app.alt_solto();
        assert_eq!(app.dicas.nivel, Some(Nivel::Abas));
        let k = |c: &str| keyboard::Key::Character(c.into());
        let _ = app.tecla_dicas(&k("s"), keyboard::Modifiers::default());
        assert_eq!(app.faixa_ativa, AbaFaixa::Dados);
        assert_eq!(app.dicas.nivel, Some(Nivel::Comandos));
        assert!(!app.dicas.comandos.is_empty(), "a aba Dados tem botões com letra");
        // Esc volta às abas; Esc de novo fecha.
        let esc = keyboard::Key::Named(keyboard::key::Named::Escape);
        let _ = app.tecla_dicas(&esc, keyboard::Modifiers::default());
        assert_eq!(app.dicas.nivel, Some(Nivel::Abas));
        let _ = app.tecla_dicas(&esc, keyboard::Modifiers::default());
        assert_eq!(app.dicas.nivel, None);
        // Uma letra de comando executa: Página Inicial ▸ Negrito.
        app.dicas.alt_sozinho = true;
        app.alt_solto();
        let _ = app.tecla_dicas(&k("c"), keyboard::Modifiers::default());
        let (letra, _, _) = app.dicas.comandos.first().cloned().expect("a Página Inicial tem botões com letra");
        for c in letra.chars() { let _ = app.tecla_dicas(&k(&c.to_string()), keyboard::Modifiers::default()); }
        assert_eq!(app.dicas.nivel, None, "o comando fecha as dicas");
        // Barra lateral: as letras vão para o trilho e o painel.
        app.config.barra_lateral = true;
        app.dicas.alt_sozinho = true;
        app.alt_solto();
        let editar = app.trilho_com_letra().into_iter().find(|(m, _)| *m == Some(1)).map(|(_, l)| l).unwrap();
        for c in editar.chars() { let _ = app.tecla_dicas(&k(&c.to_string()), keyboard::Modifiers::default()); }
        assert_eq!(app.aba_lateral, lateral::AbaLateral::Menu(1));
        assert_eq!(app.dicas.nivel, Some(Nivel::Comandos));
        assert!(app.dicas.comandos.iter().any(|(_, n, _)| n == tr!("Desfazer")), "{:?}", app.dicas.comandos.iter().map(|c| &c.1).collect::<Vec<_>>());
        // Dados: os dois "A → Z" (intervalo e página) têm letras e chaves diferentes.
        let _ = app.tecla_dicas(&keyboard::Key::Named(keyboard::key::Named::Escape), keyboard::Modifiers::default());
        let dados = app.trilho_com_letra().into_iter().find(|(m, _)| *m == Some(5)).map(|(_, l)| l).unwrap();
        for c in dados.chars() { let _ = app.tecla_dicas(&k(&c.to_string()), keyboard::Modifiers::default()); }
        let az: Vec<_> = app.dicas.comandos.iter().filter(|(_, c, _)| c.starts_with("A → Z")).collect();
        assert_eq!(az.len(), 2, "{:?}", app.dicas.comandos.iter().map(|c| &c.1).collect::<Vec<_>>());
        assert_ne!(az[0].0, az[1].0);
    }
}
