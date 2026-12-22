//! Avalia a árvore de uma fórmula.
//!
//! Tradução de `src/core/evaluator.ts`.
//!
//! O que ele **não** faz é tão importante quanto o que faz: ele não sabe onde
//! as células moram. Tudo que precisa da planilha passa pelo
//! [`EvalContext`] — é isso que permite testá-lo com uma planilha de mentira,
//! e é isso que vai permitir trocar o armazenamento na etapa 2 sem tocar aqui.
//!
//! ## Por que o contexto é `&self` e não `&mut self`
//!
//! No TypeScript, `getValue` "dispara recálculo sob demanda": ler uma célula
//! pode mudar a planilha. Traduzir isso como `&mut self` contaminaria o
//! avaliador inteiro de `&mut` e brigaria com a recursão — uma fórmula lê uma
//! célula que avalia outra fórmula que lê outra célula. Então o contexto
//! recebe `&self` e quem implementa guarda o que precisa mudar atrás de um
//! `RefCell`. A mutação é detalhe de quem armazena, não do avaliador.

use std::collections::HashMap;
use std::rc::Rc;

use crate::formula::ast::{BinaryOp, Node, UnaryOp};
use crate::funcoes::functions;
use crate::celulas::refs::{Rect, MAX_COLS, MAX_ROWS};
use crate::celulas::values::{
    compare, to_boolean, to_number, CellError, Computed, ErrorCode, Lambda, Matrix, Value,
};

/// O trabalho que uma função pede para ser feito fora da hora do cálculo.
pub type AsyncTask = Box<dyn FnOnce() -> Computed + Send>;

/// O que o avaliador precisa saber da planilha.
pub trait EvalContext {
    /// Valor já calculado da célula (dispara recálculo sob demanda).
    fn get_value(&self, row: u32, col: u32, sheet: Option<&str>) -> Value;

    /// Percorre **apenas as células não vazias** do retângulo. É o que torna
    /// possível somar uma coluna inteira declarada (`A:A`) sem varrer dez
    /// milhões de linhas.
    fn for_each_in_range(&self, rect: &Rect, visit: &mut dyn FnMut(&Value, u32, u32));

    /// Quantas células o retângulo cobre de fato (o `COUNT` e o `LINS` usam).
    fn range_size(&self, rect: &Rect) -> u64;

    /// A última linha com conteúdo da aba (a área derramada conta), para quem
    /// varre uma coluna inteira célula por célula parar nela. `None`: não
    /// sabe, e quem pergunta varre o intervalo todo.
    fn ultima_linha_usada(&self, _sheet: Option<&str>) -> Option<u32> {
        None
    }

    /// A última linha com conteúdo nas colunas `c0..=c1` da aba, para o corte de `A:A` (ver
    /// [`Evaluator::cortar_na_area_usada`]). Conta as áreas derramadas de outras fórmulas nessas colunas,
    /// mas não a da âncora `propria` (a fórmula que calcula agora), senão ela se realimenta. `None`: não sabe.
    fn ultima_linha_das_colunas(&self, sheet: Option<&str>, _c0: u32, _c1: u32, _propria: Option<(u32, u32)>) -> Option<u32> {
        self.ultima_linha_usada(sheet)
    }

    /// O retângulo lido de uma vez (e guardado até a aba mudar), para quem
    /// percorre um intervalo grande célula por célula. `None`: ler com
    /// [`Self::get_value`], como sempre.
    fn faixa_lida(&self, _rect: &Rect) -> Option<std::sync::Arc<crate::planilha::faixa_lida::FaixaLida>> {
        None
    }

    /// O agregado por critério das faixas (soma, contagem, máximo e mínimo
    /// por tupla de valores de critério), montado uma vez por conjunto de
    /// faixas. `None`: varrer célula por célula. Ver
    /// [`crate::planilha::agregado`].
    fn agregado(&self, _soma: Option<&Rect>, _criterios: &[Rect])
        -> Option<std::sync::Arc<crate::planilha::agregado::Agregado>> {
        None
    }

    /// Intervalo nomeado, ou `None` se o nome não existir.
    fn resolve_name(&self, name: &str) -> Option<Rect>;

    /// `A1#`: a área derramada cuja âncora é (row, col); `None` se a célula não é âncora de matriz.
    fn area_derramada(&self, _row: u32, _col: u32, _sheet: Option<&str>) -> Option<Rect> {
        None
    }

    /// CATEGORIA (#176): o nome da lista ("Várias listas" da validação) de onde veio o valor da célula.
    fn categoria_da_lista(&self, _row: u32, _col: u32, _sheet: Option<&str>) -> Option<String> {
        None
    }

    /// A fórmula de um nome de valor/fórmula (`Taxa` = `=0,1`), quando ele não é intervalo.
    fn resolve_name_formula(&self, _name: &str) -> Option<Node> {
        None
    }

    /// Se o nome é de uma função criada por macro. Quem executa é a
    /// interface, e o valor chega como o de uma pergunta assíncrona.
    fn funcao_externa(&self, _nome: &str) -> bool {
        false
    }

    /// Se a linha está oculta (altura 0: filtro ou "ocultar"). `SUBTOTAL` e
    /// `AGREGAR` usam para pular essas linhas.
    fn linha_oculta(&self, _row: u32, _sheet: Option<&str>) -> bool {
        false
    }

    /// Se a linha faz parte de um grupo da estrutura de tópicos: oculta por
    /// recolher o grupo, ela conta como "oculta à mão" (o `SUBTOTAL` 1–11 a
    /// soma; o 101–111 não), não como filtrada.
    fn linha_no_topico(&self, _row: u32, _sheet: Option<&str>) -> bool {
        false
    }

    /// As faixas de linhas (inclusivas) onde uma linha oculta foi escondida por filtro, não à mão
    /// ([`crate::planilha::sheet::linhas_de_filtro`]). O `SUBTOTAL` 1–11 pula só essas.
    fn linhas_de_filtro(&self, _sheet: Option<&str>) -> Vec<(u32, u32)> {
        Vec::new()
    }

    /// Se a célula guarda uma fórmula com `SUBTOTAL`/`AGREGAR` (que o
    /// subtotal de fora não deve contar duas vezes).
    fn celula_com_subtotal(&self, _row: u32, _col: u32, _sheet: Option<&str>) -> bool {
        false
    }

    /// Valor que não chega na hora (ver `core/async.ts`, ainda a portar).
    ///
    /// O padrão recusa: um contexto de teste ou uma avaliação avulsa não têm
    /// para onde mandar a pergunta, e é melhor dizer isso do que fingir que a
    /// resposta está a caminho.
    fn request_async(&self, _task_key: &str, _cell: (u32, u32), _start: AsyncTask) -> Computed {
        Computed::Scalar(Value::Error(CellError::com_motivo(
            ErrorCode::Value,
            &crate::tr!("este valor só pode ser pedido de dentro de uma célula"),
        )))
    }

    /// A cor de fundo (ou da fonte, com `fonte`) gravada na célula, como
    /// `#RRGGBB`; `None` = sem cor. É o que `SOMAR.POR.COR` compara.
    fn cor_celula(&self, _row: u32, _col: u32, _sheet: Option<&str>, _fonte: bool) -> Option<String> {
        None
    }

    /// O texto da fórmula guardada na célula (com o `=`), ou `None` se a
    /// célula não tem fórmula. É o que `FÓRMULATEXTO` e `ÉFÓRMULA` leem.
    fn formula_de(&self, _row: u32, _col: u32, _sheet: Option<&str>) -> Option<String> {
        None
    }

    /// Os nomes das abas da pasta, na ordem das guias, e a aba desta fórmula
    /// (`PLAN`, `PLANS`, `INFORMAÇÃO`). Vazio: o contexto não conhece a pasta.
    fn abas(&self) -> (Vec<String>, Option<String>) {
        (Vec::new(), None)
    }
}

/// Acima disto um intervalo não vira matriz e a conta dá `#NÚM!` com o
/// motivo (#114). O Excel calcula até faltar memória; aqui 5 milhões de
/// células (umas 4 colunas inteiras, ~200 MB de `Value`) é o teto seguro.
/// Antes era 50 mil e o intervalo virava a primeira célula, calado.
pub(crate) const MATRIX_LIMIT: u64 = 5_000_000;
/// LAMBDAs uma dentro da outra (a recursão `f(f)`). Cada nível empilha várias
/// chamadas do avaliador; isto cabe na pilha de 2 MB de uma thread de cálculo.
const MAX_LAMBDA: u32 = 100;

/// A planilha inteira, como retângulo.
/// O Excel não tem zero negativo. Desde o Rust 1.81 a soma de uma lista
/// vazia de `f64` dá `-0.0` (`=SOMA(A1:A3)` vazio virava "-0" na tela).
fn sem_zero_negativo(c: Computed) -> Computed {
    match c {
        Computed::Scalar(Value::Number(n)) if n == 0.0 => Computed::Scalar(Value::Number(0.0)),
        outro => outro,
    }
}

pub fn sheet_rect() -> Rect {
    Rect::new(0, 0, MAX_ROWS - 1, MAX_COLS - 1)
}

/// A chave escondida no ambiente que diz que o parâmetro da LAMBDA não veio
/// (`ÉOMITIDO`). Começa com um caractere que nenhum nome digitado tem.
pub fn marca_omitido(param: &str) -> String {
    format!("\u{1}OMITIDO:{}", param.to_uppercase())
}

thread_local! {
    /// Quantos nomes de fórmula estão sendo avaliados um dentro do outro: `A` = `=B+1` e `B` = `=A+1`
    /// não podem girar para sempre.
    static NOMES_ABERTOS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// O valor de um nome de fórmula (`Taxa` = `=0,1`), com o ambiente limpo (o `LET` de quem usa o nome
/// não vaza para dentro dele) e a mesma célula (`LIN()` sem argumento).
fn avaliar_nome_formula(ev: &Evaluator<'_>, name: &str, no: &Node) -> Computed {
    no_nome_aberto(ev, |ev| ev.eval_array(no)).unwrap_or_else(|| Computed::Scalar(Value::Error(CellError::com_motivo(
        ErrorCode::Name, crate::trf!("o nome \"{name}\" depende dele mesmo")))))
}

/// Faz a conta dentro de um nome de fórmula; `None` quando o nome depende dele mesmo.
pub(crate) fn no_nome_aberto<T>(ev: &Evaluator<'_>, conta: impl FnOnce(&Evaluator<'_>) -> T) -> Option<T> {
    const LIMITE: u32 = 64;
    let fundo = NOMES_ABERTOS.with(|n| { let v = n.get() + 1; n.set(v); v });
    let r = (fundo <= LIMITE).then(|| conta(&ev.filho(HashMap::new())));
    NOMES_ABERTOS.with(|n| n.set(n.get() - 1));
    r
}

/// Os nomes locais, sempre em maiúscula: os que o `LET` cria e os parâmetros de uma função da planilha.
pub type Ambiente = HashMap<String, Rc<Local>>;

/// O que um nome local guarda: a faixa, quando ele aponta para uma referência (`LET(r;C1:C9;…)`), ou o valor. O
/// valor da faixa só é lido se alguém pedir: `SOMASE(A:A;"x";r)` não monta a matriz de `r`.
#[derive(Clone, Debug, PartialEq)]
pub struct Local {
    pub(crate) faixa: Option<Rect>,
    valor: std::cell::OnceCell<Computed>,
}

impl From<Computed> for Local {
    fn from(valor: Computed) -> Local {
        Local { faixa: None, valor: valor.into() }
    }
}

impl From<Rect> for Local {
    fn from(faixa: Rect) -> Local {
        Local { faixa: Some(faixa), valor: Default::default() }
    }
}

impl Local {
    fn valor(&self, ev: &Evaluator<'_>) -> &Computed {
        self.valor.get_or_init(|| match &self.faixa {
            Some(faixa) => ev.matrix_of(faixa),
            None => Computed::Scalar(Value::Empty),
        })
    }
}

pub struct Evaluator<'a> {
    pub ctx: &'a dyn EvalContext,
    pub env: Ambiente,
    /// Célula que está sendo calculada agora. É o que `LIN()` e `COL()` sem
    /// argumento devolvem; a planilha marca antes de avaliar e desmarca
    /// depois.
    pub here: Option<(u32, u32)>,
    /// A fórmula inteira (quando quem avalia é uma célula): todas as faixas de coluna inteira dela levam o
    /// mesmo corte. `corte` guarda esse corte depois da primeira conta.
    raiz: Option<&'a Node>,
    corte: std::cell::OnceCell<Option<u32>>,
    /// A raiz é a fórmula guardada em `here`: a área derramada dela não entra no corte. Falso numa árvore
    /// avulsa avaliada na célula (formatação condicional, validação), que vê o derramamento da âncora.
    propria: bool,
}

impl<'a> Evaluator<'a> {
    pub fn new(ctx: &'a dyn EvalContext) -> Evaluator<'a> {
        Evaluator { ctx, env: HashMap::new(), here: None, raiz: None, corte: Default::default(), propria: false }
    }

    /// A fórmula inteira que este avaliador calcula: ver os campos `raiz` e `propria`.
    pub fn com_raiz(mut self, raiz: &'a Node, propria: bool) -> Self {
        self.raiz = Some(raiz);
        self.propria = propria;
        self
    }

    /// Outro avaliador da mesma fórmula (LET, LAMBDA, nome): mesma célula, mesmo corte.
    fn filho(&self, env: Ambiente) -> Evaluator<'a> {
        Evaluator { ctx: self.ctx, env, here: self.here, raiz: self.raiz, corte: self.corte.clone(), propria: self.propria }
    }

    /// Intervalo do nome. `Tabela1[@Preço]` / `[@Preço]` (Excel: "esta linha") é a célula da coluna
    /// `Preço` na linha da fórmula; fora das linhas da tabela não existe.
    fn resolver_nome(&self, name: &str) -> Option<Rect> {
        let Some(arroba) = name.find("[@") else { return self.ctx.resolve_name(name) };
        let coluna = name[arroba + 2..].strip_suffix(']')?.trim();
        // `Tabela1[@[Preço unitário]]`: nome com espaço vem entre colchetes.
        let coluna = coluna.strip_prefix('[').and_then(|c| c.strip_suffix(']')).unwrap_or(coluna);
        let r = self.ctx.resolve_name(&format!("{}[{coluna}]", &name[..arroba]))?;
        let (linha, _) = self.here?;
        (r.r0..=r.r1).contains(&linha).then(|| Rect { r0: linha, r1: linha, ..r })
    }

    pub fn na_celula(ctx: &'a dyn EvalContext, row: u32, col: u32) -> Evaluator<'a> {
        Evaluator { here: Some((row, col)), ..Evaluator::new(ctx) }
    }

    /// Um avaliador igual a este, com nomes a mais.
    pub fn with_scope<I, K>(&self, bindings: I) -> Evaluator<'a>
    where
        I: IntoIterator<Item = (K, Computed)>,
        K: AsRef<str>,
    {
        let mut env = self.env.clone();
        for (k, v) in bindings {
            env.insert(k.as_ref().to_uppercase(), Rc::new(v.into()));
        }
        self.filho(env)
    }

    /// Chama uma função da planilha. Os argumentos podem vir como árvore
    /// (avaliada aqui) ou já prontos.
    pub fn invoke_lambda(&self, lambda: &Lambda, args: &[ArgOrValue<'_>]) -> Computed {
        // Uma LAMBDA que chama a si mesma (`f(f)`) descia sem fim e estourava a
        // pilha (#124): acima do teto, #NÚM!.
        thread_local!(static PROFUNDIDADE: std::cell::Cell<u32> = const { std::cell::Cell::new(0) });
        let nivel = PROFUNDIDADE.with(|p| { p.set(p.get() + 1); p.get() });
        let r = if nivel > MAX_LAMBDA {
            Computed::Scalar(Value::Error(CellError::new(ErrorCode::Num)))
        } else {
            self.invoke_lambda_dentro(lambda, args)
        };
        PROFUNDIDADE.with(|p| p.set(p.get() - 1));
        r
    }

    fn invoke_lambda_dentro(&self, lambda: &Lambda, args: &[ArgOrValue<'_>]) -> Computed {
        let mut env = lambda.closure.clone();
        for (i, p) in lambda.params.iter().enumerate() {
            let val = match args.get(i) {
                Some(ArgOrValue::Node(Node::Blank)) | None => {
                    env.insert(marca_omitido(p), Rc::new(Computed::Scalar(Value::Bool(true)).into()));
                    env.insert(p.to_uppercase(), Rc::new(Computed::Scalar(Value::Empty).into()));
                    continue;
                }
                Some(ArgOrValue::Node(n)) => self.avaliar_local(n),
                Some(ArgOrValue::Value(v)) => Rc::new(v.clone().into()),
            };
            env.remove(&marca_omitido(p));
            env.insert(p.to_uppercase(), val);
        }
        let filho = self.filho(env);
        filho.eval_array(&lambda.body)
    }

    /// Referência 3D (`Jan:Dez!B5`): as abas da primeira à última, na ordem
    /// das guias. `None`: aba comum (ou ponta que não existe, e a leitura
    /// normal dá o `#REF!` dela).
    fn abas_3d(&self, sheet: Option<&str>) -> Option<Vec<String>> {
        let (a, b) = sheet?.split_once(':')?;
        let (nomes, _) = self.ctx.abas();
        let i = nomes.iter().position(|n| crate::planilha::sheet::mesmo_nome(n, a))?;
        let j = nomes.iter().position(|n| crate::planilha::sheet::mesmo_nome(n, b))?;
        Some(nomes[i.min(j)..=i.max(j)].to_vec())
    }

    /// O mesmo retângulo em cada aba de uma referência 3D, empilhado numa
    /// matriz só: é o que SOMA, MÉDIA, CONT.NÚM, MÁXIMO… precisam (o Excel
    /// só aceita 3D nessas contas).
    fn matriz_3d(&self, rect: &Rect, abas: Vec<String>) -> Computed {
        let mut linhas = Vec::new();
        for aba in abas {
            match self.matrix_of(&Rect { sheet: Some(aba), ..rect.clone() }) {
                Computed::Matrix(m) => linhas.extend(m.rows().iter().cloned()),
                Computed::Scalar(Value::Error(e)) => return Computed::Scalar(Value::Error(e)),
                outro => linhas.push(vec![outro.scalar()]),
            }
        }
        Computed::Matrix(Matrix::new(linhas))
    }

    /// Avaliação escalar: uma matriz que chegue aqui vira o seu primeiro valor.
    pub fn eval(&self, node: &Node) -> Value {
        // O intervalo vira a primeira célula sem montar a matriz inteira.
        if let Node::Range { r0, c0, sheet, .. } = node {
            if !sheet.as_deref().is_some_and(|s| s.contains(':')) {
                return self.ctx.get_value(*r0, *c0, sheet.as_deref());
            }
        }
        self.eval_array(node).scalar()
    }

    /// Pede um valor que responde depois. Devolve `#CALCULANDO!` enquanto a
    /// resposta não chega, e o valor de verdade nas avaliações seguintes — a
    /// planilha recalcula a célula sozinha quando a tarefa termina.
    ///
    /// A `task_key` precisa descrever a pergunta inteira (função e
    /// argumentos): duas células com a mesma pergunta dividem a mesma tarefa.
    pub fn async_value(&self, task_key: &str, start: AsyncTask) -> Computed {
        match self.here {
            Some(cell) => self.ctx.request_async(task_key, cell, start),
            None => Computed::Scalar(Value::Error(CellError::com_motivo(
                ErrorCode::Value,
                &crate::tr!("este valor só pode ser pedido de dentro de uma célula"),
            ))),
        }
    }

    /// Uma função criada por macro (`makeCustomFunction`): os argumentos são
    /// avaliados aqui — o intervalo de uma linha ou de uma coluna vira lista,
    /// o resto vira tabela — e a pergunta vai à interface com eles na chave
    /// (`macro:NOME` + NUL + os argumentos em JSON).
    fn chamar_externa(&self, nome: &str, args: &[Node]) -> Computed {
        let mut valores: Vec<String> = Vec::with_capacity(args.len());
        for arg in args {
            let Node::Range { r0, c0, r1, c1, sheet } = arg else {
                let v = self.value(arg);
                if let Value::Error(e) = v {
                    return Computed::Scalar(Value::Error(e));
                }
                valores.push(json_de_valor(&v));
                continue;
            };
            let linhas: Vec<Vec<String>> = (*r0..=*r1)
                .map(|r| (*c0..=*c1).map(|c| json_de_valor(&self.ctx.get_value(r, c, sheet.as_deref()))).collect())
                .collect();
            let lista = |itens: Vec<String>| format!("[{}]", itens.join(","));
            valores.push(if linhas.len() == 1 {
                lista(linhas.into_iter().next().unwrap_or_default())
            } else if linhas.iter().all(|l| l.len() == 1) {
                lista(linhas.into_iter().flatten().collect())
            } else {
                lista(linhas.into_iter().map(lista).collect())
            });
        }
        let chave = format!("macro:{nome}\u{0}[{}]", valores.join(","));
        self.async_value(&chave, Box::new(|| Computed::Scalar(Value::Empty)))
    }

    /// Avaliação crua, que pode devolver uma matriz para derramar.
    pub fn eval_array(&self, node: &Node) -> Computed {
        match node {
            Node::Num(n) => Computed::Scalar(Value::Number(*n)),
            Node::Str(s) => Computed::Scalar(Value::Text(s.clone())),
            Node::Bool(b) => Computed::Scalar(Value::Bool(*b)),
            // Código que o motor não conhece vira `#ERROR!`. O TypeScript
            // guardava o texto como veio, mas ele não tinha um conjunto
            // fechado de códigos — aqui tem, e um código inventado não
            // sobreviveria a ida e volta do arquivo de qualquer forma.
            Node::Error(code) => Computed::Scalar(Value::Error(CellError::new(
                ErrorCode::from_code(code).unwrap_or(ErrorCode::Error),
            ))),
            Node::Blank => Computed::Scalar(Value::Empty),
            Node::Ref { row, col, sheet } => match self.abas_3d(sheet.as_deref()) {
                Some(abas) => self.matriz_3d(&Rect { r0: *row, c0: *col, r1: *row, c1: *col, sheet: None }, abas),
                None => Computed::Scalar(self.ctx.get_value(*row, *col, sheet.as_deref())),
            },
            Node::Range { r0, c0, r1, c1, sheet } => {
                let rect = Rect { r0: *r0, c0: *c0, r1: *r1, c1: *c1, sheet: sheet.clone() };
                match self.abas_3d(sheet.as_deref()) {
                    Some(abas) => self.matriz_3d(&rect, abas),
                    None => self.matrix_of(&rect),
                }
            }
            Node::Name(name) => {
                let maiusculo = name.to_uppercase();
                if let Some(v) = self.env.get(&maiusculo) {
                    return v.valor(self).clone();
                }
                match self.resolver_nome(name) {
                    Some(rect) => self.matrix_of(&rect),
                    None => match self.ctx.resolve_name_formula(name) {
                        Some(no) => avaliar_nome_formula(self, name, &no),
                        None => Computed::Scalar(Value::Error(CellError::com_motivo(
                            ErrorCode::Name,
                            crate::trf!("\"{name}\" não existe"),
                        ))),
                    },
                }
            }
            Node::Array { rows } => Computed::Matrix(Matrix::new(
                rows.iter()
                    .map(|linha| linha.iter().map(|n| self.eval(n)).collect())
                    .collect(),
            )),
            Node::Unary { op, operand } => self.eval_unary(*op, operand),
            Node::Binary { op, left, right } => self.eval_binary(*op, left, right),
            Node::Call { name, args } => {
                // Sem copiar o nome a cada chamada (já vem em maiúsculas quase sempre) e sem consultar o
                // `env` vazio: as duas coisas pesavam no cálculo de milhões de fórmulas.
                let maiusculo = functions::maiusculas(name);
                if let Some(Computed::Lambda(l)) = (!self.env.is_empty()).then(|| self.env.get(maiusculo.as_ref())).flatten().map(|l| l.valor(self)) {
                    let l = Rc::clone(l);
                    let nos: Vec<ArgOrValue<'_>> = args.iter().map(ArgOrValue::Node).collect();
                    return self.invoke_lambda(&l, &nos);
                }
                match maiusculo.as_ref() {
                    "LET" | "DEIXAR" => match self.escopo_do_let(args) {
                        Ok((ev, conta)) => ev.eval_array(conta),
                        Err(e) => Computed::Scalar(Value::Error(e)),
                    },
                    "LAMBDA" => self.eval_lambda_def(args),
                    "APLICAR.LAMBDA" => match args.first().map(|n| self.eval_array(n)) {
                        Some(Computed::Lambda(l)) => {
                            let nos: Vec<ArgOrValue<'_>> = args[1..].iter().map(ArgOrValue::Node).collect();
                            self.invoke_lambda(&l, &nos)
                        }
                        _ => Computed::Scalar(Value::erro(ErrorCode::Value)),
                    },
                    "MAP" | "MAPEAR" => self.eval_map(args),
                    "REDUCE" | "REDUZIR" => self.eval_reduce(args),
                    "SUBTOTAL" if crate::funcoes::fn_subtotal::e_desloc(args) => crate::funcoes::fn_subtotal::desloc_por_item(args, self)
                        .unwrap_or_else(|| sem_zero_negativo(crate::funcoes::fn_subtotal::fn_subtotal(&self.resolver_referencias(args), self))),
                    _ => match functions::lookup(&maiusculo) {
                        Some(f) if functions::levanta_por_item(&maiusculo) => {
                            let args = self.resolver_referencias(args);
                            match self.levantar(f, &args) {
                                Some(c) => c,
                                None => sem_zero_negativo(f(&args, self)),
                            }
                        }
                        Some(f) => sem_zero_negativo(f(&self.resolver_referencias(args), self)),
                        None if self.ctx.funcao_externa(&maiusculo) => self.chamar_externa(&maiusculo, args),
                        // LAMBDA com nome (Gerenciador de Nomes), como no Excel: `IMPOSTO = LAMBDA(x; x*15%)` e
                        // `=IMPOSTO(A2)`. A recursão pelo nome fica no limite do `invoke_lambda`.
                        None => match self.ctx.resolve_name_formula(name).map(|no| avaliar_nome_formula(self, name, &no)) {
                            Some(Computed::Lambda(l)) => {
                                let nos: Vec<ArgOrValue<'_>> = args.iter().map(ArgOrValue::Node).collect();
                                self.invoke_lambda(&l, &nos)
                            }
                            _ => Computed::Scalar(Value::Error(CellError::com_motivo(
                                ErrorCode::Name,
                                crate::trf!("Função {name} não existe"),
                            ))),
                        },
                    },
                }
            }
        }
    }

    /// O avaliador com as variáveis do `LET` e a conta final dele.
    pub(crate) fn escopo_do_let<'n>(&self, args: &'n [Node]) -> Result<(Evaluator<'a>, &'n Node), CellError> {
        if args.len() < 3 || args.len() % 2 == 0 {
            return Err(CellError::com_motivo(
                ErrorCode::Value,
                &crate::tr!("LET exige número ímpar de argumentos (pelo menos 3)"),
            ));
        }
        let expr_idx = args.len() - 1;
        let mut cur_ev = self.filho(self.env.clone());
        for i in (0..expr_idx).step_by(2) {
            let var_name = match &args[i] {
                Node::Name(n) => n.clone(),
                Node::Str(s) => s.clone(),
                _ => {
                    return Err(CellError::com_motivo(
                        ErrorCode::Value,
                        &crate::tr!("Nome de variável inválido no LET"),
                    ))
                }
            };
            let val = cur_ev.avaliar_local(&args[i + 1]);
            cur_ev.env.insert(var_name.to_uppercase(), val);
        }
        Ok((cur_ev, &args[expr_idx]))
    }

    /// O que um nome local recebe deste nó: a faixa, se o [`crate::funcoes::fn_helpers::node_rect`] acha uma, senão o
    /// valor. `SE` e `LET` entram aqui para o teste e as variáveis deles não serem calculados duas vezes.
    fn avaliar_local(&self, node: &Node) -> Rc<Local> {
        use crate::funcoes::{fn_helpers::{has, node_rect}, fn_lookup};
        match node {
            // `Jan:Dez!B5` são várias áreas: só o valor.
            Node::Ref { sheet: Some(s), .. } | Node::Range { sheet: Some(s), .. } if s.contains(':') => {}
            Node::Name(nome) => {
                if let Some(l) = self.env.get(&nome.to_uppercase()) { return Rc::clone(l); }
                if let Some(faixa) = self.resolver_nome(nome) { return Rc::new(faixa.into()); }
                if let Some(l) = self.ctx.resolve_name_formula(nome).and_then(|no| no_nome_aberto(self, |ev| ev.avaliar_local(&no))) {
                    return l;
                }
            }
            Node::Call { name, args } if !self.env.contains_key(functions::maiusculas(name).as_ref()) => {
                match functions::maiusculas(functions::canonical(name).unwrap_or(name)).as_ref() {
                    "IF" if (2..=3).contains(&args.len()) => {
                        let teste = self.eval_array(&args[0]);
                        let ramo = match &teste {
                            Computed::Scalar(v) => to_boolean(v).ok().map(|sim| if sim { 1 } else { 2 }).filter(|i| has(args, *i)),
                            _ => None,
                        };
                        return match ramo {
                            Some(i) => self.avaliar_local(&args[i]),
                            None => Rc::new(fn_lookup::se_pelo_teste(teste, args, self).into()),
                        };
                    }
                    "LET" => if let Ok((ev, conta)) = self.escopo_do_let(args) { return ev.avaliar_local(conta) },
                    _ => {}
                }
                if let Some(faixa) = node_rect(node, self) { return Rc::new(faixa.into()); }
            }
            _ => if let Some(faixa) = node_rect(node, self) { return Rc::new(faixa.into()) },
        }
        Rc::new(sem_zero_negativo(self.eval_array(node)).into())
    }

    fn eval_lambda_def(&self, args: &[Node]) -> Computed {
        if args.is_empty() {
            return Computed::Scalar(Value::Error(CellError::com_motivo(
                ErrorCode::Value,
                &crate::tr!("LAMBDA exige pelo menos o corpo da função"),
            )));
        }
        let body_idx = args.len() - 1;
        let mut params = Vec::with_capacity(body_idx);
        for arg in &args[..body_idx] {
            let name = match arg {
                Node::Name(n) => n.clone(),
                Node::Str(s) => s.clone(),
                _ => {
                    return Computed::Scalar(Value::Error(CellError::com_motivo(
                        ErrorCode::Value,
                        &crate::tr!("Nome de parâmetro inválido na LAMBDA"),
                    )))
                }
            };
            params.push(name.to_uppercase());
        }
        let lambda = Lambda {
            params,
            body: args[body_idx].clone(),
            closure: self.env.clone(),
        };
        Computed::Lambda(Rc::new(lambda))
    }

    fn eval_map(&self, args: &[Node]) -> Computed {
        if args.len() != 2 {
            return Computed::Scalar(Value::Error(CellError::com_motivo(
                ErrorCode::Value,
                "MAP exige 2 argumentos: intervalo e lambda",
            )));
        }
        let arr = self.eval_array(&args[0]);
        let lambda_comp = self.eval_array(&args[1]);
        let lambda = match lambda_comp {
            Computed::Lambda(l) => l,
            _ => {
                return Computed::Scalar(Value::Error(CellError::com_motivo(
                    ErrorCode::Value,
                    &crate::tr!("O segundo argumento de MAP deve ser uma LAMBDA"),
                )))
            }
        };

        match arr {
            Computed::Scalar(v) => {
                self.invoke_lambda(&lambda, &[ArgOrValue::Value(Computed::Scalar(v))])
            }
            Computed::Matrix(m) => {
                let h = m.height();
                let w = m.width();
                let mut rows = Vec::with_capacity(h);
                for r in 0..h {
                    let mut line = Vec::with_capacity(w);
                    for c in 0..w {
                        let elem = m.at(r, c).clone();
                        let res = self.invoke_lambda(&lambda, &[ArgOrValue::Value(Computed::Scalar(elem))]);
                        line.push(res.scalar());
                    }
                    rows.push(line);
                }
                Computed::Matrix(crate::celulas::values::Matrix::new(rows))
            }
            Computed::Lambda(_) => Computed::Scalar(Value::erro(ErrorCode::Value)),
        }
    }

    fn eval_reduce(&self, args: &[Node]) -> Computed {
        if args.len() != 3 {
            return Computed::Scalar(Value::Error(CellError::com_motivo(
                ErrorCode::Value,
                "REDUCE exige 3 argumentos: valor inicial, intervalo e lambda",
            )));
        }
        let mut acc = self.eval_array(&args[0]);
        let arr = self.eval_array(&args[1]);
        let lambda_comp = self.eval_array(&args[2]);
        let lambda = match lambda_comp {
            Computed::Lambda(l) => l,
            _ => {
                return Computed::Scalar(Value::Error(CellError::com_motivo(
                    ErrorCode::Value,
                    &crate::tr!("O terceiro argumento de REDUCE deve ser uma LAMBDA"),
                )))
            }
        };

        let items: Vec<Value> = match arr {
            Computed::Scalar(v) => vec![v],
            Computed::Matrix(m) => m.values().cloned().collect(),
            Computed::Lambda(_) => return Computed::Scalar(Value::erro(ErrorCode::Value)),
        };

        for item in items {
            let res = self.invoke_lambda(
                &lambda,
                &[
                    ArgOrValue::Value(acc),
                    ArgOrValue::Value(Computed::Scalar(item)),
                ],
            );
            acc = res;
        }

        acc
    }




    /// Troca os argumentos que são `DESLOC`/`INDIRETO`/`AJUSTARINTERVALO`
    /// pela referência que eles devolvem: assim `SOMA(DESLOC(A1;0;0;9))`
    /// soma o intervalo e `LIN(INDIRETO("B7"))` vê a referência, como no
    /// Excel. Sem nenhum deles, nada é copiado.
    pub fn resolver_referencias<'n>(&self, args: &'n [Node]) -> std::borrow::Cow<'n, [Node]> {
        use crate::funcoes::fn_referencia::{devolve_referencia, referencia};
        let e_ref = |a: &Node| matches!(a, Node::Call { name, .. } if devolve_referencia(name));
        if !args.iter().any(e_ref) {
            return std::borrow::Cow::Borrowed(args);
        }
        std::borrow::Cow::Owned(
            args.iter()
                .map(|a| match a {
                    Node::Call { name, args: dentro } if devolve_referencia(name) => referencia(name, dentro, self)
                        .unwrap_or_else(|e| Node::Error(e.code.as_str().to_string())),
                    outro => outro.clone(),
                })
                .collect(),
        )
    }

    /// A função de argumentos escalares com um intervalo ou matriz no argumento: uma chamada por item, como
    /// o Excel 365 (`=NÚM.CARACT(B1:B3)` derrama três números). O item de um intervalo vai como referência à
    /// própria célula (a função vê a célula vazia como vazia); o de uma matriz calculada, como valor. Tamanhos
    /// diferentes: o de 1 se repete, o que falta dá `#N/D`. `None` quando nenhum argumento é matriz.
    fn levantar(&self, f: crate::funcoes::fn_helpers::FnImpl, args: &[Node]) -> Option<Computed> {
        enum Fonte { Fixo, Faixa(Rect), Matriz(Matrix) }
        let matriz_ou_fixo = |a: &Node| match self.eval_array(a) {
            Computed::Matrix(m) if m.size() > 1 => Fonte::Matriz(m),
            _ => Fonte::Fixo,
        };
        let fontes: Vec<Fonte> = args.iter().map(|a| match a {
            Node::Range { r0, c0, r1, c1, sheet } if (r1 > r0 || c1 > c0) && !sheet.as_deref().is_some_and(|s| s.contains(':')) =>
                Fonte::Faixa(self.cortar_na_area_usada(&Rect { r0: *r0, c0: *c0, r1: *r1, c1: *c1, sheet: sheet.clone() })),
            Node::Name(_) | Node::Array { .. } => matriz_ou_fixo(a),
            Node::Call { .. } | Node::Binary { .. } | Node::Unary { .. } if crate::planilha::sheet_spill::maybe_matrix(a) => matriz_ou_fixo(a),
            _ => Fonte::Fixo,
        }).collect();
        let forma = |f: &Fonte| match f {
            Fonte::Fixo => (1, 1),
            Fonte::Faixa(r) => ((r.r1 - r.r0 + 1) as usize, (r.c1 - r.c0 + 1) as usize),
            Fonte::Matriz(m) => (m.height(), m.width()),
        };
        if fontes.iter().all(|f| matches!(f, Fonte::Fixo)) {
            return None;
        }
        let (altura, largura) = fontes.iter().map(forma).fold((1, 1), |(a, l), (h, w)| (a.max(h), l.max(w)));
        if (altura * largura) as u64 > MATRIX_LIMIT {
            return Some(Computed::Scalar(Value::erro(ErrorCode::Num)));
        }
        let item = |n: usize, i: usize| if n == 1 { Some(0) } else { (i < n).then_some(i) };
        let no_do_valor = |v: &Value| match v {
            Value::Number(n) => Node::Num(*n),
            Value::Text(t) => Node::Str(t.clone()),
            Value::Bool(b) => Node::Bool(*b),
            Value::Error(e) => Node::Error(e.code.as_str().to_string()),
            _ => Node::Blank,
        };
        let mut linhas = Vec::with_capacity(altura);
        let mut nos: Vec<Node> = Vec::with_capacity(args.len());
        for r in 0..altura {
            let mut linha = Vec::with_capacity(largura);
            for c in 0..largura {
                nos.clear();
                let mut fora = false;
                for (a, fonte) in args.iter().zip(&fontes) {
                    let (h, w) = forma(fonte);
                    let pos = item(h, r).zip(item(w, c));
                    nos.push(match (fonte, pos) {
                        (Fonte::Fixo, _) => a.clone(),
                        (Fonte::Faixa(f), Some((i, j))) => Node::Ref { row: f.r0 + i as u32, col: f.c0 + j as u32, sheet: f.sheet.clone() },
                        (Fonte::Matriz(m), Some((i, j))) => no_do_valor(m.at(i, j)),
                        (_, None) => { fora = true; Node::Blank }
                    });
                }
                linha.push(if fora { Value::erro(ErrorCode::Na) } else { sem_zero_negativo(f(&nos, self)).scalar() });
            }
            linhas.push(linha);
        }
        Some(Computed::Matrix(Matrix::new(linhas)))
    }

    /// A faixa acima do [`MATRIX_LIMIT`] (`A:A`, 100 milhões de linhas) para na última linha com conteúdo:
    /// depois dela tudo é vazio. Diferente do Excel, que traz as 1.048.576 linhas (as vazias no fim também).
    /// Faixa normal não muda; a de fato preenchida acima do teto continua grande.
    ///
    /// O corte é a última linha com conteúdo **nas colunas lidas** (as gravadas e as derramadas por outras
    /// fórmulas), o maior entre todas as faixas grandes da fórmula, mesmo de abas diferentes: assim
    /// `FILTRO(A:A;Plan2!A:A>0)` e `(A:A=0)*LIN(A:A)` têm o mesmo tamanho. A área derramada da própria
    /// fórmula não conta, nem o resto da aba: senão `=CLASSIFICAR(A:A)` em C50001 se lia a si mesma e
    /// crescia a cada recálculo. A célula da própria fórmula conta só se estiver nas colunas lidas (e aí
    /// é circular, como no Excel).
    pub(crate) fn cortar_na_area_usada(&self, rect: &Rect) -> Rect {
        let grande = |r: &Rect| u64::from(r.r1 - r.r0 + 1) * u64::from(r.c1 - r.c0 + 1) > MATRIX_LIMIT;
        if !grande(rect) {
            return rect.clone();
        }
        let ultima = |r: &Rect| self.ctx.ultima_linha_das_colunas(r.sheet.as_deref(), r.c0, r.c1, self.here.filter(|_| self.propria));
        let Some(u) = ultima(rect) else { return rect.clone() };
        // shortcut: só as faixas escritas na fórmula e os nomes entram no corte comum; a que nasce de
        // INDIRETO/DESLOC leva o corte das próprias colunas (tamanho pode não bater com as outras);
        // incluir as faixas calculadas no corte comum se alguém combinar INDIRETO("A:A") com outra coluna inteira.
        let da_formula = *self.corte.get_or_init(|| {
            let mut maior = None;
            self.raiz?.walk(&mut |n| {
                let r = match n {
                    Node::Range { r0, c0, r1, c1, sheet } if !sheet.as_deref().is_some_and(|s| s.contains(':')) =>
                        Rect { r0: *r0, c0: *c0, r1: *r1, c1: *c1, sheet: sheet.clone() },
                    Node::Name(nome) => match self.resolver_nome(nome) { Some(r) => r, None => return },
                    _ => return,
                };
                if grande(&r) {
                    maior = maior.max(ultima(&r));
                }
            });
            maior
        });
        Rect { r1: rect.r1.min(u.max(da_formula.unwrap_or(0)).max(rect.r0)), ..rect.clone() }
    }

    /// Um intervalo vira matriz — é isso que faz `B2:B9>10` produzir uma
    /// coluna de verdadeiro/falso, como no Excel. Intervalo acima do
    /// [`MATRIX_LIMIT`] dá `#NÚM!`: nunca um valor errado calado.
    pub fn matrix_of(&self, rect: &Rect) -> Computed {
        let rect = &self.cortar_na_area_usada(rect);
        let altura = (rect.r1 - rect.r0 + 1) as u64;
        let largura = (rect.c1 - rect.c0 + 1) as u64;
        if altura == 1 && largura == 1 {
            return Computed::Scalar(self.ctx.get_value(rect.r0, rect.c0, rect.sheet.as_deref()));
        }
        if altura * largura > MATRIX_LIMIT {
            return Computed::Scalar(Value::Error(CellError::com_motivo(
                ErrorCode::Num,
                crate::trf!("o intervalo tem {} células; uma conta de matriz aceita até {MATRIX_LIMIT}",
                    altura * largura),
            )));
        }
        // Depois da última linha usada tudo é vazio: não precisa ler (`A:A`).
        let ultima = self.ctx.ultima_linha_usada(rect.sheet.as_deref()).unwrap_or(rect.r1);
        // A faixa lida (guardada, dividida entre as threads) poupa a pergunta
        // célula por célula: `SOMARPRODUTO((C:C="Sul")*…)` lê 1 milhão.
        let faixa = self.ctx.faixa_lida(rect);
        let mut rows = Vec::with_capacity(altura as usize);
        for r in rect.r0..=rect.r1 {
            if r > ultima {
                rows.push(vec![Value::Empty; largura as usize]);
                continue;
            }
            let linha = match &faixa {
                Some(f) => (rect.c0..=rect.c1).map(|c| f.valor(r, c).clone()).collect(),
                None => (rect.c0..=rect.c1).map(|c| self.ctx.get_value(r, c, rect.sheet.as_deref())).collect(),
            };
            rows.push(linha);
        }
        Computed::Matrix(Matrix::new(rows))
    }

    fn eval_unary(&self, op: UnaryOp, operand: &Node) -> Computed {
        let valor = self.eval_array(operand);
        let aplicar = |v: &Value| apply_unary(op, v);
        match valor {
            Computed::Matrix(m) => Computed::Matrix(Matrix::new(
                m.rows()
                    .iter()
                    .map(|linha| linha.iter().map(&aplicar).collect())
                    .collect(),
            )),
            outro => Computed::Scalar(aplicar(&outro.scalar())),
        }
    }

    /// A cadeia `((a+b)+c)+…` desce pela esquerda num laço, na mesma ordem: com uma
    /// chamada por termo, `=1+1+…` de milhares de termos estourava a pilha (#123).
    fn eval_binary(&self, op: BinaryOp, left: &Node, right: &Node) -> Computed {
        let mut direitas = vec![(op, right)];
        let mut ponta = left;
        while let Node::Binary { op, left, right } = ponta {
            direitas.push((*op, right));
            ponta = left;
        }
        let mut a = self.eval_array(ponta);
        for (op, right) in direitas.into_iter().rev() {
            let b = self.eval_array(right);
            // Com matriz de um lado (ou dos dois), a conta é feita item a item.
            a = if a.is_matrix() || b.is_matrix() {
                broadcast_all(&[a, b], |vs| apply_binary(op, &vs[0], &vs[1]))
            } else {
                Computed::Scalar(apply_binary(op, &a.scalar(), &b.scalar()))
            };
        }
        a
    }

    // ---- o que as funções usam para ler os seus argumentos ----

    /// Valor escalar de um argumento.
    pub fn value(&self, node: &Node) -> Value {
        self.eval(node)
    }

    /// Número escalar de um argumento, propagando erro.
    pub fn number(&self, node: &Node) -> Result<f64, CellError> {
        to_number(&self.eval(node))
    }

    pub fn boolean(&self, node: &Node) -> Result<bool, CellError> {
        to_boolean(&self.eval(node))
    }

    pub fn text(&self, node: &Node) -> Result<String, CellError> {
        match self.eval(node) {
            Value::Error(e) => Err(e),
            v => Ok(crate::celulas::values::to_text_formula(&v)),
        }
    }

    /// Retângulo de um argumento que precisa ser intervalo (ou a própria
    /// célula).
    pub fn rect(&self, node: &Node) -> Result<Rect, CellError> {
        match node {
            Node::Range { r0, c0, r1, c1, sheet } => Ok(Rect {
                r0: *r0,
                c0: *c0,
                r1: *r1,
                c1: *c1,
                sheet: sheet.clone(),
            }),
            Node::Ref { row, col, sheet } => Ok(Rect {
                r0: *row,
                c0: *col,
                r1: *row,
                c1: *col,
                sheet: sheet.clone(),
            }),
            Node::Name(name) if self.env.contains_key(&name.to_uppercase()) => self.env[&name.to_uppercase()].faixa.clone()
                .ok_or_else(|| CellError::com_motivo(ErrorCode::Value, crate::tr!("Esperava um intervalo"))),
            Node::Name(name) => self.resolver_nome(name).ok_or_else(|| {
                CellError::com_motivo(ErrorCode::Name, crate::trf!("\"{name}\" não existe"))
            }),
            _ => Err(CellError::com_motivo(ErrorCode::Value, crate::tr!("Esperava um intervalo"))),
        }
    }

    /// Argumento como matriz, seja ele um intervalo, uma expressão de matriz
    /// (`B2:B9>10`) ou um valor solto — que vira uma matriz 1×1.
    pub fn matrix_arg(&self, node: &Node) -> Result<Matrix, CellError> {
        match self.eval_array(node) {
            Computed::Matrix(m) => Ok(m),
            Computed::Scalar(Value::Error(e)) => Err(e),
            outro => Ok(Matrix::new(vec![vec![outro.scalar()]])),
        }
    }

    /// Célula de um retângulo, respeitando a aba de origem dele.
    pub fn cell(&self, rect: &Rect, row: u32, col: u32) -> Value {
        self.ctx.get_value(row, col, rect.sheet.as_deref())
    }

    /// Percorre os valores de um argumento: intervalos e matrizes são
    /// expandidos, qualquer outra coisa entra como um valor único.
    ///
    /// O segundo parâmetro do `visit` diz se o valor veio de uma **coleção** —
    /// quem coleta números usa isso para ignorar texto e lógicos lá dentro,
    /// como o Excel faz. É o que faz `MAIOR(SE(...))` ignorar os `FALSO`.
    pub fn for_each_value(
        &self,
        node: &Node,
        visit: &mut dyn FnMut(&Value, bool),
    ) -> Option<CellError> {
        let rect = match node {
            // Referência a uma célula conta como intervalo (Excel: SOMA(A1;B1) ignora texto e lógico em B1).
            // A 3D (`Jan:Mar!B5`) segue pelo valor: lá a aba que falta vira erro.
            Node::Ref { sheet: Some(s), .. } if s.contains(':') => None,
            Node::Ref { row, col, sheet } => Some(Rect { r0: *row, c0: *col, r1: *row, c1: *col, sheet: sheet.clone() }),
            Node::Range { r0, c0, r1, c1, sheet } => Some(Rect {
                r0: *r0,
                c0: *c0,
                r1: *r1,
                c1: *c1,
                sheet: sheet.clone(),
            }),
            // Variável de LET/LAMBDA não é intervalo nomeado: vai pelo valor.
            Node::Name(name) if self.env.contains_key(&name.to_uppercase()) => None,
            Node::Name(name) => match self.resolver_nome(name) {
                Some(r) => Some(r),
                None => {
                    return Some(CellError::com_motivo(
                        ErrorCode::Name,
                        crate::trf!("\"{name}\" não existe"),
                    ))
                }
            },
            _ => None,
        };

        if let Some(rect) = rect {
            // 3D: o mesmo retângulo em cada aba, uma depois da outra.
            let rects: Vec<Rect> = match self.abas_3d(rect.sheet.as_deref()) {
                Some(abas) => abas.into_iter().map(|a| Rect { sheet: Some(a), ..rect.clone() }).collect(),
                None => vec![rect],
            };
            let mut erro: Option<CellError> = None;
            for rect in &rects {
                self.ctx.for_each_in_range(rect, &mut |v, _r, _c| {
                    if erro.is_some() {
                        return;
                    }
                    if let Value::Error(e) = v {
                        erro = Some(e.clone());
                    }
                    visit(v, true);
                });
            }
            return erro;
        }

        match self.eval_array(node) {
            Computed::Scalar(Value::Error(e)) => Some(e),
            Computed::Matrix(m) => {
                for v in m.values() {
                    if v.is_empty() {
                        continue;
                    }
                    if let Value::Error(e) = v {
                        return Some(e.clone());
                    }
                    visit(v, true);
                }
                None
            }
            outro => {
                visit(&outro.scalar(), false);
                None
            }
        }
    }

    /// Igual ao [`Evaluator::for_each_value`], mas só com os números.
    ///
    /// Dentro de intervalo ou matriz, texto e lógico **não contam** — fora
    /// dela, contam. É a regra do Excel: `SOMA(A1:A9)` ignora o texto que
    /// estiver no meio, mas `SOMA("2")` vale 2.
    pub fn for_each_number(
        &self,
        node: &Node,
        visit: &mut dyn FnMut(f64),
    ) -> Option<CellError> {
        self.for_each_value(node, &mut |v, de_colecao| match v {
            Value::Number(n) => visit(*n),
            _ if de_colecao => {}
            Value::Bool(b) => visit(if *b { 1.0 } else { 0.0 }),
            Value::Text(_) => {
                if let Ok(n) = to_number(v) {
                    visit(n);
                }
            }
            _ => {}
        })
    }
}

/// Um argumento de função da planilha: ainda como árvore, ou já avaliado.
pub enum ArgOrValue<'n> {
    Node(&'n Node),
    Value(Computed),
}

/// Combina vários resultados item a item, repetindo os escalares.
///
/// É o que faz `SE(A1:A9>10; B1:B9; 0)` andar linha a linha, e o que uma
/// coluna contra uma linha usa para se expandir nas duas direções.
/// O valor como o `JSON.stringify` do JavaScript o escreveria (vazio e erro
/// viram `null`, número não finito também). Só para a chave da função de
/// macro — o `sheet-core` não depende de biblioteca de JSON.
fn json_de_valor(v: &Value) -> String {
    match v {
        Value::Number(n) if n.is_finite() => crate::celulas::number::to_js_string(*n),
        Value::Bool(b) => b.to_string(),
        Value::Text(t) => {
            let mut s = String::with_capacity(t.len() + 2);
            s.push('"');
            for c in t.chars() {
                match c {
                    '"' => s.push_str("\\\""),
                    '\\' => s.push_str("\\\\"),
                    '\n' => s.push_str("\\n"),
                    '\r' => s.push_str("\\r"),
                    '\t' => s.push_str("\\t"),
                    c if (c as u32) < 0x20 => s.push_str(&format!("\\u{:04x}", c as u32)),
                    c => s.push(c),
                }
            }
            s.push('"');
            s
        }
        _ => "null".to_string(),
    }
}

pub fn broadcast_all(fontes: &[Computed], f: impl Fn(&[Value]) -> Value) -> Computed {
    let mut altura = 1usize;
    let mut largura = 1usize;
    for fonte in fontes {
        let (h, w) = fonte.shape();
        altura = altura.max(h);
        largura = largura.max(w);
    }
    if altura == 1 && largura == 1 {
        let vs: Vec<Value> = fontes.iter().map(|s| s.clone().scalar()).collect();
        return Computed::Scalar(f(&vs));
    }
    let mut rows = Vec::with_capacity(altura);
    let mut vs: Vec<Value> = Vec::with_capacity(fontes.len());
    for r in 0..altura {
        let mut linha = Vec::with_capacity(largura);
        for c in 0..largura {
            vs.clear();
            vs.extend(fontes.iter().map(|s| s.pick(r, c)));
            linha.push(f(&vs));
        }
        rows.push(linha);
    }
    Computed::Matrix(Matrix::new(rows))
}

/// Um operador binário aplicado a dois valores escalares.
/// `-x`, `+x` e `x%` sobre um valor só (o item de uma matriz, ou o escalar).
pub fn apply_unary(op: UnaryOp, v: &Value) -> Value {
    if let Value::Error(e) = v {
        return Value::Error(e.clone());
    }
    match to_number(v) {
        Err(e) => Value::Error(e),
        Ok(n) => Value::Number(match op {
            UnaryOp::Neg => -n,
            UnaryOp::Percent => n / 100.0,
            UnaryOp::Plus => n,
        }),
    }
}

pub fn apply_binary(op: BinaryOp, a: &Value, b: &Value) -> Value {
    if let Value::Error(e) = a {
        return Value::Error(e.clone());
    }
    if let Value::Error(e) = b {
        return Value::Error(e.clone());
    }

    if op == BinaryOp::Concat {
        return Value::Text(format!("{}{}", crate::celulas::values::to_text_formula(a), crate::celulas::values::to_text_formula(b)));
    }

    if matches!(
        op,
        BinaryOp::Eq | BinaryOp::Ne | BinaryOp::Lt | BinaryOp::Le | BinaryOp::Gt | BinaryOp::Ge
    ) {
        let ordem = match compare(a, b) {
            Ok(o) => o,
            Err(e) => return Value::Error(e),
        };
        let resposta = match op {
            BinaryOp::Eq => ordem.is_eq(),
            BinaryOp::Ne => !ordem.is_eq(),
            BinaryOp::Lt => ordem.is_lt(),
            BinaryOp::Le => ordem.is_le(),
            BinaryOp::Gt => ordem.is_gt(),
            _ => ordem.is_ge(),
        };
        return Value::Bool(resposta);
    }

    let x = match to_number(a) {
        Ok(n) => n,
        Err(e) => return Value::Error(e),
    };
    let y = match to_number(b) {
        Ok(n) => n,
        Err(e) => return Value::Error(e),
    };
    match op {
        BinaryOp::Add => Value::Number(x + y),
        BinaryOp::Sub => Value::Number(x - y),
        BinaryOp::Mul => Value::Number(x * y),
        BinaryOp::Div => {
            if y == 0.0 {
                Value::Error(CellError::new(ErrorCode::Div0))
            } else {
                Value::Number(x / y)
            }
        }
        BinaryOp::Pow => {
            let r = x.powf(y);
            if r.is_finite() {
                Value::Number(r)
            } else {
                Value::Error(CellError::new(ErrorCode::Num))
            }
        }
        _ => unreachable!("os outros operadores já foram tratados acima"),
    }
}

#[cfg(test)]
pub(crate) mod planilha_de_mentira {
    use super::*;
    use std::collections::HashMap as Mapa;

    /// Uma planilha de brinquedo para os testes: células soltas num mapa e
    /// intervalos nomeados. É a menor coisa que satisfaz o [`EvalContext`].
    #[derive(Default)]
    pub struct Fake {
        pub celulas: Mapa<(u32, u32), Value>,
        pub nomes: Mapa<String, Rect>,
    }

    impl Fake {
        pub fn com(celulas: &[(&str, Value)]) -> Fake {
            let mut f = Fake::default();
            for (ref_, v) in celulas {
                let (r, c) = crate::celulas::refs::parse_cell_ref(ref_).expect("referência do teste");
                f.celulas.insert((r, c), v.clone());
            }
            f
        }
    }

    impl EvalContext for Fake {
        fn get_value(&self, row: u32, col: u32, _sheet: Option<&str>) -> Value {
            self.celulas.get(&(row, col)).cloned().unwrap_or(Value::Empty)
        }

        fn for_each_in_range(&self, rect: &Rect, visit: &mut dyn FnMut(&Value, u32, u32)) {
            // Em ordem de leitura, para o teste ser previsível — e só o que
            // existe, como a planilha de verdade faz.
            let mut chaves: Vec<&(u32, u32)> = self
                .celulas
                .keys()
                .filter(|(r, c)| rect.contains(*r, *c))
                .collect();
            chaves.sort();
            for (r, c) in chaves {
                visit(&self.celulas[&(*r, *c)], *r, *c);
            }
        }

        fn range_size(&self, rect: &Rect) -> u64 {
            rect.area()
        }

        fn resolve_name(&self, name: &str) -> Option<Rect> {
            self.nomes.get(&name.to_uppercase()).cloned()
        }
    }
}

#[cfg(test)]
mod testes;

