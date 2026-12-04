//! Monitor F12. A janela inteira (memória, CPU, console, gráfico) é do
//! `feather_ui::monitor`; aqui o FeatherSheet só entrega o que é dele: o
//! diário do motor no console e as métricas do documento.
use super::{App, Msg};
use feather_ui::monitor::{Metricas, Nivel};
use pelicano::Element;

/// "2 × Controle ActiveX — aba Vendas".
pub(super) fn descrever(x: &feathersheet_io::xlsx_read::nao_convertidos::NaoConvertido) -> String {
    match &x.aba {
        Some(a) => format!("{} × {} — {} {a}", x.quantos, tr!(x.o_que), tr!("aba")),
        None => format!("{} × {}", x.quantos, tr!(x.o_que)),
    }
}

impl App {
    /// Métricas que o motor anotou (abrir, desfazer…) vão para o Console.
    pub(super) fn recolher_diario_motor(&mut self) {
        for linha in crate::vigia::recolher() {
            self.monitor.registrar(Nivel::Aviso, "Tela", &linha);
        }
        for (modelo, linha) in feathersheet_core::diario::recolher_com_modelo() {
            let linha = match modelo {
                Some(modelo) => crate::idioma::traduzir_formatado(modelo, linha),
                None => linha,
            };
            self.monitor.registrar(Nivel::Info, tr!("Motor"), &linha);
        }
        // Diagnóstico da caneta (FEATHERSHEET_CANETA_DIAG=1): eventos crus
        // da camada e do XInput2. Também no terminal, para o usuário mandar.
        for linha in feather_ui::caneta::recolher_diagnostico() {
            if super::desenhar::diagnostico_no_terminal() {
                println!("{linha}");
            }
            self.monitor.registrar(Nivel::Info, tr!("Caneta"), &linha);
        }
    }

    pub(super) fn view_monitor(&self) -> Element<'_, Msg> {
        let celulas: usize = (0..self.workbook.len())
            .filter_map(|i| self.workbook.aba(i))
            .map(|a| a.sheet.len())
            .sum();
        let mut linhas = vec![
            (tr!("Documento").into(), self.nome_documento()),
            (tr!("Estado").into(), if self.alterado { tr!("Alterações não salvas") } else { tr!("Salvo") }.into()),
            (tr!("Operação").into(), if self.carregando { tr!("Importando planilha") } else { tr!("Pronto") }.into()),
        ];
        linhas.extend(self.linhas_nao_convertidas());
        let mut cartoes = vec![
            (tr!("Abas").into(), self.workbook.len().to_string(), tr!("No documento atual").into()),
            (tr!("Células ocupadas").into(), celulas.to_string(), tr!("Dados e fórmulas").into()),
        ];
        linhas.extend(self.linhas_por_aba());
        // MEM-10: o Monitor do sistema (GNOME) mostra a residente menos a compartilhada (`RssAnon`);
        // a "Memória em uso" da aba Memória é o `VmRSS`, que soma bibliotecas, fontes e o driver de vídeo.
        if let (Some(propria), Some(rss)) = (campo_status_kb("RssAnon:"), campo_status_kb("VmRSS:")) {
            let mb = |kb: u64| format!("{:.0} MB", kb as f64 / 1024.0);
            cartoes.push((tr!("Memória própria").into(), mb(propria), tr!("O mesmo número do Monitor do sistema").into()));
            linhas.push((tr!("Bibliotecas e fontes compartilhadas").into(),
                trf!("{} (a diferença entre a Memória em uso e o Monitor do sistema)", mb(rss.saturating_sub(propria)))));
        }
        let metricas = Metricas {
            cartoes,
            linhas,
            ocupado: self.carregando.then(|| tr!("Importação em andamento").into()),
        };
        self.monitor.view(metricas, Msg::MonitorEvento)
    }

    /// Uma linha por tipo do que o .xlsx/.xlsm aberto tem e não foi convertido (por aba).
    /// O que o .xlsx/.xlsm aberto tem e não foi convertido; `None` se não é Excel.
    /// Guardado por caminho e data do arquivo (salvar por cima muda a lista).
    pub(super) fn nao_convertidos_do_arquivo(&self) -> Option<Result<Vec<feathersheet_io::xlsx_read::nao_convertidos::NaoConvertido>, String>> {
        let c = self.caminho.as_ref().filter(|c| {
            c.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("xlsx") || e.eq_ignore_ascii_case("xlsm"))
        })?;
        let data = std::fs::metadata(c).and_then(|m| m.modified()).ok();
        let mut cache = self.nao_convertidos.borrow_mut();
        if cache.as_ref().map(|(p, d, _)| (p, *d)) != Some((c, data)) {
            // shortcut: lê o arquivo de novo (F12 ou Ctrl+S); se ficar lento em arquivo grande, guardar na importação.
            use feathersheet_io::xlsx_senha::{decifrar, eh_protegido};
            let lista = std::fs::read(c).map_err(|e| e.to_string())
                .and_then(|b| match &self.senha_documento {
                    Some(senha) if eh_protegido(&b) => decifrar(&b, senha).map_err(|e| format!("{e:?}")),
                    _ => Ok(b),
                })
                .and_then(feathersheet_io::xlsx_read::nao_convertidos::nao_convertidos);
            *cache = Some((c.clone(), data, lista));
        }
        cache.as_ref().map(|(_, _, l)| l.clone())
    }

    /// Uma linha por aba, como Revisão ▸ Estatísticas da pasta do Excel: células, fórmulas e a última célula (Ctrl+End).
    // shortcut: conta as fórmulas avulsas a cada quadro com o F12 aberto; se pesar em aba com milhões delas, guardar a conta.
    fn linhas_por_aba(&self) -> Vec<(String, String)> {
        (0..self.workbook.len()).filter_map(|i| self.workbook.aba(i)).map(|aba| {
            let s = &aba.sheet;
            let formulas = s.formulas.size() as usize + s.cells.values().filter(|c| c.formula.is_some()).count();
            let u = s.used_rect();
            let ultima = if s.is_empty() { "—".to_owned() } else { feathersheet_core::celulas::refs::cell_name(u.r1, u.c1) };
            (s.name.clone(), trf!("{} células, {} fórmulas, última célula {}", s.len(), formulas, ultima))
        }).collect()
    }

    /// Uma linha por tipo do que o .xlsx/.xlsm aberto tem e não foi convertido (por aba).
    fn linhas_nao_convertidas(&self) -> Vec<(String, String)> {
        let rotulo = || tr!("Não convertido do Excel").to_owned();
        match self.nao_convertidos_do_arquivo() {
            None => Vec::new(),
            Some(Err(e)) => vec![(rotulo(), e)],
            Some(Ok(lista)) if lista.is_empty() => vec![(rotulo(), tr!("Nada encontrado").into())],
            Some(Ok(lista)) => lista.iter().map(|x| (rotulo(), descrever(x))).collect(),
        }
    }
}

/// Um campo em KiB do `/proc/self/status` (Linux; nos outros sistemas, `None`).
fn campo_status_kb(nome: &str) -> Option<u64> {
    std::fs::read_to_string("/proc/self/status").ok()?
        .lines().find_map(|l| l.strip_prefix(nome))?
        .split_whitespace().next()?.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::EventoMonitor;

    #[test]
    fn monitor_renderiza_as_tres_abas() {
        let mut app = App::default();
        for aba in 0..3 {
            let _ = app.update(Msg::MonitorEvento(EventoMonitor::Aba(aba)));
            let _view = app.view_monitor();
        }
    }

    #[test]
    fn metricas_dizem_celulas_formulas_e_ultima_celula_de_cada_aba() {
        let mut app = App::default();
        app.workbook.escrever_celula(0, 0, 0, "1".into());
        app.workbook.escrever_celula(0, 4, 2, "=A1*2".into());
        let linhas = app.linhas_por_aba();
        assert_eq!(linhas.len(), app.workbook.len());
        assert!(linhas[0].1.contains("2 células, 1 fórmulas, última célula C5"), "{:?}", linhas[0]);
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn memoria_propria_e_a_do_monitor_do_sistema() {
        // MEM-10: a própria (RssAnon, o número do GNOME) é parte da residente (VmRSS).
        let (propria, rss) = (campo_status_kb("RssAnon:").unwrap(), campo_status_kb("VmRSS:").unwrap());
        assert!(propria > 0 && propria <= rss, "{propria} {rss}");
    }

    #[test]
    fn periodo_20_40_80_e_alterado_sem_modificar_a_planilha() {
        let mut app = App::default();
        let nomes = app.workbook.nomes();
        for n in [20, 40, 80] {
            let _ = app.update(Msg::MonitorEvento(EventoMonitor::AlternarAmostras));
            assert!(app.monitor.menu_amostras_aberto());
            drop(app.view_monitor());
            let _ = app.update(Msg::MonitorEvento(EventoMonitor::Amostras(n)));
            assert_eq!(app.monitor.amostras(), n);
        }
        assert_eq!(app.workbook.nomes(), nomes);
        assert!(!app.alterado);
    }

    #[test]
    fn console_recebe_log_real_de_macro_e_repeticao() {
        let mut app = App::default();
        app.macro_visual.documento = "modulo:teste".into();
        app.macro_codigo =
            pelicano::Content::with_text("log('mensagem de teste');");
        let _ = app.update(Msg::MacroExecutar);
        let _ = app.update(Msg::MacroExecutar);
        assert_eq!(
            app.monitor.console.registros()
                .filter(|r| r.origem == "Macros" && r.mensagem.contains("mensagem de teste"))
                .count(),
            2
        );
        let _ = app.update(Msg::Aberto(Err("Falha após pausar rolagem".into())));
        assert!(app.monitor.console.registros().last().unwrap().mensagem.contains("pausar rolagem"));
    }

    #[test]
    fn console_recebe_erros_repetidos_sem_f12_aberto() {
        let mut app = App::default();
        let erro = "Arquivo ZIP corrompido".to_owned();
        let _ = app.update(Msg::Aberto(Err(erro.clone())));
        let _ = app.update(Msg::Aberto(Err(erro)));
        assert_eq!(app.monitor.console.erros(), 2);
        let _ = app.update(Msg::MonitorEvento(EventoMonitor::Limpar));
        assert_eq!(app.monitor.console.registros().count(), 0);
    }
}
