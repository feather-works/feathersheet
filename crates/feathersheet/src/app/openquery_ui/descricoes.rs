//! O que faz cada botão da faixa do FeatherQuery, por aba: a dica do botão (como as do Excel)
//! e a seção FeatherQuery da Ajuda F1. Rótulo e descrição são chaves dos dicionários
//! (`tr!` de variável: o teste `todo_botao_da_faixa_tem_descricao_traduzida` confere).

pub(crate) const FAIXA: &[(&str, &[(&str, &str)])] = &[
    ("Página Inicial", &[
        ("Fechar e\nCarregar", "Grava a consulta e carrega o resultado numa aba (a nova ou a de antes); fonte grande roda em segundo plano."),
        ("Fechar e Carregar Para…", "Escolhe para onde vai o resultado: aba nova, a aba atual ou só a conexão, sem carregar."),
        ("Fechar", "Fecha o editor sem gravar o que mudou desde o último carregar."),
        ("Obter\ndados ▾", "Todas as fontes: arquivo, banco de dados, Web, tabela desta pasta, outra consulta e as recentes."),
        ("De arquivo", "Importa Excel, FeatherSheet, CSV ou texto, JSON, Parquet ou SQLite; arquivo com várias abas abre o Navegador."),
        ("Da Web", "Lê uma tabela ou um arquivo de um endereço da internet."),
        ("De tabela", "Usa uma tabela ou um intervalo desta pasta como fonte."),
        ("Da pasta…", "Junta todos os arquivos de uma pasta numa tabela só; a coluna Arquivo diz de onde veio cada linha."),
        ("Digitar dados", "Cria uma tabela pequena digitada à mão, para usar como fonte."),
        ("Atualizar\nvisualização", "Relê a fonte e refaz a prévia com as etapas."),
        ("Editor avançado", "Mostra o script da consulta para editar à mão; aceita colar o M do Power Query do Excel."),
        ("Desfazer", "Desfaz a última etapa (Ctrl+Z)."),
        ("Refazer", "Refaz a etapa desfeita (Ctrl+Y)."),
        ("Duplicar", "Copia a consulta aberta como uma conexão nova."),
        ("Referenciar", "Cria uma consulta nova que parte do resultado desta."),
        ("Renomear…", "Troca o nome da coluna; os dados não mudam."),
        ("Remover colunas", "Tira as colunas selecionadas."),
        ("Remover outras colunas", "Fica só com as colunas selecionadas."),
        ("Filtrar", "Mantém só as linhas que passam nas condições, ou cujo valor está marcado na lista."),
        ("Manter primeiras linhas…", "Mantém só as primeiras linhas da tabela."),
        ("Remover linhas…", "Tira linhas do começo, do fim ou as que estão em branco."),
        ("Remover duplicatas", "Tira as linhas repetidas, olhando as colunas selecionadas."),
        ("Mesclar consultas", "Junta outra consulta pelas colunas em comum, como um PROCV da tabela inteira."),
        ("Acrescentar consultas", "Põe as linhas de outra consulta embaixo destas."),
    ]),
    ("Transformar", &[
        ("Tipo de\ndados ▾", "Converte os valores da coluna para outro tipo."),
        ("Despivotar outras", "Transforma as colunas não selecionadas em pares Atributo e Valor, uma linha por par."),
        ("Pivotar…", "Transforma os valores de uma coluna em colunas, com uma conta em cada célula."),
        ("Substituir valores…", "Troca um valor por outro em toda a coluna."),
        ("Substituir erros…", "Troca os erros da coluna por um valor."),
        ("Preencher…", "Repete o último valor nas células vazias, como num relatório agrupado."),
        ("Agrupar\npor", "Resume as linhas por grupo, com uma ou mais contas."),
        ("1ª linha como cabeçalho", "Usa a primeira linha como nomes das colunas."),
        ("Cabeçalho como 1ª linha", "Desce os nomes das colunas para a primeira linha dos dados."),
        ("Transpor", "Troca linhas por colunas."),
        ("Dividir coluna…", "Separa o texto da coluna em várias colunas (ou linhas)."),
        ("Mesclar colunas", "Junta as colunas selecionadas numa só, com um separador."),
        ("Formatar…", "Limpa ou muda o texto da coluna: espaços, maiúsculas, prefixo."),
        ("Extrair texto…", "Pega uma parte do texto: antes ou depois de um delimitador, os primeiros ou os últimos caracteres."),
        ("Extrair da data…", "Cria uma coluna com uma parte da data: ano, mês, dia…"),
        ("Esquerda", "Move a coluna uma posição para a esquerda."),
        ("Direita", "Move a coluna uma posição para a direita."),
        ("Início", "Move a coluna para o começo da tabela."),
        ("Fim", "Move a coluna para o fim da tabela."),
        ("Filtrar…", "Mantém só as linhas que passam nas condições, ou cujo valor está marcado na lista."),
        ("Remover erros", "Tira as linhas com erro na coluna selecionada."),
        ("Inverter linhas", "Põe as linhas na ordem inversa."),
        ("Crescente", "Ordena as linhas pela coluna, do menor para o maior."),
        ("Decrescente", "Ordena as linhas pela coluna, do maior para o menor."),
    ]),
    ("Adicionar Coluna", &[
        ("Coluna\npersonalizada", "Cria uma coluna calculada por fórmula, linha a linha."),
        ("Índice", "Cria uma coluna numerada 1, 2, 3… na ordem das linhas."),
        ("Coluna condicional…", "Cria uma coluna com um valor quando a condição vale e outro quando não."),
        ("Duplicar coluna", "Cria uma cópia da coluna selecionada."),
        ("Juntar", "Junta outra consulta escolhendo o tipo de junção: interna, esquerda, direita, completa…"),
    ]),
    ("Exibir", &[
        ("Consultas", "Mostra ou esconde o painel de consultas."),
        ("Etapas", "Mostra ou esconde o painel de etapas aplicadas."),
        ("Erros e\nlog", "Mostra os erros e o registro do que a consulta fez."),
        ("Dependências", "Mostra de onde cada consulta lê e para onde escreve."),
        ("Fonte\ninicial", "Mostra a tabela da fonte, antes das etapas."),
        ("Ver dados", "Volta para a prévia dos dados."),
        ("Editor\navançado", "Mostra o script da consulta para editar à mão; aceita colar o M do Power Query do Excel."),
    ]),
];

/// A descrição do botão de rótulo `rotulo` (já traduzido), traduzida.
pub(crate) fn descricao(rotulo: &str) -> Option<&'static str> {
    FAIXA.iter().flat_map(|(_, botoes)| botoes.iter())
        .find(|(r, _)| tr!(r) == rotulo)
        .map(|(_, d)| tr!(d))
}
