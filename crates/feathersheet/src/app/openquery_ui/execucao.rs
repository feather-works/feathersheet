//! Execução de consultas gravadas. Preserva o vínculo ao destino e relê a
//! origem na atualização. Só modifica o retângulo que a consulta criou.
use super::*;

impl App {
    /// A fonte de uma consulta gravada (origem, área, tabela), relida da pasta.
    /// `Consulta: nome` (Referenciar) é o resultado de outra consulta gravada.
    /// `previa`: a aba de origem grande vem só nas primeiras linhas (o editor) e o
    /// quarto valor é o total de linhas dela; sem `previa`, vem inteira (executar).
    fn fonte_da_salva(&self, dados: &serde_json::Value, profundidade: u8, previa: bool) -> Result<(String, Rect, Tabela, Option<usize>), String> {
        let Some((nome, area)) = registro::origem(dados) else {
            // Consultas legadas TS podem não possuir a referência da
            // origem. É possível editá-las a partir do snapshot,
            // mas não sobrescrever o resultado sem a área gerada.
            let fonte = registro::fonte_snapshot(dados)?;
            let area = Rect::new(0, 0, fonte.linhas.len() as u32, fonte.cabecalho.len().saturating_sub(1) as u32);
            return Ok((tr!("Consulta salva").into(), area, fonte, None));
        };
        if nome.starts_with("Arquivo: ") || nome.starts_with("Pasta: ") || nome.starts_with("Web: ") || nome.starts_with("Banco: ") || nome == "Entrada manual" {
            // Arquivo grande (#172): a pasta guarda só o cabeçalho. O editor abre vazio para
            // "Reimportar arquivo"; executar sem o arquivo daria um resultado vazio.
            if registro::fonte_grande(dados) && !previa {
                return Err(tr!("A fonte desta consulta é grande e fica fora da pasta (arquivo ou banco de dados): abra a consulta e use Reimportar arquivo ou Reler o banco para ler de novo.").into());
            }
            // Arquivo importado: reabre o snapshot salvo. Atualizar
            // arquivo externo exige reimportação explícita, nunca
            // leitura silenciosa de caminho arbitrário no disco.
            return Ok((nome, area, registro::fonte_snapshot(dados)?, None));
        }
        if let Some(outra) = nome.strip_prefix("Consulta: ") {
            let tabela = self.resultado_da_salva(outra, profundidade + 1)?;
            return Ok((nome.clone(), area, tabela, None));
        }
        let indice = self.workbook.indice_por_nome(&nome).ok_or_else(|| {
            trf!("A origem '{nome}' foi removida; a consulta não pode ser atualizada")
        })?;
        if previa {
            let (tabela, total) = super::ler_previa(&self.workbook, indice, area.clone())?;
            return Ok((nome, area, tabela, total));
        }
        let tabela = ler_tabela(&self.workbook, indice, area.clone())?;
        Ok((nome, area, tabela, None))
    }

    /// As fontes adicionais (juntar, acrescentar) de uma consulta gravada. "Consulta: X" (mesclar com
    /// outra consulta, como no Power Query importado) é o resultado de X, calculado agora.
    fn fontes_extra_da_salva(&self, dados: &serde_json::Value, profundidade: u8) -> Result<HashMap<String, Tabela>, String> {
        let mut fontes = HashMap::new();
        for nome in registro::fontes_extra(dados) {
            if let Some(outra) = nome.strip_prefix("Consulta: ") {
                let tabela = self.resultado_da_salva(outra, profundidade + 1)?;
                fontes.insert(nome, tabela);
                continue;
            }
            if nome.starts_with("Arquivo: ") {
                let tabela = registro::fonte_de_arquivo(dados, &nome)?;
                fontes.insert(nome, tabela);
                continue;
            }
            let (indice, area) = if let Some(tabela) = nome.strip_prefix("Tabela: ") {
                tabelas_existentes(&self.workbook).into_iter()
                    .find(|(_, n, _)| n == tabela)
                    .map(|(i, _, a)| (i, a))
                    .ok_or_else(|| trf!("A tabela adicional '{tabela}' não existe mais"))?
            } else {
                // Compatibilidade com consultas antigas que mesclavam abas.
                let indice = self.workbook.indice_por_nome(&nome).ok_or_else(|| {
                    trf!("A fonte adicional '{nome}' não existe mais")
                })?;
                let area = self.workbook.aba(indice).ok_or(tr!("Aba indisponível"))?.sheet.used_rect();
                (indice, area)
            };
            fontes.insert(nome, ler_tabela(&self.workbook, indice, area)?);
        }
        Ok(fontes)
    }

    /// O resultado de uma consulta gravada pelo nome, sem abrir o editor (a fonte
    /// de quem a referencia).
    pub(in crate::app) fn resultado_da_salva(&self, nome: &str, profundidade: u8) -> Result<Tabela, String> {
        if profundidade > 8 {
            return Err(trf!("A consulta '{nome}' referencia a si mesma (ou uma cadeia longa demais)"));
        }
        let salva = registro::listar(&self.workbook)?.into_iter()
            .find(|s| s.dados["nome"].as_str() == Some(nome))
            .ok_or_else(|| trf!("A consulta referenciada '{nome}' não existe mais"))?;
        let (_, _, fonte, _) = self.fonte_da_salva(&salva.dados, profundidade, false)?;
        let passos = json_passos::ler(&serde_json::to_string(&salva.dados["passos"]).map_err(|e| e.to_string())?)?;
        executar_query_limitado(fonte, &passos, &self.fontes_extra_da_salva(&salva.dados, profundidade)?, u64::MAX)
    }

    pub(super) fn abrir_consulta_salva(&mut self, id: &str) -> bool {
        let resultado = (|| -> Result<Estado, String> {
            let salva = registro::buscar(&self.workbook, id)?;
            let (origem_aba, origem, fonte, previa_de) = self.fonte_da_salva(&salva.dados, 0, true)?;
            let mut estado = Estado::novo(fonte, origem_aba, origem);
            estado.previa_de = previa_de;
            estado.linhas_fora = registro::fonte_grande(&salva.dados);
            estado.nome = salva.dados["nome"].as_str().unwrap_or(tr!("Consulta")).into();
            estado.edicao = Some(id.to_owned());
            estado.destino_modo = match salva.dados["destino"]["modo"].as_str() {
                Some("apenas_conexao") => DestinoModo::ApenasConexao,
                Some("aba_atual") => DestinoModo::AbaAtual,
                _ => DestinoModo::NovaAba,
            };
            let texto = serde_json::to_string(&salva.dados["passos"])
                .map_err(|e| e.to_string())?;
            estado.passos = json_passos::ler(&texto)?;
            estado.etapas_info = registro::etapas_info(&salva.dados);
            estado.fontes = self.fontes_extra_da_salva(&salva.dados, 0)?;
            estado.registrar_passos();
            // A consulta gravada abre sem Ctrl+Z para "nenhuma etapa".
            estado.esquecer_historico();
            if let Some(url) = estado.origem_aba.strip_prefix("Web: ") {
                estado.url_web = url.to_owned();
            }
            if !estado.erro.is_empty() { return Err(estado.erro); }
            estado.salvas = registro::listar(&self.workbook)?.into_iter()
                .filter_map(|salva| Some((
                    salva.dados["id"].as_str()?.to_string(),
                    salva.dados["nome"].as_str()?.to_string(),
                ))).collect();
            Ok(estado)
        })();
        match resultado {
            Ok(estado) => {
                self.openquery = Some(estado);
                self.contexto = None;
                self.menu_aberto = false;
                self.status = tr!("FeatherQuery: consulta carregada para edição").into();
                true
            }
            Err(erro) => {
                if let Some(editor) = self.openquery.as_mut() { editor.erro = erro.clone(); }
                self.status = erro;
                false
            }
        }
    }

    /// Apenas conexão: guarda receita e snapshot sem criar/modificar
    /// células da grade. O registro mora numa aba existente para que a
    /// serialização FSHZ continue no contrato Sheet.oq do TypeScript.
    /// Duplicar: a consulta gravada `id` copiada como conexão (sem escrever células);
    /// "Fechar e Carregar Para…" escolhe depois onde ela vai.
    pub(super) fn duplicar_consulta(&mut self, id: &str) -> Result<String, String> {
        let original = registro::buscar(&self.workbook, id)?;
        let novo_id = registro::proximo_id(&self.workbook)?;
        let nomes: Vec<String> = registro::listar(&self.workbook)?.iter()
            .filter_map(|s| s.dados["nome"].as_str().map(str::to_owned)).collect();
        let base = original.dados["nome"].as_str().unwrap_or(tr!("Consulta")).to_owned();
        let nome = (2..).map(|n| format!("{base} ({n})")).find(|n| !nomes.contains(n)).unwrap_or(base);
        let mut reg = original.dados.clone();
        reg["id"] = serde_json::json!(novo_id);
        reg["nome"] = serde_json::json!(nome);
        reg["destino"]["modo"] = serde_json::json!("apenas_conexao");
        reg["_feather"]["areaSaida"] = serde_json::Value::Null;
        let aba = registro::destino(&original.dados).and_then(|n| self.workbook.indice_por_nome(n)).unwrap_or(self.folha);
        let plano = registro::preparar_gravacao(&self.workbook, aba, &reg)?;
        registro::aplicar_gravacao(&mut self.workbook, plano);
        self.alterado = true;
        Ok(nome)
    }

    /// Referenciar: uma consulta nova cuja fonte é o resultado da consulta `id` (como o
    /// Referência do Power Query); ao atualizar, ela recalcula a outra antes.
    pub(super) fn referenciar_consulta(&mut self, id: &str) -> Result<(), String> {
        let original = registro::buscar(&self.workbook, id)?;
        let nome = original.dados["nome"].as_str().ok_or(tr!("Consulta sem nome"))?.to_owned();
        let fonte = self.resultado_da_salva(&nome, 0)?;
        let area = Rect::new(0, 0, fonte.linhas.len() as u32, fonte.cabecalho.len().saturating_sub(1) as u32);
        let salvas = self.openquery.as_ref().map(|e| e.salvas.clone()).unwrap_or_default();
        let mut estado = Estado::novo(fonte, format!("Consulta: {nome}"), area);
        estado.nome = trf!("{} (referência)", nome);
        estado.salvas = salvas;
        estado.registrar_passos();
        estado.esquecer_historico();
        self.openquery = Some(estado);
        Ok(())
    }

    pub(super) fn salvar_conexao_openquery(&mut self) {
        let preparado = (|| -> Result<(usize, serde_json::Value, String), String> {
            let editor = self.openquery.as_mut().ok_or(tr!("Editor de consulta não está aberto"))?;
            editor.recalcular();
            if !editor.erro.is_empty() { return Err(editor.erro.clone()); }
            let id = if let Some(id) = &editor.edicao {
                let anterior = registro::buscar(&self.workbook, id)?;
                if registro::area_saida(&anterior.dados).is_some() {
                    return Err(tr!("Para converter uma consulta materializada em conexão,                          desvincule primeiro sua tabela de resultado").into());
                }
                id.to_owned()
            } else {
                registro::proximo_id(&self.workbook)?
            };
            let aba = if let Some(id) = &editor.edicao {
                let anterior = registro::buscar(&self.workbook, id)?;
                registro::destino(&anterior.dados)
                    .and_then(|nome| self.workbook.indice_por_nome(nome))
                    .unwrap_or(self.folha)
            } else { self.folha };
            let nome_aba = self.workbook.aba(aba)
                .ok_or(tr!("Aba escolhida para armazenar a conexão não existe"))?
                .sheet.name.clone();
            let nome = if editor.nome.trim().is_empty() { tr!("Consulta") } else {
                editor.nome.trim()
            };
            let adicionais: Vec<String> = editor.fontes.keys().cloned().collect();
            let area = Rect::new(0, 0, 0, 0);
            let grande = editor.fonte_grande();
            let so_cabecalho = grande.then(|| Tabela { cabecalho: editor.fonte.cabecalho.clone(), linhas: Vec::new() });
            let mut reg = registro::montar(
                &id, nome, so_cabecalho.as_ref().unwrap_or(&editor.fonte), &editor.passos, &editor.origem_aba,
                &editor.origem, &nome_aba, &area, &adicionais,
            )?;
            if grande { reg["_feather"]["fonteGrande"] = serde_json::json!(true); }
            registro::gravar_etapas_info(&mut reg, &editor.etapas_info, editor.passos.len());
            registro::gravar_fontes_de_arquivo(&mut reg, &editor.fontes);
            reg["destino"]["modo"] = serde_json::json!("apenas_conexao");
            reg["_feather"]["areaSaida"] = serde_json::Value::Null;
            reg["status"]["linhasAfetadas"] = serde_json::json!(0);
            // Também valida metadados de outras abas antes de qualquer escrita.
            registro::preparar_gravacao(&self.workbook, aba, &reg)?;
            Ok((aba, reg, id))
        })();
        match preparado {
            Ok((aba, reg, id)) => {
                match registro::preparar_gravacao(&self.workbook, aba, &reg) {
                    Ok(plano) => {
                        registro::aplicar_gravacao(&mut self.workbook, plano);
                        self.alterado = true;
                        self.openquery = None;
                        self.status = trf!("FeatherQuery '{id}': conexão salva sem escrever células");
                    }
                    Err(erro) => {
                        if let Some(e) = &mut self.openquery { e.erro = erro.clone(); }
                        self.status = erro;
                    }
                }
            }
            Err(erro) => {
                if let Some(e) = &mut self.openquery { e.erro = erro.clone(); }
                self.status = erro;
            }
        }
    }

    /// Salva e carrega: retorna erro no editor sem descartar o rascunho.
    /// Antes de gravar o resultado: a aba de origem que o editor via só na prévia é lida inteira.
    // shortcut: a leitura inteira da aba desta pasta roda na thread da janela (o Workbook não sai dela); a vigia de
    // memória a interrompe. A fonte externa já chega lida pelo `ler_fonte_em_fundo`.
    pub(super) fn fonte_inteira_openquery(&mut self) -> Result<(), String> {
        let Some(e) = &self.openquery else { return Ok(()) };
        if e.previa_de.is_none() { return Ok(()); }
        if let Some(g) = e.fonte_externa.clone() {
            let tabela = g.ler()?;
            if let Some(e) = &mut self.openquery { e.fonte = tabela; e.previa_de = None; e.fonte_externa = None; }
            return Ok(());
        }
        let nome = &e.origem_aba;
        let indice = self.workbook.indice_por_nome(nome)
            .ok_or_else(|| trf!("A origem '{nome}' foi removida; a consulta não pode ser atualizada"))?;
        let tabela = ler_tabela(&self.workbook, indice, e.origem.clone())?;
        if let Some(e) = &mut self.openquery {
            e.fonte = tabela;
            e.previa_de = None;
        }
        Ok(())
    }

    /// O nome da aba nova do resultado: o da consulta, sem os caracteres proibidos, sem repetir.
    fn nome_de_aba_nova(workbook: &Workbook, nome_consulta: &str) -> String {
        let nomes = workbook.nomes();
        let base: String = nome_consulta.chars().map(|c| {
            if matches!(c, '/' | '\\' | '!' | '[' | ']') { '_' } else { c }
        }).collect();
        let base = if base.trim().is_empty() { tr!("Consulta") } else { &base };
        let mut novo = base.to_owned();
        let mut numero = 2;
        while nomes.iter().any(|n| n.eq_ignore_ascii_case(&novo)) {
            novo = format!("{base}_{numero}");
            numero += 1;
        }
        novo
    }

    /// #172: consulta nova sobre uma fonte grande que só escolhe, ordena e renomeia colunas
    /// vai para uma aba nova copiando as colunas como o app as guarda, sem tabela célula a
    /// célula (1 milhão × 13: de 6,7 s e 2 GB para 0,5 s). `false`: não se aplica, e o caminho
    /// normal segue; `true`: tratado (com o erro no editor, se houve).
    fn concluir_openquery_por_colunas(&mut self) -> bool {
        use feathersheet_core::consulta::sheet_query::preparar_copia;
        let Some(e) = &self.openquery else { return false };
        if e.previa_de.is_none() || e.edicao.is_some() || e.destino_modo != DestinoModo::NovaAba || !e.fontes.is_empty() {
            return false;
        }
        let Some(colunas) = colunas_simples(&e.fonte.cabecalho, &e.passos) else { return false };
        let absolutas = |c0: u32| colunas.iter().map(|(i, n)| (c0 + *i as u32, n.clone())).collect::<Vec<_>>();
        let copia = match &e.fonte_externa {
            Some(g) => {
                // Arquivo que só tem a prévia aberta: a carga em fundo abre e copia.
                let Some((wb, aba)) = g.ja_aberta() else { return false };
                let Ok(wb) = wb.lock() else { return false };
                preparar_copia(&wb, aba, &g.area, &absolutas(g.area.normalized().c0))
            }
            None => {
                let Some(i) = self.workbook.indice_por_nome(&e.origem_aba) else { return false };
                preparar_copia(&self.workbook, i, &e.origem, &absolutas(e.origem.normalized().c0))
            }
        };
        let Some(copia) = copia else { return false };
        let area_saida = Rect::new(0, 0, copia.linhas, colunas.len().saturating_sub(1) as u32);
        let nomes: Vec<String> = colunas.into_iter().map(|(_, n)| n).collect();
        self.instalar_resultado_grande(area_saida, &nomes, |sheet| copia.gravar(sheet).map(|_| ()));
        true
    }

    /// #172: consulta nova sobre uma fonte grande com etapas que mexem nos valores ou nas
    /// linhas (filtrar, agrupar…): roda linha a linha numa thread de fundo, sem a fonte inteira
    /// na memória, e a barra do editor mostra quantas linhas já foram lidas. `None`: não se
    /// aplica (o `concluir_openquery` segue, inclusive para recusar a fonte sem linhas).
    pub(super) fn carga_em_fundo_openquery(&mut self) -> Option<Task<Msg>> {
        use feathersheet_core::consulta::sheet_query::{executar_para_aba, preparar_copia};
        let e = self.openquery.as_ref()?;
        if e.processando.is_some() { return Some(Task::none()); }
        // Consulta nova em aba nova, ou atualizar uma salva (no lugar do resultado de antes).
        if e.previa_de.is_none() || e.linhas_fora || (e.edicao.is_none() && e.destino_modo != DestinoModo::NovaAba) {
            return None;
        }
        // Só escolher, ordenar e renomeia colunas: o caminho rápido copia na hora, a não ser que
        // o arquivo ainda precise ser aberto (aí a cópia também vai para o fundo).
        let colunas = colunas_simples(&e.fonte.cabecalho, &e.passos);
        let so_previa = e.fonte_externa.as_ref().is_some_and(|g| g.ja_aberta().is_none());
        if colunas.is_some() && !so_previa && e.edicao.is_none() { return None; }
        // A fonte vai para a thread: o arquivo de fora já está num `Arc` (ou é aberto lá); a aba
        // desta pasta vira uma pasta à parte com as colunas dela (blocos compartilhados, não copiados).
        let fonte = match &e.fonte_externa {
            Some(g) => g.clone(),
            None => {
                let i = self.workbook.indice_por_nome(&e.origem_aba)?;
                let a = e.origem.normalized();
                let colunas: Vec<(u32, String)> = (a.c0..=a.c1).zip(&e.fonte.cabecalho).map(|(c, n)| (c, n.clone())).collect();
                let copia = preparar_copia(&self.workbook, i, &e.origem, &colunas)?;
                let mut wb = Workbook::new();
                let area = Rect::new(0, 0, copia.linhas, colunas.len().saturating_sub(1) as u32);
                let mut falha = None;
                wb.editar(0, |s| if let Err(x) = copia.gravar(s) { falha = Some(x) });
                if falha.is_some() { return None; }
                importador::FonteGrande::aberta(std::sync::Arc::new(std::sync::Mutex::new(wb)), 0, area, e.previa_de.unwrap_or(0))
            }
        };
        let ticket = IMPORTACAO_SEQ.fetch_add(1, Ordering::Relaxed);
        let lidas = std::sync::Arc::new(AtomicU64::new(0));
        let (passos, fontes, total) = (e.passos.clone(), e.fontes.clone(), e.previa_de.unwrap_or(0));
        let contador = lidas.clone();
        let parar = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let cancelado = parar.clone();
        if let Some(e) = &mut self.openquery {
            e.erro.clear();
            e.processando = Some(Processando { ticket, lidas, total, parar: parar.clone() });
        }
        self.status = tr!("FeatherQuery: processando a consulta em segundo plano…").into();
        Some(Task::perform(async move {
            tokio::task::spawn_blocking(move || {
                let mut destino = feathersheet_core::planilha::sheet::Sheet::new("Consulta");
                // CSV: aos pedaços, sem o arquivo inteiro na memória (inclusive as etapas de colunas).
                if let Some((caminho, tsv)) = fonte.csv() {
                    let mut memoria = feathersheet_io::memoria::Vigia::new(tr!("A execução da consulta"), 4096);
                    let area = carregar_csv_em_lotes(caminho, tsv, &fonte.area, &passos, &fontes, &mut destino, &mut |n| {
                        contador.store(n, Ordering::Relaxed);
                        if cancelado.load(Ordering::Relaxed) { return Err(tr!("Consulta cancelada").into()); }
                        memoria.tique()
                    })?;
                    return Ok((destino, area));
                }
                // Banco: os filtros do começo vão para o servidor (WHERE); o resto roda aqui.
                if let Some((c, senha, sql, previa)) = fonte.banco() {
                    let tipos: Vec<Option<bool>> = (0..previa.cabecalho.len()).map(|j| {
                        let mut v = previa.linhas.iter().map(|l| l.get(j).unwrap_or(&Value::Empty)).filter(|v| !v.is_empty());
                        let primeiro = v.next()?;
                        let numerica = matches!(primeiro, Value::Number(_));
                        (numerica || matches!(primeiro, Value::Text(_))).then_some(numerica)
                            .filter(|n| v.all(|x| matches!(x, Value::Number(_)) == *n && (*n || matches!(x, Value::Text(_)))))
                    }).collect();
                    // Todas as etapas rodam aqui também: o WHERE só corta o que elas cortariam.
                    let (sql, _) = banco::dobrar(c.tipo, sql, &previa.cabecalho, &tipos, &passos);
                    let t = banco::ler_item(c, senha, &sql)?;
                    if cancelado.load(Ordering::Relaxed) { return Err(tr!("Consulta cancelada").into()); }
                    let mut linhas = t.linhas.into_iter();
                    let mut n = 0u64;
                    let mut memoria = feathersheet_io::memoria::Vigia::new(tr!("A execução da consulta"), 4096);
                    let area = feathersheet_core::consulta::sheet_query::executar_linhas_para_aba(t.cabecalho, &mut |_, _| {
                        n += 1;
                        Ok(linhas.next().map(|l| (Some(l), n)))
                    }, &passos, &fontes, &mut destino, &mut |n| {
                        contador.store(n, Ordering::Relaxed);
                        if cancelado.load(Ordering::Relaxed) { return Err(tr!("Consulta cancelada").into()); }
                        memoria.tique()
                    })?;
                    return Ok((destino, area));
                }
                // Parquet: aos pedaços, como o CSV.
                if let Some(caminho) = fonte.parquet() {
                    let mut memoria = feathersheet_io::memoria::Vigia::new(tr!("A execução da consulta"), 4096);
                    let mut lotes = feathersheet_io::parquet_read::ParquetEmLotes::abrir(caminho, 65_536)?;
                    let Some(primeiro) = lotes.proximo()? else { return Err(tr!("Arquivo sem colunas").into()) };
                    let area = carregar_em_lotes(primeiro, &mut || lotes.proximo(), &fonte.area, &passos, &fontes, &mut destino, &mut |n| {
                        contador.store(n, Ordering::Relaxed);
                        if cancelado.load(Ordering::Relaxed) { return Err(tr!("Consulta cancelada").into()); }
                        memoria.tique()
                    })?;
                    return Ok((destino, area));
                }
                // .fshz: lote a lote; com fórmula (ou formato antigo), aberto inteiro abaixo.
                if let Some((caminho, aba)) = fonte.fshz() {
                    let mut memoria = feathersheet_io::memoria::Vigia::new(tr!("A execução da consulta"), 4096);
                    if let Some(area) = carregar_fshz_em_lotes(caminho, aba, &fonte.area, &passos, &fontes, &mut destino, &mut |n| {
                        contador.store(n, Ordering::Relaxed);
                        if cancelado.load(Ordering::Relaxed) { return Err(tr!("Consulta cancelada").into()); }
                        memoria.tique()
                    })? {
                        return Ok((destino, area));
                    }
                }
                let (wb, aba) = fonte.abrir()?;
                if cancelado.load(Ordering::Relaxed) { return Err(tr!("Consulta cancelada").into()); }
                let wb = wb.lock().map_err(|_| tr!("Arquivo indisponível").to_string())?;
                if let Some(colunas) = colunas {
                    let c0 = fonte.area.normalized().c0;
                    let absolutas: Vec<(u32, String)> = colunas.into_iter().map(|(i, n)| (c0 + i as u32, n)).collect();
                    if let Some(copia) = preparar_copia(&wb, aba, &fonte.area, &absolutas) {
                        let area = copia.gravar(&mut destino)?;
                        contador.store(area.r1 as u64, Ordering::Relaxed);
                        return Ok((destino, area));
                    }
                }
                let mut memoria = feathersheet_io::memoria::Vigia::new(tr!("A execução da consulta"), 4096);
                let area = executar_para_aba(&wb, aba, &fonte.area, &passos, &fontes, &mut destino, &mut |n| {
                    contador.store(n, Ordering::Relaxed);
                    if cancelado.load(Ordering::Relaxed) { return Err(tr!("Consulta cancelada").into()); }
                    memoria.tique()
                })?;
                Ok((destino, area))
            }).await.unwrap_or_else(|e| Err(trf!("Falha no importador: {e}")))
        }, move |r| Msg::OpenQuery(Evento::CargaPronta(ticket, CargaPronta::nova(r)))))
    }

    /// O resultado da carga em fundo chegou: grava a aba nova como o caminho rápido.
    /// Banco ou arquivo grande com só a prévia, quando a carga em fundo não serve (aba atual, atualizar
    /// uma salva): a fonte inteira é lida fora da janela e o `concluir_openquery` vem depois, já com ela.
    pub(super) fn ler_fonte_em_fundo(&mut self) -> Option<Task<Msg>> {
        let e = self.openquery.as_mut()?;
        if e.processando.is_some() { return Some(Task::none()); }
        if e.linhas_fora { return None; }
        let total = e.previa_de?;
        let fonte = e.fonte_externa.clone()?;
        let ticket = IMPORTACAO_SEQ.fetch_add(1, Ordering::Relaxed);
        e.erro.clear();
        e.processando = Some(Processando { ticket, lidas: std::sync::Arc::new(AtomicU64::new(0)), total,
            parar: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)) });
        self.status = tr!("FeatherQuery: processando a consulta em segundo plano…").into();
        Some(Task::perform(async move {
            tokio::task::spawn_blocking(move || fonte.ler()).await.unwrap_or_else(|e| Err(trf!("Falha no importador: {e}")))
        }, move |lida| Msg::OpenQuery(Evento::FonteLida(ticket, lida))))
    }

    pub(super) fn fonte_lida_openquery(&mut self, ticket: u64, lida: Result<Tabela, String>) {
        let Some(e) = &mut self.openquery else { return };
        if e.processando.as_ref().map(|p| p.ticket) != Some(ticket) { return; }
        // Cancelado no meio: a leitura não para sozinha, o resultado só é deixado de lado.
        if e.processando.take().is_some_and(|p| p.parar.load(Ordering::Relaxed)) { return; }
        match lida {
            Err(erro) => {
                e.erro = erro.clone();
                self.status = trf!("FeatherQuery: {erro}");
            }
            Ok(tabela) => {
                e.fonte = tabela;
                e.previa_de = None;
                e.fonte_externa = None;
                self.concluir_openquery();
            }
        }
    }

    pub(super) fn carga_pronta_openquery(&mut self, ticket: u64, carga: CargaPronta) {
        let Some(e) = &mut self.openquery else { return };
        if e.processando.as_ref().map(|p| p.ticket) != Some(ticket) { return; }
        e.processando = None;
        match carga.tirar() {
            Err(erro) => {
                e.erro = erro.clone();
                self.status = trf!("FeatherQuery: {erro}");
            }
            Ok((resultado, area_saida)) => {
                let nomes: Vec<String> = (0..=area_saida.c1).map(|c| feathersheet_core::celulas::values::to_text(&resultado.get_value(0, c))).collect();
                self.instalar_resultado_grande(area_saida, &nomes, |sheet| sheet.receber_valores_de(resultado));
            }
        }
    }

    /// Grava numa aba nova o resultado de uma consulta sobre fonte grande (caminho rápido e
    /// carga em fundo): registro da consulta só com o cabeçalho da fonte, tabela do resultado,
    /// formatos das colunas e a aba à vista. Em erro, o editor fica aberto com a mensagem.
    fn instalar_resultado_grande(&mut self, area_saida: Rect, nomes: &[String],
        preencher: impl FnOnce(&mut feathersheet_core::planilha::sheet::Sheet) -> Result<(), String>) {
        let preparado = (|| -> Result<_, String> {
            let e = self.openquery.as_ref().ok_or(tr!("Editor não está aberto"))?;
            let nome_consulta = e.nome.trim();
            let nome_consulta = if nome_consulta.is_empty() { tr!("Consulta") } else { nome_consulta };
            // Atualizar uma consulta salva: o mesmo id, a mesma aba e a área de antes, que é
            // apagada; a aba não pode ter nada fora dela (como no caminho normal).
            let (id, nome_aba, anterior) = match &e.edicao {
                Some(id) => {
                    let salva = registro::buscar(&self.workbook, id)?;
                    let antigo = registro::area_saida(&salva.dados).filter(|a| a.r0 == 0 && a.c0 == 0)
                        .ok_or(tr!("Somente atualizações ancoradas em A1 estão disponíveis"))?;
                    let nome = registro::destino(&salva.dados).ok_or(tr!("Destino salvo inválido"))?.to_owned();
                    let indice = self.workbook.indice_por_nome(&nome).ok_or(tr!("A aba de resultado vinculada não existe mais"))?;
                    let usado = self.workbook.aba(indice).ok_or(tr!("Aba de resultado indisponível"))?.sheet.used_rect();
                    if usado.r1 > antigo.r1 || usado.c1 > antigo.c1 {
                        return Err(tr!("A aba do resultado tem dados fora da área da consulta; libere o destino antes de atualizar.").into());
                    }
                    (id.clone(), nome, Some((indice, antigo)))
                }
                None => (registro::proximo_id(&self.workbook)?, Self::nome_de_aba_nova(&self.workbook, nome_consulta), None),
            };
            let so_cabecalho = Tabela { cabecalho: e.fonte.cabecalho.clone(), linhas: Vec::new() };
            let adicionais: Vec<String> = e.fontes.keys().cloned().collect();
            let mut reg = registro::montar(&id, nome_consulta, &so_cabecalho, &e.passos,
                &e.origem_aba, &e.origem, &nome_aba, &area_saida, &adicionais)?;
            registro::gravar_etapas_info(&mut reg, &e.etapas_info, e.passos.len());
            registro::gravar_fontes_de_arquivo(&mut reg, &e.fontes);
            if e.fonte_grande() { reg["_feather"]["fonteGrande"] = serde_json::json!(true); }
            if e.destino_modo == DestinoModo::AbaAtual { reg["destino"]["modo"] = serde_json::json!("aba_atual"); }
            let plano_tabela = vinculo::preparar(&self.workbook, anterior.as_ref().map(|(i, _)| *i), &id, nome_consulta, area_saida.clone())?;
            Ok((id, nome_aba, reg, plano_tabela, anterior))
        })();
        let (id, nome_aba, reg, plano_tabela, anterior) = match preparado {
            Ok(p) => p,
            Err(erro) => {
                if let Some(e) = &mut self.openquery { e.erro = erro.clone(); }
                self.status = erro;
                return;
            }
        };
        let Some(editor) = self.openquery.take() else { return };
        let destino = match &anterior {
            Some((indice, _)) => *indice,
            None => self.workbook.criar_aba(nome_aba.clone()),
        };
        let plano = match registro::preparar_gravacao(&self.workbook, destino, &reg) {
            Ok(p) => p,
            Err(erro) => {
                self.status = erro.clone();
                self.openquery = Some(editor);
                if let Some(e) = &mut self.openquery { e.erro = erro; }
                return;
            }
        };
        let linhas = area_saida.r1;
        // Os formatos da fonte e das etapas de tipo, como no caminho normal (a prévia tem os nomes).
        let formatos = super::janela::formatos_das_etapas(&editor, &editor.resultado, editor.passos.len());
        let mut falha = None;
        self.workbook.editar(destino, |sheet| {
            if let Some((_, antigo)) = &anterior { sheet.limpar_area(antigo); }
            if let Err(erro) = preencher(sheet) { falha = Some(erro); return; }
            for (c, nome) in nomes.iter().enumerate() {
                let Some(estilo) = formatos.get(nome) else { continue };
                let mut patch = feathersheet_core::celulas::estilo_parcial::de_style(estilo);
                patch.retain(|k, _| matches!(k.as_str(), "format" | "code" | "decimals"));
                // Aba nova, sem estilo: o formato vai para a faixa de uma vez. O `formatar_faixa`
                // guarda o texto digitado de cada número (para a edição à mão): 2,6 s em 1 milhão.
                if let (true, Some(idx)) = (linhas > 0, sheet.registrar_parcial(patch)) {
                    sheet.styles.inserir_faixa(c as u32, 1, linhas, idx);
                }
            }
            sheet.clear_history();
        });
        if let Some(erro) = falha {
            self.status = erro.clone();
            self.openquery = Some(editor);
            if let Some(e) = &mut self.openquery { e.erro = erro; }
            return;
        }
        registro::aplicar_gravacao(&mut self.workbook, plano);
        vinculo::instalar(&mut self.workbook, destino, plano_tabela);
        self.folha = destino;
        self.linha = 0;
        self.coluna = 0;
        self.fim_selecao = (0, 0);
        self.nome_aba = nome_aba.clone();
        self.endereco = "A1".into();
        self.alterado = true;
        self.status = trf!("FeatherQuery '{id}': {linhas} linhas em {nome_aba}; consulta salva no FSHZ");
    }

    pub(super) fn concluir_openquery(&mut self) {
        if let Some(e) = self.openquery.as_mut().filter(|e| e.linhas_fora) {
            // Sem as linhas, o resultado sairia vazio e apagaria o anterior.
            e.erro = tr!("A fonte desta consulta é grande e fica fora da pasta (arquivo ou banco de dados): abra a consulta e use Reimportar arquivo ou Reler o banco para ler de novo.").into();
            self.status = e.erro.clone();
            return;
        }
        if self.concluir_openquery_por_colunas() { return; }
        // Arquivo grande: a consulta guarda só o cabeçalho (as linhas iriam inteiras para o JSON da pasta).
        let fonte_grande = self.openquery.as_ref().is_some_and(|e| e.fonte_grande());
        let preparado = (|| -> Result<
            (String, String, usize, Option<Rect>, DestinoModo, serde_json::Value, vinculo::Plano), String
        > {
            self.fonte_inteira_openquery()?;
            let editor = self.openquery.as_mut().ok_or(tr!("Editor não está aberto"))?;
            editor.recalcular();
            if !editor.erro.is_empty() { return Err(editor.erro.clone()); }
            let tabela = &editor.resultado;
            if tabela.cabecalho.is_empty() {
                return Err(tr!("A consulta não tem colunas para carregar").into());
            }
            let linhas = tabela.linhas.len() as u64 + 1;
            let colunas = tabela.linhas.iter().map(Vec::len)
                .max().unwrap_or(0).max(tabela.cabecalho.len()) as u64;
            if linhas > MAX_ROWS as u64 || colunas > MAX_COLS as u64 {
                return Err(tr!("Resultado acima do orçamento FeatherQuery").into());
            }
            let id = match &editor.edicao {
                Some(id) => id.clone(),
                None => registro::proximo_id(&self.workbook)?,
            };
            let nome_consulta = editor.nome.trim();
            let nome_consulta = if nome_consulta.is_empty() { tr!("Consulta") } else { nome_consulta };
            let (aba, nome_aba, anterior) = if let Some(id) = &editor.edicao {
                let salva = registro::buscar(&self.workbook, id)?;
                // Legacy TS não registra a área de saída. É inseguro
                // sobrescrevê-la, sobretudo com outras tabelas na aba.
                let antigo = registro::area_saida(&salva.dados).ok_or(
                    tr!("Esta consulta antiga não tem área de saída vinculada. \
                     Não sobrescrevi a aba; crie a consulta de novo.")
                )?;
                let nome = registro::destino(&salva.dados).ok_or(tr!("Destino salvo inválido"))?;
                let indice = self.workbook.indice_por_nome(nome)
                    .ok_or(tr!("A aba de resultado vinculada não existe mais"))?;
                if antigo.r0 != 0 || antigo.c0 != 0 {
                    return Err(tr!("Somente atualizações ancoradas em A1 estão disponíveis").into());
                }
                // Crescimento não deve apagar valores manuais fora da antiga
                // área gerada. Validar antes de escrever qualquer célula.
                let planilha = &self.workbook.aba(indice)
                    .ok_or(tr!("Aba de resultado indisponível"))?.sheet;
                for linha in 0..linhas as u32 {
                    for coluna in 0..colunas as u32 {
                        if (linha > antigo.r1 || coluna > antigo.c1)
                            && planilha.snapshot(linha, coluna).is_some() {
                            return Err(trf!(
                                "O resultado atingiria {} com dados fora da área anterior; \
                                 libere o destino antes de atualizar.",
                                cell_name(linha, coluna),
                            ));
                        }
                    }
                }
                (indice, nome.to_string(), Some(antigo))
            } else if editor.destino_modo == DestinoModo::AbaAtual {
                // Carga nova em aba existente: não substitui células com
                // valores nem células apenas formatadas sem confirmação.
                let aba = self.folha;
                let sheet = &self.workbook.aba(aba).ok_or(
                    tr!("Aba atual de destino não está disponível")
                )?.sheet;
                for r in 0..linhas as u32 {
                    for c in 0..colunas as u32 {
                        if sheet.snapshot(r,c).is_some() {
                            return Err(trf!(
                                "A aba atual já contém dados em {}.                                  Escolha uma aba vazia ou 'Nova aba' para preservar seu trabalho.",
                                cell_name(r,c),
                            ));
                        }
                    }
                }
                (aba, sheet.name.clone(), None)
            } else {
                // Sem alterar o workbook ainda: a criação ocorre depois da
                // validação de todos os metadados e da origem.
                (self.workbook.len(), Self::nome_de_aba_nova(&self.workbook, nome_consulta), None)
            };
            let area_saida = feathersheet_core::consulta::sheet_query::area_saida(
                0, 0, tabela, true, u64::MAX,
            )?;
            let adicionais: Vec<String> = editor.fontes.keys().cloned().collect();
            let so_cabecalho = fonte_grande.then(|| Tabela { cabecalho: editor.fonte.cabecalho.clone(), linhas: Vec::new() });
            let mut reg = registro::montar(
                &id, nome_consulta, so_cabecalho.as_ref().unwrap_or(&editor.fonte), &editor.passos,
                &editor.origem_aba, &editor.origem, &nome_aba,
                &area_saida, &adicionais
            )?;
            if fonte_grande { reg["_feather"]["fonteGrande"] = serde_json::json!(true); }
            registro::gravar_etapas_info(&mut reg, &editor.etapas_info, editor.passos.len());
            registro::gravar_fontes_de_arquivo(&mut reg, &editor.fontes);
            if editor.destino_modo == DestinoModo::AbaAtual {
                reg["destino"]["modo"] = serde_json::json!("aba_atual");
            }
            // Garantir que a área de saída não cruze outra tabela, antes
            // de alterar qualquer dado no Workbook.
            let plano_tabela = vinculo::preparar(
                &self.workbook,
                if anterior.is_some() || editor.destino_modo == DestinoModo::AbaAtual {
                    Some(aba)
                } else { None },
                &id, nome_consulta, area_saida,
            )?;
            registro::listar(&self.workbook)?;
            if anterior.is_some() {
                registro::preparar_gravacao(&self.workbook, aba, &reg)?;
            }
            Ok((id, nome_aba, aba, anterior, editor.destino_modo, reg, plano_tabela))
        })();
        let (id, nome_aba, destino, anterior, modo_destino, registro, plano_tabela) = match preparado {
            Ok(dados) => dados,
            Err(erro) => {
                if let Some(e) = &mut self.openquery { e.erro = erro.clone(); }
                self.status = erro;
                return;
            }
        };
        let editor = self.openquery.take().expect("Editor validado");
        let linhas_geradas = editor.resultado.linhas.len();
        let destino = if anterior.is_some() || modo_destino == DestinoModo::AbaAtual {
            destino
        } else {
            self.workbook.criar_aba(nome_aba.clone())
        };
        let mut plano = match registro::preparar_gravacao(&self.workbook, destino, &registro) {
            Ok(plano) => plano,
            Err(erro) => {
                self.openquery = Some(editor);
                self.status = erro.clone();
                if let Some(e) = &mut self.openquery { e.erro = erro; }
                return;
            }
        };
        // A ponte sheet-query pertence ao motor, não à interface:
        // a escrita é tipada e apaga apenas a área da consulta anterior.
        // Em falha, o editor permanece aberto e o vínculo não é atualizado.
        let mut falha_escrita = None;
        self.workbook.editar(destino, |sheet| {
            match feathersheet_core::consulta::sheet_query::escrever_tabela(
                sheet, 0, 0, &editor.resultado, true,
                anterior.clone(), u64::MAX,
            ) {
                Ok(_) => {
                    // Data, hora, %… da fonte voltam com o formato (senão a aba mostra 46322).
                    let linhas = editor.resultado.linhas.len() as u32;
                    // Os da fonte e os das etapas de tipo (data, moeda, %…), como a prévia mostra.
                    let formatos = super::janela::formatos_das_etapas(&editor, &editor.resultado, editor.passos.len());
                    for (c, nome) in editor.resultado.cabecalho.iter().enumerate() {
                        let Some(estilo) = formatos.get(nome) else { continue };
                        let mut patch = feathersheet_core::celulas::estilo_parcial::de_style(estilo);
                        patch.retain(|k, _| matches!(k.as_str(), "format" | "code" | "decimals"));
                        if linhas > 0 && !patch.is_empty() {
                            sheet.formatar_faixa(&Rect::new(1, c as u32, linhas, c as u32), &patch);
                        }
                    }
                    sheet.clear_history();
                }
                Err(erro) => falha_escrita = Some(erro),
            }
        });
        if let Some(erro) = falha_escrita {
            self.status = erro.clone();
            self.openquery = Some(editor);
            if let Some(e) = &mut self.openquery { e.erro = erro; }
            return;
        }
        registro::aplicar_gravacao(&mut self.workbook, std::mem::take(&mut plano));
        vinculo::instalar(&mut self.workbook, destino, plano_tabela);
        self.folha = destino;
        self.linha = 0;
        self.coluna = 0;
        self.fim_selecao = (0, 0);
        self.nome_aba = nome_aba.clone();
        self.endereco = "A1".into();
        self.alterado = true;
        self.status = trf!("FeatherQuery '{id}': {linhas_geradas} linhas em {nome_aba}; consulta salva no FSHZ");
    }

    /// Ao abrir o arquivo: recalcula as consultas com "Atualizar ao abrir". As fontes são
    /// abas da pasta ou a cópia guardada (arquivo e Web nunca são relidos sem a pessoa pedir).
    /// A aba e a seleção à vista não mudam.
    /// O mesmo, na thread que abre o arquivo (antes de a pasta chegar à janela): uma
    /// consulta sobre 1 milhão de linhas não trava a tela. Devolve a pasta e o aviso.
    pub(in crate::app) fn atualizar_consultas_na_pasta(workbook: Workbook, folha: usize) -> (Workbook, Option<String>) {
        let tem = registro::listar(&workbook).unwrap_or_default().iter().any(|s| registro::atualiza_ao_abrir(&s.dados));
        if !tem { return (workbook, None); }
        let mut app = App { workbook, folha, ..App::default() };
        app.atualizar_consultas_ao_abrir();
        (std::mem::take(&mut app.workbook), Some(std::mem::take(&mut app.status)))
    }

    pub(in crate::app) fn atualizar_consultas_ao_abrir(&mut self) {
        self.atualizar_consultas(true);
    }

    /// Dados ▸ Atualizar Tudo (`so_ao_abrir = false`) ou as marcadas "Atualizar ao abrir".
    // shortcut: uma consulta de cada vez na thread da janela; fonte grande pede reimportar (fica nas falhas).
    pub(in crate::app) fn atualizar_consultas(&mut self, so_ao_abrir: bool) {
        // A fonte pode ter mudado sem a consulta mudar (apenas conexão não grava nada).
        registro::esquecer_respostas(&self.workbook);
        let ids: Vec<String> = registro::listar(&self.workbook).unwrap_or_default().into_iter()
            .filter(|s| !so_ao_abrir || registro::atualiza_ao_abrir(&s.dados))
            .filter_map(|s| s.dados["id"].as_str().map(str::to_owned)).collect();
        if ids.is_empty() {
            if !so_ao_abrir { self.status = tr!("FeatherQuery: nenhuma consulta salva nesta pasta.").into(); }
            return;
        }
        let vista = (self.folha, self.linha, self.coluna, self.fim_selecao, self.nome_aba.clone(), self.endereco.clone());
        let mut falhas = Vec::new();
        for id in &ids {
            if !self.abrir_consulta_salva(id) { falhas.push(self.status.clone()); continue; }
            self.concluir_openquery();
            // Só sobra editor aberto quando a gravação falhou.
            if let Some(e) = self.openquery.take() { falhas.push(if e.erro.is_empty() { id.clone() } else { e.erro }); }
        }
        (self.folha, self.linha, self.coluna, self.fim_selecao, self.nome_aba, self.endereco) = vista;
        self.status = match (falhas.is_empty(), so_ao_abrir) {
            (true, true) => trf!("FeatherQuery: {} consulta(s) atualizada(s) ao abrir", ids.len()),
            (false, true) => trf!("FeatherQuery: falhou ao atualizar ao abrir: {}", falhas.join("; ")),
            (true, false) => trf!("FeatherQuery: {} consulta(s) atualizada(s)", ids.len()),
            (false, false) => trf!("FeatherQuery: {} de {} consulta(s) não atualizaram: {}", falhas.len(), ids.len(), falhas.join("; ")),
        };
    }

    #[cfg(test)]
    pub(super) fn atualizar_consulta_salva(&mut self, id: &str) {
        if self.abrir_consulta_salva(id) {
            self.concluir_openquery();
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    /// Consulta que acrescenta (ou mescla) outra consulta gravada ("Consulta: Base", como vem do Power
    /// Query importado): reabrir e atualizar recalculam a outra, em vez de dizer que a fonte sumiu.
    #[test]
    fn consulta_que_le_outra_consulta_reabre_e_atualiza() {
        let mut app = App::default();
        app.workbook.escrever_celula(0, 0, 0, "Valor".into());
        for (r, v) in ["3", "1"].iter().enumerate() { app.workbook.escrever_celula(0, r as u32 + 1, 0, (*v).into()); }
        abrir_aba_para_teste(&mut app);
        app.evento_openquery(Evento::Nome("Base".into()));
        app.evento_openquery(Evento::Destino(DestinoModo::ApenasConexao));
        app.evento_openquery(Evento::Carregar);
        let base = app.resultado_da_salva("Base", 0).unwrap();
        abrir_aba_para_teste(&mut app);
        let e = app.openquery.as_mut().unwrap();
        e.nome = "Juntas".into();
        e.fontes.insert("Consulta: Base".into(), base);
        e.passos.push(Passo::Acrescentar { fonte: "Consulta: Base".into() });
        e.recalcular();
        assert_eq!(e.resultado.linhas.len(), 4, "{}", e.erro);
        app.evento_openquery(Evento::Destino(DestinoModo::ApenasConexao));
        app.evento_openquery(Evento::Carregar);
        let id = registro::listar(&app.workbook).unwrap().into_iter()
            .find(|s| s.dados["nome"] == "Juntas").unwrap().dados["id"].as_str().unwrap().to_owned();
        // A origem muda: a outra consulta é recalculada junto.
        app.workbook.escrever_celula(0, 2, 0, "7".into());
        assert!(app.abrir_consulta_salva(&id), "{}", app.status);
        assert!(app.openquery.as_ref().unwrap().fontes.contains_key("Consulta: Base"));
        let r = app.resultado_da_salva("Juntas", 0).unwrap();
        assert_eq!(r.linhas.len(), 4);
        assert_eq!(r.linhas.iter().filter(|l| l[0] == Value::Number(7.0)).count(), 2, "{:?}", r.linhas);
    }

    #[test]
    fn consulta_na_formula_derrama_e_renova_no_atualizar_tudo() {
        let mut app = App::default();
        app.workbook.escrever_celula(0, 0, 0, "Valor".into());
        app.workbook.escrever_celula(0, 1, 0, "1".into());
        abrir_aba_para_teste(&mut app);
        app.openquery.as_mut().unwrap().nome = "Base".into();
        app.evento_openquery(Evento::Destino(DestinoModo::ApenasConexao));
        app.evento_openquery(Evento::Carregar);
        app.workbook.escrever_celula(0, 0, 3, "=CONSULTA(\"Base\")".into());
        app.workbook.escrever_celula(0, 0, 4, "=CONSULTA(\"Nenhuma\")".into());
        let _ = (app.workbook.valor(0, 0, 3), app.workbook.valor(0, 0, 4));
        let _ = app.pulso_web();
        assert_eq!(app.workbook.valor(0, 0, 3), Value::Text("Valor".into()));
        assert_eq!(app.workbook.valor(0, 1, 3), Value::Number(1.));
        assert!(matches!(app.workbook.valor(0, 0, 4), Value::Error(_)), "consulta que não existe");
        // A fonte muda e a consulta é atualizada: a fórmula pergunta de novo.
        app.workbook.escrever_celula(0, 1, 0, "7".into());
        app.atualizar_consultas(false);
        let _ = app.workbook.valor(0, 0, 3);
        let _ = app.pulso_web();
        assert_eq!(app.workbook.valor(0, 1, 3), Value::Number(7.));
    }

    #[test]
    fn apenas_conexao_grava_receita_sem_criar_aba_nem_escrever_celulas() {
        let mut app = App::default();
        app.workbook.escrever_celula(0, 0, 0, "MWh".into());
        app.workbook.escrever_celula(0, 1, 0, "42".into());
        abrir_aba_para_teste(&mut app);
        app.evento_openquery(Evento::Destino(DestinoModo::ApenasConexao));
        app.evento_openquery(Evento::Carregar);
        assert_eq!(app.workbook.len(),1);
        assert_eq!(app.workbook.valor(0,1,0),Value::Number(42.));
        let salva = registro::listar(&app.workbook).unwrap();
        assert_eq!(salva.len(),1);
        assert_eq!(salva[0].dados["destino"]["modo"],"apenas_conexao");
        assert!(salva[0].dados["_feather"]["areaSaida"].is_null());
        let id = salva[0].dados["id"].as_str().unwrap().to_string();
        assert!(app.abrir_consulta_salva(&id));
        assert_eq!(app.openquery.as_ref().unwrap().destino_modo,DestinoModo::ApenasConexao);
    }

    #[test]
    fn consulta_marcada_atualiza_ao_abrir_o_arquivo_sem_trocar_de_aba() {
        let mut app = App::default();
        app.workbook.escrever_celula(0, 0, 0, "Valor".into());
        app.workbook.escrever_celula(0, 1, 0, "1".into());
        abrir_aba_para_teste(&mut app);
        app.concluir_openquery();
        let destino = app.folha;
        assert_ne!(destino, 0);
        assert_eq!(app.workbook.valor(destino, 1, 0), Value::Number(1.));
        let id = registro::listar(&app.workbook).unwrap()[0].dados["id"].as_str().unwrap().to_owned();
        app.evento_openquery(Evento::AoAbrir(id.clone()));
        // A fonte muda depois da consulta: o resultado gravado fica velho.
        app.workbook.escrever_celula(0, 1, 0, "7".into());
        let bytes = feathersheet_io::da_workbook::pasta_gravar_bytes(&app.workbook, 0).unwrap();
        let mut aberto = App::default();
        aberto.carregar(std::path::PathBuf::from("consulta.fshz"), bytes).unwrap();
        assert_eq!(aberto.folha, 0, "a aba à vista não muda");
        assert_eq!(aberto.workbook.valor(destino, 1, 0), Value::Number(7.));
        assert!(aberto.openquery.is_none());
        // Atualizar de novo (grava o registro outra vez) não perde a opção.
        assert!(registro::atualiza_ao_abrir(&registro::buscar(&aberto.workbook, &id).unwrap().dados));
        aberto.evento_openquery(Evento::AoAbrir(id.clone()));
        assert!(!registro::atualiza_ao_abrir(&registro::buscar(&aberto.workbook, &id).unwrap().dados));
    }

    #[test]
    fn apenas_conexao_sobrevive_roundtrip_fshz_e_renovacao() {
        let mut app = App::default();
        app.workbook.escrever_celula(0, 0, 0, "ID".into());
        app.workbook.escrever_celula(0, 1, 0, "1".into());
        abrir_aba_para_teste(&mut app);
        app.evento_openquery(Evento::Destino(DestinoModo::ApenasConexao));
        app.salvar_conexao_openquery();
        let bytes=feathersheet_io::da_workbook::pasta_gravar_bytes(&app.workbook,0).unwrap();
        let wb=feathersheet_io::para_workbook::para_workbook(
            &feathersheet_io::fshz_read::ler_fshz(&bytes).unwrap());
        let id=registro::listar(&wb).unwrap()[0].dados["id"]
            .as_str().unwrap().to_owned();
        let mut carregado=App::default();
        carregado.workbook=wb;
        carregado.workbook.escrever_celula(0,1,0,"2".into());
        carregado.atualizar_consulta_salva(&id);
        assert_eq!(carregado.workbook.len(),1);
        assert_eq!(carregado.workbook.valor(0,1,0),Value::Number(2.));
        assert_eq!(registro::buscar(&carregado.workbook,&id)
            .unwrap().dados["destino"]["modo"],"apenas_conexao");
    }

    #[test]
    fn aba_atual_rejeita_colisao_sem_alterar_entrada() {
        let mut app = App::default();
        app.workbook.escrever_celula(0, 0, 0, "ID".into());
        app.workbook.escrever_celula(0, 1, 0, "9".into());
        abrir_aba_para_teste(&mut app);
        app.evento_openquery(Evento::Destino(DestinoModo::AbaAtual));
        app.concluir_openquery();
        assert_eq!(app.workbook.len(),1);
        assert!(app.status.contains("já contém dados"));
        assert_eq!(app.workbook.valor(0,1,0),Value::Number(9.));
        assert!(registro::listar(&app.workbook).unwrap().is_empty());
    }
    #[test]
    fn aba_atual_vazia_recebe_resultado_e_vinculo() {
        let mut app = App::default();
        app.workbook.escrever_celula(0,0,0,"Código".into());
        app.workbook.escrever_celula(0,1,0,"42".into());
        abrir_aba_para_teste(&mut app);
        let nova=app.workbook.criar_aba("Destino");
        app.folha=nova;
        app.evento_openquery(Evento::Destino(DestinoModo::AbaAtual));
        app.concluir_openquery();
        assert_eq!(app.workbook.len(),2);
        assert_eq!(app.workbook.valor(nova,1,0),Value::Number(42.));
        let consultas=registro::listar(&app.workbook).unwrap();
        assert_eq!(consultas[0].dados["destino"]["modo"],"aba_atual");
        assert_eq!(consultas[0].dados["destino"]["nomeAba"],"Destino");
    }

    #[test]
    fn persistir_e_atualizar_na_mesma_aba_sem_acumular_linhas() {
        let mut app = App::default();
        app.workbook.escrever_celula(0, 0, 0, "MWh".into());
        for (r, valor) in ["1","2","3"].iter().enumerate() {
            app.workbook.escrever_celula(0, (r + 1) as u32, 0, (*valor).into());
        }
        abrir_aba_para_teste(&mut app);
        app.concluir_openquery();
        assert_eq!(app.workbook.len(), 2);
        assert!(app.workbook.aba(1).unwrap().sheet.oq.is_some());
        let id = registro::listar(&app.workbook).unwrap()[0].dados["id"].as_str().unwrap().to_string();
        app.workbook.escrever_celula(0, 1, 0, "10".into());
        app.atualizar_consulta_salva(&id);
        assert_eq!(app.workbook.len(), 2);
        assert_eq!(app.workbook.valor(1, 1, 0), Value::Number(10.0));
        assert_eq!(registro::listar(&app.workbook).unwrap().len(), 1);
    }

    #[test]
    fn consulta_cria_tabela_vinculada_e_preserva_id_na_atualizacao() {
        let mut app = App::default();
        app.workbook.escrever_celula(0, 0, 0, "Id".into());
        app.workbook.escrever_celula(0, 1, 0, "123".into());
        abrir_aba_para_teste(&mut app);
        app.concluir_openquery();
        let table_before: Vec<serde_json::Value> = serde_json::from_str(
            app.workbook.aba(1).unwrap().sheet.tb.as_deref().unwrap()).unwrap();
        assert_eq!(table_before.len(),1);
        let id = table_before[0]["openQueryId"].as_str().unwrap().to_owned();
        app.workbook.escrever_celula(0, 1, 0, "456".into());
        app.atualizar_consulta_salva(&id);
        let table_after: Vec<serde_json::Value> = serde_json::from_str(
            app.workbook.aba(1).unwrap().sheet.tb.as_deref().unwrap()).unwrap();
        assert_eq!(table_after.len(),1);
        assert_eq!(table_after[0]["id"],table_before[0]["id"]);
        assert_eq!(table_after[0]["openQueryId"],id);
    }

    #[test]
    fn consulta_gravada_sobrevive_fshz_e_atualiza_apos_reabrir() {
        let mut app = App::default();
        app.workbook.escrever_celula(0, 0, 0, "Consumo".into());
        app.workbook.escrever_celula(0, 1, 0, "7".into());
        abrir_aba_para_teste(&mut app);
        app.concluir_openquery();
        let bytes = feathersheet_io::da_workbook::pasta_gravar_bytes(
            &app.workbook, app.folha as u32).unwrap();
        let reaberta = feathersheet_io::para_workbook::para_workbook(
            &feathersheet_io::fshz_read::ler_fshz(&bytes).unwrap());
        let id = registro::listar(&reaberta).unwrap()[0].dados["id"]
            .as_str().unwrap().to_string();
        assert_eq!(reaberta.aba(1).unwrap().sheet.oq.is_some(), true);
        let mut app2 = App::default();
        app2.workbook = reaberta;
        app2.workbook.escrever_celula(0, 1, 0, "21".into());
        app2.atualizar_consulta_salva(&id);
        assert_eq!(app2.workbook.len(), 2);
        assert_eq!(app2.workbook.valor(1, 1, 0), Value::Number(21.0));
    }

    #[test]
    fn fonte_removida_nunca_altera_resultado_salvo() {
        let mut app = App::default();
        app.workbook.escrever_celula(0, 0, 0, "A".into());
        app.workbook.escrever_celula(0, 1, 0, "2".into());
        abrir_aba_para_teste(&mut app);
        app.concluir_openquery();
        let id = registro::listar(&app.workbook).unwrap()[0].dados["id"]
            .as_str().unwrap().to_string();
        assert!(app.workbook.renomear_aba(0, "OrigemRenomeada"));
        let anterior = app.workbook.valor(1, 1, 0);
        app.atualizar_consulta_salva(&id);
        assert_eq!(app.workbook.valor(1, 1, 0), anterior);
        assert_eq!(app.workbook.len(), 2);
        assert!(app.status.contains("foi removida"));
    }

    #[test]
    fn crescer_resultado_nao_apaga_dados_manuais_no_destino() {
        let mut app = App::default();
        app.workbook.escrever_celula(0, 0, 0, "MWh".into());
        app.workbook.escrever_celula(0, 1, 0, "5".into());
        abrir_aba_para_teste(&mut app);
        app.concluir_openquery();
        let id = registro::listar(&app.workbook).unwrap()[0].dados["id"]
            .as_str().unwrap().to_string();
        app.workbook.escrever_celula(1, 2, 0, "NOTA".into());
        app.workbook.escrever_celula(0, 2, 0, "6".into());
        app.abrir_consulta_salva(&id);
        // A consulta guarda a origem escolhida: amplia para A1:A3 à mão,
        // como a pessoa faria no editor, para o resultado crescer.
        let area = Rect::new(0, 0, 2, 0);
        let fonte = super::ler_tabela(&app.workbook, 0, area.clone()).unwrap();
        let editor = app.openquery.as_mut().expect("editor aberto");
        editor.fonte = fonte;
        editor.origem = area;
        editor.registrar_passos();
        app.concluir_openquery();
        assert!(app.status.contains("fora da área anterior"), "{}", app.status);
        assert_eq!(app.workbook.valor(1, 2, 0), Value::Text("NOTA".into()));
        assert_eq!(app.workbook.valor(1, 1, 0), Value::Number(5.));
    }

    #[test]
    fn atualizar_limpa_sobra_sem_apagar_celula_fora_do_resultado() {
        let mut app = App::default();
        app.workbook.escrever_celula(0, 0, 0, "Número".into());
        app.workbook.escrever_celula(0, 1, 0, "11".into());
        app.workbook.escrever_celula(0, 2, 0, "12".into());
        abrir_aba_para_teste(&mut app);
        app.concluir_openquery();
        let id = registro::listar(&app.workbook).unwrap()[0].dados["id"].as_str().unwrap().to_string();
        app.workbook.escrever_celula(1, 8, 8, "Não tocar".into());
        app.abrir_consulta_salva(&id);
        app.openquery.as_mut().unwrap().passos.push(Passo::Limite { quantas: 1.0 });
        app.openquery.as_mut().unwrap().registrar_passos();
        app.concluir_openquery();
        assert_eq!(app.workbook.valor(1, 2, 0), Value::Empty);
        assert_eq!(app.workbook.valor(1, 8, 8), Value::Text("Não tocar".into()));
    }
}

/// As colunas do resultado ((índice na fonte, nome), em ordem) quando as etapas só escolhem,
/// ordenam e renomeiam colunas; `None` se alguma mexe nos valores ou nas linhas. A ordem sai
/// da execução das próprias etapas numa linha com o índice de cada coluna.
pub(super) fn colunas_simples(cabecalho: &[String], passos: &[Passo]) -> Option<Vec<(usize, String)>> {
    let so_colunas = passos.iter().all(|p| matches!(p,
        Passo::Colunas { .. } | Passo::Renomear { .. } | Passo::RenomearColunas { .. } | Passo::Reordenar { .. }));
    if !so_colunas { return None; }
    let sonda = Tabela {
        cabecalho: cabecalho.to_vec(),
        linhas: vec![(0..cabecalho.len()).map(|i| Value::Number(i as f64)).collect()],
    };
    let saida = executar_query_limitado(sonda, passos, &HashMap::new(), u64::MAX).ok()?;
    let linha = saida.linhas.first()?;
    saida.cabecalho.iter().zip(linha).map(|(nome, v)| match v {
        Value::Number(i) => Some((*i as usize, nome.clone())),
        _ => None,
    }).collect()
}

/// #172: a consulta sobre um CSV lido aos pedaços de 16.384 registros (`CsvEmLotes`), cada
/// pedaço importado como a importação inteira.
pub(super) fn carregar_csv_em_lotes(caminho: &std::path::Path, tsv: bool, area: &Rect, passos: &[Passo],
    fontes: &HashMap<String, Tabela>, destino: &mut feathersheet_core::planilha::sheet::Sheet,
    vigia: &mut dyn FnMut(u64) -> Result<(), String>) -> Result<Rect, String> {
    let mut lotes = feathersheet_io::csv_workbook::CsvEmLotes::abrir(caminho, tsv, 16_384)?;
    let Some(primeiro) = lotes.proximo()? else { return Err(tr!("Arquivo sem colunas").into()) };
    carregar_em_lotes(primeiro, &mut || lotes.proximo(), area, passos, fontes, destino, vigia)
}

/// #172: a consulta sobre a aba `aba` de um `.fshz` lida lote a lote (`ler_fshz_em_lotes`, numa
/// thread que entrega um lote de cada vez). `None`: o arquivo só se lê inteiro (fórmulas, FSH2).
pub(super) fn carregar_fshz_em_lotes(caminho: &std::path::Path, aba: &str, area: &Rect, passos: &[Passo],
    fontes: &HashMap<String, Tabela>, destino: &mut feathersheet_core::planilha::sheet::Sheet,
    vigia: &mut dyn FnMut(u64) -> Result<(), String>) -> Result<Option<Rect>, String> {
    const PAROU: &str = "consulta parou";
    let (envia, recebe) = std::sync::mpsc::sync_channel::<Workbook>(1);
    let (caminho, aba) = (caminho.to_owned(), aba.to_owned());
    let leitor = std::thread::spawn(move || feathersheet_io::fshz_read::ler_fshz_em_lotes(&caminho, &aba,
        &mut |_, _, wb| envia.send(wb).map_err(|_| PAROU.to_owned())));
    let resultado = match recebe.recv() {
        Ok(primeiro) => carregar_em_lotes(primeiro, &mut || Ok(recebe.recv().ok()), area, passos, fontes, destino, vigia).map(Some),
        Err(_) => Ok(None),
    };
    drop(recebe); // a consulta parou antes do fim: o leitor para no próximo lote
    match leitor.join().map_err(|_| tr!("Falha na leitura do arquivo").to_string())? {
        Err(erro) if erro != PAROU => Err(erro),
        Ok(false) => Ok(None),
        _ => resultado,
    }
}

/// As etapas sobre uma fonte em pedaços (pastas de uma aba; o cabeçalho na linha `area.r0` do
/// primeiro); as linhas vão para `destino`.
fn carregar_em_lotes(primeiro: Workbook, proximo: &mut dyn FnMut() -> Result<Option<Workbook>, String>, area: &Rect,
    passos: &[Passo], fontes: &HashMap<String, Tabela>, destino: &mut feathersheet_core::planilha::sheet::Sheet,
    vigia: &mut dyn FnMut(u64) -> Result<(), String>) -> Result<Rect, String> {
    use feathersheet_core::consulta::sheet_query::{cabecalho_da_area, executar_linhas_para_aba, linha_da_aba};
    let a = area.normalized();
    let c1 = a.c1.min(feathersheet_core::celulas::refs::MAX_COLS - 1);
    let mut atual = primeiro;
    let cabecalho = cabecalho_da_area(&atual, 0, &a)?;
    let ultima = |wb: &Workbook| wb.aba(0).map_or(0, |x| x.sheet.used_rect().r1);
    let (mut r, mut fim, mut antes) = (a.r0, ultima(&atual), 0u64);
    let mut fonte = |filtros: &[feathersheet_core::consulta::query::TesteDeLinha], lidas: Option<&[bool]>| -> Result<Option<(Option<Vec<Value>>, u64)>, String> {
        r += 1;
        if r > fim {
            let Some(seguinte) = proximo()? else { return Ok(None) };
            antes += u64::from(fim) + 1;
            atual = seguinte;
            (r, fim) = (0, ultima(&atual));
        }
        Ok(Some((linha_da_aba(&atual, 0, r, a.c0, c1, filtros, lidas), antes + u64::from(r))))
    };
    executar_linhas_para_aba(cabecalho, &mut fonte, passos, fontes, destino, vigia)
}
