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
- [x] Auditorias de 30/11: `LOCALIZAR`/`LIKE` sem travar com curingas, `=SQL` mais rápido (GROUP BY, colunas),
      cópia de recuperação quando o salvamento automático falha, vínculo ao vivo espaçado pelo custo.

## Antes de lançar

- [ ] Postar as respostas ao fadi123go (#164 fechar, #175, #182, #185) depois do push.
- [ ] Conferir `[@Coluna]` com um `.xlsx` de tabela feito no Excel (arquivo público ou gerado pelo LibreOffice).
- [ ] Fotos da Ajuda dos tópicos que mudaram (`SO="dados tabelas"` no `scripts/ajuda_fotos.sh`).
- [ ] `VERSOES` com a data do lançamento; README "New in v0.4.2".

## Ciclo seguinte: robustez

Bugs abertos, os que travam ou perdem dados primeiro:

- [ ] #166 janela "não responde" numa pasta com tabela dinâmica grande.
- [ ] #172 FeatherQuery numa aba enorme come a memória (25 GB) sem aviso de carga.
- [ ] #174 FeatherQuery: classificar coluna que mistura número, texto, vazio e erro pode entrar em pânico.
- [ ] #173 `+` digitado depois de apontar com as setas entra antes da referência.
- [ ] #171 várias formas com Ctrl+clique ou arrastando juntas.
- [ ] #27 Excel tira o desenho da aba de gráfico do `.xlsx` exportado.

Conferências com dados reais (eu mesmo, até 1 milhão de linhas, com o teto de memória):

- [ ] Abrir um lote de `.xlsx` públicos grandes e comparar valores com o LibreOffice.
- [ ] Medir o `=SQL` (100 mil e 1 milhão de linhas) e um vínculo ao vivo com área grande.
- [ ] Auditar o que as rodadas de 30/11 não leram: gravador de `.xlsx`/Parquet/SQLite, FeatherQuery (web e bancos),
      motor das macros, ferramentas do MCP uma a uma.

## Ideias guardadas (sem prazo)

- Sintaxe própria de referência (`C@(row)`, sem `$`, `aba.A1`), um dr só por aba, número de linha como id durante a
  classificação (fadi123go, #182/#185): recusadas por quebrar o `.xlsx`; o útil já entrou nas Tabelas.
- `[@…]` sem nome numa aba com várias tabelas (hoje pede `Tabela[@…]`).
- `=SQL` fora das voláteis (pede reescrever o texto do FROM ao inserir linhas).
- `.ods` (OpenDocument), ler e gravar.
- Os itens grandes do ROADMAP: #145 segmentação, #146 complementos, #141 mais idiomas, #70 conectores.
