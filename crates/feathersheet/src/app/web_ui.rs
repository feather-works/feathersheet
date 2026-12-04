//! Respostas que chegam depois (#187): o motor anota a pergunta (`Assincronos::pedir`) e a célula mostra
//! #CALCULANDO!; aqui o pulso pega as pendentes, busca na rede fora da janela (`spawn_blocking`), passa o texto
//! por `feathersheet_io::web::interpretar` e devolve ao motor, que recalcula quem pediu.
//!
//! Também as funções criadas por macro (`sheet.defineFunction`, a `Function` do VBA convertida): com as macros
//! ativadas, os nomes vão ao motor (`definir_funcoes_externas`) e `=DOBRO(A1)` pergunta `macro:DOBRO` + argumentos;
//! a resposta sai de `feathersheet_macros::chamar_funcao`, também fora da janela.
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
    /// Respostas que chegaram com a pasta fora (cálculo ou macro em fundo).
    chegadas: Vec<(u32, String, Resposta)>,
    /// O código das macros que criam funções, para esquecer as respostas quando ele muda.
    codigo_funcoes: String,
}

/// Pode ir ao ar agora? A web espera o "Ativar conteúdo"; a macro só existe com as macros ativadas.
fn liberada(chave: &str, bloqueado: bool) -> bool {
    !bloqueado || chave.starts_with("macro:")
}

/// O retorno da função da macro como valor da célula; lista de listas derrama.
fn resposta_de_json(j: serde_json::Value) -> Resposta {
    use feathersheet_core::celulas::values::Value;
    use serde_json::Value as J;
    fn valor(j: &J) -> Value {
        match j {
            J::Null => Value::Empty,
            J::Bool(b) => Value::Bool(*b),
            J::Number(n) => n.as_f64().map_or(Value::Empty, Value::Number),
            J::String(t) => Value::Text(t.clone()),
            outro => Value::Text(outro.to_string()),
        }
    }
    match j {
        J::Array(linhas) if linhas.iter().all(J::is_array) && !linhas.is_empty() => Resposta::Matriz(
            linhas.iter().map(|l| l.as_array().map(|l| l.iter().map(valor).collect()).unwrap_or_default()).collect()),
        J::Array(itens) if !itens.is_empty() => Resposta::Matriz(vec![itens.iter().map(valor).collect()]),
        outro => Resposta::Valor(valor(&outro)),
    }
}

/// O resultado da consulta derramado: o cabeçalho na primeira linha.
fn resposta_de_tabela(t: feathersheet_core::consulta::query::Tabela) -> Resposta {
    use feathersheet_core::celulas::values::Value;
    if t.cabecalho.is_empty() { return Resposta::Valor(Value::Empty); }
    let mut linhas = vec![t.cabecalho.into_iter().map(Value::Text).collect::<Vec<_>>()];
    linhas.extend(t.linhas);
    Resposta::Matriz(linhas)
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
        for (id, chave, r) in std::mem::take(&mut self.web.chegadas) { self.web_aplicar(id, &chave, r); }
        self.registrar_funcoes_macro();
        for i in 0..self.workbook.len() {
            let Some(aba) = self.workbook.aba(i) else { continue };
            if !aba.sheet.assincronos.borrow().tem_pendentes() { continue; }
            let novas = aba.sheet.assincronos.borrow_mut().tomar_pendentes();
            let id = aba.id;
            self.web.fila.extend(novas.into_iter().map(|chave| (id, chave)));
        }
        // `=CONSULTA("nome")`: a fonte é a própria pasta (ou a cópia guardada), nada vai à rede.
        // shortcut: roda na thread da janela, como o Atualizar tudo; consulta sobre aba enorme trava enquanto roda — levar para fora junto com ele.
        let (consultas, resto): (VecDeque<_>, VecDeque<_>) = std::mem::take(&mut self.web.fila).into_iter().partition(|(_, k)| k.starts_with("consulta:"));
        self.web.fila = resto;
        for (id, chave) in consultas {
            let r = self.resultado_da_salva(&chave["consulta:".len()..], 0).map_or_else(Resposta::falha, resposta_de_tabela);
            self.web_aplicar(id, &chave, r);
        }
        let mut tarefas = Vec::new();
        while self.web.no_ar < NO_AR {
            let bloqueado = self.web.bloqueado;
            let Some(pos) = self.web.fila.iter().position(|(_, k)| liberada(k, bloqueado)) else { break };
            let Some((id, chave)) = self.web.fila.remove(pos) else { break };
            // A função da macro: o código do módulo que a cria (o motor só pergunta pelo nome que demos a ele).
            let codigo = chave.strip_prefix("macro:").and_then(|resto| resto.split_once('\u{0}')).and_then(|(nome, _)| {
                self.macro_catalogo.macros.iter().find(|m| feathersheet_macros::nomes_de_funcoes(&m.code).iter().any(|n| n == nome))
                    .map(|m| m.code.clone())
            });
            self.web.no_ar += 1;
            tarefas.push(Task::perform(
                async move {
                    let k = chave.clone();
                    let r = tokio::task::spawn_blocking(move || {
                        if let Some((nome, args)) = k.strip_prefix("macro:").and_then(|r| r.split_once('\u{0}')) {
                            return match codigo {
                                Some(c) => feathersheet_macros::chamar_funcao(&c, nome, args).map_or_else(Resposta::falha, resposta_de_json),
                                None => Resposta::falha(trf!("A função {nome} não existe mais nas macros")),
                            };
                        }
                        match url_da_chave(&k).map(buscar) {
                            Some(Ok(texto)) => feathersheet_io::web::interpretar(&k, &texto),
                            Some(Err(e)) => Resposta::falha(e),
                            None => Resposta::falha(tr!("pergunta desconhecida")),
                        }
                    }).await.unwrap_or_else(|e| Resposta::falha(e.to_string()));
                    (id, chave, r)
                },
                |(id, chave, r)| Msg::Web(Evento::Chegou(id, chave, r)),
            ));
        }
        Task::batch(tarefas)
    }

    /// Com as macros ativadas, as funções que elas criam valem na fórmula; código mudado, respostas esquecidas.
    fn registrar_funcoes_macro(&mut self) {
        let modulos: Vec<&feather_macros::Macro> = if self.macros_bloqueadas { Vec::new() } else {
            self.macro_catalogo.macros.iter().filter(|m| m.code.contains("defineFunction(")).collect()
        };
        let codigo: String = modulos.iter().map(|m| m.code.as_str()).collect::<Vec<_>>().join("\u{0}");
        let nomes: Vec<String> = modulos.iter().flat_map(|m| feathersheet_macros::nomes_de_funcoes(&m.code)).collect();
        self.workbook.definir_funcoes_externas(nomes);
        if codigo != self.web.codigo_funcoes {
            self.web.codigo_funcoes = codigo;
            for i in 0..self.workbook.len() {
                let Some(aba) = self.workbook.aba(i) else { continue };
                let quem = aba.sheet.assincronos.borrow_mut().esquecer("macro:");
                aba.sheet.sujar_celulas(&quem);
            }
            self.cache_grade.desenho.clear();
        }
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
                    self.web.chegadas.push((id, chave, r));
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

    /// Os nomes da pasta que se chamam como função, para o autocompletar: LAMBDA com nome e função de macro.
    pub(super) fn nomes_chamaveis(&self) -> Vec<String> {
        let mut v: Vec<String> = self.workbook.nomes_formula().into_iter()
            .filter(|n| n.formula.trim_start_matches('=').trim_start().to_uppercase().starts_with("LAMBDA(")).map(|n| n.nome).collect();
        v.extend(self.workbook.funcoes_externas.iter().cloned());
        v.sort();
        v.dedup();
        v
    }

    /// Há buscas no ar ou esperando a vez (o pulso rápido segue até acabar).
    pub(super) fn web_ocupada(&self) -> bool {
        self.web.no_ar > 0 || !self.web.chegadas.is_empty() || self.web.fila.iter().any(|(_, k)| liberada(k, self.web.bloqueado))
    }

    /// Faixa "Este arquivo busca dados na Web", no desenho da faixa dos vínculos.
    pub(in crate::app) fn view_faixa_web(&self) -> Element<'_, Msg> {
        if !self.web.bloqueado || self.web.faixa_fechada || !self.web.fila.iter().any(|(_, k)| url_da_chave(k).is_some()) {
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

    #[test]
    fn funcao_de_macro_vale_na_formula_so_com_macros_ativadas() {
        use feathersheet_core::celulas::values::Value;
        let mut app = App::default();
        app.macro_catalogo.macros.push(feather_macros::Macro {
            name: "Modulo1".into(), auto: false,
            code: "function Dobro(x) { return x * 2; }\nsheet.defineFunction(\"DOBRO\", Dobro);".into(),
        });
        app.macros_bloqueadas = true;
        app.workbook.escrever_celula(0, 0, 0, "21".into());
        app.workbook.escrever_celula(0, 0, 1, "=DOBRO(A1)".into());
        let _ = app.pulso_web();
        assert!(matches!(app.workbook.valor(0, 0, 1), Value::Error(_)), "desativadas: #NOME?");
        app.macros_bloqueadas = false;
        let _ = app.pulso_web();
        let _ = app.workbook.valor(0, 0, 1);
        let _ = app.pulso_web();
        assert_eq!(app.web.no_ar, 1, "a macro não espera o Ativar conteúdo da web");
        let (id, chave) = (app.workbook.aba(0).unwrap().id, "macro:DOBRO\u{0}[21]".to_string());
        let r = feathersheet_macros::chamar_funcao(&app.macro_catalogo.macros[0].code, "DOBRO", "[21]").map(resposta_de_json).unwrap();
        let _ = app.evento_web(Evento::Chegou(id, chave, r));
        assert_eq!(app.workbook.valor(0, 0, 1), Value::Number(42.0));
    }
}
