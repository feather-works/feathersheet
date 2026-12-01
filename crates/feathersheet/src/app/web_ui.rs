//! Respostas que chegam depois (#187): o motor anota a pergunta (`Assincronos::pedir`) e a célula mostra
//! #CALCULANDO!; aqui o pulso pega as pendentes, busca na rede fora da janela (`spawn_blocking`), passa o texto
//! por `feathersheet_io::web::interpretar` e devolve ao motor, que recalcula quem pediu.
//!
//! Arquivo aberto do disco não busca nada até "Ativar conteúdo" na faixa (como o aviso de segurança do Excel):
//! uma planilha recebida não manda pedido a um endereço sem o usuário saber.
use super::*;
use feathersheet_core::planilha::assincrono::Resposta;
use std::collections::VecDeque;

/// Buscas ao mesmo tempo; o resto espera na fila.
const NO_AR: usize = 8;
/// Resposta maior que isto vira erro em vez de encher a memória.
const TETO: u64 = 64 * 1024 * 1024;

#[derive(Debug, Clone)]
pub enum Evento {
    /// A resposta da pergunta `chave` da aba de id `aba`.
    Chegou(u32, String, Resposta),
    Ativar,
    /// Tique enquanto há busca no ar (a pergunta nova também é vista no pulso de 1 s).
    Pulso,
    FaixaFechar,
}

#[derive(Default)]
pub(crate) struct Estado {
    /// Aberto do disco e ainda sem "Ativar conteúdo".
    bloqueado: bool,
    faixa_fechada: bool,
    /// (aba, chave) esperando a vez ou a permissão.
    fila: VecDeque<(u32, String)>,
    no_ar: usize,
}

/// O endereço da pergunta (`web:texto:URL`, `web:dados:URL\0sep`, `web:json:URL\0caminho`).
fn url_da_chave(chave: &str) -> Option<&str> {
    let resto = ["web:texto:", "web:dados:", "web:json:"].iter().find_map(|p| chave.strip_prefix(p))?;
    Some(resto.split('\u{0}').next().unwrap_or(resto))
}

fn buscar(url: &str) -> Result<String, String> {
    use std::io::Read;
    let endereco = reqwest::Url::parse(url.trim()).map_err(|e| trf!("URL inválida: {e}"))?;
    if !matches!(endereco.scheme(), "http" | "https") {
        return Err(tr!("A fonte Web precisa usar http:// ou https://").into());
    }
    let cliente = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(25))
        .redirect(reqwest::redirect::Policy::limited(3))
        .build().map_err(|e| trf!("Erro no cliente Web: {e}"))?;
    let resposta = cliente.get(endereco).send()
        .and_then(reqwest::blocking::Response::error_for_status)
        .map_err(|e| trf!("Não foi possível obter dados da Web: {e}"))?;
    let mut bytes = Vec::new();
    resposta.take(TETO + 1).read_to_end(&mut bytes).map_err(|e| trf!("Falha ao baixar os dados: {e}"))?;
    if bytes.len() as u64 > TETO {
        return Err(trf!("A resposta da Web passa de {} MB; baixe o arquivo e use Obter dados ▸ De arquivo.", TETO >> 20));
    }
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

impl App {
    /// A pasta veio do disco: a rede espera o "Ativar conteúdo".
    pub(super) fn web_novo_documento(&mut self, do_disco: bool) {
        self.web = Estado { bloqueado: do_disco, ..Default::default() };
    }

    /// Pulso: pega as perguntas novas de cada aba e põe as buscas no ar.
    pub(super) fn pulso_web(&mut self) -> Task<Msg> {
        // Pasta em outra thread (cálculo ou macro em fundo): a da janela é o espelho.
        if self.calculo_rodando.is_some() || self.macro_rodando.is_some() { return Task::none(); }
        for i in 0..self.workbook.len() {
            let Some(aba) = self.workbook.aba(i) else { continue };
            if !aba.sheet.assincronos.borrow().tem_pendentes() { continue; }
            let novas = aba.sheet.assincronos.borrow_mut().tomar_pendentes();
            let id = aba.id;
            for chave in novas {
                if url_da_chave(&chave).is_some() {
                    self.web.fila.push_back((id, chave));
                } else {
                    // shortcut: função de macro na fórmula ainda não roda (item 3c do RUMO-0.5.0); até lá, erro dizendo.
                    let r = Resposta::falha(tr!("Função de macro ainda não calcula dentro da fórmula"));
                    self.web_aplicar(id, &chave, r);
                }
            }
        }
        if self.web.bloqueado { return Task::none(); }
        let mut tarefas = Vec::new();
        while self.web.no_ar < NO_AR {
            let Some((id, chave)) = self.web.fila.pop_front() else { break };
            self.web.no_ar += 1;
            let url = url_da_chave(&chave).unwrap_or_default().to_string();
            tarefas.push(Task::perform(
                async move {
                    let k = chave.clone();
                    let r = tokio::task::spawn_blocking(move || match buscar(&url) {
                        Ok(texto) => feathersheet_io::web::interpretar(&k, &texto),
                        Err(e) => Resposta::falha(e),
                    }).await.unwrap_or_else(|e| Resposta::falha(e.to_string()));
                    (id, chave, r)
                },
                |(id, chave, r)| Msg::Web(Evento::Chegou(id, chave, r)),
            ));
        }
        Task::batch(tarefas)
    }

    fn web_aplicar(&mut self, id: u32, chave: &str, r: Resposta) {
        let Some(aba) = self.workbook.indice_do_id(id).and_then(|i| self.workbook.aba(i)) else { return };
        let quem = aba.sheet.assincronos.borrow_mut().resolver(chave, r);
        aba.sheet.sujar_celulas(&quem);
        self.cache_grade.desenho.clear();
    }

    pub(super) fn evento_web(&mut self, evento: Evento) -> Task<Msg> {
        match evento {
            Evento::Chegou(id, chave, r) => {
                self.web.no_ar = self.web.no_ar.saturating_sub(1);
                // Chegou durante um cálculo em fundo: a pasta de verdade está fora; pergunta de novo depois.
                if self.calculo_rodando.is_some() || self.macro_rodando.is_some() {
                    self.web.fila.push_back((id, chave));
                    return Task::none();
                }
                self.web_aplicar(id, &chave, r);
                self.pulso_web()
            }
            Evento::Ativar => {
                self.web.bloqueado = false;
                self.pulso_web()
            }
            Evento::Pulso => self.pulso_web(),
            Evento::FaixaFechar => { self.web.faixa_fechada = true; Task::none() }
        }
    }

    /// Há buscas no ar ou esperando a vez (o pulso rápido segue até acabar).
    pub(super) fn web_ocupada(&self) -> bool {
        self.web.no_ar > 0 || (!self.web.bloqueado && !self.web.fila.is_empty())
    }

    /// Faixa "Este arquivo busca dados na Web", no desenho da faixa dos vínculos.
    pub(in crate::app) fn view_faixa_web(&self) -> Element<'_, Msg> {
        if !self.web.bloqueado || self.web.faixa_fechada || self.web.fila.is_empty() {
            return Space::new(0.0, 0.0).into();
        }
        container(
            row![
                feather_ui::icones::icone_traco("alert-triangle", 16.),
                text(tr!("Este arquivo busca dados na Web. Ative só se você confia na origem do arquivo."))
                    .size(12.5).width(Length::FILL),
                button(text(tr!("Ativar conteúdo")).size(12))
                    .padding([5, 12])
                    .style(estilo_botao_primario)
                    .on_press(Msg::Web(Evento::Ativar)),
                feather_ui::formatacao::dica(
                    button(feather_ui::icones::icone_traco("x", 14.))
                        .padding([5, 7])
                        .style(estilo_botao_pequeno(false))
                        .on_press(Msg::Web(Evento::FaixaFechar)),
                    tr!("Fechar aviso"),
                ),
            ]
            .spacing(10)
            .align(pelicano::Align::Center),
        )
        .padding([6, 12])
        .width(Length::FILL)
        .style(|_: &pelicano::Theme| pelicano::Style {
            background: Some(pelicano::Background::Color(COR_AZUL_FUNDO())),
            border: pelicano::Border { color: COR_BORDA_SUAVE(), width: 1., ..Default::default() },
            ..Default::default()
        })
        .into()
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn endereco_sai_da_chave() {
        assert_eq!(url_da_chave("web:texto:https://a.test/x"), Some("https://a.test/x"));
        assert_eq!(url_da_chave("web:json:https://a.test\u{0}dados.itens"), Some("https://a.test"));
        assert_eq!(url_da_chave("macro:DOBRO\u{0}[1]"), None);
    }

    #[test]
    fn arquivo_do_disco_so_busca_depois_de_ativar() {
        let mut app = App::default();
        app.web_novo_documento(true);
        app.workbook.escrever_celula(0, 0, 0, "=BUSCARTEXTO(\"https://exemplo.test\")".into());
        let _ = app.workbook.valor(0, 0, 0);
        let _ = app.pulso_web();
        assert_eq!(app.web.fila.len(), 1, "fica na fila");
        assert_eq!(app.web.no_ar, 0, "nada no ar sem Ativar");
        assert!(!app.web_ocupada());
        // A resposta chega e a célula sai do #CALCULANDO!.
        let id = app.workbook.aba(0).unwrap().id;
        let chave = app.web.fila.pop_front().unwrap().1;
        let _ = app.evento_web(Evento::Chegou(id, chave, Resposta::Valor(feathersheet_core::celulas::values::Value::Text("oi".into()))));
        assert_eq!(app.workbook.valor(0, 0, 0), feathersheet_core::celulas::values::Value::Text("oi".into()));
    }
}
