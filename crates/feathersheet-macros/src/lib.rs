//! Interpretador Rust para as macros JavaScript do documento.
pub mod enderecos;
pub mod procedimentos;
mod operacoes_valores;
mod funcoes_criterio;
mod funcoes_busca;
mod copiar;
mod movimento;
mod preenchimento;
mod operacoes_formato;
mod bordas;
mod operacoes_dados;
mod validacoes;
mod condicionais;
mod navegacao;
mod visiveis;
mod varias_areas;
pub mod filtro_avancado;
mod navegacao_intervalos;
mod estrutura;
mod mesclagem;
mod pasta;
pub mod formularios;
pub mod riscos;
mod formas;
mod tabelas;
pub mod gravador;
/// A forma de nome `nome` no JSON `ob` da aba (o nome padrão vale em qualquer língua).
pub use formas::achar as achar_forma;
pub use pasta::{AcaoFiltro, Contexto, Escolha, PedidoArquivo, PedidoFiltro, PedidoForma, PedidoImagem, PedidoProtecao};
pub use feather_macros::Limites;
use feather_macros::HospedeiroMacros;
use feathersheet_core::{
    celulas::{refs::parse_range_ref, estilo_parcial::{Campo, EstiloParcial, nome_do_formato}},
    planilha::workbook::Workbook,
    Value, MAX_COLS, MAX_ROWS,
};
use serde_json::{json, Value as Json};
use std::{cell::RefCell, collections::BTreeSet, rc::Rc};

#[derive(Default, Debug)]
pub struct Resultado {
    pub alterou: bool,
    pub saida: Vec<String>,
    pub erro: Option<String>,
    /// Última mensagem solicitada pela macro, só aplicável se a execução terminar bem.
    pub status: Option<String>,
    /// Pergunta Sim/Não ainda sem resposta. A execução foi desfeita: o
    /// aplicativo pergunta à pessoa e roda de novo com a resposta em
    /// [`Contexto::respostas`].
    pub pergunta: Option<String>,
    /// A [`Self::pergunta`] é de vários botões (`app.choose`); `None` é Sim/Não. A resposta
    /// (índice do botão) volta em [`Contexto::escolhas`].
    pub escolha: Option<Escolha>,
    /// A [`Self::pergunta`] pede um texto (`prompt`, o `InputBox`): o valor que vem escrito. A
    /// resposta (`None` = Cancelar) volta em [`Contexto::textos`].
    pub entrada: Option<String>,
    /// Mensagens de `alert`/`MsgBox`, na ordem, para o aplicativo mostrar.
    pub mensagens: Vec<String>,
    /// Aba que a macro deixou ativa (`wb.activate`, `sheet.activate()`).
    pub aba_ativa: Option<usize>,
    /// Arquivos pedidos (`sheet.exportPdf`, `wb.saveSheetsAs`), na ordem. A
    /// macro não grava nada: o aplicativo grava estes se ela terminou bem.
    pub arquivos: Vec<PedidoArquivo>,
    /// Formulário a abrir (`sheet.showComponent`) com os dados que a macro
    /// passou; só se ela terminou bem.
    pub formulario: Option<(String, Json)>,
    /// Mudanças no formulário aberto (`sheet.field(nome).value = …`): campo,
    /// propriedade (`value`, `enabled`, `visible`) e valor; só se terminou bem.
    pub campos: Vec<(String, String, Json)>,
    /// `sheet.hideComponent()`: fecha o formulário aberto.
    pub fechar_formulario: bool,
    /// `wb.cancelSave()`/`wb.cancelClose()` (o `Cancel = True` do `Workbook_BeforeSave` e do
    /// `Workbook_BeforeClose`): o app não grava ou não fecha. Vale mesmo com erro depois dele, como no
    /// Excel, onde o Cancel já ficou marcado.
    pub cancelar: bool,
    /// `app.shell(comando)` (o `Shell` do VBA), na ordem. A macro não roda
    /// nada: o aplicativo mostra os comandos, pergunta, e só então roda.
    pub programas: Vec<String>,
    /// `sheet.protect`/`unprotect`, na ordem; o aplicativo aplica se a macro terminou bem.
    pub protecoes: Vec<PedidoProtecao>,
    /// `sheet.showGridlines(on)`: linhas de grade por aba (id), como o `DisplayGridlines`.
    pub grades: Vec<(u32, bool)>,
    /// `sheet.autoFilter`/`showAllData`/`autoFilterOff`, na ordem; o aplicativo filtra se a macro terminou bem.
    pub filtros: Vec<PedidoFiltro>,
    /// `shape.left/top/width/height = …`, na ordem; o aplicativo move a forma se a macro terminou bem.
    pub formas: Vec<PedidoForma>,
    /// `sheet.pastePicture`: as imagens de intervalo a colar, se a macro terminou bem.
    pub imagens: Vec<PedidoImagem>,
    /// `app.openUrl(link)` (o `ShellExecute "open"` do VBA): o app abre os links web.
    pub links: Vec<String>,
}

struct Estado {
    pasta: Workbook,
    alteradas: BTreeSet<usize>,
    status: Option<String>,
    aba_ativa: usize,
    extra: pasta::Acumulado,
    /// Abas criadas, apagadas e renomeadas, para desfazer na ordem inversa se a macro der erro.
    estrutura: Vec<PassoAba>,
}

enum PassoAba {
    Criou(u32),
    /// A aba apagada inteira, onde estava e se a macro já tinha mexido nela (transação aberta).
    Apagou { indice: usize, aba: feathersheet_core::planilha::workbook::AbaViva, aberta: bool },
    Renomeou(u32, String),
}

impl Estado {
    /// Os índices guardados andam quando uma aba entra (`+1` a partir de `em`) ou sai (`-1` depois de `em`).
    fn deslocar_indices(&mut self, em: usize, entrou: bool) {
        let mover = |i: usize| if entrou { if i >= em { i + 1 } else { i } } else if i > em { i - 1 } else { i };
        self.alteradas = self.alteradas.iter().filter(|&&i| entrou || i != em).map(|&i| mover(i)).collect();
        self.aba_ativa = mover(self.aba_ativa).min(self.pasta.len().saturating_sub(1));
        self.extra.ativou = self.extra.ativou.filter(|&i| entrou || i != em).map(mover);
    }

    /// Desfaz as abas criadas, apagadas e renomeadas (a macro deu erro).
    fn desfazer_estrutura(&mut self) {
        while let Some(p) = self.estrutura.pop() {
            match p {
                PassoAba::Criou(id) => {
                    if let Some(i) = self.pasta.indice_do_id(id) {
                        self.pasta.retirar_aba(i);
                        self.deslocar_indices(i, false);
                    }
                }
                PassoAba::Apagou { indice, aba, aberta } => {
                    self.pasta.devolver_aba(indice, aba);
                    self.deslocar_indices(indice, true);
                    if aberta { self.alteradas.insert(indice); }
                }
                PassoAba::Renomeou(id, antigo) => {
                    if let Some(i) = self.pasta.indice_do_id(id) { self.pasta.renomear_aba(i, &antigo); }
                }
            }
        }
    }
}

/// `wb.addSheet`, `wb.deleteSheet`, `wb.renameSheet`: as abas entram e saem pelo id
/// (o índice das outras muda).
fn estrutura_de_abas(e: &mut Estado, op: &str, dados: &Json) -> Result<Json, String> {
    let indice = |e: &Estado, v: &Json| v.as_u64().and_then(|id| e.pasta.indice_do_id(id as u32)).ok_or_else(|| "Aba inexistente".to_string());
    match op {
        "criarAba" => {
            let nomes = e.pasta.nomes();
            let livre = |n: &str| !nomes.iter().any(|x| x.eq_ignore_ascii_case(n));
            let nome = match dados[0].as_str() {
                Some(n) if !livre(n.trim()) => return Err(feathersheet_core::trf!("Já existe uma aba chamada \"{}\"", n.trim())),
                Some(n) => n.trim().to_string(),
                None => (nomes.len() + 1..).map(|k| format!("Planilha{k}")).find(|n| livre(n)).unwrap_or_default(),
            };
            if nome.is_empty() || nome.contains('!') { return Err(feathersheet_core::tr!("Nome de aba inválido").into()); }
            // Como o Excel: antes da aba pedida, depois dela, ou antes da aba ativa.
            let em = if !dados[1].is_null() { indice(e, &dados[1])? }
                else if !dados[2].is_null() { indice(e, &dados[2])? + 1 }
                else { e.extra.ativou.unwrap_or(e.aba_ativa) };
            let em = e.pasta.inserir_aba(nome, em);
            e.deslocar_indices(em, true);
            let id = e.pasta.ids()[em];
            e.estrutura.push(PassoAba::Criou(id));
            e.extra.ativou = Some(em);
            Ok(json!(em))
        }
        "apagarAba" => {
            let i = indice(e, &dados[0])?;
            let aberta = e.alteradas.contains(&i);
            let aba = e.pasta.retirar_aba(i).ok_or_else(|| feathersheet_core::tr!("A pasta precisa ficar com pelo menos uma aba visível"))?;
            e.deslocar_indices(i, false);
            e.estrutura.push(PassoAba::Apagou { indice: i, aba, aberta });
            Ok(Json::Null)
        }
        _ => {
            let i = indice(e, &dados[0])?;
            let antigo = e.pasta.nomes()[i].clone();
            let novo = dados[1].as_str().unwrap_or_default();
            if !e.pasta.renomear_aba(i, novo) { return Err(feathersheet_core::trf!("Nome de aba inválido ou repetido: \"{novo}\"")); }
            e.estrutura.push(PassoAba::Renomeou(e.pasta.ids()[i], antigo));
            Ok(Json::Null)
        }
    }
}

/// Adaptador específico do Sheet para o motor de macros compartilhado.
/// Somente o produto conhece o Workbook, endereços A1 e suas transações.
struct HospedeiroSheet {
    estado: Rc<RefCell<Estado>>,
}

fn valor_json(valor: Value) -> Json {
    match valor {
        Value::Empty => Json::Null,
        Value::Number(n) => json!(n),
        Value::Text(s) => json!(s),
        Value::Bool(b) => json!(b),
        // Diferencia erro de planilha de texto literal "#N/A" ao
        // atravessar a ponte JSON para JavaScript.
        Value::Error(e) => json!({"__ftCellError":e.code.as_str(),"detail":e.detail}),
    }
}

fn bruto(v: &Json) -> String {
    match v {
        Json::Null => String::new(),
        Json::String(s) => s.clone(),
        Json::Bool(b) => if *b { "VERDADEIRO" } else { "FALSO" }.into(),
        // Conta do JS chega como 9980.0: a célula guarda "9980", como o número digitado.
        Json::Number(n) => match n.as_f64() {
            Some(x) if x.fract() == 0.0 && x.abs() < 1e15 => format!("{}", x as i64),
            _ => n.to_string(),
        },
        // `app.error(…)`/`CVErr`: o literal do erro, que a célula lê de volta como erro (não o JSON do objeto).
        Json::Object(m) => match m.get("__ftCellError").and_then(Json::as_str) {
            Some(codigo) => codigo.to_string(),
            None => v.to_string(),
        },
        outro => outro.to_string(),
    }
}

impl HospedeiroMacros for HospedeiroSheet {
    fn chamar(&self, op: &str, dados: &Json) -> Result<Json, String> {
        if let Some(r) = varias_areas::executar(op, dados, &|o, d| self.chamar(o, d)) { return r; }
        let mut e = self.estado.borrow_mut();
        if pasta::OPERACOES.contains(&op) {
            let nomes = e.pasta.nomes();
            let ids = e.pasta.ids();
            let ativa = e.aba_ativa;
            return pasta::executar(op, dados, &mut e.extra, &nomes, &ids, ativa)
                .unwrap_or_else(|| Err(feathersheet_core::trf!("Operação desconhecida: {op}")));
        }
        let resposta = if op == "nomes" {
            json!(e.pasta.nomes())
        } else if op == "idAba" {
            let i = dados[0].as_u64().ok_or_else(|| feathersheet_core::tr!("Índice de aba inválido"))? as usize;
            json!(e.pasta.ids().get(i).ok_or("Aba inexistente")?)
        } else if op == "nomeAba" {
            let i = dados[0].as_u64().and_then(|id| e.pasta.indice_do_id(id as u32)).ok_or("Aba inexistente")?;
            json!(e.pasta.nomes()[i])
        } else if matches!(op, "criarAba" | "apagarAba" | "renomearAba") {
            estrutura_de_abas(&mut e, op, dados)?
        } else if op == "indiceAba" {
            // API wb.sheet de api-pasta.ts: nomes sem distinção
            // de maiúsculas/minúsculas, usando Workbook::indice_por_nome.
            let nome = dados[0].as_str().ok_or_else(|| feathersheet_core::tr!("O nome da aba precisa ser texto"))?;
            // O nome exato primeiro: o Excel aceita aba com espaço no fim ("ESTUDO ").
            json!(e.pasta.indice_por_nome(nome).or_else(|| e.pasta.nomes().iter().position(|n| n.trim().to_lowercase() == nome.trim().to_lowercase())))
        } else if matches!(op, "worksheetCountIf" | "worksheetSumIf"
            | "worksheetAverageIf" | "worksheetAverage" | "worksheetMedian"
            | "worksheetSum" | "worksheetCount" | "worksheetCountA"
            | "worksheetMax" | "worksheetMin") {
            funcoes_criterio::executar(op, dados)?
        } else if matches!(op, "worksheetVLookup" | "worksheetHLookup"
            | "worksheetMatch" | "worksheetIndex") {
            funcoes_busca::executar(op, dados)?
        } else if op == "appCalculate" {
            let aba = e.aba_ativa;
            let folha = e.pasta.aba_mut(aba)
                .ok_or("app.calculate: aba ativa inexistente")?;
            folha.sheet.invalidar_todos_calculos();
            Json::Null
        } else if op == "mostrarFormulario" {
            let nome = dados[0].as_str().ok_or_else(|| feathersheet_core::tr!("showComponent: o nome do formulário precisa ser texto"))?;
            let lista = formularios::ler(e.pasta.formularios.as_deref())?;
            let f = formularios::obter(&lista, nome).ok_or_else(|| feathersheet_core::trf!("showComponent: não existe o formulário \"{nome}\""))?;
            let extra = if dados[1].is_object() || dados[1].is_null() { dados[1].clone() }
                else { return Err(feathersheet_core::tr!("showComponent: os dados precisam ser um objeto { campo: valor }").into()) };
            e.extra.formulario = Some((f.nome.clone(), extra));
            Json::Null
        } else if op == "campoFormulario" {
            let nome = dados[0].as_str().ok_or_else(|| feathersheet_core::tr!("field: o nome do campo precisa ser texto"))?;
            let prop = dados[1].as_str().unwrap_or_default();
            if !matches!(prop, "value" | "enabled" | "visible" | "backColor" | "foreColor" | "caption") { return Err(format!("field: propriedade \"{prop}\" desconhecida")); }
            if e.extra.campos.len() >= 1000 { return Err(feathersheet_core::tr!("field: mudanças demais no formulário numa execução").into()); }
            e.extra.campos.push((nome.to_owned(), prop.to_owned(), dados[2].clone()));
            Json::Null
        } else if op == "fecharFormulario" {
            e.extra.fechar_formulario = true;
            Json::Null
        } else if op == "cancelarEvento" {
            e.extra.cancelar = true;
            Json::Null
        } else if op == "appStatus" {
            let mensagem = dados.get(0).and_then(Json::as_str)
                .ok_or_else(|| feathersheet_core::tr!("app.status: informe uma mensagem de texto"))?;
            // Não permite textos enormes na barra de status.
            e.status = Some(mensagem.chars().take(1024).collect());
            Json::Null
        } else if op == "appError" {
            // Os códigos de erro pertencem ao motor Rust, não a JS.
            let codigo = dados.get(0).and_then(Json::as_str)
                .and_then(feathersheet_core::celulas::values::ErrorCode::from_code)
                .ok_or_else(|| feathersheet_core::tr!("app.error: código de erro de planilha inválido"))?;
            let detalhe = dados.get(1).and_then(Json::as_str)
                .map(|s|s.chars().take(2048).collect::<String>());
            json!({"__ftCellError":codigo.as_str(),"detail":detalhe})
        } else if op == "appRgb" {
            let canal = |i: usize| -> Result<u8, String> {
                let n = dados[i].as_u64().ok_or_else(|| feathersheet_core::tr!("RGB exige inteiros de 0 a 255"))?;
                u8::try_from(n).map_err(|_|feathersheet_core::tr!("RGB exige canais de 0 a 255").into())
            };
            json!(enderecos::rgb_vba(canal(0)?, canal(1)?, canal(2)?))
        } else if op == "appVbaColorToHex" {
            let n = dados[0].as_i64().ok_or("Cor VBA exige numero inteiro")?;
            json!(enderecos::vba_cor_hex(n as u32))
        } else {
            // O objeto da aba no JavaScript guarda o id: o índice muda quando se cria ou apaga aba.
            let id = dados[0].as_u64().ok_or_else(|| feathersheet_core::tr!("Aba inválida"))?;
            let aba = e.pasta.indice_do_id(id as u32).ok_or_else(|| "Aba inexistente".to_string())?;
            // API de navegação: cada comando é escalar; nunca gera
            // uma matriz 10M x 16K para devolver metadados.
            if op == "tableRange" {
                let s = &e.pasta.aba(aba).ok_or("Aba inexistente")?.sheet;
                return tabelas::parte(s, &dados[1], dados[2].as_str().unwrap_or("range"));
            }
            if matches!(op, "lastRow" | "lastColumn" | "getLastRow"
                | "getLastColumn" | "getDataRange" | "address")
            {
                use feathersheet_core::celulas::refs::{cell_name,col_index};
                let s=&mut e.pasta.aba_mut(aba).unwrap().sheet;
                return match op {
                    "lastRow" => Ok(json!(s.max_row_ts() + 1)),
                    "lastColumn" => Ok(json!(s.max_col_ts() + 1)),
                    "getLastRow" => {
                        let coluna=if let Some(nome)=dados[1].as_str() {
                            col_index(nome.trim()).ok_or_else(||feathersheet_core::trf!("Coluna inválida: {nome} (use A a XFD)"
                            ))?
                        } else {
                            let n=dados[1].as_u64()
                                .ok_or_else(|| feathersheet_core::tr!("Coluna deve ser letra ou número inteiro a partir de 1"))?;
                            if n==0 || n>u64::from(MAX_COLS) {
                                return Err(feathersheet_core::tr!("Coluna fora dos limites (1 a 16384)").into());
                            }
                            (n-1) as u32
                        };
                        Ok(json!(s.ultima_linha_na_coluna(coluna)))
                    }
                    "getLastColumn" => {
                        let n=dados[1].as_u64().ok_or_else(|| feathersheet_core::tr!("Linha deve ser número inteiro a partir de 1"))?;
                        if n==0 || n>u64::from(MAX_ROWS) {
                            return Err(feathersheet_core::trf!("Linha fora dos limites (1 a {MAX_ROWS})"));
                        }
                        Ok(json!(s.ultima_coluna_na_linha((n-1) as u32)))
                    }
                    "getDataRange" => {
                        s.acertar_limites();
                        if s.is_empty() { Ok(Json::Null) }
                        else {
                            let usada=s.used_rect();
                            let ret=feathersheet_core::celulas::refs::Rect::new(
                                0,0,usada.r1,usada.c1,
                            );
                            Ok(json!(operacoes_valores::endereco_a1(&ret)))
                        }
                    }
                    "address" => {
                        let linha=dados[1].as_u64()
                            .ok_or_else(|| feathersheet_core::tr!("Linha deve ser inteiro a partir de 1"))?;
                        let coluna=dados[2].as_u64()
                            .ok_or_else(|| feathersheet_core::tr!("Coluna deve ser inteiro a partir de 1"))?;
                        if linha==0 || linha>u64::from(MAX_ROWS)
                            || coluna==0 || coluna>u64::from(MAX_COLS) {
                            return Err(feathersheet_core::tr!("Endereço fora dos limites da planilha").into());
                        }
                        Ok(json!(cell_name((linha-1) as u32,(coluna-1) as u32)))
                    }
                    _ => unreachable!(),
                };
            }
            if matches!(op, "insertRow" | "deleteRow" | "insertColumn" | "deleteColumn") {
                let estado: &mut Estado = &mut *e;
                movimento::linhas_colunas(&mut estado.pasta, &mut estado.alteradas, aba, op, &dados[1], &dados[2])?;
                return Ok(Json::Null);
            }
            if formas::OPERACOES.contains(&op) {
                // Formas pelo nome (`sheet.shape`): `alterar_objetos` entra na transação da macro.
                let iniciou = e.alteradas.insert(aba);
                if iniciou { e.pasta.aba_mut(aba).unwrap().sheet.abrir_transacao(); }
                let mut resultado = Err(String::new());
                e.pasta.editar(aba, |sheet| { resultado = formas::executar(op, sheet, dados); });
                let mudou = resultado.as_ref().is_ok_and(|(_, m)| *m);
                if iniciou && !mudou {
                    e.pasta.aba_mut(aba).unwrap().sheet.reverter_transacao();
                    e.alteradas.remove(&aba);
                }
                return resultado.map(|(r, _)| r);
            }
            if matches!(op, "setRowHeight" | "setColumnWidth" | "hideRow" | "hideColumn") {
                // API de dimensões: o armazenamento e o undo já existem
                // em Sheet::definir_dimensao / alterar_visibilidade_dimensoes.
                let acao = estrutura::preparar(op, dados)?;
                let iniciou = e.alteradas.insert(aba);
                if iniciou {
                    e.pasta.aba_mut(aba).unwrap().sheet.abrir_transacao();
                }
                let mut resultado = Ok(false);
                e.pasta.editar(aba, |sheet| {
                    resultado = estrutura::aplicar(sheet, acao);
                });
                let mudou = resultado?;
                if iniciou && !mudou {
                    e.pasta.aba_mut(aba).unwrap().sheet.reverter_transacao();
                    e.alteradas.remove(&aba);
                }
                return Ok(Json::Null);
            }
            if op == "autoFitColumns" {
                // A mesma medida do duplo clique na borda da coluna (`operacoes::autoajuste`).
                let endereco = dados[1].as_str().ok_or("autoFitColumns: informe as colunas (\"A:F\")")?;
                let area = parse_range_ref(endereco).ok_or_else(|| feathersheet_core::trf!("Endereço inválido: {endereco}"))?.normalized();
                let sheet = &e.pasta.aba(aba).unwrap().sheet;
                let padrao = sheet.largura_padrao.unwrap_or(122);
                let larguras = feathersheet_core::operacoes::autoajuste::larguras_ideais(&e.pasta, aba, area.c0, area.c1, padrao, &mesclagem::ler(sheet));
                let iniciou = e.alteradas.insert(aba);
                if iniciou { e.pasta.aba_mut(aba).unwrap().sheet.abrir_transacao(); }
                let mut mudou = false;
                let mut erro = None;
                e.pasta.editar(aba, |sheet| {
                    for (indice, pixels) in larguras {
                        match estrutura::aplicar(sheet, estrutura::Acao::Definir { coluna: true, indice, pixels }) {
                            Ok(m) => mudou |= m,
                            Err(x) => { erro = Some(x); break; }
                        }
                    }
                });
                if let Some(x) = erro { return Err(x); }
                if iniciou && !mudou {
                    e.pasta.aba_mut(aba).unwrap().sheet.reverter_transacao();
                    e.alteradas.remove(&aba);
                }
                return Ok(Json::Null);
            }
            if matches!(op, "offset" | "resize" | "columnOf" | "rowOf") {
                return navegacao_intervalos::executar(op, dados);
            }
            // getRegion do api-navegacao.ts: o algoritmo já é nativo
            // em feathersheet-core::operacoes::ops::regiao_atual. Não
            // duplicar a expansão de vizinhança no host das macros.
            if op == "filtroAvancado" || op == "mostrarListaAvancada" {
                return filtro_avancado_no_host(&mut e, aba, op, dados);
            }
            if op == "getRegion" {
                let endereco=dados[1].as_str()
                    .ok_or_else(|| feathersheet_core::tr!("getRegion: informe o endereço A1 da seleção"))?;
                let area=parse_range_ref(endereco)
                    .ok_or_else(||feathersheet_core::trf!("getRegion: endereço inválido: {endereco}"))?
                    .normalized();
                if area.sheet.is_some() {
                    return Err(feathersheet_core::tr!("Use wb.sheet(nome).getRegion(endereço) para outra aba").into());
                }
                let folha=&e.pasta.aba(aba).unwrap().sheet;
                let regiao=feathersheet_core::operacoes::ops::regiao_atual(folha,area);
                return Ok(json!(operacoes_valores::endereco_a1(&regiao)));
            }
            // `Evaluate("SUM(A1:A3)")`/`[SUM(A1:A3)]` do VBA: a fórmula em texto, no jeito do Excel
            // (vírgula separa argumentos), avaliada nesta aba como se estivesse em A1.
            if op == "evaluate" {
                let texto = dados[1].as_str().ok_or_else(|| feathersheet_core::tr!("Fórmula do Evaluate inválida"))?;
                let mut corpo = String::with_capacity(texto.len());
                let mut aspas = false;
                for c in texto.trim().trim_start_matches('=').chars() {
                    if c == '"' { aspas = !aspas; }
                    corpo.push(if c == ',' && !aspas { ';' } else { c });
                }
                let no = feathersheet_core::formula::parser::parse_formula(&corpo)
                    .map_err(|_| feathersheet_core::trf!("Evaluate não entendeu a fórmula: {texto}"))?;
                return Ok(valor_json(e.pasta.avaliar_em(aba, 0, 0, &no)));
            }
            if op == "find" {
                let texto = dados[1].as_str().ok_or_else(|| feathersheet_core::tr!("Texto da busca inválido"))?;
                let opcoes = &dados[2];
                let sheet = &e.pasta.aba(aba).unwrap().sheet;
                if sheet.is_empty() { return Ok(Json::Null); }
                let usada = sheet.used_rect();
                let pedido = if let Some(endereco) = opcoes["range"].as_str() {
                    let pedido = parse_range_ref(endereco)
                        .ok_or_else(||feathersheet_core::trf!("Intervalo de busca inválido: {endereco}"))?
                        .normalized();
                    if pedido.sheet.is_some() {
                        return Err(feathersheet_core::tr!("Use wb.sheet(nome).find(...) para outra aba").into());
                    }
                    pedido
                } else {
                    usada.clone()
                };
                let area = (
                    pedido.r0.max(usada.r0), pedido.c0.max(usada.c0),
                    pedido.r1.min(usada.r1), pedido.c1.min(usada.c1),
                );
                if area.0 > area.2 || area.1 > area.3 {
                    return Ok(Json::Null);
                }
                let area = feathersheet_core::celulas::refs::Rect::new(
                    area.0,area.1,area.2,area.3,
                );
                if area.area() > 500_000 {
                    return Err(feathersheet_core::tr!("A busca excede 500.000 células; indique options.range").into());
                }
                let depois = match opcoes["after"].as_str() {
                    Some(a) => Some(parse_range_ref(a).ok_or_else(||feathersheet_core::trf!("Célula de início da busca inválida: {a}"))?.normalized()),
                    None => None,
                };
                let busca = operacoes_valores::Busca {
                    maiusculas: opcoes["matchCase"].as_bool().unwrap_or(false),
                    inteira: opcoes["wholeCell"].as_bool().unwrap_or(false),
                    formulas: opcoes["inFormulas"].as_bool().unwrap_or(false),
                    curinga: opcoes["wildcards"].as_bool().unwrap_or(false),
                    reverso: opcoes["reverse"].as_bool().unwrap_or(false),
                    por_colunas: opcoes["byColumns"].as_bool().unwrap_or(false),
                    depois: depois.map(|d| (d.r0, d.c0)),
                };
                return Ok(json!(operacoes_valores::localizar(&e.pasta,aba,&area,texto,&busca)));
            }
            let endereco = dados[1].as_str().ok_or_else(|| feathersheet_core::tr!("Endereço precisa ser texto A1"))?;
            // `range("Taxa")`: o nome definido (o desta macro ou o da pasta) que aponta para esta aba ou para nenhuma.
            let nomeado = if parse_range_ref(endereco).is_none() {
                let aqui = e.pasta.nomes().get(aba).cloned().unwrap_or_default();
                e.extra.nomes.iter().rev().cloned().chain(e.pasta.nomeados().into_iter().map(|n| (n.nome, n.area)))
                    .find(|(n, _)| n.eq_ignore_ascii_case(endereco)).map(|(_, a)| a)
                    .filter(|a| a.sheet.as_deref().is_none_or(|s| s.eq_ignore_ascii_case(&aqui)))
                    .map(|mut a| { a.sheet = None; a })
            } else { None };
            let area = match nomeado {
                Some(a) => a.normalized(),
                None => parse_range_ref(endereco).ok_or_else(|| feathersheet_core::trf!("Endereço inválido: {endereco}"))?.normalized(),
            };
            if area.sheet.is_some() { return Err(feathersheet_core::tr!("Use wb.sheet(nome).range(endereço) para outra aba")); }
            // `Cells.Copy` / `Columns("A:C").Copy` / `Columns("A").TextToColumns` / `.SpecialCells`:
            // como o Excel, só o que tem dado (a área usada da aba).
            // `areasEspeciais` devolve poucas áreas (as linhas visíveis do filtro de uma tabela
            // grande), não uma lista célula a célula: o teto dela é maior, logo abaixo.
            let area = if matches!(op, "copy" | "textToColumns" | "specialCells" | "areasEspeciais") && area.area() > 500_000 {
                let usada = e.pasta.aba(aba).map(|a| a.sheet.used_rect()).ok_or("Aba inexistente")?;
                let (r0, c0, r1, c1) = (area.r0.max(usada.r0), area.c0.max(usada.c0), area.r1.min(usada.r1), area.c1.min(usada.c1));
                if r0 > r1 || c0 > c1 { return Ok(Json::Null); }
                // A colagem ancora no canto pedido: o recorte começa nele.
                feathersheet_core::celulas::refs::Rect::new(area.r0, area.c0, r1, c1)
            } else { area };
            // Leitura de uma única célula/metadata: sem percorrer A:A.
            if !matches!(op, "area" | "getText" | "getAddress" | "getFormat" | "intersect" | "union" | "rowCount" | "columnCount" | "isMerged" | "unmerge" | "setDataValidation" | "clearDataValidation"
                | "addConditionalFormat" | "addColorScale" | "addDataBar" | "clearConditionalFormats"
                // Ordenar e tirar repetidas rodam inteiros no motor (nada volta célula a célula).
                | "sort" | "removeDuplicates")
                && u64::from(area.r1-area.r0+1) * u64::from(area.c1-area.c0+1) > if op == "areasEspeciais" { 20_000_000 } else { 500_000 } {
                return Err(feathersheet_core::tr!("Restrinja o intervalo a 500.000 células"));
            }
            match op {
                "addConditionalFormat" | "addColorScale" | "addDataBar" | "clearConditionalFormats" => {
                    let novo=condicionais::preparar(
                        &e.pasta.aba(aba).unwrap().sheet,&area,op,&dados[2],
                    )?;
                    if e.pasta.aba(aba).unwrap().sheet.r != novo {
                        if e.alteradas.insert(aba) {
                            e.pasta.aba_mut(aba).unwrap().sheet.abrir_transacao();
                        }
                        e.pasta.editar(aba,|sheet|{sheet.alterar_condicionais(novo,&area);});
                    }
                    Json::Null
                }
                "setDataValidation" | "clearDataValidation" => {
                    // Metadados de validação: não percorremos a grade.
                    // Planeja e serializa antes de abrir a transação.
                    let novo = validacoes::preparar(
                        &e.pasta.aba(aba).unwrap().sheet,&area,op,&dados[2],
                    )?;
                    let precisa = e.pasta.aba(aba).unwrap().sheet.va != novo;
                    if precisa {
                        if e.alteradas.insert(aba) {
                            e.pasta.aba_mut(aba).unwrap().sheet.abrir_transacao();
                        }
                        e.pasta.editar(aba,|sheet| {
                            sheet.alterar_validacoes(novo,&area);
                        });
                    }
                    Json::Null
                }
                "isMerged" => {
                    json!(mesclagem::esta_mesclada(
                        &e.pasta.aba(aba).unwrap().sheet, &area,
                    ))
                }
                "merge" | "unmerge" => {
                    let plano=mesclagem::preparar(
                        &e.pasta.aba(aba).unwrap().sheet,&area,op=="merge",
                    )?;
                    if plano.tem_alteracoes() {
                        if e.alteradas.insert(aba) {
                            e.pasta.aba_mut(aba).unwrap().sheet.abrir_transacao();
                        }
                        e.pasta.editar(aba,|sheet|mesclagem::aplicar(sheet,&area,plano));
                    }
                    Json::Null
                }
                "specialCells" | "areasEspeciais" => {
                    let tipo = dados[2].as_str()
                        .ok_or_else(|| feathersheet_core::tr!("specialCells exige o tipo: blanks, formulas, constants, errors ou visible"))?;
                    let celulas = navegacao::celulas_especiais(&e.pasta, aba, &area, tipo, &e.extra.filtros)?;
                    if op == "areasEspeciais" { json!(varias_areas::endereco(&celulas)) }
                    else { json!(celulas.iter().map(|&(r, c)| feathersheet_core::celulas::refs::cell_name(r, c)).collect::<Vec<_>>()) }
                }
                "intersect" | "union" => {
                    // Reaproveita as operações de retângulo já portadas
                    // de enderecos.ts; não cria um motor de geometria novo.
                    let segundo = dados[2].as_str()
                        .ok_or_else(|| feathersheet_core::tr!("O segundo intervalo precisa ser um endereço A1"))?;
                    let outro = parse_range_ref(segundo)
                        .ok_or_else(||feathersheet_core::trf!("Intervalo inválido: {segundo}"))?
                        .normalized();
                    if outro.sheet.is_some() {
                        return Err(feathersheet_core::tr!("Use a mesma aba para intersect e union").into());
                    }
                    if op == "intersect" {
                        json!(enderecos::intersecao(&area, &outro)
                            .map(|r| operacoes_valores::endereco_a1(&r)))
                    } else {
                        json!(operacoes_valores::endereco_a1(
                            &enderecos::uniao(&area, &outro)))
                    }
                }
                "setBorder" | "setOutline" => {
                    let opts = bordas::preparar(&area, op, &dados[2])?;
                    let iniciou = e.alteradas.insert(aba);
                    if iniciou {
                        e.pasta.aba_mut(aba).unwrap().sheet.abrir_transacao();
                    }
                    let mut mudadas = 0;
                    e.pasta.editar(aba, |sheet| {
                        mudadas = bordas::aplicar(sheet, &area, &opts);
                    });
                    if iniciou && mudadas == 0 {
                        e.pasta.aba_mut(aba).unwrap().sheet.reverter_transacao();
                        e.alteradas.remove(&aba);
                    }
                    Json::Null
                }
                comando if operacoes_formato::comando(comando) => {
                    let patch = operacoes_formato::preparar(op, dados)?;
                    let texto = if op == "setHyperlink" {
                        dados[3].as_str()
                    } else { None };
                    if op == "setHyperlink" && !dados[3].is_null() && texto.is_none() {
                        return Err(feathersheet_core::tr!("O texto do hyperlink deve ser uma string").into());
                    }
                    let iniciou = e.alteradas.insert(aba);
                    if iniciou {
                        e.pasta.aba_mut(aba).unwrap().sheet.abrir_transacao();
                    }
                    let mut mudadas = 0;
                    e.pasta.editar(aba, |sheet| {
                        mudadas = operacoes_formato::aplicar(sheet, &area, &patch, texto);
                    });
                    if iniciou && mudadas == 0 {
                        e.pasta.aba_mut(aba).unwrap().sheet.reverter_transacao();
                        e.alteradas.remove(&aba);
                    }
                    Json::Null
                }
                "autoFill" => {
                    let alvo = dados[2].as_str()
                        .ok_or_else(|| feathersheet_core::tr!("O destino de autoFill precisa ser texto A1"))?;
                    let alvo = parse_range_ref(alvo)
                        .ok_or_else(||feathersheet_core::trf!("Destino inválido: {alvo}"))?
                        .normalized();
                    if !preenchimento::validar(&area, &alvo)? {
                        json!(0)
                    } else {
                        // A série, a fórmula deslocada e os estilos são
                        // calculados pelo motor Rust existente.
                        let iniciou = e.alteradas.insert(aba);
                        if iniciou {
                            e.pasta.aba_mut(aba).unwrap().sheet.abrir_transacao();
                        }
                        let mut preenchidas=0;
                        e.pasta.editar(aba, |sheet| {
                            preenchidas = preenchimento::aplicar(sheet, &area, &alvo);
                        });
                        if iniciou && preenchidas == 0 {
                            e.pasta.aba_mut(aba).unwrap().sheet.reverter_transacao();
                            e.alteradas.remove(&aba);
                        }
                        json!(preenchidas)
                    }
                }
                "deleteCells" | "insertCells" => {
                    let padrao = if op == "deleteCells" { "up" } else { "down" };
                    let sentido = dados[2].as_str().unwrap_or(padrao);
                    let estado: &mut Estado = &mut *e;
                    movimento::deslocar_celulas(
                        &mut estado.pasta, &mut estado.alteradas,
                        aba, &area, op == "insertCells", sentido,
                    )?;
                    Json::Null
                }
                "move" => {
                    let destino = dados[2].as_str()
                        .ok_or_else(|| feathersheet_core::tr!("Destino de move precisa ser endereço A1"))?;
                    let destino = parse_range_ref(destino)
                        .ok_or_else(||feathersheet_core::trf!("Destino inválido: {destino}"))?
                        .normalized();
                    let estado: &mut Estado = &mut *e;
                    movimento::mover(
                        &mut estado.pasta, &mut estado.alteradas,
                        aba, &area, &destino,
                    )?;
                    Json::Null
                }
                "copy" => {
                    // 1. Planejar e congelar a origem ANTES de alterar a
                    // planilha: cópias sobrepostas têm a mesma semântica TS.
                    let destino = dados[2].as_str()
                        .ok_or_else(|| feathersheet_core::tr!("Destino da cópia precisa ser endereço A1"))?;
                    // Colar em outra aba: { sheet: "Nome" } ou "Nome!B2" / "'Nome X'!B2".
                    let (prefixo, endereco) = match destino.rsplit_once('!') {
                        Some((a, b)) => (Some(a.trim_matches('\'').replace("''", "'")), b),
                        None => (None, destino),
                    };
                    let destino = parse_range_ref(endereco)
                        .ok_or_else(||feathersheet_core::trf!("Destino inválido: {destino}"))?
                        .normalized();
                    let nome_destino = dados[3]["sheet"].as_str().map(str::to_owned).or(prefixo);
                    let alvo = match nome_destino {
                        Some(n) => (0..e.pasta.len()).find(|&i| e.pasta.aba(i)
                            .is_some_and(|a| a.sheet.name.eq_ignore_ascii_case(&n)))
                            .ok_or_else(|| feathersheet_core::trf!("Aba de destino inexistente: {n}"))?,
                        None => aba,
                    };
                    let modo = copiar::Modo::ler(
                        dados[3]["paste"].as_str().unwrap_or("all")
                    )?;
                    let plano = copiar::preparar(
                        &e.pasta, aba, &area, &destino, modo,
                    )?;
                    if let Some(plano) = plano {
                        let iniciou = e.alteradas.insert(alvo);
                        if iniciou {
                            e.pasta.aba_mut(alvo).unwrap().sheet.abrir_transacao();
                        }
                        let mut alteradas = 0;
                        e.pasta.editar(alvo, |sheet| {
                            alteradas = copiar::aplicar(sheet, plano);
                        });
                        if iniciou && alteradas == 0 {
                            e.pasta.aba_mut(alvo).unwrap().sheet.reverter_transacao();
                            e.alteradas.remove(&alvo);
                        }
                    }
                    Json::Null
                }
                "clearContents" | "clearFormats" | "replace" => {
                    let antigo = if op == "replace" {
                        Some(dados[2].as_str().ok_or_else(|| feathersheet_core::tr!("Texto de busca inválido"))?)
                    } else { None };
                    let novo = if op == "replace" {
                        dados[3].as_str().ok_or_else(|| feathersheet_core::tr!("Texto de substituição inválido"))?
                    } else { "" };
                    let match_case = dados[4]["matchCase"].as_bool().unwrap_or(false);
                    if antigo == Some("") {
                        return Ok(json!(0));
                    }
                    let transacao_nova = e.alteradas.insert(aba);
                    if transacao_nova {
                        e.pasta.aba_mut(aba).unwrap().sheet.abrir_transacao();
                    }
                    let mut modificadas = 0;
                    e.pasta.editar(aba, |sheet| {
                        modificadas = match op {
                            "clearContents" => operacoes_valores::limpar_conteudo(sheet, &area),
                            "clearFormats" => operacoes_valores::limpar_formatos(sheet, &area),
                            _ => operacoes_valores::substituir(
                                sheet, &area, antigo.unwrap_or_default(), novo, match_case,
                            ),
                        };
                    });
                    if modificadas == 0 && transacao_nova {
                        // Sem alteração real, não deixa transação vazia
                        // nem marca o documento como modificado.
                        e.pasta.aba_mut(aba).unwrap().sheet.reverter_transacao();
                        e.alteradas.remove(&aba);
                    }
                    if op == "replace" { json!(modificadas) } else { Json::Null }
                }
                "sort" | "removeDuplicates" | "textToColumns" => {
                    // A validação e o planejamento não alteram nada. Só
                    // abrimos uma transação quando há mudança de verdade.
                    let plano = operacoes_dados::preparar(&e.pasta, aba, &area, op, dados)?;
                    if let Some(mudanca) = plano.mudanca {
                        if e.alteradas.insert(aba) {
                            e.pasta.aba_mut(aba).unwrap().sheet.abrir_transacao();
                        }
                        e.pasta.editar(aba, |sheet| {
                            operacoes_dados::aplicar(sheet, &area, mudanca);
                        });
                    }
                    plano.resposta
                }
                "setNumberFormat" => {
                    let mascara = dados[2].as_str()
                        .ok_or_else(|| feathersheet_core::tr!("A máscara de formato deve ser texto"))?;
                    let formato = enderecos::mascara_para_estilo(mascara)?;
                    let mut patch = EstiloParcial::new();
                    patch.insert("format".into(),match nome_do_formato(formato.formato) {
                        Some(nome) => Campo::Texto(nome.into()),
                        None => Campo::Nulo,
                    });
                    patch.insert("decimals".into(),match formato.casas {
                        Some(casas) => Campo::Numero(f64::from(casas)),
                        None => Campo::Nulo,
                    });
                    patch.insert("numFmt".into(),match formato.codigo {
                        Some(codigo) => Campo::Texto(codigo),
                        None => Campo::Nulo,
                    });
                    if e.alteradas.insert(aba) {
                        e.pasta.aba_mut(aba).unwrap().sheet.abrir_transacao();
                    }
                    e.pasta.editar(aba, |sheet| {
                        // Célula a célula (inclusive as vazias), na transação da macro: o UNDO
                        // da macro inteira fica um passo só, como em set().
                        sheet.formatar_faixa(&area, &patch);
                    });
                    Json::Null
                }
                "area" => json!([area.r0,area.c0,area.r1,area.c1]),
                "rowCount" => json!(area.r1 - area.r0 + 1),
                "columnCount" => json!(area.c1 - area.c0 + 1),
                "getText" => json!(operacoes_valores::texto_exibido(&e.pasta,aba,area.r0,area.c0)),
                // O formato da primeira célula, para ler de volta o que a macro (ou a pessoa) pôs.
                "getFormat" => {
                    use feathersheet_core::celulas::style::Align;
                    let sheet = &e.pasta.aba(aba).unwrap().sheet;
                    let s = sheet.estilo_resolvido(area.r0, area.c0).unwrap_or_default();
                    let formula = sheet.is_formula(area.r0, area.c0);
                    // O AutoFilter pedido antes na macro já esconde a linha (`Rows(3).Hidden` logo depois).
                    let escondida = visiveis::linhas_escondidas(&e.pasta, aba, area.r0, area.r0, &e.extra.filtros, false)?.first() == Some(&true);
                    json!({ "bold": s.bold, "italic": s.italic, "underline": s.underline, "strikethrough": s.strike,
                        "fontColor": s.color, "background": s.bg, "fontSize": s.font_size, "fontFamily": s.font_family,
                        "alignHorizontal": match s.align { Align::Left => "left", Align::Center => "center", Align::Right => "right", Align::Auto => "general" },
                        "wrap": s.wrap, "numberFormat": enderecos::mascara_do_estilo(&s), "hasFormula": formula,
                        "rowHidden": escondida, "columnHidden": sheet.coluna_oculta(area.c0),
                        "formulaR1C1": if formula { Some(enderecos::a1_para_r1c1(&sheet.get_raw(area.r0, area.c0), area.r0 + 1, area.c0 + 1)) } else { None } })
                }
                "getAddress" => json!(operacoes_valores::endereco_a1(&area)),
                "get" => valor_json(e.pasta.valor(aba,area.r0,area.c0)),
                "raw" => json!(e.pasta.aba(aba).unwrap().sheet.get_raw(area.r0,area.c0)),
                "values" | "formulas" => json!((area.r0..=area.r1).map(|r| {
                    (area.c0..=area.c1).map(|c| if op == "values" { valor_json(e.pasta.valor(aba,r,c)) }
                        else { json!(e.pasta.aba(aba).unwrap().sheet.get_raw(r,c)) }).collect::<Vec<_>>()
                }).collect::<Vec<_>>()),
                "set" | "clear" | "setFormula" | "setFormulaR1C1" => {
                    let mut escritas = Vec::new();
                    if let Some(linhas) = dados[2].as_array().filter(|_| op == "set") {
                        for (dr,linha) in linhas.iter().enumerate() {
                            let campos = linha.as_array().cloned().unwrap_or_else(|| vec![linha.clone()]);
                            for (dc,valor) in campos.iter().enumerate() {
                                let r = area.r0 as usize + dr;
                                let c = area.c0 as usize + dc;
                                if r >= MAX_ROWS as usize || c >= MAX_COLS as usize || escritas.len() >= 500_000 {
                                    return Err(feathersheet_core::tr!("A matriz excede os limites de escrita"));
                                }
                                escritas.push((r as u32,c as u32,bruto(valor)));
                            }
                        }
                    } else {
                        let texto = if op == "clear" {
                            String::new()
                        } else { bruto(&dados[2]) };
                        // O teto do Excel por célula; sem ele, um texto enorme era clonado em cada célula da área.
                        if texto.len() > 32_767 && texto.chars().count() > 32_767 {
                            return Err(feathersheet_core::tr!("O texto passa de 32.767 caracteres, o limite de uma célula.").into());
                        }
                        if (op == "setFormula" || op == "setFormulaR1C1")
                            && !texto.trim_start().starts_with('=') {
                            return Err(feathersheet_core::tr!("A fórmula deve começar com '='").into());
                        }
                        for r in area.r0..=area.r1 {
                            for c in area.c0..=area.c1 {
                                let convertido = match op {
                                    "setFormula" => enderecos::deslocar_formula(
                                        &texto,
                                        i64::from(r) - i64::from(area.r0),
                                        i64::from(c) - i64::from(area.c0),
                                    ),
                                    "setFormulaR1C1" => enderecos::r1c1_para_a1(
                                        &texto, r + 1, c + 1,
                                    ),
                                    _ => texto.clone(),
                                };
                                escritas.push((r,c,convertido));
                            }
                        }
                    }
                    if !escritas.is_empty() {
                        if e.alteradas.insert(aba) { e.pasta.aba_mut(aba).unwrap().sheet.abrir_transacao(); }
                        e.pasta.editar(aba, |sheet| {
                            // Matriz (`Range.Value = m`): o caminho de escrita em lote (analisa uma vez,
                            // mesmo desfazer); a transação da macro já está aberta.
                            if op == "set" && dados[2].is_array() {
                                let r1 = escritas.iter().map(|e| e.0).max().unwrap_or(area.r0);
                                let c1 = escritas.iter().map(|e| e.1).max().unwrap_or(area.c0);
                                let vazio = sheet.bloco_vazio(area.r0, area.c0, r1, c1);
                                if vazio || sheet.so_literais(area.r0, area.c0, r1, c1) {
                                    // Área vazia ou só de literais: direto na coluna de dados, um passo
                                    // de desfazer que guarda só o que havia.
                                    let mut linhas: Vec<Vec<String>> = vec![Vec::new(); (r1 - area.r0 + 1) as usize];
                                    for (r,c,texto) in escritas {
                                        let l = &mut linhas[(r - area.r0) as usize];
                                        l.resize((c - area.c0) as usize, String::new());
                                        l.push(texto);
                                    }
                                    if vazio { sheet.gravar_bloco_vazio(area.r0, area.c0, linhas); }
                                    else { sheet.gravar_bloco_literais(area.r0, area.c0, linhas); }
                                } else {
                                    for (r,c,texto) in escritas { sheet.set_cell_divisao(r,c,&texto); }
                                }
                            } else {
                                for (r,c,texto) in escritas { sheet.set_cell(r,c,&texto); }
                            }
                        });
                    }
                    Json::Null
                }
                _ => return Err(feathersheet_core::trf!("Operação de macro ainda não migrada: {op}")),
            }
        };
        Ok(resposta)
    }
}

/// Executa só por comando explícito. Nenhum filesystem, rede ou DOM é exposto.
/// Escritas são agrupadas por aba e revertidas se a execução lançar erro.
/// Macro que pode inserir, excluir ou renomear (o motor esquece o histórico nisso, e a transação da macro some)
/// ou mexer em outra aba (o histórico é por aba: seriam vários Ctrl+Z). Pelo texto, largo de propósito: quem
/// executa tira uma foto da pasta antes, e o falso positivo só custa a foto.
pub fn pede_foto_da_pasta(codigo: &str) -> bool {
    let c = codigo.to_ascii_lowercase();
    ["insert", "delete", "rename", "wb.sheet", "addsheet"].iter().any(|p| c.contains(p))
}

pub fn executar(pasta: &mut Workbook, aba: usize, codigo: &str) -> Resultado {
    executar_com(pasta, aba, codigo, Contexto::default())
}

/// Como [`executar`], com o arquivo, a seleção e as respostas já dadas.
pub fn executar_com(pasta: &mut Workbook, aba: usize, codigo: &str, contexto: Contexto) -> Resultado {
    if aba >= pasta.len() {
        return Resultado { erro: Some("Aba inexistente".into()), ..Default::default() };
    }
    // O compartilhado apenas executa JS. O Sheet é dono do Workbook e do undo.
    let estado = Rc::new(RefCell::new(Estado {
        pasta: std::mem::take(pasta), alteradas: BTreeSet::new(), status: None, estrutura: Vec::new(),
        aba_ativa: aba,
        extra: pasta::Acumulado { contexto, ..Default::default() },
    }));
    let host: Rc<dyn HospedeiroMacros> = Rc::new(HospedeiroSheet {
        estado: Rc::clone(&estado),
    });
    // O prelúdio fica na MESMA linha da 1ª linha do código: as linhas do erro
    // batem com as do editor; só a coluna da linha 1 anda (ver `posicoes`).
    let valores = estado.borrow().extra.contexto.valores.as_ref().map_or_else(|| "{}".to_string(), |v| Json::Object(v.clone()).to_string());
    let prefixo = format!("(function() {{ const sheet=__sheet({aba}), planilha=sheet; const range=sheet.range, cell=sheet.cell, cells=sheet.cell, worksheets=wb.sheet, sheets=wb.sheet; const valores={valores}; globalThis.__valores=valores; __sel[sheet.__id]=__ft('selecaoInicial',[]); ");
    let script = format!("{prefixo}{codigo}\n}})()");
    let limites = estado.borrow().extra.contexto.limites.clone();
    let mut resultado = feather_macros::executar_com_limites(host, API, &script, Some(posicoes::ORIGEM), &limites);
    resultado.erro = resultado.erro.map(|e| posicoes::ajustar_erro(&e, prefixo.chars().count(), codigo));
    let mut e = estado.borrow_mut();
    let extra = std::mem::take(&mut e.extra);
    // Pergunta sem resposta: a macro seguiu com "Não", então nada fica.
    let vale = resultado.erro.is_none() && extra.pergunta.is_none();
    if !vale { e.desfazer_estrutura(); }
    let estrutura_mudou = !e.estrutura.is_empty();
    let alteradas: Vec<_> = e.alteradas.iter().copied().collect();
    for aba in &alteradas {
        e.pasta.editar(*aba, |sheet| {
            if vale { sheet.fechar_transacao(); } else { sheet.reverter_transacao(); }
        });
    }
    if vale {
        for (nome, area) in &extra.nomes { e.pasta.definir_nome(nome, area.clone()); }
    }
    *pasta = std::mem::take(&mut e.pasta);
    Resultado {
        alterou: vale && (!alteradas.is_empty() || !extra.nomes.is_empty() || estrutura_mudou),
        saida: resultado.saida,
        status: if vale {e.status.take()} else {None},
        // A pergunta vem antes do erro: ele pode ser só o caminho do "Não".
        erro: if extra.pergunta.is_none() { resultado.erro } else { None },
        mensagens: if extra.pergunta.is_none() { extra.mensagens } else { Vec::new() },
        aba_ativa: if vale { extra.ativou } else { None },
        arquivos: if vale { extra.arquivos } else { Vec::new() },
        formulario: if vale { extra.formulario } else { None },
        campos: if vale { extra.campos } else { Vec::new() },
        fechar_formulario: vale && extra.fechar_formulario,
        cancelar: extra.pergunta.is_none() && extra.cancelar,
        programas: if vale { extra.programas } else { Vec::new() },
        protecoes: if vale { extra.protecoes } else { Vec::new() },
        grades: if vale { extra.grades } else { Vec::new() },
        links: if vale { extra.links } else { Vec::new() },
        filtros: if vale { extra.filtros } else { Vec::new() },
        formas: if vale { extra.formas } else { Vec::new() },
        imagens: if vale { extra.imagens } else { Vec::new() },
        escolha: if extra.pergunta.is_some() { extra.escolha } else { None },
        entrada: if extra.pergunta.is_some() { extra.entrada } else { None },
        pergunta: extra.pergunta,
    }
}

/// Os nomes que o código cria com `sheet.defineFunction("NOME", …)`, em maiúsculas.
pub fn nomes_de_funcoes(codigo: &str) -> Vec<String> {
    let mut nomes = Vec::new();
    for pedaco in codigo.split("defineFunction(").skip(1) {
        let p = pedaco.trim_start();
        let Some(aspa) = p.chars().next().filter(|c| matches!(c, '"' | '\'' | '`')) else { continue };
        let Some(fim) = p[1..].find(aspa) else { continue };
        let nome = p[1..1 + fim].trim().to_uppercase();
        if !nome.is_empty() && nome.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '.') && !nomes.contains(&nome) {
            nomes.push(nome);
        }
    }
    nomes
}

/// Marca da linha que traz a resposta da função no `log`.
const MARCA_RESPOSTA: char = '\u{1}';

/// `=DOBRO(A1)` com `DOBRO` criada por `sheet.defineFunction` em `codigo`: roda o código numa pasta vazia
/// (quem chama está fora da janela e a pasta de verdade fica onde está) e devolve o que a função retornou.
/// `args` é a lista de argumentos em JSON, como o motor monta na chave `macro:NOME`.
// shortcut: a função não lê a planilha (a pasta é vazia); quem precisa de célula recebe o valor por argumento, como no Excel bem-comportado.
pub fn chamar_funcao(codigo: &str, nome: &str, args: &str) -> Result<Json, String> {
    let nome_js = serde_json::to_string(&nome.to_uppercase()).unwrap_or_default();
    // Tudo na mesma linha da 1ª linha do código, para o erro apontar a linha certa.
    let antes = "globalThis.__udf={};sheet.defineFunction=(n,f)=>{__udf[String(n).toUpperCase()]=f;return sheet;};";
    let depois = format!(
        "\n;{{const f=__udf[{nome_js}];if(typeof f!=='function')throw new Error('defineFunction sem função');\
         const r=f(...{args});log('{MARCA_RESPOSTA}'+JSON.stringify(r===undefined?null:r));}}"
    );
    let mut pasta = Workbook::new();
    let r = executar(&mut pasta, 0, &format!("{antes}{codigo}{depois}"));
    if let Some(e) = r.erro { return Err(e); }
    let linha = r.saida.iter().rev().find_map(|l| l.strip_prefix(MARCA_RESPOSTA)).ok_or("a função não devolveu nada")?;
    serde_json::from_str(linha).map_err(|e| e.to_string())
}

const API: &str = r#"
// O Boa vem sem `intl` (seriam MB de dados ICU): toLocaleString ignorava a
// língua e devolvia "Mon Oct 19 2026…". Aqui, pt-BR (padrão), en-US, es-ES e fr-FR.
// shortcut: só essas quatro línguas e moeda BRL/USD/EUR; outra língua cai no pt-BR.
(() => {
    const P = n => String(n).padStart(2, '0');
    const lingua = l => { l = String(l || 'pt-BR').toLowerCase(); return l.startsWith('en') ? 'en' : l.startsWith('es') ? 'es' : l.startsWith('fr') ? 'fr' : 'pt'; };
    const data = (x, l) => {
        const [d, m, a] = [x.getDate(), x.getMonth() + 1, x.getFullYear()];
        return l === 'en' ? m + '/' + d + '/' + a : l === 'es' ? d + '/' + m + '/' + a : P(d) + '/' + P(m) + '/' + a;
    };
    const hora = (x, l) => {
        if (l !== 'en') return P(x.getHours()) + ':' + P(x.getMinutes()) + ':' + P(x.getSeconds());
        const h = x.getHours() % 12 || 12;
        return h + ':' + P(x.getMinutes()) + ':' + P(x.getSeconds()) + (x.getHours() < 12 ? ' AM' : ' PM');
    };
    Date.prototype.toLocaleDateString = function (l) { return data(this, lingua(l)); };
    Date.prototype.toLocaleTimeString = function (l) { return hora(this, lingua(l)); };
    Date.prototype.toLocaleString = function (l) { l = lingua(l); return data(this, l) + ', ' + hora(this, l); };
    const numeroOriginal = Number.prototype.toLocaleString;
    Number.prototype.toLocaleString = function (l, o) {
        o = o || {}; l = lingua(l);
        let n = Number(this);
        if (!isFinite(n)) return numeroOriginal.call(n);
        const moeda = o.style === 'currency', pct = o.style === 'percent';
        if (pct) n *= 100;
        const min = o.minimumFractionDigits ?? (moeda ? 2 : 0);
        const max = Math.max(min, o.maximumFractionDigits ?? (moeda ? 2 : pct ? 0 : 3));
        let [int, dec = ''] = Math.abs(n).toFixed(max).split('.');
        while (dec.length > min && dec.endsWith('0')) dec = dec.slice(0, -1);
        const [mil, virg] = l === 'en' ? [',', '.'] : l === 'fr' ? ['\u202f', ','] : ['.', ','];
        if (o.useGrouping !== false) int = int.replace(/\B(?=(\d{3})+(?!\d))/g, mil);
        let s = (n < 0 ? '-' : '') + int + (dec ? virg + dec : '');
        if (pct) s += l === 'en' ? '%' : ' %';
        if (moeda) {
            const simbolo = { BRL: 'R$', USD: '$', EUR: '€' }[String(o.currency || 'BRL').toUpperCase()] || o.currency;
            s = l === 'es' || l === 'fr' ? s + ' ' + simbolo : simbolo + (l === 'en' ? '' : ' ') + s;
        }
        return s;
    };
})();
const __nome =(r,c) => { let s=''; for(let n=c+1;n>0;n=Math.floor((n-1)/26)) s=String.fromCharCode(65+(n-1)%26)+s; return s+(r+1); };
// O tipo de erro vive no JavaScript da macro, mas os códigos validados
// e a avaliação das fórmulas continuam pertencendo ao core Rust.
const __codigosErro = new Set(['#DIV/0!','#VALUE!','#REF!','#NAME?','#ERROR!','#NUM!','#N/A','#SPILL!','#CIRCULAR!','#CALCULANDO!','#NULL!']);
class __CellError {
    constructor(code,detail) {
        if(!__codigosErro.has(code)) throw new Error('Código de erro de planilha inválido: '+code);
        this.code=code; this.detail=detail;
        this.__ftCellError=code;
    }
    toString(){return this.code;}
}
// No próprio array que veio da ponte, e só desce em objeto: com `map`, cada célula lida
// era uma chamada de função (0,8 s em 200 mil linhas, 27/10/2026).
const __ftRevive = v => {
    if(Array.isArray(v)) {
        for(let i=0;i<v.length;i++){ const x=v[i]; if(x!==null && typeof x==='object') v[i]=__ftRevive(x); }
        return v;
    }
    if(v!==null && typeof v==='object' && __codigosErro.has(v.__ftCellError))
        return new __CellError(v.__ftCellError,v.detail);
    return v;
};
// `sheet.shape(nome)`: forma ou caixa de texto pelo nome do Excel ("TextBox 39").
// Posição pedida pela macro e ainda não aplicada (o app move a forma no fim), por aba e nome.
const __posFormas = {};
const __forma = (i, nome) => {
    const ler = () => { const r = __ft('formaLer',[i,nome]); if (!r.exists) throw new Error('A aba não tem a forma "'+nome+'"'); return r; };
    const pos = (__posFormas[i + '|' + String(nome).toLowerCase()] ??= {});
    const f = {
        name: nome,
        get exists(){ return __ft('formaLer',[i,nome]).exists; },
        get text(){ return ler().text; },
        set text(v){ __ft('formaTexto',[i,nome,v==null?'':String(v)]); },
        // font() lê; font({ bold, italic, size, color }) muda só o que vier.
        font(o){ if (o === undefined) { const r = ler(); return { bold:r.bold, italic:r.italic, size:r.size, color:r.color }; }
            __ft('formaFonte',[i,nome,o]); return f; },
        get visible(){ return ler().visible; },
        set visible(v){ ler(); __ft('formaVisivel',[i,nome,!!v]); },
        // A macro que o clique na forma roda (o OnAction do VBA).
        get onAction(){ return ler().onAction; },
        set onAction(v){ ler(); __ft('formaMacro',[i,nome,v==null?'':String(v)]); },
        // Posição e tamanho em pontos, como no VBA; o aplicativo move a forma quando a macro termina.
        move(o){ ler(); __ft('formaPosicao',[i,nome,o||{}]); Object.assign(pos, o||{}); return f; },
        // Lida a posição: o que a macro já mudou vale (o app só move a forma no fim).
        get left(){ return pos.left ?? ler().left; }, get top(){ return pos.top ?? ler().top; },
        get width(){ return pos.width ?? ler().width; }, get height(){ return pos.height ?? ler().height; },
        set left(v){ f.move({ left: Number(v) }); },
        set top(v){ f.move({ top: Number(v) }); },
        set width(v){ f.move({ width: Number(v) }); },
        set height(v){ f.move({ height: Number(v) }); },
    };
    return f;
};
function __sheet(indice) {
    const i = __ft('idAba',[indice]);
    const range = address => {
        const a = __ft('area',[i,address]);
        const x = {
            // Várias áreas ("A2:E2,A4:E9", o specialAreas): o endereço inteiro; o resto olha a primeira, como o Excel.
            address:String(address).includes(',')?String(address):__nome(a[0],a[1])+(a[0]===a[2]&&a[1]===a[3]?'':':'+__nome(a[2],a[3])),
            rows:a[2]-a[0]+1, columns:a[3]-a[1]+1,
            get value(){return __ftRevive(__ft('get',[i,address]));},
            set value(v){__ft('set',[i,address,v]);},
            get text(){return __ft('raw',[i,address]);},
            set text(v){__ft('set',[i,address,v]);},
            get displayText(){return __ft('getText',[i,address]);},
            getText(){return __ft('getText',[i,address]);},
            getAddress(){return __ft('getAddress',[i,address]);},
            getFormat(){return __ft('getFormat',[i,address]);},
            values:()=>__ftRevive(__ft('values',[i,address])),
            formulas:()=>__ft('formulas',[i,address]),
            set(v){__ft('set',[i,address,v]);return x;},
            setFormula(f){__ft('setFormula',[i,address,f]);return x;},
            setFormulaR1C1(f){__ft('setFormulaR1C1',[i,address,f]);return x;},
            setNumberFormat(mask){__ft('setNumberFormat',[i,address,mask]);return x;},
            setFontFamily(name){__ft('setFontFamily',[i,address,name]);return x;},
            setFontSize(px){__ft('setFontSize',[i,address,px]);return x;},
            style(o){__ft('style',[i,address,o]);return x;},
            setBold(v=true){__ft('setBold',[i,address,v]);return x;},
            setItalic(v=true){__ft('setItalic',[i,address,v]);return x;},
            setUnderline(v='single'){__ft('setUnderline',[i,address,v]);return x;},
            setStrikethrough(v=true){__ft('setStrikethrough',[i,address,v]);return x;},
            setFontColor(color){__ft('setFontColor',[i,address,color]);return x;},
            setBackground(color){__ft('setBackground',[i,address,color]);return x;},
            setAlignHorizontal(v){__ft('setAlignHorizontal',[i,address,v]);return x;},
            setAlignVertical(v){__ft('setAlignVertical',[i,address,v]);return x;},
            setWrapText(v=true){__ft('setWrapText',[i,address,v]);return x;},
            setTextRotation(deg){__ft('setTextRotation',[i,address,deg]);return x;},
            setHyperlink(url,text=undefined){__ft('setHyperlink',[i,address,url,text]);return x;},
            setBorder(opts){__ft('setBorder',[i,address,opts]);return x;},
            setOutline(opts={}){__ft('setOutline',[i,address,opts]);return x;},
            copy(dest,opts={}){__ft('copy',[i,address,dest,opts]);return x;},
            move(dest){__ft('move',[i,address,dest]);return x;},
            deleteCells(shift='up'){__ft('deleteCells',[i,address,shift]);return x;},
            insertCells(shift='down'){__ft('insertCells',[i,address,shift]);return x;},
            autoFill(dest){return __ft('autoFill',[i,address,dest]);},
            sort(keys,opts={}){__ft('sort',[i,address,keys,opts]);return x;},
            removeDuplicates(cols,opts={}){return __ft('removeDuplicates',[i,address,cols,opts]);},
            textToColumns(opts={}){return __ft('textToColumns',[i,address,opts]);},
            setDataValidation(rule){__ft('setDataValidation',[i,address,rule]);return x;},
            clearDataValidation(){__ft('clearDataValidation',[i,address]);return x;},
            addConditionalFormat(o){__ft('addConditionalFormat',[i,address,o]);return x;},
            addColorScale(o){__ft('addColorScale',[i,address,o]);return x;},
            addDataBar(o={}){__ft('addDataBar',[i,address,o]);return x;},
            clearConditionalFormats(){__ft('clearConditionalFormats',[i,address]);return x;},
            clearContents(){__ft('clearContents',[i,address]);return x;},
            clearFormats(){__ft('clearFormats',[i,address]);return x;},
            replace(oldText,newText,opts={}){return __ft('replace',[i,address,oldText,newText,opts]);},
            find(text,opts={}){return __ft('find',[i,text,{...opts,range:address}]);},
            specialCells(tipo){return __ft('specialCells',[i,address,tipo]);},
            specialAreas(tipo){return __ft('areasEspeciais',[i,address,tipo]);},
            clear(){__ft('clear',[i,address]);return x;},
            select(){__sel[i]=x.address;__ft('ativar',[i]);return x;},
            activate(){return x.select();},
            forEach(fn){if(String(address).includes(',')){for(const p of String(address).split(','))range(p).forEach(fn);return x;}const values=x.values();values.forEach((row,r)=>row.forEach((v,c)=>fn(v,r,c,__nome(a[0]+r,a[1]+c))));return x;},
            map(fn){x.forEach((v,r,c,addr)=>{const next=fn(v,r,c);if(next!==undefined)__ft('set',[i,addr,next]);});return x;}
        }; return x;
    };
    const sheet = {range, cell:(r,c)=>typeof r==='string'?range(r):range(__nome(r-1,c-1)),
        get lastRow(){return __ft('lastRow',[i]);},
        get lastColumn(){return __ft('lastColumn',[i]);},
        address:(r,c)=>__ft('address',[i,r,c]),
        getLastRow:col=>__ft('getLastRow',[i,col===undefined?'A':col]),
        tableRange:(nome,parte)=>__ft('tableRange',[i,nome,parte===undefined?'range':parte]),
        getLastColumn:r=>__ft('getLastColumn',[i,r===undefined?1:r]),
        // Tamanhos das seleções são metadados, sem varredura de células.
        rowCount:a=>__ft('rowCount',[i,a]),
        columnCount:a=>__ft('columnCount',[i,a]),
        setRowHeight:(r,px)=>{__ft('setRowHeight',[i,r,px]);return sheet;},
        setColumnWidth:(c,px)=>{__ft('setColumnWidth',[i,c,px]);return sheet;},
        // Largura pelo conteúdo, como o duplo clique na borda: "A:F", "B" ou "B2:D9".
        autoFitColumn:c=>sheet.autoFitColumns(c),
        autoFitColumns:a=>{a=String(a);__ft('autoFitColumns',[i,/^[A-Z]+$/i.test(a)?a+':'+a:a]);return sheet;},
        hideRow:(r,hide=true)=>{__ft('hideRow',[i,r,hide]);return sheet;},
        hideColumn:(c,hide=true)=>{__ft('hideColumn',[i,c,hide]);return sheet;},
        getDataRange:()=>{
            const endereco=__ft('getDataRange',[i]);
            return endereco===null?null:range(endereco);
        },
        getRegion:a=>range(__ft('getRegion',[i,a])),
        merge:a=>{__ft('merge',[i,a]);return sheet;},
        unmerge:a=>{__ft('unmerge',[i,a]);return sheet;},
        isMerged:a=>__ft('isMerged',[i,a]),
        offset:(a,dr,dc)=>range(__ft('offset',[i,a,dr,dc])),
        resize:(a,rows,cols)=>range(__ft('resize',[i,a,rows,cols])),
        columnOf:(a,n)=>range(__ft('columnOf',[i,a,n])),
        rowOf:(a,n)=>range(__ft('rowOf',[i,a,n])),
        // Os atalhos da aba vão direto à ponte, sem montar o objeto de range(a): no laço célula a célula
        // (`Cells(i, 2) = Cells(i, 1) * 2`) ele era quase todo o tempo (11/12/2026).
        get:a=>__ftRevive(__ft('get',[i,a])),
        getText:a=>__ft('getText',[i,a]),
        // O texto da célula como foi digitado: a fórmula, se houver (o `Range.Formula` do VBA).
        formula:a=>__ft('raw',[i,a]),
        evaluate:f=>__ftRevive(__ft('evaluate',[i,String(f)])),
        getAddress:r=>{
            if(r!==null && typeof r==='object' && 'address' in r) return r.address;
            if(r!==null && typeof r==='object' && 'r0' in r){
                if(!['r0','c0','r1','c1'].every(k=>Number.isInteger(r[k]))
                    || r.r0<0 || r.r1<0 || r.c0<0 || r.c1<0
                    || r.r0>=100000000 || r.r1>=100000000
                    || r.c0>=16384 || r.c1>=16384) throw new Error('Retângulo inválido');
                r=__nome(r.r0,r.c0)+':'+__nome(r.r1,r.c1);
            }
            return __ft('getAddress',[i,r]);
        },
        set:(a,v)=>{__ft('set',[i,a,v]);return sheet;},
        setFormula:(a,v)=>{__ft('setFormula',[i,a,v]);return sheet;},
        setFormulaR1C1:(a,v)=>{__ft('setFormulaR1C1',[i,a,v]);return sheet;},
        setNumberFormat:(a,v)=>{__ft('setNumberFormat',[i,a,v]);return sheet;},
        setFontFamily:(a,name)=>{__ft('setFontFamily',[i,a,name]);return sheet;},
        setFontSize:(a,px)=>{__ft('setFontSize',[i,a,px]);return sheet;},
        setBold:(a,v=true)=>{__ft('setBold',[i,a,v]);return sheet;},
        setItalic:(a,v=true)=>{__ft('setItalic',[i,a,v]);return sheet;},
        setUnderline:(a,v='single')=>{__ft('setUnderline',[i,a,v]);return sheet;},
        setStrikethrough:(a,v=true)=>{__ft('setStrikethrough',[i,a,v]);return sheet;},
        setFontColor:(a,color)=>{__ft('setFontColor',[i,a,color]);return sheet;},
        setBackground:(a,color)=>{__ft('setBackground',[i,a,color]);return sheet;},
        setAlignHorizontal:(a,v)=>{__ft('setAlignHorizontal',[i,a,v]);return sheet;},
        setAlignVertical:(a,v)=>{__ft('setAlignVertical',[i,a,v]);return sheet;},
        setWrapText:(a,v=true)=>{__ft('setWrapText',[i,a,v]);return sheet;},
        setTextRotation:(a,deg)=>{__ft('setTextRotation',[i,a,deg]);return sheet;},
        setHyperlink:(a,url,text=undefined)=>{__ft('setHyperlink',[i,a,url,text]);return sheet;},
        setBorder:(a,opts)=>{__ft('setBorder',[i,a,opts]);return sheet;},
        setOutline:(a,opts={})=>{__ft('setOutline',[i,a,opts]);return sheet;},
        copy:(a,b,opts={})=>{__ft('copy',[i,a,b,opts]);return sheet;},
        move:(a,b)=>{__ft('move',[i,a,b]);return sheet;},
        deleteCells:(a,shift='up')=>{__ft('deleteCells',[i,a,shift]);return sheet;},
        insertCells:(a,shift='down')=>{__ft('insertCells',[i,a,shift]);return sheet;},
        insertRow:(r,n=1)=>{__ft('insertRow',[i,r,n]);return sheet;},
        deleteRow:(r,n=1)=>{__ft('deleteRow',[i,r,n]);return sheet;},
        insertColumn:(c,n=1)=>{__ft('insertColumn',[i,c,n]);return sheet;},
        deleteColumn:(c,n=1)=>{__ft('deleteColumn',[i,c,n]);return sheet;},
        autoFill:(a,b)=>__ft('autoFill',[i,a,b]),
        sort:(a,keys,opts={})=>{__ft('sort',[i,a,keys,opts]);return sheet;},
        removeDuplicates:(a,cols,opts={})=>__ft('removeDuplicates',[i,a,cols,opts]),
        textToColumns:(a,opts={})=>__ft('textToColumns',[i,a,opts]),
        setDataValidation:(a,rule)=>{__ft('setDataValidation',[i,a,rule]);return sheet;},
        clearDataValidation:a=>{__ft('clearDataValidation',[i,a]);return sheet;},
        addConditionalFormat:(a,o)=>{__ft('addConditionalFormat',[i,a,o]);return sheet;},
        addColorScale:(a,o)=>{__ft('addColorScale',[i,a,o]);return sheet;},
        addDataBar:(a,o={})=>{__ft('addDataBar',[i,a,o]);return sheet;},
        clearConditionalFormats:a=>{__ft('clearConditionalFormats',[i,a]);return sheet;},
        clearContents:a=>{__ft('clearContents',[i,a]);return sheet;},
        clearFormats:a=>{__ft('clearFormats',[i,a]);return sheet;},
        replace:(a,oldText,newText,opts={})=>__ft('replace',[i,a,oldText,newText,opts]),
        find:(text,opts={})=>__ft('find',[i,text,opts]),
        specialCells:(a,tipo)=>__ft('specialCells',[i,a,tipo]),
        specialAreas:(a,tipo)=>__ft('areasEspeciais',[i,a,tipo]),
        intersect:(a,b)=>{const addr=__ft('intersect',[i,a,b]);return addr===null?null:range(addr);},
        union:(a,b)=>range(__ft('union',[i,a,b])),
        clear:a=>{__ft('clear',[i,a]);return sheet;},
        getRaw:a=>__ft('raw',[i,a]),
        read:a=>__ftRevive(__ft('values',[i,a])),write:(a,v)=>{__ft('set',[i,a,v]);return sheet;},
        value:a=>__ftRevive(__ft('get',[i,a])),
        // Seleção da macro: não move a tela, só responde a selection()/activeCell().
        select:a=>range(a).select(),
        style:(a,s)=>{range(a).style(s);return sheet;},
        goToSheet:name=>{wb.sheet(name).activate();return sheet;},
        selection:()=>range(__sel[i]||'A1'),
        activeCell:()=>range((__sel[i]||'A1').split(':')[0]),
        activate:()=>{__ft('ativar',[i]);return sheet;},
        // Arquivos: só anotados; o aplicativo grava se a macro terminar bem.
        exportPdf:path=>{__ft('exportarPdf',[i,String(path)]);return sheet;},
        shape:name=>__forma(i,String(name)),
        saveAs:path=>{__ft('salvarAbas',[[__ft('nomeAba',[i])],String(path)]);return sheet;},
        // Proteção: anotada; o aplicativo aplica (com o hash da senha) se a macro terminar bem.
        protect:(password=null,opts={})=>{__ft('protecao',[i,true,password==null?null:String(password),
            Object.keys(opts||{}).filter(k=>opts[k])]);return sheet;},
        showGridlines:on=>{__ft('grade',[i,!!on]);return sheet;},
        setShowGridlines:on=>sheet.showGridlines(on),
        // AutoFiltro: anotado; o aplicativo filtra se a macro terminar bem (as linhas somem no fim).
        autoFilter:(address,field=null,criteria=null)=>{__ft('filtro',[i,'aplicar',String(address),
            field==null?null:Number(field),criteria===undefined?null:criteria]);return sheet;},
        showAllData:()=>{__ft('filtro',[i,'tudo',null,null,null]);__ft('mostrarListaAvancada',[i]);return sheet;},
        // Filtro Avançado do Excel: { copyTo, sheet, unique }. Sem copyTo, esconde no lugar as linhas que não passam.
        // Cola a imagem de um intervalo (o CopyPicture + Paste do VBA) com o canto em `cell`; o app a desenha no fim.
        // Devolve a figura: width/height em pontos.
        pastePicture:(source,cell,opts={})=>{const de=opts.sheet==null?i:wb.sheet(String(opts.sheet)).__id;
            const n=__ft('colarImagem',[i,de,String(source),String(cell)]);
            return {set width(v){__ft('tamanhoImagem',[n,'width',Number(v)]);},set height(v){__ft('tamanhoImagem',[n,'height',Number(v)]);}};},
        advancedFilter:(list,criteria=null,opts={})=>{const r=__ft('filtroAvancado',[i,String(list),criteria==null?null:String(criteria),opts.copyTo==null?null:String(opts.copyTo),!!opts.unique]);
            if(r)sheet.copy(r,String(opts.copyTo),opts.sheet?{sheet:String(opts.sheet)}:{});return sheet;},
        autoFilterOff:()=>{__ft('filtro',[i,'remover',null,null,null]);return sheet;},
        unprotect:(password=null)=>{__ft('protecao',[i,false,password==null?null:String(password),[]]);return sheet;},
        // Rodando a macro, não faz nada: a fórmula acha a função pelo código (`nomes_de_funcoes`, `chamar_funcao`).
        defineFunction:()=>sheet,
        status:m=>app.status(m),
        // Abre o formulário quando a macro terminar; `dados` preenche os campos.
        showComponent:(nome,dados)=>{__ft('mostrarFormulario',[String(nome),dados===undefined?null:dados]);return sheet;},
        hideComponent:()=>{__ft('fecharFormulario',[]);return sheet;},
        field:n=>{n=String(n);return {get value(){return (globalThis.__valores||{})[n];},set value(v){if(globalThis.__valores)globalThis.__valores[n]=v;__ft('campoFormulario',[n,'value',v===undefined?null:v]);},
            set enabled(b){__ft('campoFormulario',[n,'enabled',!!b]);},set visible(b){__ft('campoFormulario',[n,'visible',!!b]);},
            set backColor(c){__ft('campoFormulario',[n,'backColor',c==null?'':String(c)]);},set foreColor(c){__ft('campoFormulario',[n,'foreColor',c==null?'':String(c)]);},
            set caption(t){__ft('campoFormulario',[n,'caption',t==null?'':String(t)]);}};},
        log, __id:i, get name(){return __ft('nomeAba',[i]);}};
    sheet.cells=sheet.cell; sheet.worksheets=wb.sheet; sheet.sheets=name=>name===undefined?wb.sheetNames():wb.sheet(name); return sheet;
}
const __sel = {};
const alert = t => { __ft('alerta',[t===undefined?'':String(t)]); };
const confirm = t => __ft('confirmar',[t===undefined?'':String(t)]);
// O texto digitado, ou null (Cancelar), como o prompt do navegador.
const prompt = (t, padrao) => __ft('perguntarTexto',[t===undefined?'':String(t), padrao==null?'':String(padrao)]);
const wb = {
    activate:name=>wb.sheet(name).activate(),
    get activeSheet(){return __sheet(__ft('abaAtiva',[]));},
    addName:(name,ref)=>{__ft('definirNome',[String(name),String(ref),__ft('abaAtiva',[])]);},
    get name(){return __ft('arquivo',[]).nome;},
    get path(){return __ft('arquivo',[]).pasta;},
    get fullName(){return __ft('arquivo',[]).completo;},
    // Uma pasta nova só com estas abas (nomes, números do 1 ou abas), .xlsx ou .fshz.
    saveSheetsAs:(names,path)=>{__ft('salvarAbas',[(Array.isArray(names)?names:[names])
        .map(n=>n!==null&&typeof n==='object'?n.name:n),String(path)]);},
    sheet(name){
    const names=__ft('nomes',[]);
    const i=typeof name==='number'
        ? (Number.isInteger(name)?name-1:-1)
        : __ft('indiceAba',[String(name)]);
    if(i===null||i<0||i>=names.length)throw new Error('Aba inexistente: '+name);
    return __sheet(i);
},sheetNames:()=>__ft('nomes',[]),get sheetCount(){return __ft('nomes',[]).length;},
    // Aba nova (nome opcional) antes/depois de outra (aba ou nome); sem posição, antes da ativa. Fica ativa.
    addSheet:(name,o={})=>{const id=s=>s==null?null:(typeof s==='object'?s:wb.sheet(s)).__id;
        return __sheet(__ft('criarAba',[name==null?null:String(name),id(o.before),id(o.after)]));},
    deleteSheet:s=>{__ft('apagarAba',[(typeof s==='object'?s:wb.sheet(s)).__id]);},
    renameSheet:(s,name)=>{__ft('renomearAba',[(typeof s==='object'?s:wb.sheet(s)).__id,String(name)]);},
    // No evento antesDeSalvar: o arquivo não é gravado (o Cancel = True do Workbook_BeforeSave).
    cancelSave:()=>{__ft('cancelarEvento',[]);},
    // No evento antesDeFechar: a pasta não fecha (o Cancel = True do Workbook_BeforeClose).
    cancelClose:()=>{__ft('cancelarEvento',[]);}};
// Documentos do Word: um .docx novo a partir de um modelo, trocando marcadores (mala direta = um fill por linha).
// Valores viram texto com String(); moeda e data como aparecem na célula: sheet.getText("B2").
const docs = {
    fill:(model,replacements,path)=>{const t={};for(const k of Object.keys(replacements||{})){const v=replacements[k];
        t[String(k)]=v==null?'':String(v);}__ft('preencherDocx',[String(model),t,String(path)]);}};
const app = {
    // O separador decimal da língua do app ("," em pt-BR): o CStr e o & do VBA convertido escrevem número com ele.
    get decimalSeparator(){return __ft('separadorDecimal',[]);},
    batch: fn => fn(),
    // Eventos e redesenho da tela do Excel: sem efeito aqui.
    setEventsEnabled: () => {},
    setScreenUpdating: () => {},
    rgb: (r,g,b) => __ft('appRgb',[r,g,b]),
    // Pergunta com até 3 botões (códigos do MsgBox: 1 OK, 2 Cancelar, 3 Anular, 4 Repetir, 5 Ignorar,
    // 6 Sim, 7 Não); devolve o índice do escolhido.
    choose: (text, buttons, icon=0, def=0) => __ft('escolher',[text===undefined?'':String(text),
        Array.from(buttons||[], Number), Number(icon)||0, Number(def)||0]),
    vbaColorToHex: n => __ft('appVbaColorToHex',[n]),
    isError: v => v instanceof __CellError,
    // api-aplicacao.ts: mantém a sintaxe pública JS; validações/estado no Rust.
    error: (code,detail=undefined) => __ftRevive(__ft('appError',
        [String(code),detail===undefined?null:String(detail)])),
    status: message => __ft('appStatus',[String(message)]),
    // O Shell do VBA: o app pergunta à pessoa depois da macro e só então roda.
    shell: command => __ft('programa',[String(command)]),
    // Abre um link web no navegador depois que a macro termina bem (só http/https/mailto).
    openUrl: url => __ft('abrirLink',[String(url)]),
    calculate: () => __ft('appCalculate',[]),
    fn: Object.freeze({
        sum: values => __ft('worksheetSum',[values]),
        count: values => __ft('worksheetCount',[values]),
        countA: values => __ft('worksheetCountA',[values]),
        max: values => __ft('worksheetMax',[values]),
        min: values => __ft('worksheetMin',[values]),
        average: values => __ftRevive(__ft('worksheetAverage',[values])),
        median: values => __ftRevive(__ft('worksheetMedian',[values])),
        averageIf: (values,criterion,amounts=undefined) => __ftRevive(
            amounts===undefined
                ? __ft('worksheetAverageIf',[values,criterion])
                : __ft('worksheetAverageIf',[values,criterion,amounts])
        ),
        vlookup: (key,table,column,exact=true) => __ftRevive(
            __ft('worksheetVLookup',[key,table,column,exact])),
        hlookup: (key,table,row,exact=true) => __ftRevive(
            __ft('worksheetHLookup',[key,table,row,exact])),
        match: (value,list,type=0) => __ftRevive(
            __ft('worksheetMatch',[value,list,type])),
        index: (matrix,row,column=undefined) => __ftRevive(
            column===undefined
                ? __ft('worksheetIndex',[matrix,row])
                : __ft('worksheetIndex',[matrix,row,column])),
        countIf: (values,criterion) => __ft('worksheetCountIf',[values,criterion]),
        sumIf: (values,criterion,amounts=undefined) =>
            amounts===undefined
                ? __ft('worksheetSumIf',[values,criterion])
                : __ft('worksheetSumIf',[values,criterion,amounts])
    })
};
"#;

mod posicoes;
#[cfg(test)]
mod testes_formato;
#[cfg(test)]
mod testes_estrutura;
#[cfg(test)]
mod testes_aplicacao;
#[cfg(test)]
mod testes_busca;
#[cfg(test)]
mod testes_validacoes;
#[cfg(test)]
mod testes_condicionais;
#[cfg(test)]
mod testes_pasta;

#[cfg(test)]
mod testes;
// O app roda a macro do botão noutra thread, levando a pasta junto.
const _: fn() = || { fn envia<T: Send>() {} envia::<Workbook>(); envia::<Contexto>(); envia::<Resultado>(); };

/// `sheet.advancedFilter` (`filtroAvancado`) e a volta do `showAllData` (`mostrarListaAvancada`).
/// No lugar: esconde as linhas da lista que não passam (dentro da transação da macro) e guarda a
/// lista no nome `_xlnm._FilterDatabase`, como o Excel. Copiando: devolve as áreas (cabeçalho e
/// linhas que passam) para o JS copiar juntas no destino.
fn filtro_avancado_no_host(e: &mut Estado, aba: usize, op: &str, dados: &Json) -> Result<Json, String> {
    use feathersheet_core::celulas::refs::Rect;
    let area = |v: &Json| -> Result<Option<Rect>, String> {
        let Some(t) = v.as_str() else { return Ok(None) };
        let r = parse_range_ref(t).ok_or_else(|| format!("AdvancedFilter: intervalo inválido: {t}"))?.normalized();
        if r.sheet.is_some() { return Err("AdvancedFilter: a lista e os critérios ficam na mesma aba".into()); }
        Ok(Some(r))
    };
    let sheet = &e.pasta.aba(aba).ok_or("Aba inexistente")?.sheet;
    let nome_aba = sheet.name.clone();
    let ocultar = |e: &mut Estado, a: u32, b: u32, esconder: bool| -> Result<(), String> {
        if e.alteradas.insert(aba) { e.pasta.aba_mut(aba).unwrap().sheet.abrir_transacao(); }
        let mut r = Ok(0);
        e.pasta.editar(aba, |s| { r = s.alterar_visibilidade_dimensoes(false, esconder, a, b); });
        r.map(|_| ())
    };
    if op == "mostrarListaAvancada" {
        // Só a lista que o Filtro Avançado escondeu (a do nome), e só se nenhuma tabela da aba a cobre:
        // o AutoFiltro das tabelas o app desfaz pelo pedido do filtro.
        let lista = e.pasta.nomeados().into_iter().map(|n| (n.nome, n.area)).chain(e.extra.nomes.iter().cloned())
            .filter(|(n, a)| n.eq_ignore_ascii_case(filtro_avancado::NOME_DA_LISTA) && a.sheet.as_deref().is_some_and(|s| s.eq_ignore_ascii_case(&nome_aba)))
            .last().map(|(_, a)| a);
        let Some(l) = lista else { return Ok(Json::Null) };
        if visiveis::areas_das_tabelas(sheet).iter().any(|t| t.r0 <= l.r1 && l.r0 <= t.r1 && t.c0 <= l.c1 && l.c0 <= t.c1) { return Ok(Json::Null); }
        let fim = l.r1.min(sheet.max_row);
        if l.r0 < fim && (l.r0 + 1..=fim).any(|r| sheet.linha_oculta(r)) { ocultar(e, l.r0 + 1, fim, false)?; }
        return Ok(Json::Null);
    }
    let mut lista = area(&dados[1])?.ok_or("AdvancedFilter: informe a lista")?;
    if lista.r0 == lista.r1 && lista.c0 == lista.c1 { lista = feathersheet_core::operacoes::ops::regiao_atual(sheet, lista); }
    if lista.area() > 5_000_000 { return Err("AdvancedFilter: lista grande demais (mais de 5 milhões de células)".into()); }
    let criterios = area(&dados[2])?;
    let passam = filtro_avancado::linhas_que_passam(&e.pasta, aba, &lista, criterios.as_ref(), dados[4].as_bool().unwrap_or(false))?;
    if dados[3].is_null() {
        let fim = lista.r1.min(sheet.max_row);
        if lista.r0 < fim {
            ocultar(e, lista.r0 + 1, fim, false)?;
            let mut r = lista.r0 + 1;
            for &p in passam.iter().chain(std::iter::once(&(fim + 1))) {
                if p > r { ocultar(e, r, p - 1, true)?; }
                r = p + 1;
            }
        }
        let mut guardada = Rect::new(lista.r0, lista.c0, fim.max(lista.r0), lista.c1);
        guardada.sheet = Some(nome_aba);
        e.extra.nomes.retain(|(n, _)| !n.eq_ignore_ascii_case(filtro_avancado::NOME_DA_LISTA));
        e.extra.nomes.push((filtro_avancado::NOME_DA_LISTA.into(), guardada));
        return Ok(Json::Null);
    }
    let linhas: Vec<(u32, u32)> = std::iter::once(lista.r0).chain(passam).flat_map(|r| (lista.c0..=lista.c1).map(move |c| (r, c))).collect();
    Ok(json!(varias_areas::endereco(&linhas)))
}
