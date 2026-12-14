//! Recuperação automática, como a do Excel: acabou a luz, travou, o PC
//! desligou — a planilha alterada (mesmo a que nunca foi salva) volta.
//!
//! Enquanto há alteração sem salvar, uma cópia vai para
//! `Documentos/FeatherSheet/Temporarios/Recuperacao/<pid>.fshz` em segundo
//! plano, poucos segundos depois de a pessoa parar de digitar. Ao lado, um
//! `<pid>.json` com o nome do documento e um pulso renovado enquanto o app
//! vive. Salvar, descartar ou fechar normalmente apaga os dois. Na abertura,
//! cópia cujo pulso parou é de uma sessão que morreu: a tela inicial oferece
//! recuperar ou descartar.
use super::*;
use std::time::SystemTime;

/// Espera depois da última edição antes de copiar (não grava no meio da digitação).
const OCIOSO: Duration = Duration::from_secs(3);
/// Intervalo mínimo entre cópias (sobe sozinho para planilhas grandes).
const INTERVALO_MS: u64 = 20_000;
/// O pulso do `.json` é renovado nesse ritmo enquanto o app está aberto.
const PULSO: Duration = Duration::from_secs(10);
/// Sem pulso há mais que isso, a sessão morreu.
const SEM_PULSO_S: u64 = 45;

#[derive(Debug, Clone)]
pub enum Evento {
    Gravada(Result<u64, String>),
    Recuperar(usize),
    Descartar(usize),
}

#[derive(Debug, Clone)]
pub(super) struct Orfa {
    pub fshz: PathBuf,
    pub json: PathBuf,
    pub nome: String,
    pub origem: Option<PathBuf>,
    pub quando: SystemTime,
    pub tamanho: u64,
}

#[derive(Default)]
pub(super) struct Estado {
    pub(super) gravando: bool,
    /// A última gravação do documento falhou: o arquivo não é cópia de nada, a recuperação volta a valer.
    pub(super) gravacao_falhou: bool,
    /// Versões das abas na última cópia: sem mudança, não grava de novo.
    pub(super) versoes: Option<Vec<(u32, u32)>>,
    ultima: Option<Instant>,
    pulso: Option<Instant>,
    custo_ms: u64,
    /// Já avisou que a pasta é grande demais para a cópia de segurança (avisa uma vez).
    avisou_grande: bool,
    /// Cópias de sessões que morreram, oferecidas na tela inicial.
    pub orfas: Vec<Orfa>,
    /// Origem do documento recuperado que está abrindo (vira o nome sugerido).
    pub origem_pendente: Option<Option<PathBuf>>,
    /// A cópia órfã que está abrindo: só sai do disco e da lista quando abrir de verdade.
    pub recuperando: Option<Orfa>,
}

pub(super) fn pasta() -> PathBuf {
    // Os testes nunca tocam na pasta de Documentos da pessoa.
    if cfg!(test) {
        return std::env::temp_dir().join(format!("feathersheet-teste-recuperacao-{}", std::process::id()));
    }
    App::pasta_temporarios().join("Recuperacao")
}
/// Esta sessão: o pid sozinho se repete depois de reiniciar o PC, e a cópia
/// da sessão que morreu seria tomada como "minha" e sobrescrita (#54).
fn sessao() -> &'static str {
    static SESSAO: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    SESSAO.get_or_init(|| {
        let ms = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_millis());
        format!("{}-{ms}", std::process::id())
    })
}
fn minhas() -> (PathBuf, PathBuf) {
    let id = sessao();
    (pasta().join(format!("{id}.fshz")), pasta().join(format!("{id}.json")))
}
fn agora_s() -> u64 {
    SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// As cópias que ficaram de sessões mortas, a mais nova primeiro.
pub(super) fn procurar_orfas() -> Vec<Orfa> {
    let Ok(entradas) = std::fs::read_dir(pasta()) else { return Vec::new() };
    let mut orfas: Vec<Orfa> = entradas.filter_map(Result::ok).filter_map(|e| {
        let json = e.path();
        if json.extension().and_then(|x| x.to_str()) != Some("json") {
            return None;
        }
        // O .json cortado (queda de energia no meio da escrita) não esconde a cópia (#203): vira "Sem título".
        let meta: serde_json::Value = std::fs::read_to_string(&json).ok().and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or(serde_json::Value::Null);
        if meta["sessao"].as_str() == Some(sessao()) {
            return None;
        }
        // Pulso recente: outra janela do FeatherSheet está viva com ela.
        if agora_s().saturating_sub(meta["pulso"].as_u64().unwrap_or(0)) < SEM_PULSO_S {
            return None;
        }
        let fshz = json.with_extension("fshz");
        let dados = std::fs::metadata(&fshz).ok()?;
        Some(Orfa {
            nome: meta["nome"].as_str().unwrap_or(tr!("Sem título")).to_owned(),
            origem: meta["origem"].as_str().map(PathBuf::from),
            quando: dados.modified().unwrap_or(SystemTime::UNIX_EPOCH),
            tamanho: dados.len(),
            fshz, json,
        })
    }).collect();
    orfas.sort_by(|a, b| b.quando.cmp(&a.quando));
    orfas
}

fn apagar(fshz: &Path, json: &Path) {
    let _ = std::fs::remove_file(fshz);
    let _ = std::fs::remove_file(json);
}

impl App {
    /// A cópia órfã que acabou de abrir passa a ser a desta sessão, sem ser apagada (#203): se o mesmo erro
    /// derrubar o app antes da próxima cópia, ela ainda está lá.
    pub(super) fn adotar_orfa(&self, o: &Orfa) {
        let (fshz, _) = minhas();
        if std::fs::rename(&o.fshz, &fshz).is_ok() {
            let _ = std::fs::remove_file(&o.json);
            self.escrever_meta();
        }
    }

    /// A cópia desta sessão não serve mais (salvou, descartou ou trocou de
    /// documento): apaga.
    pub(super) fn descartar_recuperacao(&mut self) {
        let (fshz, json) = minhas();
        apagar(&fshz, &json);
        self.recuperacao.versoes = None;
        self.recuperacao.ultima = None;
    }

    fn escrever_meta(&self) {
        let (_, json) = minhas();
        let meta = serde_json::json!({
            "pid": std::process::id(),
            "sessao": sessao(),
            "nome": self.nome_documento(),
            "origem": self.caminho.as_ref().or(self.origem.as_ref()).map(|p| p.to_string_lossy().to_string()),
            "pulso": agora_s(),
        });
        let _ = std::fs::write(json, meta.to_string());
    }

    /// Chamado a cada pulso de 1 s: grava a cópia quando é hora, renova o
    /// pulso e apaga a cópia quando não há mais o que recuperar.
    pub(super) fn pulso_recuperacao(&mut self) -> Task<Msg> {
        let (fshz, _) = minhas();
        // O "Salvar" desmarca o alterado antes de a gravação terminar: até ela
        // acabar, a cópia é o único lugar com as mudanças.
        if self.salvando { return Task::none(); }
        // Com macro ou cálculo em fundo, `self.workbook` é o espelho vazio: a cópia sairia sem dados.
        if self.macro_rodando.is_some() || self.calculo_rodando.is_some() { return Task::none(); }
        if !self.alterado {
            if self.recuperacao.versoes.is_some() || fshz.exists() {
                self.descartar_recuperacao();
            }
            return Task::none();
        }
        if self.recuperacao.pulso.is_none_or(|p| p.elapsed() >= PULSO) && fshz.exists() {
            self.recuperacao.pulso = Some(Instant::now());
            self.escrever_meta();
        }
        // O modo de captura (prints) mexe na planilha e sai sem "Sair":
        // não deixa cópia órfã na pasta da pessoa.
        let capturando = !cfg!(test) && std::env::var_os("FEATHERSHEET_CAPTURAR").is_some();
        // Com o salvamento automático cobrindo o documento (.fshz salvo), o
        // próprio arquivo é a cópia: gravar outra só dobraria o trabalho.
        let coberto_pelo_auto_salvar = self.config.auto_salvar && !self.recuperacao.gravacao_falhou && !self.arquivo_mudou_no_disco() && self.caminho.as_ref()
            .is_some_and(|p| p.extension().and_then(|e| e.to_str()) == Some("fshz"));
        if capturando || !self.config.recuperacao_automatica || coberto_pelo_auto_salvar
            || self.recuperacao.gravando || self.salvando || self.carregando
            || self.editor_formula.ativo
            || self.assistente_divisao.as_ref().is_some_and(|e| e.conversao_em_andamento())
            || !self.auto_salvar_desde.is_some_and(|t| t.elapsed() >= OCIOSO)
        {
            return Task::none();
        }
        let versoes: Vec<(u32, u32)> = (0..self.workbook.len()).filter_map(|i| self.workbook.aba(i)).map(|a| (a.id, a.versao)).collect();
        if self.recuperacao.versoes.as_ref() == Some(&versoes) {
            return Task::none();
        }
        let celulas = (0..self.workbook.len()).filter_map(|i| self.workbook.aba(i))
            .map(|aba| aba.sheet.len() as u64).fold(0u64, u64::saturating_add);
        if feathersheet_io::backup_policy::grande_demais_para_copia_automatica(celulas) {
            // Sem cópia a pessoa precisa saber: um travamento perde o que não foi salvo.
            if !self.recuperacao.avisou_grande {
                self.recuperacao.avisou_grande = true;
                self.status = tr!("Pasta grande demais para a cópia de segurança automática: salve com Ctrl+S de vez em quando.").into();
            }
            return Task::none();
        }
        let intervalo = feathersheet_io::backup_policy::intervalo_autosave(INTERVALO_MS, self.recuperacao.custo_ms, celulas, false);
        if self.recuperacao.ultima.is_some_and(|t| t.elapsed() < Duration::from_millis(intervalo)) {
            return Task::none();
        }
        if std::fs::create_dir_all(pasta()).is_err() {
            return Task::none();
        }
        self.recuperacao.gravando = true;
        self.recuperacao.ultima = Some(Instant::now());
        self.recuperacao.versoes = Some(versoes);
        self.escrever_meta();
        self.recuperacao.pulso = Some(Instant::now());
        let pasta_wb = feathersheet_io::da_workbook::da_workbook(&self.workbook, self.folha as u32);
        // Pasta com senha: a cópia sai cifrada com a mesma senha (antes ficava sem cópia nenhuma).
        let senha = self.senha_documento.clone();
        Task::perform(async move {
            let inicio = Instant::now();
            tokio::task::spawn_blocking(move || {
                let r = super::documento_operacoes::gravar_retrato(&pasta_wb, &fshz, senha.as_deref());
                // A fotografia e a compressão passam de 2 GB numa pasta de milhões de fórmulas; sem
                // devolver, o processo ficava em 4,6 GB depois da primeira cópia (#136).
                drop(pasta_wb);
                feathersheet_core::paralelismo::devolver_memoria_ao_sistema();
                r
            }).await.unwrap_or_else(|e| Err(e.to_string()))
                .map(|()| inicio.elapsed().as_millis().min(u128::from(u64::MAX)) as u64)
        }, |r| Msg::Recuperacao(Evento::Gravada(r)))
    }

    pub(super) fn evento_recuperacao(&mut self, evento: Evento) -> Task<Msg> {
        match evento {
            Evento::Gravada(r) => {
                self.recuperacao.gravando = false;
                match r {
                    Ok(ms) => {
                        self.recuperacao.custo_ms = ms;
                        // Salvou enquanto a cópia gravava: ela já não serve.
                        if !self.alterado {
                            self.descartar_recuperacao();
                        }
                    }
                    Err(e) => {
                        self.recuperacao.versoes = None;
                        self.monitor.registrar(Nivel::Aviso, tr!("Recuperação"), &trf!("Cópia de recuperação falhou: {e}"));
                    }
                }
                Task::none()
            }
            Evento::Recuperar(i) => {
                if self.carregando {
                    self.status = tr!("Aguarde a planilha em carregamento.").into();
                    return Task::none();
                }
                let Some(o) = self.recuperacao.orfas.get(i).cloned() else { return Task::none() };
                // Abre de onde está (Temporarios/: planilha nova não salva). Nada sai do disco nem
                // da lista antes de abrir: cancelar o "salvar alterações?" mantém a cópia.
                self.recuperacao.origem_pendente = Some(o.origem.clone().or_else(|| Some(PathBuf::from(&o.nome))));
                self.recente_destino = Some(o.fshz.clone());
                self.recuperacao.recuperando = Some(o);
                self.proteger(Pendente::Recente)
            }
            Evento::Descartar(i) => {
                if i < self.recuperacao.orfas.len() {
                    let o = self.recuperacao.orfas.remove(i);
                    apagar(&o.fshz, &o.json);
                }
                Task::none()
            }
        }
    }

    /// Cartão da tela inicial com as planilhas que dá para recuperar.
    pub(super) fn cartao_recuperacao(&self) -> Option<Element<'_, Msg>> {
        if self.recuperacao.orfas.is_empty() {
            return None;
        }
        let mut lista = pelicano::column![
            row![
                feather_ui::icones::icone("refresh", 18.0),
                text(tr!("Planilhas para recuperar")).size(15).font(pelicano::Font { weight: 700, ..Default::default() }),
            ].spacing(8).align(pelicano::Align::Center),
            text(tr!("O FeatherSheet fechou sem salvar estas planilhas. Recupere para continuar de onde parou."))
                .size(12).color(COR_TEXTO_MUTED()),
        ].spacing(8);
        for (i, o) in self.recuperacao.orfas.iter().enumerate() {
            let quando = o.quando.duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_secs());
            lista = lista.push(row![
                feather_ui::icones::icone("table", 18.0),
                pelicano::column![
                    text(o.nome.clone()).size(13),
                    text(trf!("Cópia de {} · {:.1} MB", feathersheet_io::recents::quando(quando * 1000, agora_s() * 1000), o.tamanho as f64 / 1_048_576.0))
                        .size(11).color(COR_TEXTO_MUTED()),
                ].spacing(2).width(Length::FILL),
                button(text(tr!("Descartar")).size(12)).padding([6, 12]).style(estilo_botao_secundario)
                    .on_press(Msg::Recuperacao(Evento::Descartar(i))),
                button(text(tr!("Recuperar")).size(12)).padding([6, 14]).style(estilo_botao_primario)
                    .on_press(Msg::Recuperacao(Evento::Recuperar(i))),
            ].spacing(10).align(pelicano::Align::Center));
        }
        Some(container(lista).padding([14, 18]).width(Length::FILL).style(|_| pelicano::Style {
            background: Some(pelicano::Background::Color(COR_PAINEL_FAIXA())),
            border: pelicano::Border { color: COR_AZUL_ACENTO(), width: 1.0, radius: [10.0; 4] },
            ..Default::default()
        }).into())
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    /// Os testes que usam a cópia desta sessão (`minhas()`) rodam um de cada vez: é o mesmo arquivo para todos.
    fn uma_vez() -> std::sync::MutexGuard<'static, ()> {
        static TRAVA: std::sync::Mutex<()> = std::sync::Mutex::new(());
        TRAVA.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Editar sem salvar grava a cópia (depois da pausa); salvar a apaga.
    #[test]
    fn copia_da_planilha_alterada_e_apagada_ao_salvar() {
        let _vez = uma_vez();
        let mut a = App::default();
        a.config.recuperacao_automatica = true;
        let _ = a.update(Msg::Colar("Nunca salva\t42".into()));
        assert!(a.alterado);
        a.auto_salvar_desde = Some(Instant::now() - Duration::from_secs(10));
        let _ = a.pulso_recuperacao();
        assert!(a.recuperacao.gravando, "começou a cópia");
        let (fshz, json) = minhas();
        let meta: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&json).unwrap()).unwrap();
        assert_eq!(meta["pid"], std::process::id());
        // A gravação em segundo plano (o Task) termina: aqui, à mão.
        std::fs::write(&fshz, b"copia").unwrap();
        let _ = a.evento_recuperacao(Evento::Gravada(Ok(5)));
        assert!(!a.recuperacao.gravando);
        // Sem mudança nova, não grava de novo.
        a.recuperacao.ultima = None;
        let _ = a.pulso_recuperacao();
        assert!(!a.recuperacao.gravando);
        // Salvou (ou descartou): a cópia some.
        a.alterado = false;
        let _ = a.pulso_recuperacao();
        assert!(!fshz.exists() && !json.exists());
    }

    /// Pasta com senha também tem cópia, cifrada com a mesma senha (sem ela, um travamento perdia tudo).
    #[test]
    fn pasta_com_senha_tem_copia_cifrada() {
        let _vez = uma_vez();
        let mut a = App::default();
        a.config.recuperacao_automatica = true;
        a.senha_documento = Some("segredo".into());
        let _ = a.update(Msg::Colar("Com senha\t7".into()));
        a.auto_salvar_desde = Some(Instant::now() - Duration::from_secs(10));
        let _ = a.pulso_recuperacao();
        assert!(a.recuperacao.gravando, "pasta com senha também grava a cópia");
        let (fshz, json) = minhas();
        let pasta_wb = feathersheet_io::da_workbook::da_workbook(&a.workbook, 0);
        super::super::documento_operacoes::gravar_retrato(&pasta_wb, &fshz, Some("segredo")).unwrap();
        let bytes = std::fs::read(&fshz).unwrap();
        assert!(feathersheet_io::xlsx_senha::eh_protegido(&bytes), "a cópia não fica em claro");
        assert!(feathersheet_io::xlsx_senha::decifrar(&bytes, "segredo").is_ok());
        apagar(&fshz, &json);
    }

    /// Salvamento automático num .fshz que não grava (pendrive protegido, disco cheio): sem a cópia de
    /// recuperação, um travamento perdia tudo desde a abertura.
    #[test]
    fn auto_salvar_que_falha_nao_desliga_a_recuperacao() {
        let _vez = uma_vez();
        let mut a = App::default();
        a.config.recuperacao_automatica = true;
        a.config.auto_salvar = true;
        a.caminho = Some(PathBuf::from("/caminho/que/nao/existe/planilha.fshz"));
        let _ = a.update(Msg::Colar("x\t1".into()));
        a.auto_salvar_desde = Some(Instant::now() - Duration::from_secs(10));
        let _ = a.pulso_recuperacao();
        assert!(!a.recuperacao.gravando, "o arquivo salvo é a cópia");
        let _ = a.gravacao_terminou(PathBuf::from("/caminho/que/nao/existe/planilha.fshz"), false, Err("somente leitura".into()));
        let _ = a.pulso_recuperacao();
        assert!(a.recuperacao.gravando, "a gravação falhou: a cópia de recuperação volta");
        let (fshz, json) = minhas();
        apagar(&fshz, &json);
    }

    #[test]
    fn recuperar_adota_a_copia_e_json_cortado_nao_a_esconde() {
        let _vez = uma_vez();
        let p = pasta();
        std::fs::create_dir_all(&p).unwrap();
        let (fshz, json) = (p.join("1-1.fshz"), p.join("1-1.json"));
        std::fs::write(&fshz, b"dados").unwrap();
        std::fs::write(&json, b"{\"nome\": \"Rel").unwrap(); // cortado no meio
        let orfa = procurar_orfas().into_iter().find(|o| o.fshz == fshz).expect("o .json cortado ainda oferece a cópia");
        assert_eq!(orfa.nome, tr!("Sem título"));
        let app = App::default();
        app.adotar_orfa(&orfa);
        assert!(!fshz.exists() && !json.exists());
        assert_eq!(std::fs::read(minhas().0).unwrap(), b"dados", "a cópia continua, agora desta sessão");
        apagar(&minhas().0, &minhas().1);
    }

    #[test]
    fn orfa_so_quando_o_pulso_parou_e_nao_e_desta_sessao() {
        let dir = pasta();
        std::fs::create_dir_all(&dir).unwrap();
        let morta = dir.join("999999991.json");
        let viva = dir.join("999999992.json");
        std::fs::write(dir.join("999999991.fshz"), b"x").unwrap();
        std::fs::write(dir.join("999999992.fshz"), b"x").unwrap();
        std::fs::write(&morta, serde_json::json!({"pid": 999999991u64, "nome": "Orçamento.xlsx", "pulso": agora_s() - 600}).to_string()).unwrap();
        std::fs::write(&viva, serde_json::json!({"pid": 999999992u64, "nome": "Viva.fshz", "pulso": agora_s()}).to_string()).unwrap();
        let orfas = procurar_orfas();
        assert!(orfas.iter().any(|o| o.nome == "Orçamento.xlsx"));
        assert!(!orfas.iter().any(|o| o.nome == "Viva.fshz"), "outra janela aberta não é órfã");
        for o in ["999999991", "999999992"] {
            apagar(&dir.join(format!("{o}.fshz")), &dir.join(format!("{o}.json")));
        }
    }

    /// Depois de reiniciar, o app novo pode ganhar o pid da sessão que morreu.
    #[test]
    fn orfa_com_o_mesmo_pid_de_outra_sessao_e_oferecida() {
        let dir = pasta();
        std::fs::create_dir_all(&dir).unwrap();
        let pid = std::process::id();
        let json = dir.join(format!("{pid}.json"));
        std::fs::write(dir.join(format!("{pid}.fshz")), b"x").unwrap();
        std::fs::write(&json, serde_json::json!({"pid": pid, "nome": "Antes da queda.fshz", "pulso": agora_s() - 600}).to_string()).unwrap();
        assert!(procurar_orfas().iter().any(|o| o.nome == "Antes da queda.fshz"));
        assert_ne!(minhas().1, json, "a cópia desta sessão não cai em cima da órfã");
        apagar(&dir.join(format!("{pid}.fshz")), &json);
    }
}
