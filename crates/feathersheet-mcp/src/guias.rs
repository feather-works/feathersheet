//! Os **prompts** do MCP: receitas que o cliente oferece para montar uma planilha inteira (relatório, controle
//! financeiro, cadastro com formulário, painel). Só valem quando o pedido é montar uma delas; no uso normal (ler,
//! mexer numa célula, perguntar) a IA vai direto às ferramentas. Como os guias do FeatherCAD (`guias.rs` de lá).

use serde_json::{json, Value};

/// (nome, título, descrição, texto).
const GUIAS: &[(&str, &str, &str, &str)] = &[
    ("planilha_relatorio", "Relatório a partir de dados",
     "Use SÓ quando o pedido for montar um relatório (resumo por categoria, período, total) a partir de uma base. Para uma pergunta pontual sobre os dados, ignore e use sheet_consulta.",
     RELATORIO),
    ("planilha_financeiro", "Controle financeiro",
     "Use SÓ quando o pedido for montar um controle de receitas e despesas (lançamentos, categorias, saldo, resumo do mês).",
     FINANCEIRO),
    ("planilha_cadastro", "Cadastro com formulário e macro",
     "Use SÓ quando o pedido for um cadastro (clientes, produtos, pedidos) com formulário de entrada e botão.",
     CADASTRO),
    ("planilha_painel", "Painel com gráfico",
     "Use SÓ quando o pedido for um painel (indicadores, gráficos, dinâmica) sobre dados que já estão na pasta.",
     PAINEL),
];

/// A lista de prompts (`prompts/list`).
pub fn listar() -> Value {
    Value::Array(GUIAS.iter().map(|(nome, titulo, descricao, _)| json!({
        "name": nome, "title": titulo, "description": descricao, "arguments": [],
    })).collect())
}

/// O conteúdo de um prompt (`prompts/get`).
pub fn obter(nome: &str) -> Option<Value> {
    let (_, titulo, _, texto) = GUIAS.iter().find(|g| g.0 == nome)?;
    Some(json!({ "description": titulo, "messages": [{ "role": "user", "content": { "type": "text", "text": format!("{texto}{COMUM}") } }] }))
}

const COMUM: &str = "\
REGRAS DE SEMPRE: comece por sheet_resumo; nunca leia a planilha inteira (sheet_amostra, sheet_estatistica, sheet_consulta); \
fórmulas em pt-BR com ; e vírgula decimal; coluna com a mesma fórmula = sheet_escrever com intervalo + formula; \
confira com sheet_ler modo \"ambos\" e, ao vivo, com sheet_ver. Cada chamada é um Ctrl+Z: diga ao usuário o que fez.";

const RELATORIO: &str = "\
GUIA: RELATÓRIO A PARTIR DE DADOS.

1. ENTENDA A BASE. sheet_resumo (abas, tamanho) e sheet_estrutura/sheet_amostra da aba de dados; sheet_estatistica nas colunas de \
valor e de data. Pergunte ao usuário o recorte (por categoria? por mês? que total?) se não estiver claro.
2. BASE COMO TABELA. sheet_tabela criar na área dos dados: o relatório cita Tabela[Coluna] e cresce com a base.
3. RESUMO. Numa aba nova (sheet_aba criar \"Relatório\"): a lista de categorias com =ÚNICO(Tabela[Categoria]) e o total com \
=SOMASES(Tabela[Valor];Tabela[Categoria];A2#) — ou uma dinâmica (sheet_dinamica) quando forem duas dimensões.
4. FORMATO. Cabeçalho em negrito, moeda/porcentagem (sheet_formatar), totais com borda em cima.
5. CONFIRA. O total do relatório bate com =SOMA(Tabela[Valor]) da base? Mostre ao usuário os dois números.
6. ENTREGA. Ao vivo, sheet_ver da aba Relatório; no arquivo, sheet_salvar. Se pedirem PDF: sheet_impressao (títulos que repetem).

";

const FINANCEIRO: &str = "\
GUIA: CONTROLE FINANCEIRO.

1. ABAS. \"Lançamentos\" (Data, Descrição, Categoria, Tipo, Valor), \"Categorias\" (lista) e \"Resumo\".
2. LANÇAMENTOS COMO TABELA (sheet_tabela criar), Data em formato de data e Valor em moeda (sheet_formatar).
3. VALIDAÇÃO (sheet_validacao): Categoria em lista ligada a =Categorias!A2:A30, Tipo em lista \"Receita;Despesa\", \
Valor decimal maior que 0. Assim a entrada fica limpa.
4. RESUMO DO MÊS. Mês escolhido numa célula (B1, =HOJE() como padrão); receitas \
=SOMASES(Lançamentos[Valor];Lançamentos[Tipo];\"Receita\";Lançamentos[Data];\">=\"&DATA(ANO(B1);MÊS(B1);1);Lançamentos[Data];\"<=\"&FIMMÊS(B1;0)), \
despesas igual com \"Despesa\", saldo = receitas − despesas; por categoria com ÚNICO + SOMASES.
5. ALERTA. sheet_condicional no saldo (vermelho se negativo).
6. CONFIRA com dois ou três lançamentos de exemplo (pergunte antes de deixá-los) e apague se o usuário não quiser.

";

const CADASTRO: &str = "\
GUIA: CADASTRO COM FORMULÁRIO E MACRO.

1. BASE. Aba \"Cadastro\" com os campos no cabeçalho e sheet_tabela criar (a tabela recebe as linhas novas).
2. REGRAS. sheet_validacao: e-mail como Texto e-mail, CPF/código como Personalizado (=CONT.SE(A:A;A2)=1 não deixa repetir), \
datas como Data, listas para campos fechados.
3. FORMULÁRIO. sheet_formulario criar com um campo por coluna (rótulos iguais aos cabeçalhos).
4. MACRO. sheet_macro com o código que lê os campos e acrescenta a linha na tabela; teste com um registro de exemplo e desfaça.
5. BOTÃO. sheet_botao ligado à macro, perto do topo da aba.
6. AVISE o usuário que macros pedem \"Ativar macros\" ao abrir o arquivo.

";

const PAINEL: &str = "\
GUIA: PAINEL COM GRÁFICO.

1. INDICADORES. Pergunte quais 3 a 5 números importam (total, média, variação do mês, maior categoria). Calcule em células \
de uma aba \"Painel\" com fórmulas sobre a tabela de dados (nunca copie valores).
2. GRÁFICOS. sheet_grafico: linha para evolução no tempo, colunas para comparar categorias, pizza só com até 5 fatias. \
A origem é um resumo pequeno (ÚNICO + SOMASES ou sheet_dinamica), não a base inteira.
3. ARRUMAÇÃO. Indicadores grandes no topo, gráficos lado a lado abaixo; ao vivo confira o leiaute com sheet_ver.
4. ATUALIZAÇÃO. Tudo por fórmula: dados novos na tabela atualizam o painel sozinhos. Diga isso ao usuário.

";

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn guias_listam_abrem_e_so_citam_ferramentas_que_existem() {
        let lista = listar();
        assert_eq!(lista.as_array().map(Vec::len), Some(GUIAS.len()));
        let ferramentas: Vec<String> = crate::esquemas::todas().iter()
            .filter_map(|f| f["name"].as_str().map(str::to_owned)).collect();
        for (nome, ..) in GUIAS {
            let g = obter(nome).unwrap();
            let texto = g["messages"][0]["content"]["text"].as_str().unwrap();
            for palavra in texto.split(|c: char| !(c.is_alphanumeric() || c == '_')).filter(|p| p.starts_with("sheet_")) {
                assert!(ferramentas.iter().any(|f| f == palavra), "{nome} cita {palavra}, que não existe");
            }
        }
        assert!(obter("nenhum").is_none());
    }
}
