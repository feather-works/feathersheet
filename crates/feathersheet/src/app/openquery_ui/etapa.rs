//! Modal de uma etapa com parâmetros (filtrar, renomear, manter/remover linhas,
//! dividir, ordenar, tipo, agrupar, formatar, preencher, substituir, coluna
//! condicional, extrair da data, coluna personalizada): cria a etapa pela faixa
//! ou pelo menu da coluna, e edita uma etapa já aplicada pela engrenagem, como no
//! Power Query.
use super::*;
use pelicano::{column, row};

/// Etapas que têm modal (as outras são aplicadas direto).
pub(super) const COM_MODAL: [&str; 17] = ["filtrar", "renomear", "limite", "dividir", "ordenar", "tipar", "agrupar",
    "formatar", "preencher", "remover_linhas", "substituir", "substituir_erros", "condicional", "derivar", "personalizada",
    "extrair_texto", "extrair_texto_nova"];

/// Operadores do filtro (valor, rótulo); viram o critério do CONT.SE em [`criterio_de`].
const OPS_FILTRO: [(&str, &str); 11] = [("=", "é igual a"), ("<>", "é diferente de"), (">", "é maior que"),
    (">=", "é maior ou igual a"), ("<", "é menor que"), ("<=", "é menor ou igual a"), ("contem", "contém"),
    ("comeca", "começa com"), ("termina", "termina com"), ("vazio", "está vazio"), ("nao_vazio", "não está vazio")];

/// Extrair texto: (valor, rótulo).
const EXTRACOES: [(&str, &str); 6] = [("antes", "Texto antes do delimitador"), ("depois", "Texto depois do delimitador"),
    ("entre", "Texto entre delimitadores"), ("primeiros", "Primeiros caracteres"), ("ultimos", "Últimos caracteres"),
    ("tamanho", "Tamanho (quantos caracteres)")];

/// Quantos valores distintos a lista do filtro mostra.
const MAX_VALORES_FILTRO: usize = 1000;

/// Uma condição do filtro: coluna, operador (de [`OPS_FILTRO`]) e valor digitado.
#[derive(Debug, Clone)]
struct Condicao { col: usize, op: &'static str, valor: String }

/// O critério do CONT.SE que o motor entende (`>100`, `*sp*`, `=`…).
fn criterio_de(c: &Condicao) -> String {
    let v = c.valor.trim();
    match c.op {
        "contem" => format!("*{v}*"),
        "comeca" => format!("{v}*"),
        "termina" => format!("*{v}"),
        "vazio" => "=".into(),
        "nao_vazio" => "<>".into(),
        "=" => format!("={v}"),
        op => format!("{op}{v}"),
    }
}

/// O caminho de volta, para editar uma etapa de filtro já feita.
fn condicao_de(col: usize, criterio: &str) -> Condicao {
    let c = |op: &'static str, valor: &str| Condicao { col, op, valor: valor.to_owned() };
    match criterio {
        "=" => return c("vazio", ""),
        "<>" => return c("nao_vazio", ""),
        _ => {}
    }
    for op in [">=", "<=", "<>", ">", "<", "="] {
        if let Some(resto) = criterio.strip_prefix(op) { return c(op, resto); }
    }
    match (criterio.strip_prefix('*'), criterio.strip_suffix('*')) {
        (Some(_), Some(_)) if criterio.len() > 1 => c("contem", &criterio[1..criterio.len() - 1]),
        (None, Some(v)) => c("comeca", v),
        (Some(v), None) => c("termina", v),
        _ => c("=", criterio),
    }
}

const AGREGACOES: [(&str, Agregacao); 8] = [
    ("Contar linhas", Agregacao::ContarValores),
    ("Soma", Agregacao::Soma),
    ("Média", Agregacao::Media),
    ("Mínimo", Agregacao::Minimo),
    ("Máximo", Agregacao::Maximo),
    ("Mediana", Agregacao::Mediana),
    ("Contar distintos", Agregacao::Distintos),
    ("Contar números", Agregacao::Contagem),
];

/// (valor no passo, rótulo) das opções de cada tipo.
const FORMATOS: [(&str, &str); 7] = [("aparar", "Aparar espaços"), ("limpar", "Limpar caracteres invisíveis"),
    ("maiusculas", "MAIÚSCULAS"), ("minusculas", "minúsculas"), ("titulo", "Primeira Maiúscula"),
    ("prefixo", "Acrescentar prefixo"), ("sufixo", "Acrescentar sufixo")];
const REMOCOES: [(&str, &str); 4] = [("primeiras", "Remover as primeiras"), ("ultimas", "Remover as últimas"),
    ("manter_ultimas", "Manter só as últimas"), ("vazias", "Remover linhas em branco")];
const DIVISOES: [(&str, &str); 3] = [("delimitador", "Por delimitador"), ("posicoes", "Por posições"), ("cada", "A cada N caracteres")];
const OPERADORES: [(&str, &str); 7] = [("=", "é igual a"), ("!=", "é diferente de"), ("contem", "contém"),
    ("comeca_com", "começa com"), ("termina_com", "termina com"), (">", "é maior que"), ("<", "é menor que")];
const PARTES_DATA: [(&str, &str); 6] = [("ano", "Ano"), ("trimestre", "Trimestre"), ("mes", "Nome do mês"),
    ("anoMes", "Ano-mês"), ("dia", "Dia"), ("diaSemana", "Dia da semana")];

#[derive(Debug, Clone)]
pub enum Evento {
    Texto(String),
    Texto2(String),
    Texto3(String),
    Coluna(usize),
    EmLinhas(bool),
    Decrescente(bool),
    Para(&'static str),
    /// A opção do tipo (como formatar, que linhas remover, operador…).
    Opcao(&'static str),
    /// Liga/desliga uma coluna do "Agrupar por".
    Grupo(usize),
    /// Conta `i` do agrupar: operação, coluna e nome.
    Agregacao(usize, usize),
    ColunaAgregada(usize, usize),
    NomeNovo(usize, String),
    MaisAgregacao,
    MenosAgregacao(usize),
    /// Filtro: `true` = lista de valores; `false` = condições.
    FiltroLista(bool),
    CondColuna(usize, usize),
    CondOperador(usize, usize),
    CondValor(usize, String),
    MaisCondicao,
    MenosCondicao(usize),
    /// Filtro: qualquer condição (OU) em vez de todas (E).
    Ou(bool),
    Marcar(usize),
    MarcarTodos(bool),
    Busca(String),
    /// Extrair texto: o resultado vai numa coluna nova (com o nome em `texto3`... ver `nome_nova`).
    NovaColuna(bool),
    NomeNova(String),
    Aplicar,
    Fechar,
}

/// Uma conta do "Agrupar por" (índice em AGREGACOES, coluna, nome da nova coluna).
#[derive(Debug, Clone)]
struct Conta { operacao: usize, col: usize, nome: String }

pub(super) struct Modal {
    pub tipo: &'static str,
    /// `Some(i)`: edita a etapa `i` em vez de acrescentar.
    pub editar: Option<usize>,
    /// Colunas que chegam a esta etapa.
    colunas: Vec<String>,
    pub(super) col: usize,
    /// Filtro, novo nome, quantidade, separador, valor procurado, nome da coluna nova…
    texto: String,
    /// Segundo e terceiro campo (substituir por, então, senão, fórmula…).
    texto2: String,
    texto3: String,
    em_linhas: bool,
    desc: bool,
    para: &'static str,
    opcao: &'static str,
    grupo: Vec<usize>,
    contas: Vec<Conta>,
    /// O `erros` da etapa de tipo (mantido ao editar pela engrenagem).
    erros_tipo: bool,
    /// Filtro por lista de valores (as caixas do Excel) em vez de condições.
    pub(super) filtro_lista: bool,
    condicoes: Vec<Condicao>,
    ou: bool,
    /// Os valores distintos da coluna `valores_col` (até [`MAX_VALORES_FILTRO`]) e quais estão marcados.
    valores: Vec<Value>,
    pub valores_col: Option<usize>,
    marcados: Vec<bool>,
    valores_cortados: bool,
    /// Os que a etapa editada já mantinha (marcados quando a lista chega).
    pre_marcados: Option<Vec<Value>>,
    busca: String,
    /// Extrair texto numa coluna nova, com este nome.
    nova_coluna: bool,
    nome_nova: String,
    /// As primeiras linhas que chegam à etapa, para a prévia do modal.
    amostra: Tabela,
    fontes: HashMap<String, Tabela>,
}

/// Linhas da prévia no modal.
const LINHAS_PREVIA: usize = 6;

/// Valor digitado num campo: vazio é vazio, número em pt-BR vira número, o resto é texto.
fn valor_digitado(s: &str) -> Value {
    let t = s.trim();
    if t.is_empty() { return Value::Empty; }
    match feathersheet_core::celulas::number::from_js_string(&t.replace(',', ".")) {
        Some(n) if !t.contains(' ') => Value::Number(n),
        _ => Value::Text(s.to_owned()),
    }
}

fn valor_para_campo(v: &Value) -> String {
    match v {
        Value::Number(n) => feathersheet_core::celulas::number::to_js_string(*n).replace('.', ","),
        outro => feathersheet_core::celulas::values::to_text(outro),
    }
}

fn opcao_de(lista: &[(&'static str, &str)], valor: &str) -> &'static str {
    lista.iter().find(|(v, _)| *v == valor).map(|(v, _)| *v).unwrap_or(lista[0].0)
}

impl Modal {
    /// Etapa nova sobre `colunas` (o resultado atual), com `selecionadas` em destaque.
    pub fn novo(tipo: &'static str, colunas: Vec<String>, col: usize, selecionadas: &[usize]) -> Self {
        let nome_col = colunas.get(col).cloned().unwrap_or_default();
        let (texto, texto2, texto3, opcao) = match tipo {
            "renomear" => (nome_col.clone(), String::new(), String::new(), ""),
            "limite" => ("100".into(), String::new(), String::new(), ""),
            "remover_linhas" => ("1".into(), String::new(), String::new(), "primeiras"),
            "dividir" => (" ".into(), "0, 2".into(), "3".into(), "delimitador"),
            "formatar" => (String::new(), String::new(), String::new(), "aparar"),
            "preencher" => (String::new(), String::new(), String::new(), "baixo"),
            "substituir_erros" => ("0".into(), String::new(), String::new(), ""),
            "condicional" => (tr!("Personalizada").into(), String::new(), String::new(), "="),
            "derivar" => (String::new(), String::new(), String::new(), "ano"),
            "personalizada" => (tr!("Personalizada").into(), format!("=[{nome_col}]"), String::new(), ""),
            _ => (String::new(), String::new(), String::new(), ""),
        };
        let grupo = if selecionadas.is_empty() { vec![col] } else { selecionadas.to_vec() };
        let (tipo, opcao) = match tipo {
            "extrair_texto" | "extrair_texto_nova" => ("extrair_texto", "antes"),
            outro => (outro, opcao),
        };
        Self {
            nova_coluna: false, nome_nova: format!("{nome_col} - {}", tr!("Texto")),
            filtro_lista: false, condicoes: vec![Condicao { col, op: "=", valor: String::new() }], ou: false,
            valores: Vec::new(), valores_col: None, marcados: Vec::new(), valores_cortados: false,
            pre_marcados: None, busca: String::new(),
            tipo, editar: None, colunas, col, texto, texto2, texto3, em_linhas: false, desc: false, para: "texto",
            opcao, grupo, contas: vec![Conta { operacao: 0, col, nome: tr!("Quantidade").into() }],
            erros_tipo: true,
            amostra: Tabela { cabecalho: Vec::new(), linhas: Vec::new() }, fontes: HashMap::new(),
        }
    }

    /// Pela faixa Adicionar Coluna: o extrair texto já vem em coluna nova.
    pub fn em_coluna_nova(mut self) -> Self {
        self.nova_coluna = true;
        self
    }

    /// Precisa da lista de valores da coluna (filtro por lista, coluna nova ou ainda sem lista).
    pub fn quer_valores(&self) -> Option<usize> {
        (self.tipo == "filtrar" && self.filtro_lista && self.valores_col != Some(self.col)).then_some(self.col)
    }

    /// Os valores distintos da coluna `col` de `entrada`, para as caixas do filtro.
    pub fn definir_valores(&mut self, entrada: &Tabela, col: usize) {
        let mut vistos = std::collections::HashSet::new();
        let mut valores = Vec::new();
        self.valores_cortados = false;
        for l in &entrada.linhas {
            let v = l.get(col).cloned().unwrap_or(Value::Empty);
            if vistos.insert(feathersheet_core::celulas::values::to_text(&v)) {
                if valores.len() == MAX_VALORES_FILTRO { self.valores_cortados = true; break; }
                valores.push(v);
            }
        }
        valores.sort_by(|a, b| feathersheet_core::celulas::values::to_text(a).to_lowercase()
            .cmp(&feathersheet_core::celulas::values::to_text(b).to_lowercase()));
        let texto = feathersheet_core::celulas::values::to_text;
        self.marcados = match self.pre_marcados.take() {
            Some(pre) => { let pre: Vec<String> = pre.iter().map(texto).collect(); valores.iter().map(|v| pre.contains(&texto(v))).collect() }
            None => vec![true; valores.len()],
        };
        self.valores = valores;
        self.valores_col = Some(col);
    }

    /// Guarda as primeiras linhas de `entrada` (e as fontes, para o juntar) para a prévia.
    // shortcut: as etapas que olham a tabela inteira (agrupar, remover as últimas) mostram a prévia só dessas linhas.
    pub fn com_amostra(mut self, entrada: &Tabela, fontes: HashMap<String, Tabela>) -> Self {
        self.amostra = Tabela { cabecalho: entrada.cabecalho.clone(),
            linhas: entrada.linhas.iter().take(200).cloned().collect() };
        self.fontes = fontes;
        self
    }

    /// O resultado da etapa sobre a amostra, ou o motivo de não dar.
    fn previa(&self) -> Result<Tabela, String> {
        if self.amostra.cabecalho.is_empty() { return Err(String::new()); }
        let passo = self.passo()?;
        executar_query_limitado(self.amostra.clone(), std::slice::from_ref(&passo), &self.fontes, 2_000_000)
    }

    /// Ícone (o mesmo da faixa) e o que a etapa faz, numa linha.
    fn icone_e_descricao(&self) -> (&'static str, &'static str) {
        match self.tipo {
            "filtrar" => ("filter", tr!("Mantém só as linhas que passam nas condições, ou cujo valor está marcado na lista.")),
            "renomear" => ("edit", tr!("Troca o nome da coluna; os dados não mudam.")),
            "limite" => ("list-numbers", tr!("Mantém só as primeiras linhas da tabela.")),
            "remover_linhas" => ("trash", tr!("Tira linhas do começo, do fim ou as que estão em branco.")),
            "dividir" => ("columns", tr!("Separa o texto da coluna em várias colunas (ou linhas).")),
            "ordenar" => ("sort-ascending", tr!("Ordena as linhas pela coluna.")),
            "tipar" => ("math-function", tr!("Converte os valores da coluna para outro tipo.")),
            "formatar" => ("text-size", tr!("Limpa ou muda o texto da coluna: espaços, maiúsculas, prefixo.")),
            "preencher" => ("arrow-down", tr!("Repete o último valor nas células vazias, como num relatório agrupado.")),
            "substituir" => ("pencil", tr!("Troca um valor por outro em toda a coluna.")),
            "substituir_erros" => ("eraser", tr!("Troca os erros da coluna por um valor.")),
            "condicional" => ("bolt", tr!("Cria uma coluna com um valor quando a condição vale e outro quando não.")),
            "derivar" => ("clock", tr!("Cria uma coluna com uma parte da data: ano, mês, dia…")),
            "personalizada" => ("math-function", tr!("Cria uma coluna calculada por fórmula, linha a linha.")),
            "extrair_texto" => ("cut", tr!("Pega uma parte do texto: antes ou depois de um delimitador, os primeiros ou os últimos caracteres.")),
            _ => ("chart-bar", tr!("Resume as linhas por grupo, com uma ou mais contas.")),
        }
    }

    /// A etapa `i` aberta para edição; `None` se ela não tem modal.
    pub fn de_passo(passo: &Passo, i: usize, colunas: Vec<String>) -> Option<Self> {
        let mut m = Self::novo("filtrar", colunas, 0, &[]);
        m.editar = Some(i);
        match passo {
            Passo::Filtrar { col, criterio } => {
                m.col = *col;
                m.condicoes = vec![condicao_de(*col, &feathersheet_core::celulas::values::to_text(criterio))];
            }
            Passo::FiltrarVarias { condicoes, ou } => {
                m.condicoes = condicoes.iter().map(|(c, v)| condicao_de(*c, &feathersheet_core::celulas::values::to_text(v))).collect();
                m.ou = *ou;
                if m.condicoes.is_empty() { return None; }
                m.col = m.condicoes[0].col;
            }
            Passo::FiltrarValores { col, valores } => {
                m.col = *col;
                m.filtro_lista = true;
                m.pre_marcados = Some(valores.clone());
            }
            Passo::ExtrairTexto { col, como, texto, texto2, quantos, nome } => {
                m.tipo = "extrair_texto";
                m.col = *col;
                m.opcao = opcao_de(&EXTRACOES, como);
                m.texto = texto.clone().unwrap_or_default();
                m.texto2 = texto2.clone().unwrap_or_default();
                m.texto3 = quantos.map(|n| n.to_string()).unwrap_or_default();
                m.nova_coluna = nome.is_some();
                if let Some(n) = nome { m.nome_nova = n.clone(); }
            }
            Passo::Renomear { col, nome } => { m.tipo = "renomear"; m.col = *col; m.texto = nome.clone(); }
            Passo::Limite { quantas } => { m.tipo = "limite"; m.texto = quantas.to_string(); }
            Passo::RemoverLinhas { modo, quantas } => {
                m.tipo = "remover_linhas";
                m.opcao = opcao_de(&REMOCOES, modo);
                m.texto = quantas.to_string();
            }
            Passo::Dividir { col, separador } | Passo::DividirColunas { col, separador } => {
                m.tipo = "dividir";
                m.col = *col;
                m.texto = separador.clone();
                m.em_linhas = matches!(passo, Passo::Dividir { .. });
            }
            Passo::DividirPosicoes { col, posicoes, cada } => {
                m.tipo = "dividir";
                m.col = *col;
                match cada {
                    Some(n) => { m.opcao = "cada"; m.texto3 = n.to_string(); }
                    None => {
                        m.opcao = "posicoes";
                        m.texto2 = posicoes.iter().map(usize::to_string).collect::<Vec<_>>().join(", ");
                    }
                }
            }
            Passo::Ordenar { por } => {
                m.tipo = "ordenar";
                let chave = por.first()?;
                m.col = chave.col;
                m.desc = chave.desc == Some(true);
            }
            Passo::Tipar { col, para, erros } => {
                m.tipo = "tipar";
                m.col = *col;
                m.erros_tipo = *erros;
                m.para = if para == "numero" { "numero" } else { "texto" };
            }
            Passo::Agrupar { por, agregar } => {
                m.tipo = "agrupar";
                m.grupo = por.clone();
                m.contas = agregar.iter().map(|a| Conta {
                    operacao: AGREGACOES.iter().position(|(_, g)| *g == a.como).unwrap_or(0),
                    col: a.col,
                    nome: a.nome.clone().unwrap_or_default(),
                }).collect();
                if m.contas.is_empty() { return None; }
            }
            Passo::Formatar { col, como, texto } => {
                m.tipo = "formatar";
                m.col = *col;
                m.opcao = opcao_de(&FORMATOS, como);
                m.texto = texto.clone().unwrap_or_default();
            }
            Passo::Preencher { col, para_cima } => {
                m.tipo = "preencher";
                m.col = *col;
                m.opcao = if *para_cima { "cima" } else { "baixo" };
            }
            Passo::Substituir { col, de, para } => {
                m.tipo = "substituir";
                m.col = *col;
                m.texto = valor_para_campo(de);
                m.texto2 = valor_para_campo(para);
            }
            Passo::SubstituirErros { col, para } => {
                m.tipo = "substituir_erros";
                m.col = *col;
                m.texto = valor_para_campo(para);
            }
            Passo::Condicional { nome, col, operador, valor, entao, senao } => {
                m.tipo = "condicional";
                m.col = *col;
                m.opcao = opcao_de(&OPERADORES, operador);
                m.texto = nome.clone();
                m.texto2 = valor.clone();
                m.texto3 = format!("{entao}\u{1}{senao}");
            }
            Passo::Derivar { col, parte, nome } => {
                m.tipo = "derivar";
                m.col = *col;
                m.opcao = opcao_de(&PARTES_DATA, parte);
                m.texto = nome.clone().unwrap_or_default();
            }
            Passo::Personalizada { nome, formula } => {
                m.tipo = "personalizada";
                m.texto = nome.clone();
                m.texto2 = formula.clone();
            }
            _ => return None,
        }
        Some(m)
    }

    /// Então/senão da coluna condicional moram em `texto3`, separados por \u{1}.
    fn entao_senao(&self) -> (String, String) {
        let (a, b) = self.texto3.split_once('\u{1}').unwrap_or((self.texto3.as_str(), ""));
        (a.to_owned(), b.to_owned())
    }

    pub fn atualizar(&mut self, ev: Evento) {
        match ev {
            Evento::Texto(t) => self.texto = t,
            Evento::Texto2(t) => self.texto2 = t,
            Evento::Texto3(t) => {
                // Na condicional, Texto3 é o "então" (o "senão" vem por `definir_senao`).
                if self.tipo == "condicional" {
                    let (_, senao) = self.entao_senao();
                    self.texto3 = format!("{t}\u{1}{senao}");
                } else {
                    self.texto3 = t;
                }
            }
            Evento::Coluna(c) => {
                if self.tipo == "renomear" && self.colunas.get(self.col) == Some(&self.texto) {
                    self.texto = self.colunas.get(c).cloned().unwrap_or_default();
                }
                self.col = c;
            }
            Evento::EmLinhas(v) => self.em_linhas = v,
            Evento::Decrescente(v) => self.desc = v,
            Evento::Para(p) => self.para = p,
            Evento::Opcao(o) => self.opcao = o,
            Evento::Grupo(c) => match self.grupo.iter().position(|g| *g == c) {
                Some(i) => { self.grupo.remove(i); }
                None => { self.grupo.push(c); self.grupo.sort_unstable(); }
            },
            Evento::Agregacao(i, op) => if let Some(c) = self.contas.get_mut(i) { c.operacao = op },
            Evento::ColunaAgregada(i, col) => if let Some(c) = self.contas.get_mut(i) { c.col = col },
            Evento::NomeNovo(i, n) => if let Some(c) = self.contas.get_mut(i) { c.nome = n },
            Evento::MaisAgregacao => {
                let col = self.contas.last().map_or(self.col, |c| c.col);
                self.contas.push(Conta { operacao: 1, col, nome: String::new() });
            }
            Evento::MenosAgregacao(i) => if self.contas.len() > 1 && i < self.contas.len() { self.contas.remove(i); },
            Evento::FiltroLista(v) => self.filtro_lista = v,
            Evento::CondColuna(i, c) => if let Some(x) = self.condicoes.get_mut(i) { x.col = c },
            Evento::CondOperador(i, op) => if let Some(x) = self.condicoes.get_mut(i) { x.op = OPS_FILTRO[op.min(OPS_FILTRO.len() - 1)].0 },
            Evento::CondValor(i, v) => if let Some(x) = self.condicoes.get_mut(i) { x.valor = v },
            Evento::MaisCondicao => {
                let col = self.condicoes.last().map_or(self.col, |c| c.col);
                self.condicoes.push(Condicao { col, op: "=", valor: String::new() });
            }
            Evento::MenosCondicao(i) => if self.condicoes.len() > 1 && i < self.condicoes.len() { self.condicoes.remove(i); },
            Evento::Ou(v) => self.ou = v,
            Evento::Marcar(i) => if let Some(m) = self.marcados.get_mut(i) { *m = !*m },
            Evento::MarcarTodos(v) => {
                let busca = self.busca.trim().to_lowercase();
                for (m, valor) in self.marcados.iter_mut().zip(&self.valores) {
                    if busca.is_empty() || feathersheet_core::celulas::values::to_text(valor).to_lowercase().contains(&busca) { *m = v; }
                }
            }
            Evento::Busca(t) => self.busca = t,
            Evento::NovaColuna(v) => self.nova_coluna = v,
            Evento::NomeNova(t) => self.nome_nova = t,
            Evento::Aplicar | Evento::Fechar => {}
        }
    }

    fn senao(&mut self, t: String) {
        let (entao, _) = self.entao_senao();
        self.texto3 = format!("{entao}\u{1}{t}");
    }

    pub fn passo(&self) -> Result<Passo, String> {
        let col = self.col;
        let quantidade = |t: &str| -> Result<f64, String> {
            let n = t.trim().replace(',', ".").parse::<f64>()
                .map_err(|_| tr!("Quantidade de linhas inválida").to_string())?;
            if !n.is_finite() || n < 0.0 { return Err(tr!("Informe um limite não negativo e finito").into()); }
            Ok(n)
        };
        Ok(match self.tipo {
            "filtrar" if self.filtro_lista => {
                let valores: Vec<Value> = self.valores.iter().zip(&self.marcados).filter(|(_, m)| **m).map(|(v, _)| v.clone()).collect();
                if valores.is_empty() { return Err(tr!("Marque ao menos um valor").into()); }
                Passo::FiltrarValores { col, valores }
            }
            "filtrar" => {
                if let Some(c) = self.condicoes.iter().find(|c| !matches!(c.op, "vazio" | "nao_vazio") && c.valor.trim().is_empty()) {
                    let _ = c;
                    return Err(tr!("Preencha o valor de cada condição").into());
                }
                match self.condicoes.as_slice() {
                    [c] => Passo::Filtrar { col: c.col, criterio: Value::Text(criterio_de(c)) },
                    lista => Passo::FiltrarVarias {
                        condicoes: lista.iter().map(|c| (c.col, Value::Text(criterio_de(c)))).collect(), ou: self.ou },
                }
            }
            "extrair_texto" => {
                let precisa = |t: &str, msg: &'static str| if t.is_empty() { Err(tr!(msg).to_string()) } else { Ok(Some(t.to_owned())) };
                let (texto, texto2, quantos) = match self.opcao {
                    "antes" | "depois" => (precisa(&self.texto, "Informe o delimitador")?, None, None),
                    "entre" => (precisa(&self.texto, "Informe o delimitador")?, precisa(&self.texto2, "Informe o delimitador final")?, None),
                    "primeiros" | "ultimos" => (None, None, Some(self.texto3.trim().parse::<usize>()
                        .map_err(|_| tr!("Informe quantos caracteres").to_string())?)),
                    _ => (None, None, None),
                };
                let nome = if self.nova_coluna {
                    if self.nome_nova.trim().is_empty() { return Err(tr!("Informe o nome da nova coluna").into()); }
                    Some(self.nome_nova.trim().to_owned())
                } else { None };
                Passo::ExtrairTexto { col, como: self.opcao.into(), texto, texto2, quantos, nome }
            }
            "renomear" => {
                if self.texto.trim().is_empty() {
                    return Err(tr!("Informe o novo nome da coluna").into());
                }
                Passo::Renomear { col, nome: self.texto.trim().into() }
            }
            "limite" => Passo::Limite { quantas: quantidade(&self.texto)? },
            "remover_linhas" => Passo::RemoverLinhas {
                modo: self.opcao.into(),
                quantas: if self.opcao == "vazias" { 0.0 } else { quantidade(&self.texto)? },
            },
            "dividir" => match self.opcao {
                "posicoes" => {
                    let posicoes = self.texto2.split([',', ';', ' ']).filter(|p| !p.trim().is_empty())
                        .map(|p| p.trim().parse::<usize>()).collect::<Result<Vec<_>, _>>()
                        .map_err(|_| tr!("Posições: números separados por vírgula (ex.: 0, 2, 6)").to_string())?;
                    if posicoes.is_empty() { return Err(tr!("Posições: números separados por vírgula (ex.: 0, 2, 6)").into()); }
                    Passo::DividirPosicoes { col, posicoes, cada: None }
                }
                "cada" => {
                    let n = self.texto3.trim().parse::<usize>().ok().filter(|n| *n > 0)
                        .ok_or_else(|| tr!("Informe de quantos em quantos caracteres dividir").to_string())?;
                    Passo::DividirPosicoes { col, posicoes: Vec::new(), cada: Some(n) }
                }
                _ => {
                    if self.texto.is_empty() {
                        return Err(tr!("Informe um separador antes de dividir").into());
                    }
                    let separador = self.texto.clone();
                    if self.em_linhas { Passo::Dividir { col, separador } } else { Passo::DividirColunas { col, separador } }
                }
            },
            "ordenar" => Passo::Ordenar { por: vec![ChaveOrdenacao { col, desc: Some(self.desc) }] },
            "tipar" => Passo::Tipar { col, para: self.para.into(), erros: self.erros_tipo },
            "agrupar" => {
                if self.grupo.is_empty() {
                    return Err(tr!("Escolha ao menos uma coluna em Agrupar por").into());
                }
                Passo::Agrupar {
                    por: self.grupo.clone(),
                    agregar: self.contas.iter().map(|c| Agregado {
                        col: c.col,
                        como: AGREGACOES[c.operacao].1,
                        nome: Some(c.nome.trim().to_owned()).filter(|n| !n.is_empty()),
                    }).collect(),
                }
            }
            "formatar" => Passo::Formatar {
                col, como: self.opcao.into(),
                texto: matches!(self.opcao, "prefixo" | "sufixo").then(|| self.texto.clone()),
            },
            "preencher" => Passo::Preencher { col, para_cima: self.opcao == "cima" },
            "substituir" => Passo::Substituir { col, de: valor_digitado(&self.texto), para: valor_digitado(&self.texto2) },
            "substituir_erros" => Passo::SubstituirErros { col, para: valor_digitado(&self.texto) },
            "condicional" => {
                if self.texto.trim().is_empty() { return Err(tr!("Informe o nome da nova coluna").into()); }
                let (entao, senao) = self.entao_senao();
                Passo::Condicional { nome: self.texto.trim().into(), col, operador: self.opcao.into(),
                    valor: self.texto2.clone(), entao, senao }
            }
            "derivar" => Passo::Derivar { col, parte: self.opcao.into(),
                nome: Some(self.texto.trim().to_owned()).filter(|n| !n.is_empty()) },
            "personalizada" => {
                if self.texto.trim().is_empty() { return Err(tr!("Informe o nome da nova coluna").into()); }
                feathersheet_core::consulta::query::traduzir_formula(&self.texto2, &self.colunas)?;
                Passo::Personalizada { nome: self.texto.trim().into(), formula: self.texto2.trim().into() }
            }
            _ => return Err(tr!("Etapa sem parâmetros").into()),
        })
    }

    fn titulo(&self) -> &'static str {
        match self.tipo {
            "filtrar" => tr!("Filtrar linhas"),
            "renomear" => tr!("Renomear coluna"),
            "limite" => tr!("Manter primeiras linhas"),
            "remover_linhas" => tr!("Remover linhas"),
            "dividir" => tr!("Dividir coluna"),
            "ordenar" => tr!("Classificar"),
            "tipar" => tr!("Alterar tipo"),
            "formatar" => tr!("Formatar texto"),
            "preencher" => tr!("Preencher"),
            "substituir" => tr!("Substituir valores"),
            "substituir_erros" => tr!("Substituir erros"),
            "condicional" => tr!("Coluna condicional"),
            "derivar" => tr!("Extrair da data"),
            "personalizada" => tr!("Coluna personalizada"),
            "extrair_texto" => tr!("Extrair texto"),
            _ => tr!("Agrupar por"),
        }
    }
}

fn ev(e: Evento) -> Msg {
    Msg::OpenQuery(super::Evento::Etapa(e))
}

fn lista<'a>(opcoes: Vec<String>, atual: usize, f: impl Fn(usize) -> Msg + 'static) -> Element<'a, Msg> {
    let selecionada = opcoes.get(atual).cloned();
    let copia = opcoes.clone();
    crate::compat::pick_list_vec(opcoes, selecionada, move |escolhida: String| {
        f(copia.iter().position(|o| *o == escolhida).unwrap_or(0))
    }).size(TAM_TEXTO).padding([5.0, 8.0]).width(Length::FILL).into()
}

fn escolha_coluna<'a>(colunas: &[String], atual: usize, evento: impl Fn(usize) -> Evento + 'static) -> Element<'a, Msg> {
    let opcoes: Vec<String> = colunas.iter().enumerate().map(|(i, n)| format!("{} · {n}", i + 1)).collect();
    lista(opcoes, atual, move |i| ev(evento(i)))
}

/// Lista suspensa das opções (`valor`, rótulo) de um tipo.
fn escolha_opcao<'a>(opcoes: &[(&'static str, &'static str)], atual: &str) -> Element<'a, Msg> {
    let rotulos: Vec<String> = opcoes.iter().map(|(_, r)| tr!(*r).to_string()).collect();
    let valores: Vec<&'static str> = opcoes.iter().map(|(v, _)| *v).collect();
    let i = valores.iter().position(|v| *v == atual).unwrap_or(0);
    lista(rotulos, i, move |i| ev(Evento::Opcao(valores[i])))
}

fn campo<'a>(rotulo: &'static str, controle: Element<'a, Msg>) -> Element<'a, Msg> {
    column![texto_oq(rotulo), controle].spacing(ESPACO_PEQUENO).into()
}

fn entrada<'a>(valor: &'a str, dica_campo: &'static str, evento: impl Fn(String) -> Evento + 'static) -> Element<'a, Msg> {
    text_input(dica_campo, valor)
        .on_input(move |v| ev(evento(v)))
        .on_submit(ev(Evento::Aplicar))
        .size(TAM_TEXTO).padding([6.0, 8.0])
        .style(estilo_entrada_suspensa).into()
}

fn radios<'a>(opcoes: &[(&'static str, &'static str)], atual: &'static str) -> Element<'a, Msg> {
    let mut modos = row![].spacing(ESPACO_GRANDE);
    for (valor, rotulo) in opcoes {
        modos = modos.push(pelicano::radio(tr!(*rotulo), *valor, Some(atual), |v| ev(Evento::Opcao(v))).size(TAM_TEXTO));
    }
    modos.into()
}

/// O cartão do modal (o fundo escurecido é do `view_openquery`).
pub(super) fn painel<'a>(m: &'a Modal, erro: &'a str) -> Element<'a, Msg> {
    let mut corpo = column![].spacing(ESPACO_GRANDE);
    if !matches!(m.tipo, "limite" | "agrupar" | "remover_linhas" | "personalizada") && !(m.tipo == "filtrar" && !m.filtro_lista) {
        corpo = corpo.push(campo(tr!("Coluna"), escolha_coluna(&m.colunas, m.col, Evento::Coluna)));
    }
    match m.tipo {
        "filtrar" => corpo = corpo.push(painel_filtro(m)),
        "extrair_texto" => {
            corpo = corpo.push(campo(tr!("O que extrair"), escolha_opcao(&EXTRACOES, m.opcao)));
            match m.opcao {
                "antes" | "depois" => corpo = corpo.push(campo(tr!("Delimitador"), entrada(&m.texto, "-", Evento::Texto))),
                "entre" => corpo = corpo.push(row![
                    container(campo(tr!("Depois de"), entrada(&m.texto, "(", Evento::Texto))).width(Length::Fill(1)),
                    container(campo(tr!("Antes de"), entrada(&m.texto2, ")", Evento::Texto2))).width(Length::Fill(1)),
                ].spacing(ESPACO_MEDIO)),
                "primeiros" | "ultimos" => corpo = corpo.push(campo(tr!("Quantos caracteres"), entrada(&m.texto3, "3", Evento::Texto3))),
                _ => {}
            }
            let mut destino = row![].spacing(ESPACO_GRANDE);
            for (rotulo, nova) in [(tr!("Na mesma coluna"), false), (tr!("Numa coluna nova"), true)] {
                destino = destino.push(pelicano::radio(rotulo, nova, Some(m.nova_coluna), |v| ev(Evento::NovaColuna(v))).size(TAM_TEXTO));
            }
            corpo = corpo.push(campo(tr!("Resultado"), destino.into()));
            if m.nova_coluna {
                corpo = corpo.push(campo(tr!("Nome da nova coluna"), entrada(&m.nome_nova, "Texto", Evento::NomeNova)));
            }
            corpo = corpo.push(legenda_oq(tr!("Se o delimitador não aparece, a célula fica vazia.")));
        }
        "renomear" => corpo = corpo.push(campo(tr!("Novo nome"), entrada(&m.texto, "Nome", Evento::Texto))),
        "limite" => corpo = corpo.push(campo(tr!("Quantidade de linhas"), entrada(&m.texto, "100", Evento::Texto))),
        "remover_linhas" => {
            corpo = corpo.push(campo(tr!("O que fazer"), escolha_opcao(&REMOCOES, m.opcao)));
            if m.opcao != "vazias" {
                corpo = corpo.push(campo(tr!("Quantidade de linhas"), entrada(&m.texto, "1", Evento::Texto)));
            } else {
                corpo = corpo.push(legenda_oq(tr!("Sai a linha em que todas as colunas estão vazias.")));
            }
        }
        "dividir" => {
            corpo = corpo.push(campo(tr!("Como dividir"), escolha_opcao(&DIVISOES, m.opcao)));
            match m.opcao {
                "posicoes" => {
                    corpo = corpo.push(campo(tr!("Posições"), entrada(&m.texto2, "0, 2, 6", Evento::Texto2)))
                        .push(legenda_oq(tr!("Onde cada pedaço começa, contando os caracteres a partir de 0: \"SP2026001\" com 0, 2, 6 vira SP | 2026 | 001.")));
                }
                "cada" => corpo = corpo.push(campo(tr!("Quantidade de caracteres"), entrada(&m.texto3, "3", Evento::Texto3))),
                _ => {
                    corpo = corpo.push(campo(tr!("Delimitador"), entrada(&m.texto, tr!("Espaço, ; , - …"), Evento::Texto)));
                    let mut modos = row![].spacing(ESPACO_GRANDE);
                    for (rotulo, linhas) in [(tr!("Em colunas"), false), (tr!("Em linhas"), true)] {
                        modos = modos.push(pelicano::radio(rotulo, linhas, Some(m.em_linhas), |v| ev(Evento::EmLinhas(v))).size(TAM_TEXTO));
                    }
                    corpo = corpo.push(campo(tr!("Dividir em"), modos.into()));
                }
            }
        }
        "ordenar" => {
            let mut modos = row![].spacing(ESPACO_GRANDE);
            for (rotulo, desc) in [(tr!("Crescente (A → Z)"), false), (tr!("Decrescente (Z → A)"), true)] {
                modos = modos.push(pelicano::radio(rotulo, desc, Some(m.desc), |v| ev(Evento::Decrescente(v))).size(TAM_TEXTO));
            }
            corpo = corpo.push(campo(tr!("Ordem"), modos.into()));
        }
        "tipar" => {
            let mut modos = row![].spacing(ESPACO_GRANDE);
            for (rotulo, para) in [(tr!("Texto"), "texto"), (tr!("Número"), "numero")] {
                modos = modos.push(pelicano::radio(rotulo, para, Some(m.para), |v| ev(Evento::Para(v))).size(TAM_TEXTO));
            }
            corpo = corpo.push(campo(tr!("Novo tipo"), modos.into()));
        }
        "agrupar" => {
            let mut grupo = column![].spacing(2);
            for (i, nome) in m.colunas.iter().enumerate() {
                grupo = grupo.push(pelicano::checkbox(format!("{} · {nome}", i + 1), m.grupo.contains(&i))
                    .on_toggle(move |_| ev(Evento::Grupo(i))).size(14));
            }
            let altura = (m.colunas.len() as f32 * 22.0 + 4.0).min(150.0);
            corpo = corpo.push(campo(tr!("Colunas para agrupar"), container(pelicano::scrollable(grupo)).height(Length::Fixed(altura)).into()));
            let nomes: Vec<String> = AGREGACOES.iter().map(|(n, _)| tr!(*n).to_string()).collect();
            let mut contas = column![row![
                container(texto_oq(tr!("Nome da nova coluna"))).width(Length::Fill(1)),
                container(texto_oq(tr!("Operação"))).width(Length::Fill(1)),
                container(texto_oq(tr!("Coluna"))).width(Length::Fill(1)),
                Space::new(Length::Fixed(28.0), 0.0),
            ].spacing(ESPACO_PEQUENO)].spacing(ESPACO_PEQUENO);
            for (i, c) in m.contas.iter().enumerate() {
                contas = contas.push(row![
                    container(entrada(&c.nome, "Total", move |t| Evento::NomeNovo(i, t))).width(Length::Fill(1)),
                    container(lista(nomes.clone(), c.operacao, move |op| ev(Evento::Agregacao(i, op)))).width(Length::Fill(1)),
                    container(escolha_coluna(&m.colunas, c.col, move |col| Evento::ColunaAgregada(i, col))).width(Length::Fill(1)),
                    button(text("−").size(TAM_TEXTO)).padding([4.0, 9.0]).style(estilo_botao_secundario)
                        .on_press_maybe((m.contas.len() > 1).then(|| ev(Evento::MenosAgregacao(i)))),
                ].spacing(ESPACO_PEQUENO).align(pelicano::Align::Center));
            }
            corpo = corpo.push(contas).push(button(text(tr!("+ Adicionar conta")).size(TAM_TEXTO))
                .on_press(ev(Evento::MaisAgregacao)).style(estilo_botao_secundario).padding([5.0, 10.0]));
        }
        "formatar" => {
            corpo = corpo.push(campo(tr!("Formatar como"), escolha_opcao(&FORMATOS, m.opcao)));
            if matches!(m.opcao, "prefixo" | "sufixo") {
                corpo = corpo.push(campo(tr!("Texto a acrescentar"), entrada(&m.texto, "UF-", Evento::Texto)));
            }
        }
        "preencher" => {
            corpo = corpo.push(campo(tr!("Direção"), radios(&[("baixo", "Para baixo"), ("cima", "Para cima")], m.opcao)))
                .push(legenda_oq(tr!("As células vazias recebem o valor da célula de cima (ou de baixo).")));
        }
        "substituir" => {
            corpo = corpo.push(campo(tr!("Valor a procurar"), entrada(&m.texto, tr!("vazio = células em branco"), Evento::Texto)))
                .push(campo(tr!("Substituir por"), entrada(&m.texto2, "0", Evento::Texto2)))
                .push(legenda_oq(tr!("A célula inteira precisa ser igual ao valor procurado. Número com vírgula vira número.")));
        }
        "substituir_erros" => {
            corpo = corpo.push(campo(tr!("Substituir os erros por"), entrada(&m.texto, "0", Evento::Texto)));
        }
        "condicional" => {
            let (entao, senao) = m.entao_senao();
            corpo = corpo
                .push(campo(tr!("Nome da nova coluna"), entrada(&m.texto, "Status", Evento::Texto)))
                .push(row![
                    container(campo(tr!("Se o valor"), escolha_opcao(&OPERADORES, m.opcao))).width(Length::Fill(1)),
                    container(campo(tr!("Valor"), entrada(&m.texto2, "1000", Evento::Texto2))).width(Length::Fill(1)),
                ].spacing(ESPACO_MEDIO))
                .push(row![
                    container(campo(tr!("Então"), text_input("Alto", entao).on_input(|v| ev(Evento::Texto3(v)))
                        .size(TAM_TEXTO).padding([6.0, 8.0]).style(estilo_entrada_suspensa).into())).width(Length::Fill(1)),
                    container(campo(tr!("Senão"), text_input("Baixo", senao).on_input(|v| Msg::OpenQuery(super::Evento::EtapaSenao(v)))
                        .size(TAM_TEXTO).padding([6.0, 8.0]).style(estilo_entrada_suspensa).into())).width(Length::Fill(1)),
                ].spacing(ESPACO_MEDIO));
        }
        "derivar" => {
            corpo = corpo.push(campo(tr!("Parte da data"), escolha_opcao(&PARTES_DATA, m.opcao)))
                .push(campo(tr!("Nome da nova coluna (opcional)"), entrada(&m.texto, "Ano", Evento::Texto)));
        }
        "personalizada" => {
            corpo = corpo
                .push(campo(tr!("Nome da nova coluna"), entrada(&m.texto, "Total", Evento::Texto)))
                .push(campo(tr!("Fórmula"), entrada(&m.texto2, "=[Preço]*[Qtd]", Evento::Texto2)))
                .push(legenda_oq(tr!("Fórmula da planilha, com [Coluna] para o valor da linha: =[Preço]*[Qtd], =SE([Valor]>1000;\"Alto\";\"Baixo\").")))
                .push(legenda_oq(trf!("Colunas: {}", m.colunas.iter().map(|c| format!("[{c}]")).collect::<Vec<_>>().join(" "))));
        }
        _ => {}
    }
    corpo = corpo.push(previa(m));
    if !erro.is_empty() {
        corpo = corpo.push(row![
            feather_ui::icones::icone("alert-triangle", 15.0),
            text(erro.to_owned()).size(TAM_TEXTO).color(pelicano::Color::rgb8(202, 85, 85)),
        ].spacing(ESPACO_PEQUENO).align(pelicano::Align::Center));
    }
    let (icone, descricao) = m.icone_e_descricao();
    let largura = if matches!(m.tipo, "agrupar" | "condicional" | "personalizada" | "filtrar") { 600.0 } else { 520.0 };
    feather_ui::dialogo::Dialogo::new(m.titulo(), corpo)
        .icone(icone)
        .subtitulo(descricao)
        .largura(largura)
        .ao_fechar(ev(Evento::Fechar))
        .secundario(tr!("Cancelar"), Some(ev(Evento::Fechar)))
        .primario(if m.editar.is_some() { tr!("Salvar etapa") } else { tr!("OK") }, Some(ev(Evento::Aplicar)))
        .painel()
}

/// Filtrar: condições (coluna, operador, valor; todas ou qualquer uma) ou a lista de valores.
fn painel_filtro<'a>(m: &'a Modal) -> Element<'a, Msg> {
    let mut modo = row![].spacing(ESPACO_GRANDE);
    for (rotulo, lista) in [(tr!("Por condições"), false), (tr!("Por lista de valores"), true)] {
        modo = modo.push(pelicano::radio(rotulo, lista, Some(m.filtro_lista), |v| ev(Evento::FiltroLista(v))).size(TAM_TEXTO));
    }
    let mut corpo = column![modo].spacing(ESPACO_MEDIO);
    if m.filtro_lista {
        let busca = m.busca.trim().to_lowercase();
        let mut caixas = column![].spacing(2);
        let mut visiveis = 0;
        for (i, (v, marcado)) in m.valores.iter().zip(&m.marcados).enumerate() {
            let texto = feathersheet_core::celulas::values::to_text(v);
            if !busca.is_empty() && !texto.to_lowercase().contains(&busca) { continue; }
            visiveis += 1;
            let rotulo = if texto.is_empty() { tr!("(vazias)").to_owned() } else { texto };
            caixas = caixas.push(pelicano::checkbox(rotulo, *marcado).on_toggle(move |_| ev(Evento::Marcar(i))).size(14));
        }
        corpo = corpo.push(entrada(&m.busca, tr!("Pesquisar"), Evento::Busca))
            .push(row![
                button(text(tr!("Marcar todos")).size(TAM_TEXTO)).on_press(ev(Evento::MarcarTodos(true))).style(estilo_botao_secundario).padding([4.0, 9.0]),
                button(text(tr!("Desmarcar todos")).size(TAM_TEXTO)).on_press(ev(Evento::MarcarTodos(false))).style(estilo_botao_secundario).padding([4.0, 9.0]),
            ].spacing(ESPACO_PEQUENO))
            .push(container(pelicano::scrollable(caixas)).height(Length::Fixed((visiveis as f32 * 22.0 + 4.0).clamp(30.0, 200.0))));
        if m.valores_cortados {
            corpo = corpo.push(legenda_oq(&trf!("Mostrando os primeiros {} valores distintos.", MAX_VALORES_FILTRO)));
        }
        return corpo.into();
    }
    let rotulos: Vec<String> = OPS_FILTRO.iter().map(|(_, r)| tr!(*r).to_string()).collect();
    for (i, c) in m.condicoes.iter().enumerate() {
        let op = OPS_FILTRO.iter().position(|(v, _)| *v == c.op).unwrap_or(0);
        let mut linha = row![
            container(escolha_coluna(&m.colunas, c.col, move |col| Evento::CondColuna(i, col))).width(Length::Fill(3)),
            container(lista(rotulos.clone(), op, move |o| ev(Evento::CondOperador(i, o)))).width(Length::Fill(3)),
        ].spacing(ESPACO_PEQUENO).align(pelicano::Align::Center);
        linha = if matches!(c.op, "vazio" | "nao_vazio") { linha.push(Space::new(Length::Fill(3), 0.0)) }
            else { linha.push(container(entrada(&c.valor, tr!("valor"), move |v| Evento::CondValor(i, v))).width(Length::Fill(3))) };
        linha = linha.push(button(text("−").size(TAM_TEXTO)).padding([4.0, 9.0]).style(estilo_botao_secundario)
            .on_press_maybe((m.condicoes.len() > 1).then(|| ev(Evento::MenosCondicao(i)))));
        corpo = corpo.push(linha);
    }
    let mut juntar = row![].spacing(ESPACO_GRANDE);
    for (rotulo, ou) in [(tr!("Todas (E)"), false), (tr!("Qualquer uma (OU)"), true)] {
        juntar = juntar.push(pelicano::radio(rotulo, ou, Some(m.ou), |v| ev(Evento::Ou(v))).size(TAM_TEXTO));
    }
    corpo = corpo.push(button(text(tr!("+ Adicionar condição")).size(TAM_TEXTO)).on_press(ev(Evento::MaisCondicao))
        .style(estilo_botao_secundario).padding([5.0, 10.0]));
    if m.condicoes.len() > 1 { corpo = corpo.push(campo(tr!("Manter as linhas que passam em"), juntar.into())); }
    corpo.push(legenda_oq(tr!("Número com vírgula vira número; * vale qualquer texto (SP* começa com SP)."))).into()
}

/// A tabela pequena com a etapa aplicada nas primeiras linhas; a coluna que a etapa
/// cria ou muda fica em destaque.
fn previa<'a>(m: &Modal) -> Element<'a, Msg> {
    let titulo = row![feather_ui::icones::icone("eye", 14.0), texto_oq(tr!("Prévia"))]
        .spacing(ESPACO_PEQUENO).align(pelicano::Align::Center);
    let t = match m.previa() {
        Ok(t) => t,
        Err(motivo) if motivo.is_empty() => return Space::new(0.0, 0.0).into(),
        Err(motivo) => return column![titulo, legenda_oq(trf!("Complete os campos para ver a prévia ({motivo})."))]
            .spacing(ESPACO_PEQUENO).into(),
    };
    let entrada = &m.amostra;
    let mudou = |c: usize| match entrada.cabecalho.iter().position(|h| Some(h) == t.cabecalho.get(c)) {
        None => true,
        Some(o) => t.linhas.iter().zip(&entrada.linhas).take(LINHAS_PREVIA)
            .any(|(a, b)| a.get(c) != b.get(o)),
    };
    let destaque = feather_ui::tema::COR_AZUL_ACENTO();
    let colunas: Vec<usize> = (0..t.cabecalho.len()).take(8).collect();
    let celula = |s: String, cab: bool, marcada: bool| -> Element<'a, Msg> {
        container(text(s).size(11.5))
            .width(Length::Fixed(96.0)).padding([3.0, 6.0]).clip(true)
            .style(move |_| pelicano::Style {
                background: Some(Background::Color(if marcada {
                    pelicano::Color { a: if cab { 0.30 } else { 0.14 }, ..destaque }
                } else if cab { pelicano::Color::rgba(0.5, 0.5, 0.5, 0.18) } else { pelicano::Color::TRANSPARENT })),
                ..Default::default()
            }).into()
    };
    let marcadas: Vec<bool> = colunas.iter().map(|&c| mudou(c)).collect();
    let mut tabela = column![row(colunas.iter().zip(&marcadas)
        .map(|(&c, &mk)| celula(t.cabecalho[c].clone(), true, mk)).collect::<Vec<_>>())].spacing(1);
    for l in t.linhas.iter().take(LINHAS_PREVIA) {
        tabela = tabela.push(row(colunas.iter().zip(&marcadas).map(|(&c, &mk)| celula(
            l.get(c).map(valor_para_campo).unwrap_or_default(), false, mk)).collect::<Vec<_>>()));
    }
    let rodape = if t.cabecalho.len() > colunas.len() { trf!("{} linhas · mostrando 8 de {} colunas", t.linhas.len(), t.cabecalho.len()) }
        else { trf!("{} linhas na amostra", t.linhas.len()) };
    column![
        titulo,
        container(pelicano::scrollable(tabela).direction(pelicano::Direction::Horizontal)).padding(1)
            .style(|_| pelicano::Style { border: Border { color: pelicano::Color::rgba(0.5, 0.5, 0.5, 0.35), width: 1.0, radius: [4.0; 4] }, ..Default::default() }),
        legenda_oq(rodape),
    ].spacing(ESPACO_PEQUENO).into()
}

impl Modal {
    /// O "senão" da coluna condicional (campo próprio, fora do `Evento`).
    pub(super) fn definir_senao(&mut self, t: String) { self.senao(t); }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn toda_etapa_com_modal_vai_e_volta_pela_engrenagem() {
        let colunas: Vec<String> = ["A", "B", "C"].map(String::from).to_vec();
        for tipo in COM_MODAL {
            let mut m = Modal::novo(tipo, colunas.clone(), 1, &[0, 2]);
            m.atualizar(Evento::Texto(";".into()));
            if matches!(tipo, "limite" | "remover_linhas") { m.atualizar(Evento::Texto("5".into())); }
            if matches!(tipo, "condicional" | "personalizada") { m.atualizar(Evento::Texto("Nova".into())); }
            if tipo == "filtrar" { m.atualizar(Evento::CondValor(0, ">5".into())); }
            let passo = m.passo().unwrap_or_else(|e| panic!("{tipo}: {e}"));
            let volta = Modal::de_passo(&passo, 3, colunas.clone()).unwrap_or_else(|| panic!("{tipo} sem volta"));
            assert_eq!((volta.tipo, volta.editar), (m.tipo, Some(3)), "{tipo}");
            assert_eq!(format!("{:?}", volta.passo().unwrap()), format!("{passo:?}"), "{tipo}");
        }
    }

    #[test]
    fn filtro_com_varias_condicoes_vai_e_volta() {
        let colunas: Vec<String> = ["UF", "Valor"].map(String::from).to_vec();
        let mut m = Modal::novo("filtrar", colunas.clone(), 0, &[]);
        m.atualizar(Evento::CondOperador(0, OPS_FILTRO.iter().position(|(o, _)| *o == "comeca").unwrap()));
        m.atualizar(Evento::CondValor(0, "S".into()));
        m.atualizar(Evento::MaisCondicao);
        m.atualizar(Evento::CondColuna(1, 1));
        m.atualizar(Evento::CondOperador(1, OPS_FILTRO.iter().position(|(o, _)| *o == ">=").unwrap()));
        m.atualizar(Evento::CondValor(1, "100".into()));
        m.atualizar(Evento::Ou(true));
        let passo = m.passo().unwrap();
        assert!(matches!(&passo, Passo::FiltrarVarias { condicoes, ou: true }
            if condicoes == &vec![(0, Value::Text("S*".into())), (1, Value::Text(">=100".into()))]), "{passo:?}");
        let volta = Modal::de_passo(&passo, 0, colunas).unwrap();
        assert_eq!(format!("{:?}", volta.passo().unwrap()), format!("{passo:?}"));
        for (criterio, op) in [("*x*", "contem"), ("=", "vazio"), ("<>", "nao_vazio"), ("<>a", "<>"), ("x*", "comeca"), ("abc", "=")] {
            assert_eq!(condicao_de(0, criterio).op, op, "{criterio}");
        }
    }

    #[test]
    fn opcoes_dos_modais_viram_a_etapa_certa() {
        let colunas: Vec<String> = ["Cod", "Valor"].map(String::from).to_vec();
        let mut m = Modal::novo("dividir", colunas.clone(), 0, &[]);
        assert!(matches!(m.passo(), Ok(Passo::DividirColunas { .. })), "padrão: por delimitador, em colunas");
        m.atualizar(Evento::Opcao("posicoes"));
        m.atualizar(Evento::Texto2("0, 2, 6".into()));
        assert!(matches!(m.passo(), Ok(Passo::DividirPosicoes { posicoes, cada: None, .. }) if posicoes == vec![0, 2, 6]));
        let mut m = Modal::novo("agrupar", colunas.clone(), 0, &[]);
        m.atualizar(Evento::MaisAgregacao);
        m.atualizar(Evento::ColunaAgregada(1, 1));
        m.atualizar(Evento::NomeNovo(1, "Total".into()));
        let Ok(Passo::Agrupar { agregar, .. }) = m.passo() else { panic!() };
        assert_eq!(agregar.len(), 2);
        assert_eq!((agregar[1].col, agregar[1].como, agregar[1].nome.as_deref()), (1, Agregacao::Soma, Some("Total")));
        let mut m = Modal::novo("substituir", colunas.clone(), 1, &[]);
        m.atualizar(Evento::Texto("N/D".into()));
        m.atualizar(Evento::Texto2("1,5".into()));
        assert!(matches!(m.passo(), Ok(Passo::Substituir { de: Value::Text(d), para: Value::Number(p), .. }) if d == "N/D" && p == 1.5));
        let mut m = Modal::novo("condicional", colunas.clone(), 1, &[]);
        m.atualizar(Evento::Opcao(">"));
        m.atualizar(Evento::Texto2("1000".into()));
        m.atualizar(Evento::Texto3("Alto".into()));
        m.definir_senao("Baixo".into());
        assert!(matches!(m.passo(), Ok(Passo::Condicional { entao, senao, operador, .. }) if entao == "Alto" && senao == "Baixo" && operador == ">"));
        let mut m = Modal::novo("personalizada", colunas, 0, &[]);
        m.atualizar(Evento::Texto2("=[Nada]*2".into()));
        assert!(m.passo().unwrap_err().contains("Nada"), "coluna que não existe é avisada no modal");
    }
}
