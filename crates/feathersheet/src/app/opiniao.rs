//! Ajuda ▸ Enviar opinião…: a tela comum da suíte (`feather_ui::opiniao`). O app só abre o rascunho no
//! programa de e-mail ou no navegador; quem envia é a pessoa, e nada sai sozinho.
use super::*;
use feather_ui::opiniao::{self, Acao, Opiniao};

pub(super) struct Estado {
    tela: Opiniao,
    /// O que aconteceu com o último botão, no subtítulo (a tela inicial não tem barra de status).
    aviso: String,
}

impl App {
    pub(super) fn abrir_opiniao(&mut self) {
        self.menu_aberto = false;
        // Pedida de novo com a tela aberta: fica o que a pessoa já escreveu.
        self.opiniao.get_or_insert_with(|| Estado { tela: Opiniao::nova("FeatherSheet", env!("CARGO_PKG_VERSION"), "feathersheet"), aviso: String::new() });
    }

    /// Na abertura sem arquivo: pergunta uma vez só. Com boas-vindas, novidades ou planilhas para
    /// recuperar na tela, esta abertura não conta e a pergunta fica para uma próxima.
    pub(super) fn perguntar_opiniao(&mut self) {
        if !self.em_tela_inicio || !self.recuperacao.orfas.is_empty()
            || self.janelas.aberta(Auxiliar::PrimeirosPassos) || self.janelas.aberta(Auxiliar::Novidades) { return; }
        let perguntar = opiniao::ao_abrir(&mut self.config.aberturas);
        self.config.gravar();
        if perguntar { self.abrir_opiniao(); }
    }

    pub(super) fn evento_opiniao(&mut self, evento: opiniao::Msg) -> Task<Msg> {
        let Some(estado) = &mut self.opiniao else { return Task::none(); };
        match estado.tela.atualizar(evento) {
            Acao::Nada => {}
            Acao::Fechar => self.opiniao = None,
            Acao::Abrir(url) => estado.aviso = match link_ui::abrir_no_sistema(&url) {
                Ok(()) => tr!("Rascunho aberto. Se nada apareceu, use Copiar texto.").into(),
                Err(e) => e,
            },
            Acao::Copiar(texto) => {
                estado.aviso = tr!("Copiado para a área de transferência.").into();
                return Task::write_clipboard(texto);
            }
        }
        Task::none()
    }

    pub(super) fn sobrepor_opiniao<'a>(&'a self, base: Element<'a, Msg>) -> Element<'a, Msg> {
        let Some(estado) = &self.opiniao else { return base; };
        let mut d = estado.tela.dialogo(Msg::Opiniao).topo(self.topo_dialogo());
        if self.tamanho_principal.height > 0.0 { d = d.altura_janela(self.tamanho_principal.height); }
        if self.tamanho_principal.width > 0.0 { d = d.largura_janela(self.tamanho_principal.width); }
        if !estado.aviso.is_empty() { d = d.subtitulo(estado.aviso.clone()); }
        d.sobre(base)
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn pergunta_uma_vez_so_e_nunca_por_cima_de_outra_tela() {
        let mut app = App::default();
        // Aberto com arquivo: não conta.
        app.perguntar_opiniao();
        assert_eq!(app.config.aberturas, 0);
        app.em_tela_inicio = true;
        app.config.aberturas = opiniao::ABERTURA_DA_PERGUNTA - 1;
        // Novidades na tela: adia sem perder a vez.
        let _ = app.alternar(Auxiliar::Novidades);
        app.perguntar_opiniao();
        assert!(app.opiniao.is_none());
        let _ = app.janelas.fechar_tipo::<Msg>(Auxiliar::Novidades);
        app.perguntar_opiniao();
        assert!(app.opiniao.is_some());
        app.opiniao = None;
        app.perguntar_opiniao();
        assert!(app.opiniao.is_none(), "uma vez só");
    }

    #[test]
    fn menu_abre_copia_avisa_e_esc_fecha() {
        let mut app = App::default();
        let acao = menu_nativo::Acao { id: "openOpiniao".into(), args: vec![] };
        let msg = app.evento_menu(&acao).unwrap();
        let _ = app.update(msg);
        let _ = app.update(Msg::Opiniao(opiniao::Msg::Nota(2)));
        let _ = app.update(Msg::Opiniao(opiniao::Msg::Copiar));
        assert!(!app.opiniao.as_ref().unwrap().aviso.is_empty());
        let _ = app.update(Msg::OpiniaoAbrir);
        assert!(!app.opiniao.as_ref().unwrap().aviso.is_empty(), "pedir de novo não recomeça");
        let id = WindowId::MAIN;
        app.janelas.principal = Some(id);
        for em_inicio in [true, false] {
            app.em_tela_inicio = em_inicio;
            let _: Element<'_, Msg> = app.view(id);
        }
        // Com a tela aberta a tecla não chega à célula; o Esc vem do campo de texto.
        let _ = app.update(Msg::Teclado(id, keyboard::Key::Character("x".into()), Default::default()));
        assert_eq!(app.edicao, "");
        let _ = app.update(Msg::TecladoNoCampo(id, keyboard::Key::Named(keyboard::key::Named::Escape), Default::default()));
        assert!(app.opiniao.is_none());
    }

    #[test]
    fn textos_da_tela_tem_traducao() {
        use crate::idioma::{dicionario_de, Lingua};
        for l in [Lingua::En, Lingua::Es, Lingua::Fr] {
            for t in opiniao::TEXTOS.iter().chain(&["Enviar opinião…"]) {
                assert!(dicionario_de(l).contains_key(*t), "{} sem {t:?}", l.codigo());
            }
        }
    }
}
