# Rumo à 0.4.2

Decidido em 30/11/2026: a 0.4.2 fecha com os recursos que já entraram e o ciclo seguinte é de **robustez**. Lista
viva; o detalhe de cada entrega fica no topo do `HISTORICO.md`. A versão só sai quando o usuário pedir.

## O filtro para pedidos de fora

O FeatherSheet é "o Excel sem as dores", para quem usa o Excel pesado todo dia. Antes de aceitar um pedido:

1. Ajuda quem vem do Excel **sem mudar o que ele já sabe**? Sim: entra, na sintaxe e no jeito do Excel
   (`[@Preço]`, não `C@(row)`). Não: fica anotado em "Ideias guardadas", sem prazo.
2. Abre ou grava o `.xlsx` igual? Nada que quebre a ida e volta.
3. Um pedido por vez: responder o que entrou e o que ficou, sem abrir frente nova a cada issue.

## Já na 0.4.2

- [x] Grade limitada do tamanho escolhido e encolhendo ao excluir (#164).
- [x] Dados ▸ Agrupar iguais, Pseudo-mesclar e a alça travada na classificação temporária (#182).
- [x] `[@Coluna]`, esta linha da tabela, como no Excel (#185).
- [x] Tabelas (Ctrl+T) gravadas no `.xlsx` como tabelas do Excel.
- [x] `=SQL` com `JOIN`/`LEFT JOIN`, apelidos e colunas qualificadas (#186).
- [x] Auditorias de 30/11: `LOCALIZAR`/`LIKE` sem travar com curingas, `=SQL` mais rápido (GROUP BY, colunas),
      cópia de recuperação quando o salvamento automático falha, vínculo ao vivo espaçado pelo custo.

## Antes de lançar

- [x] Respostas ao fadi123go postadas em 30/11 (#164 fechada, #175, #182, #185, #186); issues de bug #27, #166,
      #171, #172, #173, #174 fechadas.
- [x] Conferir `[@Coluna]` num `.xlsx`: achou que as tabelas nem iam para o `.xlsx`; corrigido e conferido no
      LibreOffice 26.8 (ver HISTORICO). Falta: um `.xlsx` de tabela com coluna calculada feito pelo Excel.
- [ ] Fotos da Ajuda dos tópicos que mudaram (`SO="dados tabelas"` no `scripts/ajuda_fotos.sh`).
- [ ] `VERSOES` com a data do lançamento; README "New in v0.4.2".

## Ciclo seguinte: robustez

Bugs abertos, os que travam ou perdem dados primeiro:

- [x] #174 FeatherQuery: classificar coluna misturada (a ordem total já estava; teste da ordem em todos os trios
      e 5 mil linhas, `Fixes #174` no commit).
- [x] #173 `+` depois de apontar com as setas (a correção já estava; teste do caso das setas, `Fixes #173`).
- [x] #172 FeatherQuery numa aba enorme: prévia de 1000 linhas e carga em fundo desde 25/11 (HISTORICO). Falta
      fechar a issue.
- [x] #166 janela presa com dinâmica grande: o caminho que prendia era o MCP ao vivo, mandado para o fundo em 24/11;
      fora dele não reproduziu (HISTORICO). Falta fechar a issue com essa explicação.
- [x] #171 várias formas: Ctrl+clique, arrastar e excluir juntas desde 25/11 (HISTORICO). Falta fechar a issue; o
      laço de seleção foi para "Ideias guardadas".
- [x] #27 gráfico da aba Gráficos no Excel: conferido sem Excel em 30/11. O `amostra-ouro.xlsx` de hoje comparado
      parte a parte com um histograma gravado pelo Excel 16 (`SimpleHistogram.xlsx`, dos testes do LibreOffice):
      mesmo nome oculto `_xlchart.v1.N`, tipos de conteúdo, relações, `mc:AlternateContent` e corpo do `chartEx`; e o
      LibreOffice 26.8 lê o nosso histograma como `chart:histogram` e a cascata como `WaterfallChartType`, como lê o
      do Excel. Falta fechar a issue com esse resumo.

Conferências com dados reais (eu mesmo, até 1 milhão de linhas, com o teto de memória):

- [x] Abrir um lote de `.xlsx` públicos grandes e comparar valores com o LibreOffice (bateria de 30/11, 954/956).
- [x] Medir o `=SQL` (100 mil e 1 milhão de linhas) (30/11, `medir_sql_join.rs`). Falta o vínculo ao vivo com área grande.
- [ ] Auditar o que as rodadas de 30/11 não leram (08/12: gravador de `.xlsx`, Parquet e SQLite feitos): FeatherQuery (web e bancos),
      motor das macros, ferramentas do MCP uma a uma.

## Ideias guardadas (sem prazo)

- Sintaxe própria de referência (`C@(row)`, sem `$`, `aba.A1`), um dr só por aba, número de linha como id durante a
  classificação (fadi123go, #182/#185): recusadas por quebrar o `.xlsx`; o útil já entrou nas Tabelas.
- `[@…]` sem nome numa aba com várias tabelas (hoje pede `Tabela[@…]`).
- Laço de seleção de formas (Selecionar objetos do Excel), sobra do #171.
- `=SQL` fora das voláteis (pede reescrever o texto do FROM ao inserir linhas).
- `.ods` (OpenDocument), ler e gravar.
- Os itens grandes do ROADMAP: #145 segmentação, #146 complementos, #141 mais idiomas, #70 conectores.
