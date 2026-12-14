//! Fórmula nova em milhões de linhas (Ctrl+D, alça, MCP) calcula em paralelo noutra thread,
//! como a abertura do arquivo. Sem isso as células calculavam uma a uma ao serem lidas: o
//! índice do `MÍNIMOSES` de 13,7 milhões de linhas travava a janela 16 s, e a dinâmica que lia
//! a coluna passava de 9 GB (28/10/2026). A pasta vai para a thread e volta no fim, como na
//! macro em fundo; enquanto isso a tela mostra o espelho e o aviso.
use super::*;
use std::sync::mpsc;

/// Abaixo disto o cálculo preguiçoso das células visíveis dá conta.
pub(super) const CELULAS_EM_FUNDO: usize = 200_000;

/// Excluir linhas de uma lista filtrada com tantos trechos (ou mais) vai para outra thread.
pub(super) const TRECHOS_EM_FUNDO: usize = 200;

pub(in crate::app) struct CalculoRodando {
    inicio: std::time::Instant,
    recebe: mpsc::Receiver<Workbook>,
    parando: bool,
    /// Para que a pasta foi: calcular, ou um dos trabalhos grandes abaixo.
    tarefa: Tarefa,
}

pub(in crate::app) enum Tarefa {
    Calculo,
    /// Excluir as linhas visíveis de uma lista filtrada.
    Exclusao(ExclusaoEmFundo),
    /// Colar muitas células (#204).
    Colagem { fim: super::edicao_formatacao::FimColagem, resultado: mpsc::Receiver<(Option<u32>, Option<AreaCopiada>)> },
    /// Ctrl+C de muitas células (#204): a cópia volta e vai para a área de transferência.
    Copia { marca: (usize, Rect), celulas: u64, resultado: mpsc::Receiver<Option<AreaCopiada>> },
}

/// O que a janela termina quando a exclusão em fundo devolve a pasta.
pub(in crate::app) struct ExclusaoEmFundo {
    foto: super::desfazer_estrutura::FotoAntes,
    status_ok: String,
    trechos: usize,
    feitos: std::sync::Arc<std::sync::atomic::AtomicUsize>,
    resultado: mpsc::Receiver<super::celulas_dialogo::TrechosAplicados>,
}

impl App {
    /// Depois de escrever `celulas` fórmulas de uma vez: muitas, calcula em fundo.
    pub(in crate::app) fn calcular_se_grande(&mut self, celulas: usize) {
        if celulas >= CELULAS_EM_FUNDO { self.calcular_em_fundo(); }
    }

    pub(in crate::app) fn calcular_em_fundo(&mut self) {
        // Senão o cálculo preguiçoso cobre.
        if !self.pode_trabalhar_em_fundo() { return; }
        let espelho = super::macro_dialogo::em_fundo::espelho_da_pasta(&self.workbook);
        let mut pasta = std::mem::replace(&mut self.workbook, espelho);
        let (envio, recebe) = mpsc::channel();
        std::thread::spawn(move || {
            // Pânico no cálculo não pode levar a pasta embora: ela volta, e o que faltou
            // fica sujo para o cálculo preguiçoso.
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| pasta.calcular_em_paralelo()));
            let _ = envio.send(pasta);
        });
        self.status = tr!("Calculando as fórmulas…").into();
        self.calculo_rodando = Some(CalculoRodando { inicio: std::time::Instant::now(), recebe, parando: false, tarefa: Tarefa::Calculo });
        #[cfg(test)]
        let _ = self.conferir_calculo_em_fundo(true);
    }

    /// Exclui as linhas visíveis (`trechos`) de uma lista filtrada na outra thread; a janela mostra o espelho e
    /// o andamento, e o Ctrl+Z (`foto`, tirada antes) é guardado quando a pasta volta.
    pub(in crate::app) fn excluir_trechos_em_fundo(&mut self, trechos: Vec<(u32, u32)>, foto: super::desfazer_estrutura::FotoAntes, status_ok: String) {
        use std::sync::{atomic::{AtomicUsize, Ordering}, Arc};
        let espelho = super::macro_dialogo::em_fundo::espelho_da_pasta(&self.workbook);
        let mut pasta = std::mem::replace(&mut self.workbook, espelho);
        let (envio, recebe) = mpsc::channel();
        let (envio_r, resultado) = mpsc::channel();
        let feitos = Arc::new(AtomicUsize::new(0));
        let (contador, folha, n) = (Arc::clone(&feitos), self.folha, trechos.len());
        std::thread::spawn(move || {
            // Pânico no meio: a pasta volta assim mesmo, e o Ctrl+Z (a foto) a desfaz inteira.
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| super::celulas_dialogo::aplicar_trechos(
                &mut pasta, folha, false, false, &trechos, &|k| contador.store(k, Ordering::Relaxed))));
            let r = r.unwrap_or(super::celulas_dialogo::TrechosAplicados {
                feitos: contador.load(Ordering::Relaxed), falhou: true, tabela: Ok(()), mescla: Ok(()) });
            let _ = envio_r.send(r);
            let _ = envio.send(pasta);
        });
        self.status = tr!("Excluindo as linhas visíveis…").into();
        self.calculo_rodando = Some(CalculoRodando { inicio: std::time::Instant::now(), recebe, parando: false,
            tarefa: Tarefa::Exclusao(ExclusaoEmFundo { foto, status_ok, trechos: n, feitos, resultado }) });
        #[cfg(test)]
        let _ = self.conferir_calculo_em_fundo(true);
    }

    /// Nada ocupa a pasta (macro, cálculo, gravação, abertura): ela pode ir para outra thread.
    pub(in crate::app) fn pode_trabalhar_em_fundo(&self) -> bool {
        // Gravando: a resposta da gravação seria barrada durante o trabalho. Abrindo (#203): o `Msg::Aberto`.
        !(self.macro_rodando.is_some() || self.calculo_rodando.is_some() || self.salvando || self.recuperacao.gravando || self.carregando)
    }

    /// Leva a pasta para outra thread rodando `trabalho` nela; a janela mostra o espelho até ela voltar.
    fn pasta_para_fundo<T: Send + 'static>(&mut self, trabalho: impl FnOnce(&mut Workbook) -> T + Send + 'static,
        tarefa: impl FnOnce(mpsc::Receiver<T>) -> Tarefa, status: String) {
        let espelho = super::macro_dialogo::em_fundo::espelho_da_pasta(&self.workbook);
        let mut pasta = std::mem::replace(&mut self.workbook, espelho);
        let (envio, recebe) = mpsc::channel();
        let (envio_r, resultado) = mpsc::channel();
        std::thread::spawn(move || {
            // Pânico no meio: a pasta volta assim mesmo (o `resultado` não chega, e a janela avisa).
            if let Ok(r) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| trabalho(&mut pasta))) {
                let _ = envio_r.send(r);
            }
            let _ = envio.send(pasta);
        });
        self.status = status;
        self.calculo_rodando = Some(CalculoRodando { inicio: std::time::Instant::now(), recebe, parando: false, tarefa: tarefa(resultado) });
        #[cfg(test)]
        let _ = self.conferir_calculo_em_fundo(true);
    }

    /// Colagem grande (#204): grava as células na outra thread; a janela termina quando a pasta volta.
    pub(in crate::app) fn colar_em_fundo(&mut self, escrita: super::edicao_formatacao::EscritaColagem, fim: super::edicao_formatacao::FimColagem) {
        let folha = self.folha;
        let celulas = fim.plano.altura * fim.plano.largura;
        self.pasta_para_fundo(move |pasta| {
            let mut escrita = escrita;
            let sem_bloco = super::edicao_formatacao::escrever_colagem(pasta, folha, &escrita);
            (sem_bloco, escrita.copia.take())
        }, |resultado| Tarefa::Colagem { fim, resultado }, trf!("Colando {celulas} células…"));
    }

    /// Ctrl+C grande (#204): monta a cópia na outra thread.
    pub(in crate::app) fn copiar_em_fundo(&mut self, area: Rect, so_visiveis: bool, marca: (usize, Rect)) {
        let folha = self.folha;
        let celulas = u64::from(area.r1 - area.r0 + 1) * u64::from(area.c1 - area.c0 + 1);
        self.pasta_para_fundo(move |pasta| super::documento_operacoes::montar_copia(pasta, folha, area, so_visiveis),
            |resultado| Tarefa::Copia { marca, celulas, resultado }, tr!("Copiando…").into());
    }

    /// `Msg::CalculoPulso`: o cálculo terminou? `esperar` bloqueia até terminar (testes). A cópia em fundo
    /// devolve a tarefa que a põe na área de transferência.
    pub(in crate::app) fn conferir_calculo_em_fundo(&mut self, esperar: bool) -> Task<Msg> {
        let Some(c) = self.calculo_rodando.as_ref() else { return Task::none() };
        let pasta = if esperar { c.recebe.recv().ok() } else { c.recebe.try_recv().ok() };
        let Some(pasta) = pasta else { return Task::none() };
        let segundos = c.inicio.elapsed().as_secs_f32();
        let parou = c.parando;
        let tarefa = self.calculo_rodando.take().map_or(Tarefa::Calculo, |c| c.tarefa);
        self.workbook = pasta;
        self.cache_grade.desenho.clear();
        let x = match tarefa {
            Tarefa::Calculo => None,
            Tarefa::Exclusao(x) => Some(x),
            Tarefa::Colagem { fim, resultado } => {
                match resultado.try_recv() {
                    Ok((sem_bloco, copia)) => {
                        if copia.is_some() { self.area_copiada = copia; }
                        self.concluir_colagem(fim, sem_bloco);
                    }
                    // Pânico no meio: a transação ficou aberta e o Ctrl+Z não a vê; a pasta volta como estava.
                    Err(_) => self.status = tr!("A colagem falhou no meio; confira as células coladas.").into(),
                }
                return Task::none();
            }
            Tarefa::Copia { marca, resultado, .. } => {
                let Some(copia) = resultado.try_recv().ok().flatten() else {
                    self.status = tr!("Não foi possível copiar as células").into();
                    return Task::none();
                };
                let texto = copia.texto.clone();
                self.area_copiada = Some(copia);
                self.marca_copia = Some(marca);
                self.status = trf!("Copiado em {segundos:.1} s.");
                return Task::write_clipboard(texto);
            }
        };
        if let Some(x) = x {
            let r = x.resultado.recv().unwrap_or(super::celulas_dialogo::TrechosAplicados {
                feitos: 0, falhou: true, tabela: Ok(()), mescla: Ok(()) });
            if r.falhou {
                self.status = tr!("Não foi possível alterar a estrutura").into();
                self.guardar_foto_da_estrutura(x.foto, r.feitos > 0);
            } else {
                // Como no caminho da janela (`aplicar_celulas`): o histórico da aba vira a foto.
                if let Some(aba) = self.workbook.aba_mut(self.folha) { aba.sheet.esquecer_historico(); }
                self.alterado = true;
                self.status = match (r.tabela, r.mescla) {
                    (Ok(()), Ok(())) => format!("{} ({segundos:.1} s)", x.status_ok),
                    (Err(e), _) | (_, Err(e)) => trf!("Estrutura alterada; revise: {e}"),
                };
                self.guardar_foto_da_estrutura(x.foto, true);
            }
            self.trocar_selecao(self.linha, self.coluna);
            return Task::none();
        }
        self.status = if parou {
            trf!("Cálculo parado em {segundos:.1} s: o que faltou calcula quando a célula aparecer; Ctrl+Z desfaz o preenchimento.")
        } else { trf!("Fórmulas calculadas em {segundos:.1} s.") };
        self.trocar_selecao(self.linha, self.coluna);
        Task::none()
    }

    /// `Msg::CalculoParar`: termina a fatia em curso e devolve a pasta.
    pub(in crate::app) fn parar_calculo_em_fundo(&mut self) {
        if let Some(c) = self.calculo_rodando.as_mut() {
            c.parando = true;
            feathersheet_core::paralelismo::andamento::pedir_parar();
            self.status = tr!("Parando o cálculo…").into();
        }
    }

    pub(in crate::app) fn sobrepor_calculo_rodando<'a>(&'a self, base: Element<'a, Msg>) -> Element<'a, Msg> {
        let Some(c) = &self.calculo_rodando else { return base };
        let (titulo, linha) = match &c.tarefa {
            Tarefa::Colagem { fim, .. } => { let celulas = fim.plano.altura * fim.plano.largura; (tr!("Colando"), trf!("{celulas} células")) }
            Tarefa::Copia { celulas, .. } => (tr!("Copiando"), trf!("{celulas} células")),
            _ => ("", String::new()),
        };
        if !titulo.is_empty() {
            let corpo = pelicano::column![
                text(trf!("{} s", c.inicio.elapsed().as_secs())).size(28),
                text(linha).size(13),
                text(tr!("A planilha volta quando terminar.")).size(12).color(COR_TEXTO_MUTED()),
            ].spacing(6);
            return self.dialogo(titulo, corpo).icone("copy").largura(420.0).clique_fora_fecha(false).sobre(base);
        }
        if let Tarefa::Exclusao(x) = &c.tarefa {
            let feitos = x.feitos.load(std::sync::atomic::Ordering::Relaxed);
            let corpo = pelicano::column![
                text(trf!("{} s", c.inicio.elapsed().as_secs())).size(28),
                text(trf!("{feitos} de {} trechos de linhas visíveis", x.trechos)).size(13),
                text(tr!("A planilha volta quando terminar; Ctrl+Z desfaz tudo de uma vez.")).size(12).color(COR_TEXTO_MUTED()),
            ].spacing(6);
            return self.dialogo(tr!("Excluindo as linhas visíveis"), corpo)
                .icone("trash").largura(420.0).clique_fora_fecha(false).sobre(base);
        }
        let (feito, total) = feathersheet_core::paralelismo::andamento::agora();
        let milhoes = |n: u64| format!("{:.1}", n as f64 / 1e6).replace('.', ",");
        let corpo = pelicano::column![
            text(trf!("{} s", c.inicio.elapsed().as_secs())).size(28),
            text(trf!("{} de {} milhões de células · {} núcleos", milhoes(feito), milhoes(total),
                feathersheet_core::paralelismo::nucleos())).size(13),
            text(if c.parando { tr!("Parando… o que faltou calcula quando a célula aparecer.") }
                else { tr!("A planilha volta assim que as contas terminarem. Menos núcleos: Configurações → Desempenho.") })
                .size(12).color(COR_TEXTO_MUTED()),
        ].spacing(6);
        self.dialogo(tr!("Calculando as fórmulas"), corpo)
            .icone("math-function")
            .largura(420.0)
            .clique_fora_fecha(false)
            .primario(tr!("Parar"), (!c.parando).then_some(Msg::CalculoParar))
            .sobre(base)
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    /// Abrindo um arquivo, nem cálculo nem macro em fundo começam (#203): o `Msg::Aberto` seria barrado.
    #[test]
    fn abrindo_nao_comeca_calculo_nem_macro_em_fundo() {
        let mut app = App::default();
        app.carregando = true;
        app.calcular_em_fundo();
        assert!(app.calculo_rodando.is_none());
        app.rodar_macro_em_fundo(super::super::historico_macros::GatilhoMacro::manual("t"), "M", "1", super::super::macro_dialogo::em_fundo::DepoisDaMacro::Editor);
        assert!(app.macro_rodando.is_none(), "{}", app.status);
    }

    /// #204: Ctrl+C e Ctrl+V acima de `CELULAS_EM_FUNDO` vão para outra thread; chega tudo, a cópia rica
    /// volta (a segunda colagem ainda desloca a fórmula) e um Ctrl+Z desfaz a colagem inteira.
    #[test]
    fn copiar_e_colar_grandes_vao_para_fundo_e_um_desfazer_volta() {
        let mut app = App::default();
        let n = CELULAS_EM_FUNDO as u32 / 2 + 5;
        app.workbook.aba_mut(0).unwrap().sheet.gravar_bloco_literais(0, 0,
            (0..n).map(|r| vec![r.to_string(), format!("t{r}")]).collect());
        app.workbook.escrever_celula(0, 0, 2, "=A1*2".into());
        app.linha = 0; app.coluna = 0; app.fim_selecao = (n - 1, 2);
        let _ = app.update(Msg::Copiar);
        assert!(app.calculo_rodando.is_none(), "o teste espera a pasta voltar");
        assert!(app.status.starts_with("Copiado"), "foi para fundo: {}", app.status);
        let texto = app.area_copiada.as_ref().map(|c| c.texto.clone()).expect("cópia");
        assert_eq!(texto.lines().count(), n as usize);
        app.linha = 0; app.coluna = 4; app.fim_selecao = (0, 4);
        let _ = app.update(Msg::Colar(texto.clone()));
        assert!(app.calculo_rodando.is_none());
        assert!(app.status.contains("células coladas"), "{}", app.status);
        let s = &app.workbook.aba(0).unwrap().sheet;
        assert_eq!(s.get_raw(n - 1, 4), (n - 1).to_string());
        assert_eq!(s.get_raw(n - 1, 5), format!("t{}", n - 1));
        assert_eq!(s.get_raw(0, 6), "=E1*2", "a fórmula andou com o destino");
        assert!(app.area_copiada.is_some(), "a cópia rica voltou com a pasta");
        let _ = app.update(Msg::Desfazer);
        let s = &app.workbook.aba(0).unwrap().sheet;
        assert!(s.get_raw(n - 1, 4).is_empty() && s.get_raw(0, 6).is_empty(), "um Ctrl+Z desfaz tudo");
        assert_eq!(s.get_raw(n - 1, 0), (n - 1).to_string(), "a origem ficou");
    }

    #[test]
    fn preencher_muitas_formulas_calcula_em_fundo_e_devolve_a_pasta() {
        let mut app = App::default();
        // De 1 a 7: critério 0 não usa o índice do MÍNIMOSES e varreria a coluna por linha.
        let n = CELULAS_EM_FUNDO as u32 + 10;
        app.workbook.aba_mut(0).unwrap().sheet.gravar_bloco_literais(0, 0,
            (0..n).map(|r| vec![(r % 7 + 1).to_string()]).collect());
        app.workbook.escrever_celula(0, 0, 1, "=MÍNIMOSES(A:A;A:A;A1)+1".into());
        app.linha = 0; app.coluna = 1; app.fim_selecao = (n - 1, 1);
        let _ = app.update(Msg::Preencher(DirecaoPreenchimento::Baixo));
        assert!(app.calculo_rodando.is_none(), "o teste espera a pasta voltar");
        assert!(app.status.contains("calculadas"), "{}", app.status);
        assert!(!app.workbook.calculo_pendente(0, n - 1, 1), "a última linha já veio calculada");
        assert_eq!(app.workbook.valor(0, n - 1, 1), feathersheet_core::Value::Number(((n - 1) % 7 + 2) as f64));
    }
}
