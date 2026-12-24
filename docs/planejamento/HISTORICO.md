# FeatherSheet — histórico de entregas e decisões (antigo CLAUDE.md, até 20/11/2026)

> **Decisão atual (12/10/2026):** não desenvolver nem manter o frontend TypeScript/Tauri. A interface oficial é Rust/Iced; uma interface web futura utilizará os motores Rust via WebAssembly. A UI TS histórica está em `descarte/feathersheet/legacy-frontend/src/`. Entradas antigas neste documento servem como referência de migração, não como estado vigente.

## v0.5.5 — 24/12/2026 (contas certas, mais rápidas, e a IA mostra onde mexeu)

Notas em `docs/planejamento/NOTAS-v0.5.5.md`.

- **A grade mostra onde a IA mexeu (#9, 23/12/2026):** depois de uma ferramenta do MCP ao vivo que muda a pasta, o
  intervalo dela ganha contorno roxo com a etiqueta "IA" por uns 4 s (`marca_ia`, `marcar_ia` no `mcp_vivo.rs`,
  `desenhar_marca_ia` na grade) e a barra de status diz "A IA mexeu em Plan1!B2:D4". Só com `celula`, `intervalo` ou
  `destino` no pedido; macro, leitura e seleção não marcam. Revisão ▸ Mostrar alterações ▸ "Só as da IA"
  lista o que ela fez em todas as abas, com hora e lugar (`acoes_ia`, `alteracoes_ui.rs`; foto `_DIALOGO=acoes_ia`). O botão da
  faixa que ela aciona ganha contorno roxo por 4 s (`botao_ia`, `contornar_ia`; foto `botao_ia`): em vez de piscar.
  Pendente para o `VERSOES` da 0.5.5. Foto: `_DIALOGO=marca_ia`.
- **Abas da faixa sem barra de rolagem (23/12/2026):** as que não cabem na janela ficam no botão "Mais ▾"
  (`abas_repartidas` em `visoes_planilha.rs`, menu `"abas"` do `menu_edicao.rs`); a ativa e as contextuais aparecem
  primeiro. Foto: `_DIALOGO=mais_abas`.
- **Criar tabela no diálogo comum (23/12/2026):** nome ou intervalo inválido aparece no próprio diálogo
  (`tabela_erro`; antes só na barra de status), Esc e clicar fora fecham, Enter no nome cria, e a tecla solta não cai na
  célula por trás. O estilo escolhido na galeria não se perde quando o nome está errado.
- **Buscas sem acento (22/12/2026):** os recentes e "Pesquisar comandos" (Alt+Q) comparam com `feather_ui::ajuda::normalizar`:
  "grafico" acha "Gráfico". Os filtros de valores (tabela e FeatherQuery) ficam como estavam: ali a busca decide que linhas entram.
- **Enviar opinião… (21/12/2026):** Configurações ▸ Sobre e menu Ajuda abrem a tela comum da suíte
  (`feather_ui::opiniao`, v0.3.19) por `app/opiniao.rs`: rascunho de e-mail ou de relato no GitHub (`opiniao.yml` em
  `.github/ISSUE_TEMPLATE/`), ou copiar o texto. Nada sai sozinho. Pergunta uma vez, na 10ª abertura pela tela inicial
  (`config.aberturas`); abertura com arquivo, Primeiros passos, O que há de novo ou planilha para recuperar não conta. O
  resultado do botão sai no subtítulo do diálogo, porque a tela inicial não tem barra de status. Foto: `_DIALOGO=opiniao`.
  Pendente para o `VERSOES` da 0.5.5: "Enviar opinião", "ORDEM em tabelas grandes" e "os comandos de macro da Ajuda".
- **ORDEM, ORDEM.EQ, ORDEM.MÉD e ORDEM.PORCENTUAL em faixa grande (21/12/2026):** cada fórmula relia a coluna inteira
  (e a ORDEM.PORCENTUAL ainda ordenava); agora usam os números ordenados da faixa lida, como MAIOR e PERCENTIL
  (`fn_stats::numeros_ordenados` e `crescentes`), e a posição sai por busca binária. PERCENTIL.EXC, QUARTIL.EXC e
  MÉDIA.INTERNA ganham pelo mesmo ajudante. Medido com `examples/medir_posicao.rs 20000`
  (1000 fórmulas, 20 mil linhas, 2 rodadas), em ms, da aba / paralelo: ORDEM.EQ 96–108 / 16–24 → 3–5 / 2; ORDEM.MÉD
  95–97 / 17–21 → 1–3 / 2–4; ORDEM.PORCENTUAL 359–372 / 58–60 → 1–2 / 2; mesma conferência. O exemplo mede também
  CONT.SE com `>`, `<>` e curinga e SOMASE com `>` (consertados no item seguinte).
  Teste `ordem_em_faixa_grande_bate_com_a_contagem`.
- **Fórmulas de critério e totais de coluna sem reler a faixa (22/12/2026):**
  - `>`, `<>`, `=` e curinga em SOMASE, SOMASES, CONT.SE, CONT.SES, MÉDIASE, MÉDIASES, MÁXIMOSES e MÍNIMOSES: as oito
    passam por `fn_helpers::acumular`, e o agregado (`planilha/agregado.rs`) ganhou as chaves em ordem com uma árvore de
    somas. As 3 primeiras fórmulas sobre as mesmas faixas varrem direto (`VARRER_ANTES`): uma fórmula só não paga o
    índice a cada edição.
  - SOMA, MÉDIA, MÁXIMO, MÍNIMO e CONT.NÚM de uma faixa só (128 células ou mais) usam os parciais da faixa lida
    (`FaixaLida::parcial`), e as faixas que começam na mesma célula dividem a leitura (`C$1:C2`, `C$1:C3`…).
  - Medido com `examples/medir_formulas.rs 20000`, em ms, 2 rodadas alternadas, recálculo total (da aba / paralelo);
    mudar uma célula dá as mesmas proporções:

  | Fórmulas | Antes | Depois |
  |---|---|---|
  | 1000 CONT.SE `>` | 276–278 / 58–79 | 22–34 / 18–26 |
  | 1000 CONT.SE `<>` | 655–666 / 100–127 | 11–15 / 4–6 |
  | 1000 CONT.SE curinga | 1862–2278 / 163–164 | 10–15 / 4–6 |
  | 1000 SOMASE `>` | 295–312 / 54–59 | 24–31 / 15–22 |
  | 1000 SOMASE `<>` | 479–792 / 114–115 | 10–13 / 4–7 |
  | 1000 MÉDIASES `<>` e `>` | 691–1304 / 132–160 | 41–63 / 22–33 |
  | 1000 MÁXIMOSES curinga | 2496–2573 / 129–223 | 13–24 / 5–8 |
  | SOMARPRODUTO(1/CONT.SE) | 366–631 / 206–368 | 11–24 / 5–9 |
  | 5000 CONT.SE acumulado (`A$1:A{n}`) | 1867–2152 / 583–815 | 132–238 / 24–42 |
  | 5000 SOMA acumulada (`C$1:C{n}`) | 506–782 / 167–261 | 9–19 / 5–7 |
  | 1000 `C{n}/SOMA(coluna)` | 112–206 / 111–183 | 17–21 / 6–20 |
  | 1000 MÉDIA + MÁXIMO da coluna | 186–356 / 181–292 | 2–3 / 2–3 |

  - Muda o último algarismo de SOMASE(S)/MÉDIASE(S) em faixa de 2048 células ou mais com `<>`, curinga ou critério que
    junta valores: a soma é compensada, como a do `">"` já era na 0.5.4 (948719380,0000072 → 948719379,9999999).
    O `">0,3"` agrupado também passa a respeitar a tolerância de 15 algarismos da comparação, como a varredura.
  - Memória: o índice só nasce no primeiro critério fora da igualdade e segue o teto de grupos por aba
    (`LIMITE_GRUPOS`); as leituras divididas seguem o teto das faixas (`TOTAL`).
    Pico do processo com 200 mil linhas e chave única em cada uma, o pior caso: 180 → 309 MB (antes não havia
    agregado para `<>`); com 5000 SOMA acumulada, 884 → 181 MB.
  - Testes: `tests/criterios.rs` compara com a conta célula a célula, bit a bit, antes e depois de editar.
  - Medido e deixado: SUBTOTAL de coluna inteira (cerca de 1 ms por fórmula em 20 mil linhas), FILTRO, ÚNICO,
    CLASSIFICAR, SOMARPRODUTO com condição, TEXTO; o saldo que soma a própria coluna (`SOMA(J$1:J{n-1})` em J) segue
    quadrático.
  - Com 200 mil linhas, da aba: 1000 CONT.SE curinga 8731–9630 → 56–64; CONT.SE `>` 2410–3330 → 289–300; MÉDIA + MÁXIMO
    1941–1982 → 6; mil CONT.SE `<>` sobre chave única no paralelo não ganham (702–792 → 682–787).
- **SOMASE e MÉDIASE com a faixa somada mais curta (22/12/2026):** `SOMASE(A1:A500;"x";B1:B200)` somava só até B200,
  sem aviso, quando a faixa somada tinha 128 células ou mais; agora vale do canto dela com o tamanho do critério, como
  no Excel e como a faixa curta já fazia. Teste `faixa_somada_curta_segue_o_tamanho_do_criterio`.
  A dependência acompanha (`Node::walk_lidas` e `soma_estendida`): mudar B300 recalcula a fórmula avulsa, a coluna
  empacotada, a que lê outra aba ou outro arquivo, no serial e no paralelo, depois de inserir ou excluir linhas e
  depois de abrir o `.fshz`. O total logo abaixo da faixa (em B201) continua certo: a célula dele só se lê, e só dá
  `#CIRCULAR!`, se a linha dela casar com o critério. Testes `editar_alem_da_faixa_somada_recalcula*`.
- **Função que devolve faixa no lugar da faixa (22/12/2026):** `SOMASE(A:A;"x";ÍNDICE(B:D;0;2))` somava, sem aviso, a
  faixa do critério; SOMASES, CONT.SE(S), MÉDIASES, MÁXIMOSES, PROCV e outras davam `#VALOR!`. O `node_rect` agora resolve
  `ÍNDICE`, `ESCOLHER`, `SE`, as que já devolviam referência (`DESLOC`, `INDIRETO`…) também dentro delas, e nome de
  fórmula. No SOMASE e no MÉDIASE, o que não vira faixa dá erro, nunca a soma de outra coluna. A dependência segue
  (`Node::faixas_possiveis`). Testes `funcao_que_devolve_faixa_*` (`tests/criterios.rs`).
- **Variável de `LET` com faixa (22/12/2026):** `LET(r;C1:C9;SOMASE(A1:A9;"x";r))` dava `#VALOR!`; a variável agora
  guarda a referência (`evaluator::Local`), direta, por outra variável, por `LET` aninhado, `ÍNDICE`/`SE`/`DESLOC` ou nome,
  e vale em todas as funções que leem faixa pelo `node_rect` e no SUBTOTAL. O parâmetro de `LAMBDA` chamada com uma
  faixa (`f(C1:C9)`) também. Os valores da faixa só são lidos se a conta pedir. Quem usa `LET` recalcula a cada mudança
  (é fórmula com nome), então a parte estendida do SOMASE também; a de outro arquivo, em `sujar_vinculo`.
  Testes `variavel_de_let_*`.
  Pendente: `PORLINHA`, `PORCOL`, `MAP`, `REDUCE` e `VARRER` passam valores, não faixas:
  `PORLINHA(A1:C9;LAMBDA(l;CONT.SE(l;">1")))` dá `#VALOR!`; no Excel funciona.
- **SOMASES, CONT.SES, MÉDIASES, MÁXIMOSES e MÍNIMOSES com faixas de tamanhos diferentes (22/12/2026):** calculavam em
  silêncio; agora dão `#VALOR!` com as duas faixas no motivo, como no Excel (a documentação pede as mesmas linhas e
  colunas). Podem estar em linhas diferentes. `A1:A1048576` (coluna inteira do Excel) casa com `B:B`.
  Teste `faixas_de_tamanhos_diferentes_nas_de_varios_criterios_dao_valor`.
  Pendente para o `VERSOES` da 0.5.5: "SOMASES com faixas de tamanhos diferentes avisa o erro" e "LET com faixa".
- Pendente (memória): `LIMITE_GRUPOS` conta os grupos, não o índice, e o "~200 MB" do comentário é baixo para chave de
  texto única; medir e contar o índice se aparecer planilha perto do teto.
  - Pendente para o `VERSOES` da 0.5.5: "Fórmulas de critério, totais e acumulados mais rápidos".
- **Escrita célula a célula e F9 depois de muitas escritas (#142, 22/12/2026):**
  - No cálculo manual, cada célula escrita guardava uma entrada em `externas_adiadas`, e o F9 percorria todas as fórmulas de
    fora (outra aba, nome, `LET`) uma vez por entrada. Agora é uma entrada por aba com as colunas mexidas
    (`Workbook::adiar_externas`). `medir_formulas 20000 "LET com faixa"`, primeira conta: 15 s → 7 ms; `5000 "LET com SE"`: 25 s →
    4 ms (com 20 mil linhas).
  - "Mostrar alterações" tirava uma do começo da lista de 5000 a cada célula escrita; agora apara ao dobrar, e
    `Sheet::alteracoes` mostra as últimas 5000. `medir_recalculo 300000`, escrever 1,2 milhão de células: 14 s → 3,4 s.
  - Fica: `SUBTOTAL` relê a faixa a cada fórmula (1 ms em 20 mil linhas) e `LET(r;faixa;SOMA(r)…)` copia a faixa (2 ms).
- **`Sheets("X").Visible` das macros VBA (22/12/2026):** virava `wb.setSheetVisible`, que o motor não tem, e a macro
  parava ao rodar; agora a conversão avisa que falta API para mostrar ou ocultar a aba.
- **Enviar opinião pedida de novo com a tela aberta (22/12/2026):** ficava em branco; agora mantém o que foi escrito.
- **Os comandos de macro da Ajuda existem (21/12/2026):** `range.style({…})` e `sheet.style(…)` não existiam no motor, e
  a macro de exemplo do editor parava neles; também `sheet.goToSheet`, `sheet.sheets()` sem nome, `setShowGridlines` e
  `autoFitColumn`. O `style` passa cada chave pela validação do `setX` dela (`operacoes_formato::estilo_do_objeto`).
  Saíram do guia, porque o motor nunca os teve: `wb.copySheet`, `moveSheet`, `setTabColor`, `setSheetVisible` e
  `freezePanes` (no ROADMAP). Testes: `todo_comando_do_guia_existe_no_motor` e `a_macro_de_exemplo_roda_nas_quatro_linguas`.

## v0.5.4 — 16/12/2026 (recálculo mais rápido e arquivos estragados abrem)

Notas em `docs/planejamento/NOTAS-v0.5.4.md`.

- **SOMASES, CONT.SES, MÉDIASES, MÁXIMOSES e MÍNIMOSES com comparação de número (#142, 16/12/2026):** o critério
  `">x"`, `">=x"`, `"<x"`, `"<=x"` varria a coluna em cada fórmula; agora passa pelo agregado que a igualdade já
  usava (um grupo por valor distinto, montado uma vez para as mesmas faixas), também misturado com igualdade
  (`"Sul"` + `">10"`). Só número casa com a comparação, como antes; `<>`, curinga e comparação de texto seguem na
  varredura. A soma dos grupos é compensada, para o resultado não mudar no último bit entre execuções. Medido com
  `examples/medir_ses.rs` (2000 fórmulas, 200 mil linhas, critério por linha), em ms:

  | Caso | Da aba antes | Paralelo antes | Da aba depois | Paralelo depois |
  |---|---|---|---|---|
  | SOMASES texto | 41 | 39 | 39 | 34 |
  | SOMASES número = | 14 | 19 | 13 | 19 |
  | SOMASES número > | 4490 | 749 | 22 | 21 |
  | SOMASES texto + número > | 3808 | 643 | 33 | 42 |
  | CONT.SES texto / número = | 7 / 10 | 24 / 13 | 8 / 10 | 27 / 12 |
  | CONT.SES número > | 3949 | 829 | 17 | 14 |
  | MÉDIASES texto / número = | 14 / 14 | 38 / 26 | 11 / 13 | 32 / 19 |
  | MÉDIASES número > | 4382 | 781 | 21 | 20 |

  As conferências (soma dos 2000 resultados) são iguais antes e depois. Teste
  `agregado::comparacao_de_numero_pelos_grupos_bate_com_a_varredura`: 120 fórmulas sorteadas (as 4 comparações,
  com e sem um critério de texto junto; dados com número, texto, vazia e FALSO) contra a conta feita linha a
  linha; trocar `>` por `>=` no caminho novo faz o teste falhar.

- **Apagar o cartão da segmentação de tabela desfaz num passo só (#145, 16/12/2026):** filtro e cartão saem e
  voltam juntos no Ctrl+Z (`tabelas::apagar_segmentacao`, pelo `filtrar_e_mudar`, a mesma transação do filtro).
  Teste: `segmentacao_de_tabela_filtra_pela_lista_e_desfaz` agora desfaz o apagar e confere cartão e filtro.

- **Segmentação de tabela comum (#145, 16/12/2026):** Design da Tabela ▸ Ferramentas ▸ Inserir segmentação escolhe
  a coluna e põe o cartão da dinâmica na pilha à direita da grade (sem estilos e sem posição livre). Fica em
  `segmentacoes: [{col}]` no JSON da tabela (coluna relativa, que acompanha inserir/excluir colunas como os totais);
  a escolha é o filtro de lista da própria coluna (`tabelas::migracao::filtrar`, com Ctrl+Z), o mesmo da seta do
  cabeçalho, e apagar o cartão tira o filtro. No `.xlsx` vai e volta como o Excel 2013+ grava:
  `x15:tableSlicerCache tableId/column` no cache, `x15:slicerCaches` no livro e um `slicerTabelaN.xml` com o
  `slicerList` numa `ext` x15 da aba; a escolha vai no `autoFilter` da tabela. Antes o arquivo do Excel com ela caía
  em "não convertido" e a segmentação sumia ao salvar. Testes: `tests/segmentacao_tabela_xlsx.rs` (ida e volta, e um
  `.xlsx` montado à mão no formato do Excel, porque o repositório não tem um gravado por ele) e
  `segmentacao_de_tabela_filtra_pela_lista_e_desfaz` no app. F1 e textos nas 4 línguas.

- **SUBTOTAL 1–11 soma a linha oculta à mão, como o Excel (16/12/2026):** antes o motor pulava toda linha oculta
  também no 1–11 (só a recolhida de um grupo de tópicos entrava). Agora 1–11 pulam só as filtradas, que são as
  ocultas nos dados de uma tabela ou AutoFiltro com critério ligado (`sheet::linhas_de_filtro`, lido do `tb` sem
  JSON; o xlsx não guarda quem escondeu a linha, e dentro de um filtro ativo o Excel também a trata como filtrada);
  101–111 seguem pulando as duas. Vale na fórmula da célula (preguiçoso e paralelo) e no
  `WorksheetFunction.Subtotal` das macros convertidas, que usa os tipos novos `"unfiltered"` e `"visibleRows"` do
  `specialCells` (só linhas: coluna oculta conta, como no SUBTOTAL; F1 nas 4 línguas). Testes:
  `fn_subtotal::subtotal_1_a_11_soma_a_oculta_a_mao` e a macro 75 da bateria (oculta à mão + AutoFilter da macro +
  fórmula). A suíte do core depois da rodada 8 (`casa_curinga`) passou inteira: 1248 ok.

- **Levantamento: segmentações (#145, 16/12/2026; só leitura, sem código).**
  - *Já existe, para tabela dinâmica:* Inserir ▸ Segmentação de dados (cartão de botões, um por item; escolher vários
    itens filtra a dinâmica e o gráfico dela; `app/dinamica_ui/segmentacao.rs`); Conexões de relatório (a mesma
    segmentação filtra outras dinâmicas da mesma origem, `liga` no JSON); linha do tempo (filtro de datas); e o
    `.xlsx` de ida e volta das duas (`xlsx_write_segmentacao.rs`: `slicerCache` com `tabular pivotCacheId`, `slicerN.xml`,
    `sle:slicer` no desenho, nome `Slicer_<campo>`; `xlsx_read/segmentacoes.rs`; `timelineCache`). Teste
    `segmentacao_vai_e_volta` (`tests/dinamica_xlsx.rs`). O filtro da dinâmica (itens ocultos, `pageFields`) é o mesmo
    que o cartão usa.
  - *Falta:* segmentação de **tabela comum** (Design da Tabela ▸ Inserir segmentação; `table.insertSlicer` em
    PARIDADE-EXCEL "Faltando"). Hoje o `.xlsx` com ela (cache sem `tabular`, `x15:tableSlicerCache`) é avisado como
    "não convertido" (`nao_convertidos.rs`). Também não há estilos do cartão, número de colunas nem posição livre
    (o cartão fica à direita da grade, na aba da dinâmica).
  - *Menor versão útil:* segmentação de tabela comum reaproveitando o cartão da dinâmica, com o alvo trocado: escolher
    itens grava o critério de lista no filtro da tabela pelo `tabelas::migracao::filtrar` (o mesmo das setas do
    AutoFiltro, com Ctrl+Z), guardado no JSON da tabela (`tb`); sem estilos nem posição livre.
  - *Tamanho estimado:* UI e filtro ~250 linhas (o cartão vira genérico: dinâmica ou tabela); `.xlsx` ida e volta do
    `tableSlicerCache` ~150 linhas no feathersheet-io, mais um teste de ida e volta e um com arquivo do Excel. Uma a
    duas rodadas. Estilos e posição livre ficam para depois (mais ~300 linhas, sem pedido de usuário).

- **Mais macros VBA de escritório (#143, 16/12/2026):** 12 macros novas na bateria (63 a 74; 88 passam): Find com
  curinga e MatchCase, Evaluate como faixa, Dictionary (contagem por `d(k) = d(k) + 1`, CompareMode, Keys, Remove),
  Collection (Before, chave, o "existe?" com On Error), Do While/Until com IsEmpty e Offset, Format de data e número,
  o bloco ScreenUpdating/Calculation/StatusBar, AutoFilter numérico com xlAnd, Sort com duas chaves, Worksheets.Add/
  Delete, Copy/PasteSpecial valores e última linha com Trim/UCase. Corrigido:
  - o `find` com curinga agora respeita o MatchCase (antes ignorava maiúsculas sempre);
  - `Evaluate("A1:B2").Value`, `[A1].Value` e `[D1:D2].Value = 7`: Evaluate de um endereço vira a faixa da aba ativa;
  - `WorksheetFunction.Subtotal(103, faixa)` (1 a 11 e 101 a 111) não convertia: agora soma, conta etc. só as
    células visíveis, coluna inteira até a área usada;
  - `Rows(n).Hidden` logo depois de um `AutoFilter` da macro dava FALSE: agora vê a linha escondida pelo filtro
    pedido (como o `SpecialCells(xlCellTypeVisible)` já via).
  Novidade da 0.5.4: junta com a de cima ("Mais macros do Excel convertem sem ajuste").

- **PROCX exato do fim pelo índice (#142, 16/12/2026):** o índice exato da `FaixaLida` guarda a primeira e a última
  posição de cada valor, e `posicao_exata(alvo, do_fim)` responde também a busca do fim (`PROCX(...;0;-1)`), que
  antes sempre varria. A varredura de PROCX numa coluna agora para na última linha usada (como PROCV já fazia).
  Testes: `faixa_lida::exata_do_fim_igual_a_varredura` (300 listas sorteadas com texto em maiúsculas misturadas,
  0,1+0,2, vazios, erros e lógicos, contra `posicao_xmatch`) e dois casos novos em
  `auditoria_recalculo::procx_e_correspx_aproximados_pela_busca_binaria` (todas as linhas, preguiçoso e paralelo;
  falha se o do fim devolver o primeiro). `examples/medir_procv_edicao.rs`, 2000 fórmulas sobre `A:A` com 200 mil
  linhas, mesma conferência: número 80,4 s → 19 ms, texto 83,5 s → 178 ms.
- **Mais macros VBA convertidas (#143, 16/12/2026):** 13 macros novas na bateria (`crates/feathersheet-vba/tests/bateria`,
  50 a 62: vetor da faixa, arredondamento bancário, Like/Split/Join, With e formato, Evaluate, laços, datas e Format,
  Transpose, FormulaR1C1, Find, ParamArray, Select/ActiveCell, caracteres). Quatro padrões não convertiam ou davam
  errado e foram corrigidos, cada um com a sua macro:
  - `Split(s, ";")(1)` (item direto da matriz que Split, Array ou Filter devolvem): dava "objeto Split desconhecido";
  - `Range.Formula` lido de volta: o `sheet.formula(endereço)` da ajuda F1 não existia na API das macros (TypeError);
  - `Cells.Find("*", SearchOrder:=xlByRows, SearchDirection:=xlPrevious).Row` (última linha usada): ignorava
    direção e ordem e procurava o `*` literal. O `find` das macros ganhou `wildcards`, `reverse`, `byColumns` e
    `after` (com volta, como o Excel), e o conversor passa SearchOrder/SearchDirection;
  - `Evaluate("SUM(A1:A3)")` e o atalho `[SUM(A1:A3)]`: eram recusados; agora viram `sheet.evaluate(fórmula)`, novo
    na API (a fórmula no jeito do Excel, vírgula entre argumentos, calculada na aba). `Evaluate` que devolve faixa
    (`Evaluate("A1:B2").Value`) ainda não converte.
  Novidade da 0.5.4: "Mais macros do Excel convertem sem ajuste: Evaluate, Find da última linha, Split(...)(n) e a
  fórmula lida de volta."

- **PROCX e CORRESPX aproximados por busca binária (#142, 16/12/2026):** `FaixaLida::posicao_crescente` virou
  `posicao_ordenada(alvo, n, modo, do_fim)`: lista crescente ou decrescente (por tipo), modos -1 (igual ou o maior
  menor) e 1 (igual ou o menor maior), do começo ou do fim, com a mesma posição da varredura (`posicao_xmatch`; a
  busca ±2 lá é a varredura de ±1). Usam: PROCX (vetor; modos -1/1, qualquer busca), CORRESPX (faixa vetor: agora
  pela faixa lida, sem copiar a coluna), PROCV/PROCH e CORRESP (tipo -1, lista decrescente, também). Lista fora de
  ordem, modo exato do fim ou curinga: varre como antes. Testes: `faixa_lida::ordenada_igual_a_varredura` (400 listas
  sorteadas, crescentes e decrescentes, 4 combinações de modo e sentido) e
  `auditoria_recalculo::procx_e_correspx_aproximados_pela_busca_binaria` (valores do Excel; falha se a busca quebrar).
  `examples/medir_procv_edicao.rs`, 2000 fórmulas sobre `A:A` com 200 mil linhas (número / texto), mesma conferência:
  PROCX próximo menor 590 → 16 ms / 1143 → 23 ms; PROCX próximo maior do fim 85 s → 13 ms / 138 s → 26 ms (a varredura
  do fim lia a coluna inteira); PROCX binária 563 → 17 ms / 1302 → 24 ms; CORRESPX próximo maior 12,5 s → 13 ms /
  21 s → 24 ms; CORRESPX binária 12,6 s → 9 ms / 21 s → 26 ms.
  Novidade da 0.5.4: junta com a do PROCV abaixo ("PROCV, PROCX e CORRESP recalculam bem mais rápido em tabelas grandes").

- **PROCV de uma fórmula só e aproximados por busca binária (#142, 16/12/2026):**
  - Risco da rodada anterior, medido com o exemplo novo `examples/medir_procv_edicao.rs` (200 mil linhas, PROCV
    exato e aproximado sobre `A:B`): editar a célula procurada refazia a faixa lida e o índice a cada vez. Texto:
    20,7 ms antes do índice, 117 ms com ele; número 6,6 → 10,6 ms. Editar outra coluna sem dependentes não custa
    (0,1 ms: o PROCV nem recalcula), então não vale descartar por coluna. Agora o índice exato só é montado depois de
    `VARRER_ANTES_DO_INDICE` (8) buscas na mesma faixa; antes disso, varre. Resultado: 6,8 ms (número) e 24 ms
    (texto) por edição, e o recálculo com 61 mil buscas (`medir_recalculo_excel`) segue no índice (~15 ms).
  - PROCV, PROCH e CORRESP aproximados (crescente) usam busca binária pela `FaixaLida::posicao_crescente`, quando
    os valores do tipo procurado crescem (vizinhos diferentes fora da tolerância de 15 dígitos; repetidos
    idênticos, ou texto igual sem maiúsculas). Dá a mesma posição da varredura: o primeiro igual (e o `ultimo_igual`
    leva ao último repetido vizinho, como o Excel), ou a primeira do maior menor; outros tipos no meio (vazio, erro,
    lógico) ficam de fora como na varredura. Lista fora de ordem: varre como antes. Teste
    `faixa_lida::crescente_igual_a_varredura` (300 listas sorteadas contra a varredura). 2000 PROCV aproximados em
    200 mil linhas: 533 → 7 ms (número), 1292 → 23 ms (texto), mesma conferência.
  Novidade da 0.5.4: "PROCV, PROCX, CORRESP e CORRESPX recalculam bem mais rápido em tabelas grandes."

- **Recálculo: PROCV, PROCH e CORRESP exatos pelo índice (#142, 15/12/2026):**
  - Medido com `examples/medir_recalculo_excel.rs 10000` (61 mil fórmulas: PROCV, PROCX, ÍNDICE+CORRESP numa
    tabela de mil produtos, SOMASE/CONT.SE, soma acumulada encadeada). O perfil (`perf`, novo argumento `vezes` que
    repete o "recalcular tudo") deu ~60% do tempo em `comparar_com` + `posicao_xmatch`: cada PROCV/CORRESP exato
    varria a tabela inteira; só o PROCX usava o índice da faixa lida (`FaixaLida::posicao_exata`).
  - `fn_lookup::buscar` manda PROCV, PROCH e CORRESP exatos (modo 0) para o mesmo índice; o resto varre como antes.
    O índice passou a seguir a regra da varredura: números iguais até 15 dígitos (`0,1+0,2` acha `0,3`; antes o PROCX
    pelo índice comparava os bits e divergia da própria varredura) e texto sem maiúsculas pelo mesmo `to_lowercase`
    do `compare`. Números ficam numa lista ordenada (janela de |y|·4e-15 em volta do procurado), textos num mapa.
    O teste `faixa_lida::indice_exato_igual_a_varredura` confere contra a varredura, com os casos de tolerância.
  - `comparar_com` responde número com número logo no começo, e o laço do `posicao_xmatch` deixou o `Box<dyn Iterator>`.
  - Números (release, 10 mil linhas, 61.020 fórmulas, mesma conferência antes e depois): tempo de CPU por recálculo
    completo 374 ms → 101 ms (3,7×; `perf stat` de 60 repetições); relógio, em 16 threads, ~32 ms → ~15 ms; mudar um
    preço (61 mil fórmulas) ~33 ms → ~13 ms.
- **`.fshz` com senha e parte estragada (15/12/2026):** depois de decifrar, o app lê pelo `fshz_read::ler_fshz_recuperando`
  (bytes; mesmo caminho do sem senha) e trata igual: abas antes da quebra inteiras, lista em `ABAS_DANIFICADAS`. Saiu o
  `shortcut`. Teste em `tests/fshz_corrompido.rs` (os mesmos bytes cortados pelas duas leituras).
  Novidade da 0.5.4: "Um .fshz com senha que veio cortado também abre as abas inteiras." (a do PROCV está acima).

- **`.fshz` estragado e mais fidelidade do `.xlsx` (15/12/2026):**
  - `.fshz` (FSH3) cortado ou com bloco ruim abre o que dá (`fshz_read::ler_fshz_arquivo_compacto_recuperando`): o
    gzip não volta a ler depois de um bloco ruim, então as abas antes da quebra vêm inteiras e a quebrada e as
    seguintes só com o que mora nos metadados (células avulsas, formatação, larguras); soma de conferência do gzip
    errada no fim entra na lista com os dados mantidos. O app trata igual ao `.xlsx` (`ABAS_DANIFICADAS`: sem
    `caminho`, status "Aberto com partes danificadas"); `ler_fshz`/`ler_fshz_arquivo`/prévia/MCP recusam como antes.
    `.fshz` com senha recuperado depois (ver acima). Teste `tests/fshz_corrompido.rs`.
  - `.xlsx`: altura padrão de linha por aba (`Sheet::altura_padrao`, px, `hp` no `.fshz`, incluída no `enxugar`) e
    `showRowColHeaders`/`zoomScale` da aba (`VistaAba::cabecalhos`/`zoom`, guardados pelo app em `vista_excel`) vão e
    voltam. Só ida e volta: a grade ainda desenha a altura e o zoom do app e mostra os cabeçalhos (`shortcut` no
    código). Teste em `tests/fidelidade_linhas_bordas_xlsx.rs` (`.xlsx` → `.xlsx` e `.xlsx` → `.fshz` → `.xlsx`).
  - `.xlsx` cortado no fim (sem o diretório central do zip): `xlsx_read/zip_cortado.rs` percorre os cabeçalhos locais,
    para na primeira parte incompleta (ou com tamanho só no fim, bit 3, ou zip64) e escreve um índice novo com as
    inteiras, sem descompactar; a leitura segue pela recuperação de sempre, e o aviso lista as partes que o livro
    aponta e não vieram ("faltam: xl/worksheets/sheet2.xml, xl/sharedStrings.xml"). Zip gravado com tamanho só no fim
    da parte (bit 3) não remonta além da primeira dessas.
  Novidade da 0.5.4: "Um .fshz ou .xlsx cortado abre as abas que vieram inteiras." e "A altura padrão das linhas, o zoom e
  os cabeçalhos ocultos de cada aba do .xlsx voltam iguais ao salvar."

- **Fidelidade do `.xlsx` e arquivo estragado (15/12/2026):**
  - Borda com traço diferente por lado (fina à esquerda, grossa embaixo) volta igual ao `.xlsx`: a leitura guarda
    `leftStyle`/`rightStyle`/`topStyle`/`bottomStyle` dentro de `borders` só quando os lados diferem
    (`xlsx_read/styles.rs`), o motor segue desenhando com o `borderLineStyle` (o mais forte) e a gravação usa os
    traços por lado enquanto eles batem com os lados e o estilo atuais (`xlsx_write::tracos_por_lado`); mudar a borda
    volta a um traço só. Linhas de altura zero (`ht="0"`, com ou sem `customHeight`, e `hidden`) e bordas médias e
    grossas iguais nos quatro lados já iam e voltavam; o teste `tests/fidelidade_linhas_bordas_xlsx.rs` cobre
    `.xlsx` → `.xlsx` → `.xlsx` e `.xlsx` → `.fshz` → `.xlsx`.
  - `.xlsx` com aba estragada (XML cortado, bytes comprimidos ruins) abre as outras abas pelo
    `xlsx_read::ler_xlsx_recuperando`/`ler_xlsx_arquivo_recuperando`: a quebrada fica vazia com o nome e a lista diz
    qual e por quê. Só a abertura do app usa essa variante (`ABAS_DANIFICADAS` em `documento_operacoes.rs`): abre sem
    `caminho` (Ctrl+S pede outro nome) e a barra de status lista as abas. O `ler_xlsx_workbook` de sempre (MCP, testes)
    recusa com o erro da aba, como antes; a primeira versão usava uma lista global no `io`, que uma leitura do MCP ao
    vivo podia esvaziar antes do `instalar` (achado do audit). Todas estragadas: erro com o nome da aba. Zip sem o fim
    (download cortado): "O arquivo parece cortado no fim". `.fshz`: o erro de bloco diz a aba. Teste
    `tests/arquivo_corrompido.rs`. Pendente: remontar o zip cortado pelos cabeçalhos locais e, no `.fshz`, ficar com
    as abas lidas antes da quebra.
  Novidade da 0.5.4: "Um .xlsx com uma aba estragada abre assim mesmo; a aba quebrada fica vazia e o Ctrl+S pede outro
  nome." e "Bordas com traço diferente em cada lado voltam iguais ao .xlsx."

- **Faixa que não existe dá o erro dela (15/12/2026):** CONT.SE, SOMASE, MÉDIASE, CONT.SES/SOMASES/…, MÁXIMOSES,
  MÍNIMOSES, CONTAR.VAZIO, PROCV/PROCH e PROCX com um nome que não existe (ou `#REF!`) no lugar do intervalo davam #VALOR!;
  agora dão #NOME? (ou #REF!), como no Excel (`fn_helpers::erro_de_faixa`, usado onde `node_rect` falha).
  Conferido que o item do ROADMAP "nome definido como intervalo no CONT.SE e lista no CORRESP" já funciona (nome da
  pasta, de fórmula, de coluna inteira e de aba): `tests/nome_em_criterio.rs`. O título da janela de arquivo que
  não é `.fshz` já mostra o nome dele (`nome_documento` usa a `origem`); item do ROADMAP fechado.
  Novidade da 0.5.4: "Um nome que não existe no lugar do intervalo (CONT.SE, SOMASE, PROCV…) dá #NOME?, como no Excel."

## v0.5.3 — 14/12/2026 (mais bancos de dados e mais seguro)

Notas em `docs/planejamento/NOTAS-v0.5.3.md`.

- **Auditoria de 14/12/2026** (`/ponytail-audit`; issues #202 a #205). Corrigido:
  - **Segurança (#202):** `app.openUrl` da macro pergunta antes de abrir (mesmo diálogo do `app.shell`,
    `macro_dialogo/programas.rs`, botões "Abrir/Não abrir" quando só há links); SQL guardado no arquivo não roda
    sozinho com a senha do cofre (`SenhaGuardada` só preenche e pede "Confira o SQL"); `sql_da_pessoa` exige SELECT
    ou WITH no começo, recusa no SQL Server SHUTDOWN/KILL/BACKUP/RESTORE/DBCC/RECONFIGURE/OPENROWSET/OPENDATASOURCE/
    OPENQUERY e qualquer `sp_`/`xp_`, e no MySQL OUTFILE/DUMPFILE; ODBC recusa `Driver=` com caminho e
    FILEDSN/SAVEFILE (o teste de verdade usa `ODBCSYSINI` com um `odbcinst.ini` próprio); o cursor da IA não aciona
    "Atualizar valores" dos vínculos antes da permissão (`mcp_vivo::menu`); a primeira linha do canal de vínculos
    tem teto de 256 bytes.
  - **Perda de dados (#203):** abrir a cópia de recuperação a adota (`adotar_orfa`, renomeia para esta sessão) em vez
    de apagá-la; `.json` cortado não esconde a cópia; o `salvar` da IA no próprio arquivo vai pelo `Msg::Salvar`
    (senha, "mudou no disco", partes não convertidas) e o MCP avulso não grava `.xlsx` que não deu para conferir;
    a IA não abre arquivo durante gravação/abertura; Renomear com alterações pede Ctrl+S antes (gravava na thread
    da janela, sem os avisos); cálculo e macro em fundo não começam durante a abertura; abrir/novo esquece o
    FeatherQuery e os Cenários (a carga em andamento caía na pasta nova); copiar aba para `.xlsx` mantém grade e
    painel congelado das abas que já estavam lá.
  - **Travadas (#204):** Cenários sem `expect` (aba sumida fecha o painel); exportar `.xlsx`/`.csv` pela IA vai para
    o `exportar_em_segundo_plano`.
  - **Contas erradas (#205, motor):** ALEATÓRIOENTRE com limites enormes não derruba o app (conta em f64, #NÚM!
    acima de 2^53) e ALEATÓRIO/ALEATÓRIOENTRE usam o mesmo sorteio com semente do relógio; INDIRETO conta como
    leitura de outra aba (`monta_referencia`), então mexer na aba lida o recalcula; texto com vírgula de milhar em
    inglês (`"1,250.50"`, `"1,5%"`); UNIRTEXTO/JUNTAR/CONT.ÚNICO devolvem o erro de argumento escalar; CHÃO/TETO com
    as regras de sinal do Excel; excluir todas as linhas de um intervalo dá `=SOMA(#REF!)` (antes `#REF!:#REF!`,
    #NOME?); `SOMA("x")` dá #VALOR!; ATAN2(0;0) dá #DIV/0!. Testes em `tests/auditoria_2026_12_14.rs` e
    `_en.rs`. A regra "inteiro acima de 2^53 vira texto" dos conectores ficou num ajudante só
    (`banco::inteiro`/`banco::numero_do_texto`).
  - O VBA e as formas do `.xlsm` são lidos e convertidos na própria tarefa de abertura (`importar_vba::VbaLido`, vai
    na `PastaLida`); o `ler_vba_do_xlsm` só relê o arquivo quando ele não veio por ali (senha, reler pelo editor).
  - Ficou para depois: colar/copiar em massa ainda na thread da janela.
  Novidade da 0.5.3: "Mais seguro: links e SQL vindos de arquivo pedem sua confirmação; correções de contas
  (CHÃO, TETO, INDIRETO, ALEATÓRIOENTRE)".

- **ODBC no FeatherQuery** (#70, 14/12/2026): sexto tipo no modal Banco de dados (`openquery_ui/odbc.rs`): Oracle,
  Access, DB2 e o que tiver driver. O gerenciador de drivers (`libodbc.so.2`/`odbc32.dll`) é carregado pelo `libloading`
  só ao conectar: o binário não liga no libodbc (`ldd` conferido) e sem ele o tipo só avisa. Campo "DSN ou cadeia de
  conexão" no lugar de servidor/porta/banco; `PWD=`/`Password=` na cadeia é recusado (a cadeia vai para o arquivo) e a
  senha entra como `PWD` só na conexão; a origem guarda a cadeia codificada (`odbc::codificar`). Só leitura: modo
  `READ_ONLY` (aviso ao driver), autocommit desligado com ROLLBACK no fim e um comando só. Tudo lido em UTF-16 aos
  pedaços (texto longo inteiro) e convertido pelo tipo SQL; nomes citados com as aspas do driver (`SQLGetInfo`). A
  prévia vai como marca `/*featherquery:primeiras n*/` e o laço de leitura para (cada driver tem seu LIMIT/TOP).
  `shortcut:` sem macOS (iODBC com wchar de 4 bytes) e sem dobra de filtro. O "Usar SSL" some no ODBC e no Firebird.
  M: `Odbc.DataSource`/`Odbc.Query` com a mesma cadeia (com o usuário, sem senha). Testes
  `cadeia_sem_senha_gravada_e_origem_que_volta`, `valores_pelo_tipo_sql` e `odbc_de_verdade` (ignorado; rodado com o
  driver SQLite `libsqliteodbc` extraído do `.deb` sem instalar: texto de 10 mil caracteres, DELETE desfeito). Foto
  `_JANELA=openquery:banco_odbc`. Novidade da 0.5.3: "FeatherQuery lê por ODBC (Oracle, Access e outros)".

- **Firebird no FeatherQuery** (#70, 14/12/2026): quinto tipo no modal Banco de dados (`openquery_ui/firebird.rs`,
  `rsfbclient` com `pure_rust`, sem fbclient). Banco = caminho do `.fdb` no servidor ou alias; usuário padrão SYSDBA,
  porta 3050; charset UTF8 (o servidor converte WIN1252/ISO8859_1). Transação padrão `READ ONLY`: o servidor recusa
  INSERT, DELETE e até `EXECUTE BLOCK` que grave. Navegador com tabelas e views de `RDB$RELATIONS` (sem esquema, sem
  contagem); resultado vazio ainda traz as colunas (`query_iter_with_columns`); prévia `SELECT FIRST n`; filtros do
  começo vão para o WHERE como nos outros. NUMERIC exato pelo texto, BIGINT acima de 2^53 → texto, DATE/TIMESTAMP como
  texto. SSL recusado com aviso (o driver não tem TLS; o login Srp já vai cifrado). `shortcut:` sem tempo limite próprio
  na conexão. M: `Odbc.DataSource`/`Odbc.Query` com o driver ODBC do Firebird. Testes `valores_do_firebird_na_celula` e
  `firebird_de_verdade` (ignorado; rodado contra `firebirdsql/firebird:5` no podman). Foto `_JANELA=openquery:banco_firebird`. Novidade da 0.5.3: "FeatherQuery
  lê do Firebird, o banco de muitos ERPs".

- **MongoDB no FeatherQuery** (#70, 14/12/2026): quarto tipo no modal Banco de dados (`openquery_ui/mongo.rs`, driver
  oficial `mongodb` em Rust puro, leitor de comandos copiado do FeatherDB com o `json5`). Navegador com as coleções do
  banco escolhido ou, em branco, de todos os bancos que o usuário vê (item `banco.coleção`, cada um lendo do seu);
  campo de comando aceita `db.x.find({...}, {...}).sort().skip().limit()` e `aggregate([...])`, recusa `$out`/`$merge`
  e qualquer outro método (só leitura). Documento → linha, objeto aninhado → colunas `a.b`, lista em JSON, datas como
  texto `aaaa-mm-dd[ hh:mm:ss]`, Decimal128 → número, Int64 acima de 2^53 → texto. Login em `authSource=admin`; servidor
  `*.mongodb.net` vai por `mongodb+srv://` (`shortcut:`); SSL como o `require` dos outros. Sem dobra de filtro para o
  servidor (`shortcut:` em `banco::dobrar`). M: `Odbc.DataSource` com o MongoDB Atlas SQL ODBC Driver. Testes
  `le_os_comandos_que_so_leem`, `documentos_viram_tabela_com_campos_aninhados`, `endereco_com_senha_codificada` e
  `mongo_de_verdade` (ignorado; rodado contra `mongo:7` no podman). Foto `_JANELA=openquery:banco_mongo`.
  Novidade da 0.5.3: "FeatherQuery lê do MongoDB (coleções, campos aninhados em colunas)".

- **Memo do DBF** (#70, 14/12/2026): `dbf_read::com_memo` lê a coluna M do `.dbt`/`.fpt` de mesmo nome na pasta
  (qualquer caixa): dBase III (blocos de 512 até o `0x1A`), dBase IV (`FF FF 08 00` + tamanho, bloco do cabeçalho),
  FoxPro/Visual FoxPro (bloco nos bytes 6-7 big-endian; ponteiro em ASCII ou 4 bytes). Memo binário (G/P, figura do
  `.fpt`) fica vazio; sem o arquivo de memo a coluna fica vazia como antes. Testes `memo_do_dbase_iii_iv_e_foxpro`,
  `acha_o_memo_ao_lado_em_qualquer_caixa`.

- **DBF no FeatherQuery** (#70, 11/12/2026): `feathersheet-io/src/dbf_read.rs`, leitor próprio sem C (dBase III/IV,
  FoxPro, Clipper, DATASUS): C, N/F, D, L, I, Y, B/O, T; registro `*` apagado fica de fora; página de código pelo byte 29
  (850/437 como 850, 1252; sem marca, UTF-8 se válido senão 1252). Memo (M) vazio e arquivo inteiro na memória
  (`shortcut:`). Obter dados ▸ Arquivo ▸ dBase/FoxPro (DATASUS) e no "Da pasta"; datas com formato Data/Data e hora;
  `.dbc` avisa para descompactar. M exportado: `Odbc.DataSource` com o Microsoft dBase Driver. Teste com
  `feathersheet-io/tests/arquivos/obitos.dbf`. Novidade da 0.5.3: "FeatherQuery lê arquivos DBF (dBase, FoxPro, DATASUS)".

- **Fonte padrão das células é a Calibri** (11/12/2026): a caixa Fonte e Configurações ▸ Letra da grade dizem
  "Calibri" em vez de "Padrão"/"Sem serifa"; `estilos_comuns::familia_da_celula` desenha `sans` como Calibri e, sem
  ela (Linux), Carlito (mesmas medidas), senão a genérica. O valor guardado continua `sans`/sem fonte (arquivo igual).
  Novidade a entrar no `VERSOES` da 0.5.3: "A fonte padrão das células é a Calibri, como no Excel".
- **Menu "Ver" virou "Exibir"** (11/12/2026) no catálogo clássico (`dados/menus.json`), que aparece no modo micro e na
  barra lateral: o mesmo nome da aba da faixa e do Excel. Novidade da 0.5.3: "No modo micro, o menu Exibir tem o nome da aba".

## v0.5.2 — 11/12/2026 (mais rápido e mais fiel ao Excel)

Notas em `docs/planejamento/NOTAS-v0.5.2.md`; pelicano 0.1.37 por tag do GitHub (sem token do crates.io nesta máquina).

- **Regex sem limite de pilha** (11/12/2026): `funcoes/regex.rs` compila a árvore em instruções e retrocede por uma
  pilha `Vec<Volta>` no heap (guarda ponto de retorno e o valor antigo de grupo/contador), sem recursão por caractere.
  Texto de célula inteira (32.767) casa; `LIMITE_DE_PILHA` saiu, `LIMITE_DE_PASSOS` (5 milhões) fica. Repetição
  gulosa de um caractere anda em laço. 100 mil células: e-mail 326→116 ms, CPF 287→81 ms. Auditoria
  (`tests/auditoria_regex.rs`, `regex2`, `regex3`, três rodadas; diferencial contra o Node quando há `node` na máquina):
  grupo dentro de repetição zera a cada volta (`RepEntra` com a faixa de grupos), lookahead quantificado (Anexo B),
  literal obrigatório (`exige`) responde "não casa" sem buscar e o `x*` do começo pula inícios (`.*x` sem casamento em
  32 mil caracteres: "demorada" → 0,4 ms), `^` só tenta a posição inicial. [i] compara como o `Canonicalize` do JS
  (não baixa mais o texto: İ, σ/ς, K Kelvin, ß iguais ao Node; `Regex::new_sem_caixa`). Pilha com entradas de 16 bytes
  e teto `TETO_DA_PILHA` (~64 MB): pior caso em 2 milhões de caracteres 272 → 28–76 MB, sempre "demorada".
- **Abrir `.xlsx` grande mais leve** (11/12/2026): número conferido contra o próprio texto no preparo paralelo,
  fórmula sem `:` pula a busca de interseção legada, mapas de texto com `HasherTexto` barato (`celulas/mapa_chave.rs`,
  limite anotado como `shortcut:`). 1 milhão de linhas: 3,86→3,76 s; auditoria comparou 18 arquivos célula a célula.
- **Coluna inteira em conta de matriz (11/12/2026)**: `FILTRO(A:A;A:A>=x)`, `CLASSIFICAR(A:C)`, `ÚNICO(A:A)`,
  `SOMARPRODUTO((A:A=0)*LIN(A:A))` param na última linha com conteúdo **nas colunas lidas** em vez de dar #NÚM! no teto
  de 5 milhões (`Evaluator::cortar_na_area_usada`, `Sheet::ultima_linha_das_colunas`). Contam literal, fórmula e a área
  derramada de outras fórmulas nessas colunas (as âncoras sujas delas são calculadas antes); a área da própria fórmula
  não conta (senão `CLASSIFICAR(A:A)` crescia a cada recálculo). Todas as faixas grandes da fórmula, inclusive de outra
  aba e de nomes, levam o mesmo corte (o maior; `Evaluator::com_raiz`), e o paralelo corta igual ao preguiçoso
  (`Contexto::ultima_linha_das_colunas` sobre a `Vista`). Diferente do Excel: as vazias depois do fim não entram
  (`LINS(ÚNICO(A:A))` não conta o 0). `shortcut:` faixa de INDIRETO/DESLOC leva só o corte das próprias colunas; mais de
  256 colunas usam a última linha da aba inteira. `avaliar_em` (formatação condicional, validação) vê o derramamento da
  âncora; a janela Avaliar Fórmula usa `avaliar_na_formula_da_celula`. Junto: LINS/COLS de matriz calculada dão o
  tamanho dela; CLASSIFICAR lê a ordem como 1/-1 (o -1 ficava crescente); FILTRO de uma célula filtra (`FILTRO(B1;
  ÉNÚM(B1))` dava #VALOR!). Classificar pelo menu e pela janela: ordem total como no Excel, números < textos < lógicos <
  erros, a vazia sempre no fim (crescente ou decrescente; antes subia no decrescente) — a coluna com número, vazia, `=""`
  e FALSO entrava em pânico no `sort_by` (`ops::comparar_menu`); o ORDER BY do SQL também. Testes:
  `tests/auditoria_coluna_inteira.rs`, `auditoria_coluna_inteira2.rs` (sorteio paralelo × preguiçoso × faixa fixa).

- **Auditoria do lote de 11/12/2026** (pedido do usuário: "não adianta ter um negócio rápido que não funciona"): revisores
  independentes, cada achado provado por teste. Recálculo (`tests/auditoria_recalculo.rs`): PROCV/PROCH/CORRESP
  aproximados com iguais repetidos devolviam o primeiro (o Excel devolve o último: `ultimo_igual` em `fn_lookup.rs`);
  `SOMASE(A5:A3004;"";D1:D3000)` dava 0 no preguiçoso (`Sheet::agregado` cortava pela faixa de critério, agora pela que
  começa mais acima, como o paralelo). Linha do tempo (`feathersheet-io/tests/auditoria_linha_tempo.rs`): regravar
  repetia `NativeTimeline_`/`Slicer_` nos nomes definidos (a leitura não traz mais os nomes dos caches como nomes da
  pasta e o `unico` da gravação conhece os da pasta); datas com fração de segundo davam itens `<d>` repetidos (um item
  por segundo, filtro casado de volta por `casar_datas`); linha do tempo descartada na leitura agora gera aviso de não
  convertido (`tempos_descartados`). Macros: 10 achados (nome definido em `Sum`/`Find`/`.Rows`, `Resume` para rótulo
  anterior, `On Error GoTo 0`, `WorksheetFunction.Round`/erro 1004, `Address(0, 0)`, `FillDown` de 1 linha,
  `NumberFormat "0"` e `"0%"` com milhar), todos consertados: `Resume x` para rótulo anterior vira laço
  `rotulo_x_volta` (outros viram pendência visível, nunca `return` calado); `On Error GoTo 0` desliga por `$ativo` em
  tempo de execução; `On Error GoTo` depois de `Resume Next` religa; `Address` com literal ou expressão (`vba.endRel`);
  nome definido resolvido por `vba.nomeado` em `recorte`/`achar`; `Round` da planilha por `vba.arred` (afasta do zero);
  `WorksheetFunction.X` sem achar lança 1004 (`vba.wf`), `Application.X` devolve o erro; `FillDown` de 1 linha copia a
  de cima; `NumberFormat "0"` vai como código; percentual nunca separa milhar (`style.rs`, vale também para o botão %
  do app: 12345%, como o Excel); `10 / ""` dá o erro 13. Bateria 63/63.

- **Fuzz de fórmulas no motor (11/12/2026)**: `src/fuzz_formulas.rs` (xorshift de semente fixa, sem dependência nova)
  monta fórmulas estranhas com nomes reais pt/en, todo tipo de referência, `1E308`/`-0`, unicode, parênteses
  desbalanceados, LET/LAMBDA aninhados e LAMBDA recursiva sem fim; calcula numa thread de 2 MiB sob o `Teto` de memória
  com `catch_unwind` e vigia de 30 s. 10 mil no `cargo test`, 400 mil no `fuzz_grande` (`#[ignore]`, `FUZZ_SEMENTE`), ~90
  casos à mão em `fuzz_casos_de_borda`. Consertou: SUBSTITUIR que pedia 900 MB (e a ocorrência N que perdia o começo do
  texto); REGEX que estourava a pilha (`LIMITE_DE_PILHA`, depois trocado pela pilha no heap, ver "Regex sem limite de pilha");
  CLASSIFICAR/FILTRO/ÚNICO de `A1:XFD1048576` e `LIN(A:A)` (teto de matriz, #NÚM!); BDV/BD/PGTOJURACUM/HIPERGEOM com laço
  do tamanho do argumento (`MAX_VOLTAS`); DIATRABALHO sem fim; COMBIN/PERMUT; DATA fora de 1900..9999 e partes de data de
  `1E308`; `-1E308` virando `i64::MIN`; SQL partindo caractere acentuado. Na auditoria: DATA passou a somar 1900 aos anos
  0..1899, como o Excel (`DATA(24;1;1)` = 1924; antes dava número negativo). Pendente: `SEQUÊNCIA(32767)` levando ~2 s no derramamento
  (a regex com pilha no heap já entrou).

- **Conversor VBA: divisão por zero e `Resume` no tratador (#199, #200, 11/12/2026)**: `x = 1 / 0` dava Infinity sem
  erro; agora `/` com divisor que não é literal diferente de zero vira `a / (b || vba.div0())` (checagem inline, sem
  chamada quando não há erro), e `\` e `Mod` checam dentro de `vba.divInt`/`vba.mod`: as três dão o erro 11, que o
  `On Error` pega. O `Resume Next` solto era lido como `On Error Resume Next`; virou instrução própria
  (`TipoInstr::Retomar`). Quando o tratador do `On Error GoTo` usa `Resume`, `Resume Next` ou `Resume Rotulo`, ele vira a
  função `$trata` (1 segue, 2 repete, o rótulo, ou nada = sai) e cada instrução simples do trecho protegido, também
  dentro de laços, ganha seu `try`; o `for (;;)` de repetir só aparece com `Resume` sem `Next`. Tratador sem `Resume`
  fica com o `try` único de antes. Release: 1 milhão de divisões 76–83 → 78–85 ms; o mesmo laço sob tratador com
  `Resume Next` 75–82 → 81–87 ms; `Cells` e matriz iguais. Limites (`shortcut:`): `0 / 0` dá 11 (no VBA é 6); erro na
  condição de `If`/laço roda o tratador mas não volta para dentro dela. Bateria 50/50 (novos 47–50). Mora em
  `gerar/expr.rs` (`aritmetico`), `gerar/ajuda.rs` (`div0`) e `gerar/instr.rs` (`com_retomada`, `retomada`).

- **Laço `Cells` das macros 6× mais rápido (11/12/2026)**: `Cells(i, 2) = Cells(i, 1) * 2` em 100 mil linhas caiu de
  1,78 s para 0,30 s (pela matriz `Range.Value`: 0,19 s). O `perf` mostrou o tempo no motor JS, não na pasta, no desfazer
  nem no recálculo: cada `sheet.value(a)`/`sheet.set(a, v)` passava por `range(a)`, que ia à ponte uma vez a mais (`area`)
  e montava um objeto de umas 60 funções para chamar uma. Os atalhos da aba (`value`, `set`, `getRaw`, `read`/`write`,
  `setFormula`, formatos, `copy`, `sort`, `clear*`…) chamam a ponte direto, com o mesmo efeito e o mesmo erro
  (`feathersheet-macros/src/lib.rs`, objeto `sheet` de `__sheet`; só `select` segue por `range`). Medida: teste ignorado
  `tempo_do_laco_em_cells_e_da_matriz` (`feathersheet-vba/tests/bateria.rs`). Limite: `sheet.range(a).value` escrito à
  mão segue com o custo antigo.

- **Recálculo (#142, 11/12/2026)**: exemplo novo `feathersheet-core/examples/medir_recalculo_excel.rs` (1000 produtos;
  PROCV, PROCX, ÍNDICE+CORRESP, soma acumulada e coluna encadeada em cada linha; 1000 SOMASE por produto e
  CONT.SE/SOMASE por região sobre colunas inteiras; CONT.SE e SOMASE por linha). Dois gargalos achados no perf: (1) o
  agregado por critério do cálculo paralelo varria as 100 milhões de linhas de `A:A` (~0,75 s por agregado, em todo
  recálculo); agora para na última linha usada pelo menor `r0` das faixas e as de fora entram como vazias (`com_total`,
  `calculo_paralelo.rs`). (2) PROCV, PROCH e CORRESP liam a tabela célula a célula pelo `get_value`; agora leem a coluna
  de busca pelo `LeitorFaixa`, como o PROCX, e o `posicao_xmatch` compara emprestado (`Cow`). Em 1 milhão de linhas:
  recalcular tudo 8,5 → 4,1 s, mudar um preço 13,2 → 3,5 s, mudar uma quantidade no meio 4,7 → 0,67 s, CONT.SE por linha
  1,7 → 0,96 s. Em 100 mil: 2,6 → 0,41 s e 1,6 s → 66 ms. Pico de memória igual (141 MB e 1,39 GB). Teste
  `coluna_inteira_no_paralelo_igual_ao_preguicoso` (`tests/faixa_lida.rs`). Limites: a busca exata do PROCV ainda varre
  a tabela (um índice mudaria a igualdade de 15 dígitos e gastaria memória); no cálculo preguiçoso o PROCV/CORRESP lê a
  coluna inteira, então fórmula da tabela que lê a própria busca pode dar `#CIRCULAR!` (o PROCX e o Excel já são assim).

- **Bateria de macros VBA do dia a dia (#143, 11/12/2026)**: 46 macros escritas à mão no estilo de fórum e de escritório
  (`crates/feathersheet-vba/tests/bateria/*.bas`) rodam no motor das macros numa pasta montada pelo cabeçalho do próprio
  arquivo (`'@abas`, `'@dados`, `'@texto`) e as células são conferidas contra o que o Excel daria (`'@espera`);
  `'@pendente` marca falha conhecida e o teste avisa quando ela passa a funcionar. Teste
  `bateria_de_macros_vba_do_dia_a_dia`, filtro `BATERIA=nome`. 26 → 44 de 46. O que ela pegou: `Application.Sum/Min/
  CountA/Match/VLookup…` sem `WorksheetFunction`; o 4º argumento do `VLookup` ia invertido (`False` virava busca
  aproximada, valor errado sem erro); `For Each ws In ThisWorkbook.Worksheets` quebrava (`vba.abas` usa
  `wb.sheetNames()`); `Find` em coluna inteira e `Range(…).Find(…) Is Nothing`; `Address(False, False)`;
  `rg.Rows(i)`/`Columns(j)` e `For Each r In rg.Rows` (`vba.fatias`); ler `Rows(n).Hidden` (`getFormat` ganhou
  `rowHidden`/`columnHidden`); `FillDown`/`FillRight` (`vba.preencher`, cópias dobrando o bloco); `Sum(Range("B:B"))`
  passava do teto de 500 mil células (`vba.recorte`, até o fim da área usada); `Dim s As <Enum do projeto>`; `Static`
  (`shortcut:` volta ao inicial a cada execução); `ParamArray`; `CLng("abc")` dá o erro 13; `range("Taxa")` aceita nome
  definido (F1 de `range`); `NumberFormat = "0.00"` vai como código (sem milhar, lido de volta "0.00"; antes virava o
  formato Número `#,##0.00`). Medido em release: 100 mil linhas de `Cells(i, 2) = Cells(i, 1) * 2` levam 1,79 s; pela
  matriz (`Range.Value`), 0,20 s (`tempo_do_laco_em_cells_e_da_matriz`, ignorado). Ficam: divisão por zero sem erro 11
  (#199) e `Resume Next` dentro do tratador do `On Error GoTo` (#200).

- **Linha do tempo no `.xlsx` (#145, 11/12/2026)**: a linha do tempo da dinâmica vai e volta (a segmentação já ia desde
  24/11). Grava (`xlsx_write_segmentacao.rs`): `xl/timelineCaches/timelineCacheK.xml` (`state` com `pivotCacheId` = o
  `x14` da segmentação, `selection` com o período e `filterType="dateBetween"`, ou `unknown` sem período), `xl/timelines/`
  da aba (nível 0–3), o `tsle:timeslicer` no desenho com forma reserva em `mc:Fallback`, o nome `NativeTimeline_<campo>`,
  o `x15:timelineCacheRefs` do livro e o `x15:timelineRefs` da aba; o período vai também como filtro `dateBetween` da
  dinâmica (`<filters>`, `x15:pivotFilter useWholeDay`). Campo de datas no cache: em eixo, itens `<d>`; só na linha do
  tempo, só `minDate`/`maxDate` (uma passada, sem copiar a coluna). Campo que não é data fica sem linha do tempo no
  `.xlsx`. Lê (`segmentacoes::ler_tempo`): vira `linhasTempo` da primeira dinâmica citada. Item `<d>` do cache passa a
  ser lido como serial (antes virava texto ISO e não casava com filtro/itens ocultos de campo de datas). Sai do aviso de
  "não convertido". Arquivo sem linha do tempo não paga nada. Testes `linha_do_tempo_vai_e_volta` e
  `linha_do_tempo_sem_periodo_e_em_campo_que_nao_e_data` (`tests/dinamica_xlsx.rs`); LibreOffice abre e refaz a
  dinâmica (não entende linha do tempo). **Sem Excel para conferir**: o caminho com período (`selection` + `<filters>`
  da dinâmica) é o de maior risco de reparo; se reparar, tirar o `<filters>`. `filterId`/`filterTabId` não vão (fora do
  XSD x15). Novidade para o `VERSOES`: "Linha do tempo da tabela dinâmica vai e volta no .xlsx".

- **Direção após Enter (#196, 10/12/2026, fadi123go)**: Configurações ▸ Planilha ▸ "Mover a seleção após Enter" (Para
  baixo, direita, cima, esquerda; `config.direcao_enter`), como a opção do Excel. `App::passo_enter(contrario)` vale para
  o Enter na grade (Shift+Enter ao contrário), o `EnviarEditor` e o painel Fórmula da barra lateral. A outra parte da
  #196 (Enter abre/quebra linha e Alt+Enter confirma) ficou de fora pelo filtro de pedidos de fora (muda o que quem vem
  do Excel sabe). Teste `enter_anda_para_a_direcao_escolhida`; foto `_JANELA=config:4`.

- **Filtro com a barra lateral e AutoFiltro que acompanha os dados (#194, 10/12/2026, fadi123go)**: (1) o menu da seta do
  filtro (tabela e AutoFiltro), o dos totais e a lista do funil da dinâmica abriam pela conta da faixa (abaixo dela, x da
  grade como x da janela): com a barra lateral caíam por cima dela. `App::origem_da_grade` dá o canto da grade na janela
  nos dois layouts e as quatro contas usam ela. (2) `tabelas::estender_auto_filtro`: ao abrir a seta de um AutoFiltro
  (`soFiltro`), as linhas preenchidas logo abaixo, até a primeira toda vazia, entram na área (sem histórico) e o
  `filtrar` reaplica os critérios. Só estende. Teste `autofiltro_estende_ate_a_primeira_linha_vazia`; foto
  `_FILTRO=menu _LATERAL=formula`. Ficou para o fadi responder: o que é "tabbed filter window" e se o "Intervalo do
  filtro" (#175) sai de vez.

- **Expansão da tabela à moda do Excel (#195, 10/12/2026, fadi123go)**: a tabela já crescia ao digitar logo abaixo ou à
  direita (`tabelas::crescer`); agora (1) à direita, com cabeçalho vazio, escreve `tr!("Coluna")`+N (o `criar` também passou
  a usar a língua do app: "Column1" em inglês); (2) `crescer` devolve `Expansao` (id, área anterior, cabeçalho escrito), o
  `confirmar` guarda em `App::tabela_expansao` e a grade desenha um raio 18×18 à direita da célula digitada
  (`Grade::expansao`, `botao_expansao`); o clique (`Msg::TabelaDesfazerExpansao`) volta a área por `redimensionar` e apaga o
  "ColunaN" se ninguém o mudou. Some na próxima gravação de célula. (3) Botão direito na alça com a seleção no canto de
  baixo à direita da tabela: o "Puxar até" (#181) vira "Puxar tabela até" e redimensiona (`tabela_no_canto`). Fotos:
  `_DIALOGO=tabela_expandida|puxar_tabela`. Teste `tabela_cresce_a_direita_desfaz_pelo_raio_e_puxa_pela_alca`.
  Limite: o raio desfaz direto, sem o menu de uma linha do Excel; Ctrl+Z da digitação não encolhe a tabela.

- **Intervalo editável ao criar tabela e nome à vista (#198, 10/12/2026, fadi123go)**: o diálogo Criar tabela troca o texto
  "Intervalo: A1:C6" por um campo (`tabela_area_texto`, `Msg::TabelaIntervaloCriar`); o `TabelaConfirmar` lê o campo com
  `parse_range_ref` e, inválido, avisa e deixa o diálogo aberto. Design da Tabela ▸ Propriedades mostra o nome acima de
  Renomear (faixa e barra lateral, que usa os mesmos grupos). Redimensionar já existia. Foto:
  `FEATHERSHEET_CAPTURAR_DIALOGO=criar_tabela`. Teste `criar_tabela_usa_o_intervalo_escrito_no_dialogo`. F1 (dados, 4 línguas).

- **Congelava depois de minimizada um tempo (#197, 10/12/2026)**, conserto no pelicano (`app.rs`): (1) `redraw` não
  desenha com a janela minimizada (`is_minimized`) ou de tamanho zero, e o quadro volta inteiro ao restaurar; o pulso de
  1 s (`MonitorPulso`) pedia quadro a uma janela escondida, e no FIFO (X11/EGL) o pedido pode esperar a tela para
  sempre; (2) `Tela::present` pede o quadro da tela antes do `write_texture`: quando falhava (minimizada), a imagem
  inteira ficava na fila do wgpu sem `submit`, ~4 MB por pulso. Wayland não diz se está minimizada (`shortcut:`).
  Provisório: `[patch]` do pelicano local no `crates/feathersheet/Cargo.toml`, trocar pela tag antes de lançar.

## v0.5.1 (08/12/2026): barra lateral completa e arquivos mais seguros

Lançada a pedido ("pode criar um release novo"). Notas em `docs/planejamento/NOTAS-v0.5.1.md`; `VERSOES` com as
novidades nas quatro línguas. O `pacote/gerar.sh` passou a compilar o Linux no contêiner com 8 GB sem swap e 4
núcleos (`MEMORIA`/`NUCLEOS` mudam; com 6 GB o link com LTO foi morto). O que entrou:

- **Auditoria do FeatherQuery (08/12/2026, último item do ciclo de robustez)**: (1) o SQL "só leitura" escrito pela pessoa
  podia gravar no banco: o `um_comando` não conhece `/* */`, `#` do MySQL nem barra invertida, e `SELECT 1 /* ' */;
  COMMIT; DROP TABLE t` passava. PostgreSQL: o `prepare` (que recusa mais de um comando) virou obrigatório, antes o erro
  era jogado fora e o `simple_query` rodava os três. MySQL: `prep` antes do `query_iter`, pelo mesmo motivo. SQL Server
  (que nem precisa de `;`): COMMIT, IMPLICIT_TRANSACTIONS, EXEC e sp_executesql recusados em qualquer lugar do texto,
  até em comentário ou nome de coluna (conservador). (2) JSON com chave diferente em cada registro (2,5 MB) montava 200 mil
  × 200 mil células: teto de 16.384 campos e 50 milhões de células. (3) Senha em `https://usuario:senha@…` ia para a origem
  da aba e para as Fontes recentes: `importador::sem_senha` (token na consulta continua, `shortcut:`). (4) O cofre de
  senhas era lido na thread da janela ao reler o banco (cofre trancado abre pedido): `Evento::SenhaGuardada`, em fundo.
  Testes `sql_escrito_e_um_comando_so` e `json_de_chaves_espalhadas_e_senha_na_url`. Depois, no mesmo dia: a leitura
  inteira da fonte externa (banco com mais de 1000 linhas, arquivo grande) para "Aba atual" ou ao atualizar uma salva
  rodava na thread da janela; agora `ler_fonte_em_fundo` lê em fundo e o `Evento::FonteLida` conclui (teste
  `fonte_externa_na_aba_atual_e_lida_em_fundo`). PostgreSQL lê por cursor (`DECLARE … CURSOR` + `FETCH` de 10 mil, na
  mesma transação só de leitura), e o teto de linhas vale antes de tudo estar na memória: conferido só pela compilação
  (sem PostgreSQL nesta máquina). **Pendente**: SQL Server ainda traz o resultado inteiro (ler em fluxo pede o
  `futures` como dependência direta); "SSL" não confere o certificado (de propósito, como o `sslmode=require`; comentário em `banco.rs`) e o redirecionamento https→http
  da Web passa sem aviso.

- **Auditoria do motor das macros (08/12/2026, ciclo de robustez)**: (1) o aviso de riscos não via `openUrl` (o endereço
  pode levar dados da planilha para fora) nem `deleteSheet` (não volta com Ctrl+Z): dois avisos novos (`Riscos::rede`,
  `Riscos::apaga`), e `__ft` (a chamada de baixo nível das de arquivo) entra em "grava". (2) `resolver_caminho` deixava a
  macro gravar por cima do próprio arquivo aberto e, por subpasta que é atalho, fora da pasta: recusa os dois. (3) Texto
  acima de 32.767 caracteres em `value`/`setFormula` era clonado em cada célula da área (500 mil × 10 MB): erro; no
  `replace`, o texto novo acima disso não troca nada. (4) `copy` de várias áreas (`A:A,B:B,…`) montava as listas de linhas
  antes do teto de 500 mil: o teto vem antes. (5) `tableRange(…, "col:4294967295")` dava a volta no u32. Testes
  `macro_recusa_texto_enorme_copia_gigante_e_coluna_fora_da_tabela` e `caminho_da_macro_nao_cobre_o_arquivo_aberto_nem_sai_da_pasta`.
  **Estrutura dentro da macro**: inserir/excluir linhas, colunas e renomear aba chamam `esquecer_historico`, que
  esvaziava a transação da macro: com pergunta Sim/Não (`confirm`) a macro rodava de novo e excluía duas vezes, erro
  depois disso não desfazia e a execução não tinha Ctrl+Z. Agora a macro cujo código tem `insert`, `delete` ou `rename`
  (`feathersheet_macros::pede_foto_da_pasta`) tira foto da pasta antes (`foto_macro`, nos dois executores: `macro_dialogo.rs` e
  `em_fundo.rs`); no erro ou na pergunta a foto é devolvida (`devolver_foto_da_estrutura`), no sucesso vira o Ctrl+Z.
  A foto vale também para a macro que usa `wb.sheet`/`addSheet` (mexe em outra aba): o que entrou nos históricos
  depois da foto sai ao guardá-la, então a execução inteira, em todas as abas, é um Ctrl+Z. Testes
  `macro_que_exclui_linha_e_pergunta_exclui_uma_vez_e_se_desfaz` e `macro_em_duas_abas_se_desfaz_com_um_ctrl_z`.
  O `sheet_macro` (executar) do MCP usa a mesma foto (`voltar_da_estrutura` no `Hospede`): "as escritas desta
  execução foram revertidas" agora vale também para a linha excluída antes do erro. Teste
  `macro_do_mcp_que_exclui_e_falha_devolve_a_linha`.

- **Auditoria das ferramentas do MCP (08/12/2026, ciclo de robustez)**: (1) `sheet_escrever`/`sheet_dividir` além de XFD
  gravavam na linha de baixo (a chave é linha*16384+coluna; "b" em XFE1 caía em A2): agora recusam, como o `copiar`.
  (2) `sheet_ver` com `A:A` montava 100 milhões de linhas antes do teto de pixels: até 1000×200. (3) `sheet_aba excluir`
  ignorava a recusa da última aba visível e dizia "Ctrl+Z desfaz" (aba excluída não volta). (4) `sheet_limpar` sem teto:
  `MAX_ESCREVER`. (5) Prévia do `sheet_consulta` sem limite de largura: 40 colunas, cabeçalho encurtado. (6) Fonte
  `{"arquivo"}` ao vivo roda na thread da janela: acima de 20 MB recusa (`shortcut:`). Teste
  `escrever_alem_de_xfd_e_recusado_sem_tocar_em_a2`. (7) `sheet_estrutura` (inserir/excluir) ao vivo só esquecia o
  histórico: agora `Hospede::antes_da_estrutura`/`depois_da_estrutura` (padrão vazio; no app, `foto_antes_da_estrutura`/
  `guardar_foto_da_estrutura`, como o botão da faixa) e um Ctrl+Z desfaz. Teste `estrutura_pelo_mcp_se_desfaz_com_ctrl_z`.

- **Auditoria do gravador de `.xlsx` (08/12/2026, item do ciclo de robustez)**: (1) célula derramada (SEQUÊNCIA etc.)
  com estilo passava `None` ao `xf`, que guarda por índice: todas as células com aquele estilo saíam sem ele; e o leitor
  pulava a célula derramada inteira, formatação junto (agora lê só o estilo). (2) Fórmula de matriz antiga levava
  `cm="1"` sem `xl/metadata.xml` (o `ha_metadata` só olhava derrames): agora vale `TextosCompartilhados::usou_cm`.
  (3) Estilo da aba + largura na coluna A gravava `<col min="1" max="1">` duas vezes. (4) U+FFFE/U+FFFF iam crus ao
  XML (inválido): no texto da célula viram `_xFFFE_`. (5) Lista de validação escrita com mais de 255 caracteres ou item
  com vírgula: o Excel apagava a regra ao reparar; agora fica de fora do `.xlsx` e vai para o diário (`lista_excel`,
  `shortcut:` para gravar numa área oculta). Teste `auditoria_do_gravador_de_08_12`. Renomear tabela usa o
  `nomes_ui::validar_nome` (recusa `ABC1`, `R1C1`, `C`, que o Excel recusa ao abrir). Fórmula com mais de 8.192
  caracteres (o Excel a apaga ao abrir) vai só com o valor e uma nota no diário (`FORMULAS_LONGAS`; a empacotada não é
  medida, `shortcut:`). Nome de aba que o Excel recusa (mais
  de 31 caracteres, `[ ] * ? / \ :`, repetido sem diferença de maiúsculas) vindo de `.fshz` antigo ou do `.xlsb`: o
  `cabe_no_excel` dá erro pedindo para renomear (o `criar_aba` do motor continua aceitando tudo; seis testes do `io`
  criavam "Planilha1" duas vezes e passaram a usar `Workbook::vazia`).

- **Nome de coluna com `[`, `]`, `#` ou `'` na referência estruturada (08/12/2026, sobra da bateria de 30/11)**: o Excel
  protege esses caracteres com `'` (`Vendas[Preço'[R$']]`, `T[O''Brien '#1]`). O `achar_fechamento_colchete` do
  tokenizador e o laço de colchetes do leitor de `.xlsx` (`xlsx_read/formula.rs`) pulam o caractere protegido, e o
  `resolver_estruturada` tira o `'` antes de comparar com o cabeçalho. Testes `coluna_com_colchete_e_aspas_simples_no_nome`
  e `esta_linha_da_tabela_ida_e_volta`. Limite: o Total da tabela (`tabelas/totais.rs`) continua usando A1 para cabeçalho
  com esses caracteres.

- **‹ aba ativa › na linha do alto da barra lateral (07/12/2026, desenho do fadi123go na #177 "the name of the active sheet,
  back and forth buttons")**: no começo da linha fx da lateral, as setas (`atalhos_teclado::aba_vizinha`, as mesmas do
  Ctrl+PageUp/PageDown, só abas visíveis, apagadas na ponta) e o nome da aba ativa (com "…"), que abre o painel Abas. As abas das
  pastas abertas (WPS) ficaram como a outra opção que ele deu: cada pasta na sua janela (botão Novo, #193).

- **Mover aba para outro arquivo (07/12/2026, #177 "copy or move a sheet to another workbook")**: o `copiar_aba.rs` (que já
  copiava) ganhou o mover: `Evento::Escolher(novo, mover)`; no `Pronto` com sucesso, a aba sai daqui pelo id (a ativa pode ter
  mudado) reaproveitando `RemoverAbaConfirmada`; com erro, fica. Na lateral, "Copiar para…" e "Mover para…" nas ações da aba; no
  botão direito da aba, "Mover aba para outro arquivo…". Destino aberto em outra janela é recusado
  (`vinculos::canal::aberto_em_outra_janela`, pelo registro de abertos dos vínculos; arquivo nunca salvo não se registra). Cada
  pasta tem a sua janela, então não há a lista de pastas abertas do Excel. Teste `mover_exclui_a_aba_daqui_so_depois_de_gravar`.

- **Excluir o grupo com as abas (07/12/2026, #177 "delete a group along with its sheets")**: na caixa do lápis do grupo, embaixo
  de OK/Cancelar, "Excluir o grupo com as abas" (`EventoAbas::ExcluirComAbas`) abre o aviso (`excluir_aba.rs`, mesmo diálogo do
  "Excluir aba"); confirmado, apaga de trás para a frente reaproveitando `Msg::RemoverAbaConfirmada`. A última aba visível não sai
  e fica solta. Não entra no Ctrl+Z (igual ao "Excluir aba"). Teste em `painel_abas_cria_renomeia_e_desfaz_grupos`.

- **Guias de contexto na barra lateral (07/12/2026, #177 "context tools … like picture tools and design tables")**:
  `contextos_laterais` (as mesmas condições das abas de contexto da faixa: tabela, dinâmica, minigráfico, forma) põe ícones a mais
  no trilho, depois de um separador; `AbaLateral::Contexto(AbaFaixa)` desenha os grupos da faixa um embaixo do outro
  (`montar_grupos_de(aba)`, o antigo `montar_grupos_faixa` agora com a aba como parâmetro; grupo largo rola de lado). Sumindo o
  objeto, o painel avisa para selecionar um. Foto: `FEATHERSHEET_CAPTURAR_LATERAL=tabela`. Teste
  `tabela_selecionada_poe_o_design_da_tabela_no_trilho`. Imagem e gráfico não têm aba de contexto na faixa: ficam de fora.

- **Painel Fórmula editável (07/12/2026, desenho do fadi123go na #177)**: o cartão "Fórmula de A1" virou um `text_editor` próprio
  (`App::painel_fx`) já aberto em várias linhas, com ← ↓ ↑ → (`Msg::PainelFxConfirmar(dr, dc)`: confirma e anda) e ✕ (`Cancelar`);
  Enter confirma e desce, Alt+Enter quebra a linha, Esc cancela. Digitar nele segue o caminho do fx (`PainelFxMudou` →
  `Msg::Editar`). O texto acompanha `edicao` com `Content::set_text` no desenho, só quando difere (digitando no painel os dois já
  são iguais e o cursor não pula). A estrutura por níveis ficou num cartão à parte, só com função aninhada. As setas usam
  `icone_traco` ("arrow-down" na faixa é o Preencher colorido). Teste `painel_formula_edita_a_celula_e_as_setas_confirmam_andando`.

- **Barra lateral com os comandos da faixa (07/12/2026, #177 "the side bar tabs do not contain all the options found in the
  ribbon")**: comparação `abas` × `menus` do menus.json; entraram nos menus clássicos (e, por eles, na lateral) Pincel, Preencher,
  AutoSoma, Link, casas decimais (Número), Bordas prontas (`setBorders`, na lateral uma fileira de ícones de `menu_bordas::icone_borda`,
  `cartao_bordas`), Ocultar e reexibir, Cor do texto e Cor de preenchimento (`corTexto`/`corFundo`, amostras na lateral;
  `edicao_formatacao::CORES_RAPIDAS` é a tabela única com a faixa), Validação de dados, Perfil da coluna e Atualizar vínculos
  (só com vínculo externo). O item "OpenQuery…" do menu Dados virou "FeatherQuery…" (regra 9). Ficou de fora "Faixas alternadas"
  (`toggleFaixas` não tinha ação; Cores alternadas já está no Formatar). Faltam as guias de contexto (imagem, tabela, gráfico).

- **Caixa Fonte com busca (07/12/2026)**: com centenas de fontes, a lista virou `pelicano::combo_box` (`faixa_caixa_fonte`, na faixa
  e no cartão Tamanho da fonte da lateral): digitar filtra sem acento nem maiúsculas, Enter aplica. `OpcaoFonte` mostra o nome
  na língua e manda o português. Limite: a caixa com busca não tem a seta de lista que as outras têm.

- **Caixa Tamanho mostra o tamanho fora da lista (07/12/2026)**: célula de `.xlsx` com 14 pt vira 19 px no motor e a caixa da
  faixa ficava com a dica "Tamanho" (19 não está em `TAMANHOS`). `faixa_nativa::rotulo_tamanho` dá o texto de 6 a 96. Limite:
  a faixa mostra px e o Excel pt (o mesmo 14 pt aparece 19 aqui); trocar a unidade é decisão maior, fica anotado.

- **Novo abre outra janela (07/12/2026, #193, fadi123go na #177 "create new workbook does not work")**: `Msg::NovaPasta` (ícone
  da barra de título, menu Novo, Ctrl+N, `newWorkbook` do menus.json) abre outro processo com `--nova-pasta`, que nasce já na
  pasta em branco (sem tela inicial); a pasta aberta fica como está, como no Excel. Na tela inicial e nos testes continua
  `Msg::Novo` (troca na mesma janela; os testes e o `Workbook_BeforeClose` usam ele). O filho nasce sem `FEATHERSHEET_CAPTURAR*`
  e `PELICANO_*`: com o roteiro herdado, cada janela abria outra sem fim.

- **Painéis Fórmula e Abas de volta na barra lateral (07/12/2026, #177, fadi123go: "I am sad you removed the functions tab and
  the sheets tab")**: refeitos no desenho dos cartões. `AbaLateral::Formula` = cartão "Fórmula de A1" (`formula_indentada`, um
  argumento por linha) + cartão Funções (`catalogo_de_funcoes`). `AbaLateral::Abas` (`painel_abas`, estado em `EstadoAbas`): soltas
  num cartão, cada grupo no seu (pasta, contagem, seta recolhe, lápis/botão direito = renomear ou excluir, as abas ficam); a seta
  da aba (ou botão direito) abre ali as ações (Renomear, Duplicar, Ocultar, Excluir, cor, grupo em botões). Grupo novo nasce vazio,
  como ele pediu; limite: grupo sem aba vive só na sessão (o `.fshz` guarda o grupo em cada aba). Ficaram de fora "Agrupar por
  letra", subgrupo pela `/` (o texto aparece inteiro) e Pastas abertas. Foto: `FEATHERSHEET_CAPTURAR_LATERAL=formula|abas`.
  Teste `painel_abas_cria_renomeia_e_desfaz_grupos`.
- **Todas as fontes do computador (07/12/2026)**: a lista das famílias instaladas vem do pelicano (`pelicano::system_fonts`, nova
  na 0.1.36: o banco que a primeira janela já carregou para desenhar, sem segunda leitura; vazio antes dela). A grade e o editor
  desenham pelo nome instalado (`estilos_comuns::familia_da_celula`, primeira da lista CSS, sem diferenciar maiúsculas, busca sem
  alocar); sem a fonte, a genérica de antes (sans/serif/mono). A lista Fonte da faixa e do cartão Tamanho da fonte da lateral =
  as 8 fixas + as instaladas (`faixa_nativa::fontes`); escolher grava o nome puro, como o Excel. Foto da faixa sem mexer na
  preferência: `FEATHERSHEET_CAPTURAR_LATERAL=nao`.
- **Barra do dropdown arrastável (07/12/2026, pelicano 0.1.36)**: no `pick_list` e no `combo_box`, os 12 px da direita do menu
  aberto são a barra (`na_barra`): apertar rola em vez de escolher e arrastar segue o mouse (`rolagem_da_barra`). Antes o clique
  ali escolhia o item embaixo e fechava. Teste `dropdown_rola_arrastando_a_barra_sem_escolher` (pelicano). O app já usa a
  0.1.36 do crates.io.

- **10 primeiros/últimos itens na janela (04/12/2026)**: `TipoCondicional::Primeiros|Ultimos` (menu Condicional e `realcar:top10|bottom10`
  no menus.json); viram `=ORDEM(B1;$B$1:$B$5)<=N` (`;1` para os últimos), como a leitura do `top10`. Uma área só. Limite: ao
  editar volta como "Fórmula personalizada" e o `.xlsx` recebe `expression`. Teste `primeiros_e_ultimos_itens_pintam_os_n_da_ponta`.

- **Barra de dados com negativos (04/12/2026)**: `BarPaint::axis` (posição do zero quando há negativos); a grade desenha o eixo
  tracejado. `.xlsx`: `negativeFillColor` lido do x14 pelo `<x14:id>` da regra clássica e gravado (`xlsx_write_condicional::ext_da_aba`,
  só para barra com cor negativa; entra no mesmo `extLst` dos minigráficos). Foto: `FEATHERSHEET_CAPTURAR_JANELA=barras_negativas`.

- **Parar se verdadeiro (04/12/2026)**: `CellCondition::stop` (só regras de célula/fórmula, como no Excel; fica fora do JSON quando
  falso). `format_for` para na regra que bate. `.xlsx`: `stopIfTrue` lido e gravado. Janela: chave abaixo dos efeitos de texto.
  Teste `parar_se_verdadeiro_corta_as_regras_de_baixo` e ida e volta em `condicional_xlsx`.

- **Conjuntos de ícones (04/12/2026)**: `rules::Condition::IconSet` (`IconSetCondition`: nome do Excel, limites `IconPoint` do 2º
  ícone em diante, `reverse`, `hide_value`; `padrao` = partes iguais em %) e `CellFormat::icon`. Desenho em
  `icones_condicionais.rs` (uma geometria 16×16 para a grade e o SVG da janela). `.xlsx`: `<iconSet>` clássico lido e gravado;
  x14 (3Stars, 3Triangles, 5Boxes) lido e contado como não convertido. Janela: tipo "Conjunto de ícones" (estilo, inverter, só o
  ícone); menu Condicional ▸ Conjuntos de ícones. Fotos: `FEATHERSHEET_CAPTURAR_JANELA=icones_grade|condicional_icones`.
  Limites: texto à esquerda passa por cima do ícone (`shortcut:` na grade); limites só editáveis pelo arquivo.

- **Janela Classificar com cor e lista (04/12/2026)**: `classificar::Nivel` ganhou `criterio` (`CriterioOrdem`); "Classificar em"
  escolhe Valores, Cor da célula ou Cor da fonte (amostras da coluna, `filtro::cores_da_coluna`, até 100 mil linhas; Ordem vira
  Em cima/Embaixo); a Ordem oferece as listas prontas e as do usuário (`listas_de_ordem`). Só valor: `ops::planejar_ordenacao_com`
  como antes; com cor ou lista: `ordenacao_ext::planejar_por_linhas` com o valor calculado da pasta. Um Ctrl+Z. Teste
  `nivel_por_cor_e_por_lista_na_janela`; foto `FEATHERSHEET_CAPTURAR_DIALOGO=classificar_cor`. Falta: por ícone.

- **Texto que começa por U+0003 (04/12/2026)**: `data_table::id_do_texto` põe a `MARCA_TEXTO` também na frente de texto que já
  começa por ela (a leitura tira uma). Bateria de `.xlsx`: 956/956 (as duas falhas eram `optimize06` e `shared_strings01`).

- **Retorno do fadi123go na #177 (04/12/2026)**: a pena da barra de título abre o Menu (`cromo::barra_editor_menu`, feather-ui
  v0.3.18); Alt+Q põe o cursor em Pesquisar comandos, como no Excel (`ID_BUSCA_COMANDOS`, atalho `pesquisarComandos`; o
  Ctrl+K continua Inserir link); o trilho da barra lateral mostra o nome embaixo de cada ícone (`TRILHO` 52 → 68).
  Recusados por decisão do usuário: abas de pastas como no WPS (prefere uma janela por pasta) e barra de status em cima.

- **Sem os botões $A$1/$A1/A$1 na barra fx (04/12/2026)**: o usuário pediu para limpar; fixar referência fica no F4,
  como no Excel. Saíram `botao_travas`, `Msg::TipoTrava`/`TrocarTravas` e a linha da Ajuda F1 nas quatro línguas.

## v0.5.0 (04/12/2026): fórmulas como no Excel 365

Notas da release: `docs/planejamento/NOTAS-v0.5.0.md`. Medição do dia (Planilha Pesada, mediana de 3, intercalado): 0.4.2 5,20 s e pico 843 MB; 0.5.0 5,30 s e pico 774 MB, resultados iguais. O que entrou:

- **F12 ▸ Métricas por aba (04/12/2026)**: uma linha por aba, como Revisão ▸ Estatísticas da pasta do Excel: células,
  fórmulas (empacotadas + avulsas) e a última célula (Ctrl+End). `monitor::linhas_por_aba`; teste
  `metricas_dizem_celulas_formulas_e_ultima_celula_de_cada_aba`.
- **Filtros de data Antes de, Depois de e Entre… (04/12/2026)**: no topo de Filtros de data (e Entre… também em Filtros de
  número e em Filtrar por condição). Abrem a janela de condição, que já lia a data digitada; Entre… tem um segundo campo
  (`filtro_extra::Estado::criterio_ate`, `Acao::CriterioAte`) e vira `{"op":"e","val":[">=a","<=b"]}` (o `Criterio::Duas`,
  que vai e volta no `.xlsx` como `customFilters and="1"`), com os valores em qualquer ordem. Voltar leva ao submenu de
  data. Teste `filtros_de_data_antes_depois_e_entre`; Ajuda F1 (Tabelas) nas quatro línguas.
- **Classificar pelas listas da pessoa (04/12/2026)**: a seta da coluna ▸ Classificar por lista mostra, depois das
  prontas, as listas de Configurações ▸ Listas personalizadas da alça (`ordenacao_ext::listas_do_usuario`), como no
  Excel, que usa a mesma lista para a alça e para classificar. Ajuda F1 (alça) nas quatro línguas.
- **`=CONSULTA("nome")` (04/12/2026)**: `FEATHERQUERY` em inglês (es `CONSULTA`, fr `REQUETE`; fora do Excel)
  derrama o resultado de uma consulta salva do FeatherQuery, com o cabeçalho. `fn_info::fn_featherquery` pergunta
  `consulta:NOME` no `Assincronos`; o pulso da `web_ui` roda `resultado_da_salva` (na thread da janela, como o
  Atualizar tudo; `shortcut` anotado) e não espera o "Ativar conteúdo" (a fonte é a pasta ou a cópia guardada).
  Renova quando os metadados das consultas mudam (`registro::aplicar_gravacao`) e no Atualizar tudo
  (`registro::esquecer_respostas`). Teste `consulta_na_formula_derrama_e_renova_no_atualizar_tudo`.
- **Correções da barra lateral (03/12/2026)**: (1) `Msg::AjudaAbrirSecao` com a Ajuda já aberta fecha e reabre a janela
  (o `WindowCmd::Focus` no Wayland só pisca na barra; a seção mudava na Ajuda escondida atrás). (2) O
  menu da aba (botão direito) descontava a barra lateral: o mouse vem em coordenadas da janela e o menu é desenhado no
  corpo (`largura_da_lateral`, teste em `cores_aba.rs`). (3) Travas da barra fx (#178): o botão A1 e a lista viraram três
  botões colados `$A$1 | $A1 | A$1` (`botao_travas`); clicar no aceso volta ao relativo.
- **Exportar .parquet (03/12/2026)**: `feathersheet-io/src/parquet_write.rs` (`gravar_parquet`, a aba atual): linha 1 =
  nomes (vazio → "Coluna N", repetido → `_2`), tipo por coluna (Int64, Float64, Date32, Timestamp ms, Boolean, Utf8;
  vazio/erro = nulo), Snappy, lotes de 65.536 linhas, gravação atômica. App: `Msg::ExportarParquet`,
  `Exportacao::Parquet` (fora da thread da janela), Arquivo ▸ Exportar ▸ Aba atual (.parquet) e cartão no Menu. A
  leitura passou a marcar Date32/Date64 como data e Timestamp como data e hora. Teste `ida_e_volta_mantem_tipos_e_valores`.
- **Barra lateral: Alinhamento e fonte (03/12/2026)**: `cartao_especial` desenha o Alinhamento em ícones (o atual
  marcado) e o Tamanho da fonte em slider 6–72 (`Msg::FonteArrastar`: com a aba sem outra mudança, cada passo desfaz o
  anterior, então o arrasto é um Ctrl+Z só). Na barra lateral o cartão Função (o submenu com
  "Todas as funções", `abre_catalogo`) é o catálogo da faixa: categoria, busca e a lista inteira, clique insere
  (`catalogo_de_funcoes`); Shift+F3 abre o Inserir com esse cartão desenrolado (`cartao_do_catalogo`).
- **Dicas de tecla, como no Excel (03/12/2026)**: `app/dicas_tecla.rs`. Alt apertado e solto sem outra tecla
  (`dicas.alt_sozinho`, ligado em `processar_teclado` e lido no `TeclaLiberada`) mostra selos nas abas da faixa (letras
  do Excel: C, T, J, P, U, S, R, K; L Macros, E Ferramentas, JT/JD/JM/JF contextuais, A = Menu; em inglês H, N, M, A, W, F) ou
  no trilho da barra lateral. A letra abre a aba e `entrar_comandos` monta a faixa (ou o painel) uma vez com
  `dicas.coleta` ligada para anotar os botões (`com_dica` nos ajudantes `faixa_pequeno/grande/icone…` e nos itens do
  painel); `atribuir` dá as letras (inicial única sozinha, repetida ganha segunda letra; nenhuma é começo de outra).
  Esc volta um nível; outra tecla fecha. Botões montados à mão (Colar, cores, bordas) ainda sem selo.
- **Grade limitada rola para baixo (03/12/2026)**: `crescer_grade_ate_o_pe` no `RolarNaGrade`/`Rolar` para baixo:
  a grade cresce até o pé da tela (antes a rolagem mostrava só vazio). Subir não encolhe.
- **Atalhos numa tabela só (03/12/2026)**: `app/atalhos_teclado.rs` (`ATALHOS`: id, nome, grupo, padrão do Excel e
  variantes como Ctrl+2 para negrito, que valem enquanto o padrão não foi trocado). O teclado
  (`despacho_teclado`, sem o `match` fixo de antes), Configurações ▸ Atalhos (por grupo, todos trocáveis; antes eram
  7) e a Ajuda F1 (`ajuda_atalhos`: fixos + um tópico por grupo) leem dali. Novos: Ctrl+; e Ctrl+Shift+: (data/hora
  no fuso, `InserirSimbolo`), Ctrl+9/0 e Ctrl+Shift+(/) (ocultar/reexibir), Ctrl+K, Shift+F2, Ctrl+5, Ctrl+2/3/4,
  Ctrl+Shift+~ ! # @ (formatos), Ctrl+Shift+& e _ (bordas), Alt+; Ctrl+Shift+O Ctrl+[ Ctrl+] (`ir_para::Evento::Direto`,
  sem abrir a janela), Ctrl+W/Ctrl+F4, Ctrl+F2, Ctrl+Alt+L, Alt+F1, Shift+F3, Ctrl+F3, Ctrl+Shift+F3, Ctrl+L,
  Alt+Shift+F1, Shift+F5, Ctrl+F12, Shift+F12. `atalho_valido`: Ctrl/Alt ou tecla F; F1, Ctrl+F1 e F12 da suíte.
  Teste `todo_atalho_tem_comando_e_nenhuma_combinacao_se_repete`.
- **Barra lateral mais limpa (03/12/2026, crítica do fadi123go na #192 "parece protótipo")**: a barra fx volta para
  cima da grade (no corpo, ao lado do painel), com Copiar/Colar na frente e a pesquisa no fim; some a segunda linha do
  alto (Menu vira o 1º ícone do trilho, Imprimir fica no Arquivo e no Ctrl+P). Trilho com ícones numa cor só, o ativo
  numa caixa na cor de destaque; o painel Fórmula/Estrutura saiu (`formula_indentada`, `Msg::ExpandirFx`), a pedido do
  usuário. Menus em cartões, no desenho do usuário (painel de tarefas do Office): `cartoes_do_menu` — os primeiros
  comandos com atalho e ícone viram botões grandes (Ações rápidas, até 4), cada submenu um cartão com título e seta
  (recolhe; nos cartões `lateral_expandidos` guarda os recolhidos), itens soltos seguidos num cartão sem título;
  opções curtas (Tema, Mesclar) lado a lado (`opcoes_lado_a_lado`). O exemplo do rótulo ("Número  1.234,56", dois
  espaços) vai à direita, em cinza. O Menu principal abre colado ao trilho. Abas de volta ao rodapé e o painel Abas
  saiu, a pedido do usuário (com ele a caixa de grupos de abas #179 e Pastas abertas; o `grupo` continua no `.fshz`,
  só sem tela para mudar); `texto_celula_abas` volta ao normal. O autocompletar do fx desloca 74 px na lateral.
- **Contorno da seleção na grade limitada (03/12/2026)**: coluna inteira desenhava o contorno azul até o pé da tela,
  abaixo do "+". `Grade::no_limite` corta a área no fim da grade (contorno e tracejado do Ctrl+C); assert em
  `grade_limitada_nao_tem_borda_depois_do_fim`.
- **Correções da auditoria de 02/12/2026**: (1) Ctrl+S não grava por cima de quem salvou o arquivo depois que ele
  foi aberto aqui: `App::assinatura_disco` (data e tamanho ao abrir/salvar/renomear), `arquivo_mudou_no_disco`; o
  Ctrl+S pede "Salvar como" (o mesmo arquivo confirma) e o salvamento automático espera. Teste
  `ctrl_s_nao_grava_por_cima_de_quem_salvou_depois`. (2) Pasta com senha tem cópia de recuperação, cifrada com a mesma
  senha (`gravar_retrato`); teste `pasta_com_senha_tem_copia_cifrada`. (3) PROCX digitado em inglês (XLOOKUP) de várias
  colunas derrama: `functions::eh_procx` (o `canonical` só traduz apelido). (4) Rodapé e Estatísticas com os
  separadores da língua (`barra_status::numero_com`; uma `agrupar` só). (5) Cálculo: `functions::bandeiras` (uma busca
  por nome em vez de uma por lista), mapas de nomes com FNV em vez de SipHash, o avaliador não copia o nome nem consulta
  `env` vazio a cada função. (6) `medir_recalculo` mede `SEERRO(PROCV)` e `SE(NÚM.CARACT)`. De quebra: o teste que troca
  a língua para francês (`espaco_comum_nao_e_milhar…`) foi para `tests/espaco_nao_e_milhar.rs` (fazia testes de moeda
  e milhar falharem de vez em quando).
- **Pioras desde a v0.4.2 achadas pela bancada (02/12/2026)**: bancada v0.4.2 × agora (exemplos `medir_*`,
  planilhas de loteria, 2026_03, 4M-EA, alternadas na mesma máquina). Duas pioras, ambas do 4babab7 (funções de uma
  célula derramando): (1) `levanta_por_item` perguntado em toda chamada de função passava por `canonical`, busca
  linear nos 578 apelidos com maiúscula alocada: cálculo da 2026_03 (82,6 mi de fórmulas) 35 → 52 s. Agora
  `canonical` é um mapa montado uma vez e `maiusculas` não aloca quando o nome já vem assim. (2) `maybe_matrix`
  contava intervalo largo em qualquer lugar da fórmula; com o SEERRO na lista dos que levantam,
  `=SEERRO(PROCH(C2;$C1:$Q1;1;0);"-")` virava "matriz": fora da coluna empacotada (LOFA_SORTEIOS 196 → 260 MB) e no
  caminho lento. Agora `espalha` só desce por contas e funções que levantam. LOFA_SORTEIOS: 130 MB. Teste
  `intervalo_consumido_por_outra_funcao_nao_derrama`. O resto da bancada ficou igual à v0.4.2.
- **`@` digitado, a interseção implícita (02/12/2026)**: `=@A1:A10` pega o valor da mesma linha (ou coluna); de
  matriz, o primeiro. O tokenizador dá `@` como operador (o `[@Coluna]` das tabelas é tratado antes, no `[`), o parser
  faz `SINGLE(operando)` só do operando (`=@A1:A3*2` é `SINGLE(A1:A3)*2`). `.xlsx`: grava `_xlfn.SINGLE(x)` em volta
  só do operando (`xlsx_write::fim_do_operando`: referência/intervalo com `#`, nome ou chamada); ao abrir **não** vira
  `@` de volta (o SINGLE das fórmulas antigas pode cobrir uma conta inteira). Teste `tests/arroba_implicita.rs`.
  De quebra: o nó de `A1#`/`@` montado dentro de `parse_postfix` aumentou o quadro da pilha e o teste do teto
  (`aninhamento_e_tamanho_tem_teto`, 100 mil parênteses) estourava a pilha no debug desde o commit do `A1#`; a
  montagem foi para `chamada_de` (`#[inline(never)]`, fora da recursão). Ajuda F1 e novidade nas quatro línguas.
- **`A1#`, a referência à matriz derramada (02/12/2026)**: faltava para o tema da 0.5.0 (`=SOMA(A1#)` dava #NOME?).
  O tokenizador dá `#` sozinho logo depois de uma referência (sem letra em seguida, então `#N/D` continua literal), o
  parser vira `ANCHORARRAY(A1)`, função que devolve referência (`fn_referencia::ancora_area`, como DESLOC) pela
  `EvalContext::area_derramada` (calcula a âncora antes; célula que não é âncora dá #REF!; no cálculo paralelo,
  `falhar` e o série responde). Está em `DINAMICAS` (derrama sozinha) e nas voláteis (`shortcut:` em
  `sheet_deps.rs`). `.xlsx`: grava `_xlfn.ANCHORARRAY(A1)` e lê de volta como `A1#`. Teste
  `tests/area_derramada_ref.rs` (soma, LINS, derrama de novo, cresce, outra aba, #REF!). Ajuda F1 (matrizes) e
  novidade nas quatro línguas. De quebra (#190): literal de erro digitado na língua (`#N/D`, `#VALOR!`) ia para o
  `.xlsx` sem tradução; agora sai o código do Excel. Falta do 365: `@` digitado (o SINGLE existe) e `A:.A`.
- **Preto e branco, na impressão (02/12/2026)**: `ConfigPagina::preto_e_branco` / `PaginaAba::preto_e_branco` (o
  `blackAndWhite` do `pageSetup`, ida e volta). No PDF e na prévia, sem cor de fundo; texto e bordas na cor padrão.
  Caixa em Opções de Exibição da janela Imprimir; foto conferida. Testes `erros_de_celula_como_vao_no_page_setup` e
  `le_a_pagina_do_excel` ampliados. Ajuda F1 e novidade nas quatro línguas.
- **Erros de célula como, na impressão (02/12/2026)**: o "Erros de célula como" do Configurar Página do Excel.
  Motor `impressao::ErrosComo` (exibidos, em branco, `--`, `#N/D`) em `ConfigPagina::erros`; `PaginaAba::erros`
  guarda o código do `.xlsx` (`blank`, `dash`, `NA`) e vai no `errors` do `pageSetup`, ida e volta. No PDF e na
  prévia, o erro sai trocado (`impressao_pdf::celula`). De quebra, o erro impresso sai na língua da interface
  (`na_lingua`, como a grade); antes era o código em inglês. Janela Imprimir: lista em Opções de Exibição, guardada
  na aba como os outros textos. Captura nova `FEATHERSHEET_CAPTURAR_JANELA=imprimir`; foto conferida. Testes
  `erros_de_celula_como_vao_no_page_setup`, `le_a_pagina_do_excel`. Ajuda F1 (impressão) e novidade nas quatro línguas.
- **Teste de CSV de 12 min para 75 s, e um custo achado no motor (02/12/2026)**: `por_colunas_igual_a_celula_a_celula`
  (io) tinha passado de 760 s na suíte (433 s já antes do c8df9d9; a suíte inteira levava 107 s em algum momento).
  `perf`: a referência grava célula por célula, e cada gravação numa aba com fórmulas faz `sujar_cascata_de` →
  `columns_in_use()` (monta e copia a lista de padrões, `to_vec` de `PatternRef`/`FaixaPadrao`) e percorre todos os
  padrões: custo por escrita proporcional ao número de padrões. As 66 mil linhas agora têm fórmula só nas primeiras
  3 mil (`gerar_com`), e a fronteira do bloco continua coberta. **Para a #142:** macro que grava célula por célula
  numa aba com muitos padrões de fórmula paga o mesmo. Primeiro passo, feito: `pattern_refs`/`pattern_faixas` em
  `Arc<[…]>` (copiar não aloca) e `esta_linha` calculado quando o padrão nasce (`pattern_esta_linha`; antes era um
  `contains("[@")` no texto a cada escrita, ~25% do tempo no `perf`). Testes de CSV 75 s → 43 s em debug. Segundo
  passo: `FormulaTable::usos()` guarda a lista montada (`Arc<Vec<ColumnUse>>`) até um padrão entrar ou sair de uma
  coluna (`usos_mudaram` nos seis lugares que mexem em `used_by_col`); as chamadas da aba usam ela. Sonda em release
  (3 mil padrões, 60 mil gravações uma a uma): 10,3 s → 2,8 s. Terceiro passo: `IndiceDeLeitura`, montado junto
  (`usos_e_indice`): para cada coluna escrita, só os padrões que podem lê-la; e a referência relativa na linha
  (`A2` na fórmula da linha 2), que é a maioria, vira consulta direta à fórmula da linha `L - deslocamento`
  (`padrao_em`) em vez de perguntar a cada padrão. `step_pattern_dependents` confere os candidatos com o mesmo corpo
  de antes; lista que não é a guardada percorre tudo. Sonda: 2,8 s → 0,77 s (13 vezes mais rápido que no começo).
  Teste `tests/sujar_pelo_indice.rs` (relativa, travada, intervalo que anda e fixo; falha se o índice das relativas
  for desligado, conferido).
  Conferido com `medir_recalculo` (1 M linhas, 4 padrões): o índice deixava 25% mais lento (as buscas em `HashMap`
  por passo da cascata custam mais que o laço sobre 4 padrões). Agora o índice é pego uma vez por cascata e só vale
  acima de 32 padrões (`IndiceDeLeitura::vale_a_pena`): recalcular tudo 1,89–1,99 s antes → 2,04 s, editar A500001
  348 → 365 ms, A1 656–680 → 705 ms (ruído da máquina), sonda de 3 mil padrões em 0,75 s.
- **Campos do cabeçalho e rodapé da impressão (02/12/2026)**: `&[Página]`, `&[Páginas]`, `&[Data]`, `&[Hora]`,
  `&[Guia]` e `&[Arquivo]` (o nome em inglês, `&[Page]`…, também vale) viram número, total, data, hora e nome da aba
  no PDF e na prévia (`impressao_pdf::com_campos`, `pagina_aba::trocar_campos`). `.xlsx`: o `&P`, `&N`, `&D`, `&T`,
  `&A`, `&F` do `oddHeader` vira o campo ao abrir (antes sumia) e o campo volta como código ao gravar texto novo
  (`codigos`). A data do PDF era a do UTC; agora é a local, como `=HOJE()` (`agora_local_ms` ficou público).
  Limite: `&[Arquivo]` imprime o nome da aba (o caminho não chega ao gerador). Dica dos campos na janela Imprimir;
  Ajuda F1 (impressão) nas quatro línguas. Testes `codigos_do_cabecalho_viram_texto_e_voltam_iguais`,
  `campos_do_cabecalho_viram_pagina_total_e_aba`.
- **Número guardado como texto: triângulo verde, "Converter em número" e o apóstrofo (02/12/2026)**: motor
  `ops::numero_como_texto` (constante de texto que `parse_literal` leria como número; fórmula e derramada ficam de
  fora sem calcular nada, porque a grade pergunta a cada quadro) e `ops::converter_em_numero` (um Ctrl+Z). Grade:
  `grade/comentarios.rs::desenhar_numeros_como_texto`, canto de cima à esquerda. Botão direito na célula marcada:
  "Converter em número" (`Msg::ConverterEmNumero`, a seleção toda; recusado em aba protegida). Digitar `'123` agora
  guarda texto com `MARCA_TEXTO` (`formula_para_gravar`) e a barra mostra `'123` de volta (`recarregar_barra_fx`);
  antes o apóstrofo ficava na célula. Testes `texto_que_parece_numero_vira_numero_e_desfaz`,
  `converter_em_numero_pelo_botao_direito`. Foto conferida. De quebra: o teste de "Salvar como" esperava a regra
  antiga do `.fshz` com senha (0550600) e a Ajuda em inglês citava "Explicar este erro" em português.
- **Ir para especial: comentários, precedentes, dependentes e matriz atual (02/12/2026)**: `app/ir_para.rs`, com o que
  o motor já tinha (`comentarios_na_area` na aba toda, `precedentes`/`dependentes` diretos desta aba,
  `area_derramada_em`). "Objetos" e todos os níveis ficam para depois. Teste
  `comentarios_precedentes_dependentes_e_matriz_atual`; Ajuda F1 (Ir para) nas quatro línguas; foto conferida
  (`FEATHERSHEET_CAPTURAR_DIALOGO=ir_para`).
- **VBA: `Workbooks(1)` e Variant que guarda aba (#143, 02/12/2026)**: na macro só há a pasta aberta, então
  `Workbooks(1)` é ela (`excel.rs`; nome de outra pasta continua de fora). E `Dim sh1, sh2 As Worksheet` (só o `sh2`
  tem tipo no VBA) ou `Dim ws` sem tipo: a variável local cujos `Set` todos recebem aba vira aba
  (`instr.rs::inferir_abas`). Bateria 88,5% → 88,8% (+120). Testes `workbooks_1_e_a_propria_pasta`,
  `variant_que_so_recebe_aba_vira_aba`. Depois, `As Excel.Worksheet`/`Excel.Range`/`VBA.String`: o prefixo da
  biblioteca não muda o tipo (`tipo_declarado`; +14, teste `tipo_com_prefixo_excel`).
- **Filtro personalizado do AutoFiltro no `.xlsx` (02/12/2026)**: `customFilters` (uma ou duas condições, E/OU,
  operadores e curingas) era descartado ao abrir e não era gravado. Agora vira `Criterio::Classico`/`Duas` (o formato
  do `CONT.SE` que o motor já filtra) em `xlsx_read/autofiltro.rs`, e volta em `xlsx_write_autofiltro.rs`
  (`filtro_personalizado`). Testes `le_cor_top10_dinamico_lista_e_ordenacao` (ampliado) e
  `grava_o_filtro_personalizado_como_o_excel`; bateria 954/956 como antes.
- **Formatação condicional do `.xlsx`: datas e percentual (02/12/2026)**: `timePeriod` (ontem, hoje, últimos 7 dias,
  esta/última/próxima semana e mês) era descartado; agora vira regra de fórmula com a fórmula que o Excel grava junto, ou
  a montada por `periodo_de_datas` quando ela falta. O `top10` por percentual (`RANK(…)<=MAX(1,INT(CONT.NÚM(…)*n/100))`)
  também entra. Teste `datas_que_ocorrem_e_10_primeiros_por_percentual`. Conjuntos de ícones continuam de fora.
- **`sheet_ver` sem o app (02/12/2026)**: no modo arquivo a IA também confere o visual. `feathersheet-mcp/src/ver.rs`
  desenha o intervalo como na impressão (`impressao_pdf::svg_da_area`, o mesmo do `CopyPicture`) e rasteriza com o
  `resvg` 0.42 (a versão do app; dependência nova do MCP, com `system-fonts`). Sem intervalo, o canto da área usada até
  40 × 15. Ao vivo continua a foto da janela. Conferido por foto pelo binário em stdio.
- **`sheet_consulta` com arquivo de fora (02/12/2026)**: `fonte` e cada item de `fontes` aceitam `{arquivo, intervalo}`
  (.csv, .xlsx, .fshz pelo mesmo `arquivo::abrir` do `sheet_abrir`, só lido; sem intervalo, a área usada da 1ª aba).
  Juntar a base aberta com um CSV de cadastro, por exemplo. Limite: abre o arquivo inteiro (`shortcut:`). Web/API e
  consulta guardada no arquivo continuam pendentes.
- **MCP `sheet_cenario` (01/12/2026)**: o JSON dos cenários (`Sheet::ce`) e a leitura de "B3;B4"/"B3:B5" saíram de
  `app/cenarios_ui.rs` para `feathersheet-io/src/cenarios.rs` (uma regra só, a tela usa dali). A IA lista, adiciona (o
  mesmo nome substitui), exclui, mostra (um Ctrl+Z, `operacoes::cenarios::aplicar`) e pede o resumo, que volta em texto
  sem criar aba nem mudar a planilha (`resumo` do motor). Como no app, a lista não entra no Ctrl+Z.
  Junto, `sheet_tabela_dados` (Tabela de dados de uma ou duas variáveis, gravada como valores, um Ctrl+Z), pelo
  `operacoes::tabela_dados::calcular` que a janela do app usa.
- **MCP `sheet_dividir` (01/12/2026)**: Texto para colunas delimitado pela IA, com a regra do assistente do app
  (`ops::planejar_divisao` + `aplicar_divisao`, um Ctrl+Z). Escreve a partir da própria coluna, como o Excel; se cobriria
  dados (fora da origem), recusa até `substituir: true` ou um `destino`. Largura fixa e tipo por coluna ficam para depois.
- **VBA com números de linha (#143, 01/12/2026)**: `800   On Error GoTo 0` e `10: x = 1` (MZ-Tools, `Erl`) viravam
  "o conversor não entendeu", inclusive no `End If`/`Next` numerados. `precompilar::sem_numeros_de_linha` tira o número
  antes de analisar (linha que continua a anterior com `_` fica). Bateria de 54 `.xlsm`: 87,5% → 87,8%. Teste
  `numeros_de_linha_do_vba_antigo_somem`. O maior bloco que sobra (720) é `CreateObject`, quase todo
  `Scripting.FileSystemObject` gravando texto: as macros não mexem em arquivo, então converter pede decisão do usuário.
  Mesma tarde: `WorksheetFunction.Transpose`/`Application.Transpose` → `vba.transpor` (como no Excel: começa em 1,
  uma dimensão vira coluna e coluna vira uma dimensão). 87,8% → 88,0%. Teste `transpose_do_vba_roda_no_motor` (roda no Falcão).
  E `Constants.ERRO_X` (constante pública citada com o nome do módulo, `expr.rs::membro`): 88,0% → 88,1%
  (+157 instruções). Teste `constante_com_nome_do_modulo_roda`.
  E `GoSub x` … `x:` … `Return` (no topo do procedimento) vira `const gosub_x = () => { … }` no começo, que enxerga
  as variáveis como no VBA; `Return` de dentro de `If` vira `return;` (`instr.rs::sub_rotinas`). 88,1% → 88,5%, os 72
  `GoSub` da bateria sumiram. Limite: `Exit Sub` dentro da sub-rotina só sai dela (`shortcut:`). Teste `gosub_e_return_rodam_no_motor`.
  E a aba passada a outro procedimento (`Call Rolar(ActiveSheet, "A1")`, `Rolar Worksheets("X")`) vai como objeto
  (`expr.rs::argumento_de_proc`); parâmetro sem tipo usado como aba ainda não. Teste `aba_passada_como_argumento_roda`.
- **Senha no `.fshz` (01/12/2026)**: só o `.xlsx` saía cifrado; o `.fshz` com senha pedia "Salvar como .xlsx".
  `gravar_retrato` gera o `.fshz` e passa pelo mesmo `xlsx_senha::cifrar` (Agile, AES-256); a abertura reconhece o
  arquivo cifrado (`tem_senha`), pede a senha pela janela de sempre e decifra antes do `ler_fshz`. Tiradas as recusas do
  Ctrl+S e do Salvar como. Limite: o `.fshz` cifrado passa inteiro pela memória (`shortcut:`). Teste
  `fshz_com_senha_sai_cifrado_e_abre_com_ela`; Ajuda F1 (senha) nas quatro línguas.
- **Aba só de gráfico do `.xlsx` (01/12/2026)**: o `absoluteAnchor` do desenho da chartsheet era ignorado, e o
  gráfico caía na 1ª aba numa posição padrão. `graficos_ancora::lugares` aceita a âncora absoluta: a aba vira aba
  comum com o gráfico em A1, do tamanho do arquivo. `chartsheet01`–`09` do corpus conferidos; bateria 954/956 como antes.
  Continua em `nao_convertidos` ("Planilha de gráfico"), porque salvar por cima a troca por aba comum.
- **MCP: recentes e modelos (01/12/2026)**: `sheet_comando` ao vivo ganhou `recentes`, `modelos` e `modelo` {id}
  (pelo mesmo `executar_pendente(Pendente::Modelo)` da tela inicial; recusa com alterações não salvas, como o `sheet_abrir`).
- **Linha de tendência no `.xlsx` (01/12/2026)**: existia no painel (Formatar gráfico) mas não ia ao arquivo nem
  vinha dele. `feathersheet-io/src/xlsx_tendencia.rs` (`<c:trendline>` ↔ `feather_charts::analitico::Tendencia`:
  linear, exponencial, log, polinomial com grau, potência, média móvel com período, avançar/recuar, equação e R²).
  Gravar: barra, linha e dispersão, da tendência do painel ou, sem estilo editado, do `_excel.tendencias`. Ler:
  `estilo_excel` põe em `_excel.tendencias` e `painel::migrar` a aplica à série. Conferido com `chart_format08/10/11/12/15`
  do corpus do Excel (antes saíam sem a linha). Limite: nome e cor própria da linha (`shortcut:`). Teste `tendencia_vai_e_volta`.
  Barras de erro pelo mesmo caminho (`barras_xml`/`ler_barras`, `_excel.barrasErro`): valor fixo, porcentagem,
  desvio-padrão, erro-padrão, direção e sem ponta; os 8 `chart_errorbars*` do corpus voltam com elas (a de X da dispersão não).
- **`sheet_abrir` ao vivo espera a carga (01/12/2026)**: respondia "abrindo" na hora e a IA lia a pasta velha. O
  pedido fica em `App::mcp_abrindo` e `responder_abertura` responde no fim do `Msg::Aberto` (com o status: tempo,
  memória, aviso) ou quando o arquivo pede senha (só a pessoa digita). Acima de 120 s vale a espera de sempre do canal.
- **Guias do MCP (01/12/2026)**: `feathersheet-mcp/src/guias.rs`, como os do FeatherCAD: `prompts/list` e
  `prompts/get` com quatro receitas (relatório, controle financeiro, cadastro com formulário e macro, painel com
  gráfico), cada uma com as regras de sempre no fim; `capabilities.prompts` e uma frase nas `INSTRUCOES`. Vale no
  avulso e ao vivo (os dois passam por `rpc::atender`). Teste `guias_listam_abrem_e_so_citam_ferramentas_que_existem`.
- **AutoFiltro da aba vindo do `.xlsx` (01/12/2026)**: o `<autoFilter>` da aba fora de tabela (Ctrl+Shift+L num
  intervalo comum, 16 dos 944 arquivos do Excel) ficava de fora e o Ctrl+S pedia "Salvar como". `sheet::
  ler_metadados` o lê como o "só filtro" do app (`soFiltro`, com `autofiltro::ler` para critérios e ordenação), que
  o gravador já devolvia como `<autoFilter>`. Levantamento dos não convertidos nos 944 (sonda descartada): formas e
  caixas de texto 44, planilha de gráfico 19, texto com formatação em parte 15, hachura 7. Teste
  `autofiltro_da_aba_vira_so_filtro`; bateria 954/956 como antes.
- **Validação Comprimento do texto (01/12/2026)**: `Regra::Comprimento { op, a, b }` (caracteres, operadores do
  número). O `type="textLength"` do `.xlsx` era descartado ao abrir; agora vem e volta. Permitir ▸ Comprimento do
  texto. Testes `comprimento_do_texto` e `comprimento_do_texto_do_excel_vem`.
- **Validação Personalizado (01/12/2026)**: `Regra::Personalizada { formula }`, escrita para a primeira célula da
  regra (como o Excel grava) e levada a cada célula com `shift_formula`; vale se der VERDADEIRO ou número ≠ 0.
  `Workbook::validar_regra` (colagem e Circular dados inválidos: a referência à própria célula vê o valor) e
  `validar_regra_digitando` (digitando: o valor entra numa transação por fora, a fórmula é avaliada e a transação
  revertida + `tocar`, como no Excel; com outra transação aberta, a aproximação). `.xlsx`: o `type="custom"` que não é
  uma das nossas era descartado ao abrir (perda ao salvar); agora vem como Personalizada e volta como `custom`.
  Diálogo: Permitir ▸ Personalizado, campo Fórmula (confere a sintaxe). Atende o "valores únicos" da #188. Testes
  `personalizada_confere_como_o_excel`, `personalizada_do_excel_vem_e_volta`, `personalizado_no_formulario_e_ao_digitar`.
- **Imprimir títulos (01/12/2026)**: `ConfigPagina::titulos_linhas/colunas`; no `impressao_pdf`, os títulos
  descontam do espaço de cada página e `com_titulos` os põe na frente da página que começa depois deles. Janela
  Imprimir: "Linhas a repetir na parte superior" (`$1:$1`) e "Colunas a repetir à esquerda" (`$A:$A`), gravados no
  `pg` (`titulos_linhas/colunas`, que já iam ao `.xlsx` como `_xlnm.Print_Titles`); a prévia mostra as linhas
  repetidas; o PDF do MCP também. Testes `imprimir_titulos_repete_a_linha_em_cada_pagina` e
  `imprimir_titulos_le_e_escreve_como_o_excel`. Limite: até 200 linhas/colunas de título (`shortcut:`).
- **LAMBDA com nome derrama e aparece no autocompletar (01/12/2026)**: `=IMPOSTO(A1:A2)` dá uma resposta por item
  (`maybe_matrix` conta `pode_ser_lambda_com_nome` como função que levanta matriz). A barra fx sugere, na frente das
  funções, os nomes da pasta que se chamam como função (`App::nomes_chamaveis`: LAMBDA com nome e função de macro;
  `EditorFormula::sugestoes_com`). Testes `lambda_com_nome_e_chamada_como_funcao` e `autocomplete_portugues`.
- **`[@Coluna]` na coluna empacotada (01/12/2026)**: `pattern_check` aceita `Node::Name` com `[@` (os outros nomes
  continuam no grafo). `PatternUse::esta_linha`: em `step_pattern_dependents`, mexer numa célula suja a mesma linha
  da coluna; mexer numa linha de `Sheet::linhas_esta_linha` (cabeçalho de cada tabela, as duas de cima, a última)
  refaz a coluna inteira, e o `tb` trocado (conferido antes e depois de cada `mudar_com_alcance_por`) também.
  No cálculo em paralelo a coluna fica na serial (o paralelo não resolve nome). `Workbook::estruturada_lembrada`
  guarda `Tabela[Coluna]` resolvida enquanto o carimbo das abas (id, versão, geração, `tb`) não muda.
  1 milhão de `=[@Preco]*[@Qtd]` (`medir_sql_join`): preencher 3,4 s → <1 ms, RSS 924 → 285 MB; cálculo 6,1 → 1,05 s (soma certa, 0 erros).
  Teste `esta_linha_empacotada_recalcula_certo`. Limite: `Tabela[@X]` de tabela de OUTRA aba não recalcula ao mexer lá
  (`shortcut:` no `pattern_check`).
- **Função de macro na fórmula (01/12/2026)**: `sheet.defineFunction("DOBRO", f)` (e a `Function` do VBA convertida,
  que gera essa linha) vale em `=DOBRO(A1)` com as macros ativadas, sem rodar a macro. `feathersheet_macros::
  nomes_de_funcoes` acha os nomes no código; o pulso do `app/web_ui.rs` os passa a `definir_funcoes_externas` (macros
  desativadas: lista vazia, a fórmula dá #NOME? como no Excel) e despacha `macro:NOME` + argumentos a
  `chamar_funcao`, que roda o módulo numa pasta vazia fora da janela (prazo de sempre do Falcão) e devolve o retorno
  (lista de listas derrama). Código mudado: `esquecer("macro:")` e recalcula. Rodando a macro, `defineFunction` não faz
  mais nada (antes avisava "definida só nesta macro"). Limite: a função não lê a planilha (`shortcut:` no código).
  Testes `funcao_da_macro_e_chamada_pela_formula` e `funcao_de_macro_vale_na_formula_so_com_macros_ativadas`.
- **IMPORTARDADOS, IMPORTARJSON e BUSCARTEXTO respondem (#187, 01/12/2026)**: o motor anotava a pergunta e o
  app nunca a atendia (ficava em #CALCULANDO! para sempre). `app/web_ui.rs`: o pulso de 1 s (e um de 200 ms enquanto
  há busca no ar) pega `tomar_pendentes` de cada aba, busca fora da janela (`spawn_blocking`, 25 s, 3 redireções,
  teto 64 MB, até 8 ao mesmo tempo), `feathersheet_io::web::interpretar` e `resolver` + `sujar_celulas`. Arquivo
  aberto do disco não busca até "Ativar conteúdo" na faixa (mesmo desenho da faixa dos vínculos); pasta nova busca
  direto. Chegou durante cálculo/macro em fundo: volta para a fila. Pergunta de macro (`macro:NOME`) ainda dá erro
  dizendo (item 3c do `RUMO-0.5.0.md`). Teste `arquivo_do_disco_so_busca_depois_de_ativar`. Ajuda F1 fica para o
  lote de 12/12.
- **LAMBDA com nome (01/12/2026)**: `IMPOSTO = LAMBDA(x;x*15%)` no Gerenciador de Nomes e `=IMPOSTO(A2)` na célula
  (antes #NOME?). No `eval_array`, a função que não existe procura `resolve_name_formula`; se dá `Computed::Lambda`,
  `invoke_lambda` (recursão pelo nome, `FATORIAL(n-1)`, no limite de sempre). `functions::pode_ser_lambda_com_nome`
  (não é função nem LET/LAMBDA/MAP/REDUCE) faz a chamada contar como `Node::Name` em `le_de_fora`, no grafo
  (`sheet_deps`), no `pattern_check` e no sujar por aba: mudar a definição recalcula quem usa. `.xlsx`: o nome vai
  como `_xlfn.LAMBDA(_xlpm.x,_xlpm.x*15%)` e volta (já existia). Testes `lambda_com_nome_e_chamada_como_funcao` e
  `lambda_com_nome_vai_e_volta_no_xlsx`. Não entrou: a LAMBDA com nome derramar sobre intervalo (`=IMPOSTO(A2:A9)`
  dá um valor só) e aparecer no autocompletar.
- **Função escalar derrama sobre intervalo, como no Excel 365 (01/12/2026)**: `=NÚM.CARACT(A1:A3)` dava um valor só.
  `functions::LEVANTA_POR_ITEM` (≈75 funções de argumentos escalares: texto, arredondamento, IS*, SEERRO, DATA…) e
  `Evaluator::levantar`: com intervalo ou matriz no argumento, uma chamada por item (o item de intervalo vai como
  `Node::Ref` da célula, então vazio é vazio; tamanhos diferentes dão #N/D). `POR_ELEMENTO` (as 128 que já calculavam
  item a item) entram no `array_lifting` para a célula derramar; fora NETWORKDAYS.INTL/WORKDAY.INTL (feriados).
  As duas listas também em `intersecao_nos_argumentos`: `.xlsx` antigo (sem `cm`) com `LEN(A1:A3)` vem com SINGLE
  (`chama_escalar` do leitor confere cada nome antes de `(`), e o gravador manda com `cm` (o `embed_image05` agora
  bate no LibreOffice). Testes `funcao_escalar_com_intervalo_derrama_como_no_excel_365` e
  `funcao_escalar_antiga_com_intervalo_vem_com_single`. Versão do app 0.5.0 (em preparo).

- **Bateria de `.xlsx` reais (30/11/2026)**: `feathersheet-io/examples/bateria_xlsx.rs` abre cada arquivo da pasta,
  grava `.xlsx`, reabre e compara texto e valor célula a célula (pânico e lentidão viram linha do relatório). Rodada
  nos 944 arquivos de referência do `rust_xlsxwriter` (feitos pelo Excel, em `~/.cargo/registry/src/*/rust_xlsxwriter-*/tests/input`):
  4 s, nenhum pânico. Depois o LibreOffice 26.8 abriu os 956 gravados e o CSV dele foi comparado com o do original.
  Corrigido (o que mudava o arquivo ao salvar):
  - **Texto que parece número/hora** ("12:00", "00123") vindo do `.xlsx` voltava como hora/número: o
    `memo_do_texto` passava o texto do pool pelo `parse_literal`. Agora o pool é o valor (só VERDADEIRO/FALSO viram lógico).
  - **Caractere de controle e `_xHHHH_` literal**: o gravador apagava o controle (célula com só `\0` sumia) e não
    protegia `_x0000_`. `escrever_texto_celula` grava `_x001B_` e `_x005F_x0000_`, o inverso do leitor. A marca de
    texto (`\u{3}`) do `snapshot` não vai mais ao arquivo (o escape antigo a escondia). Limite: célula cujo texto é só
    U+0003 sai vazia (`shortcut:` no código).
  - **`[Coluna]` sem nome da tabela** (linha de total do Excel: `SUBTOTAL(109;[Preço])`): o tokenizador não lia, a
    fórmula ia ao arquivo com `;` e dava erro. Agora é identificador (vazio ou colado num nome continua erro).
  - **Linha de total da tabela** (`mostrarTotais`) entra no `ref` com `totalsRowCount="1"`; fora dele o Excel não acha a coluna.
  - **Fórmula de matriz antiga** (`{=SOMA(B1:C1*B2:C2)}`): ia como fórmula comum e o Excel antigo/LibreOffice davam
    #VALOR!. `fn_info::precisa_marca_de_matriz` (conta com intervalo em qualquer ponto, fora de SINGLE) manda como
    matriz de uma célula (`cm="1"`), também na fórmula empacotada (`Padrao::matriz`).
  - **Imagem na célula** ("Colocar na célula") saía como o texto `data:image/…`, cortado em 32.767 caracteres:
    `xlsx_write_imagens_celula.rs` grava `t="e" vm="N"`, `xl/richData/` e `xl/media/celulaN`; o `metadata.xml`
    junta matriz dinâmica (tipo 1) e imagens.
  Resultado: 954/956 idênticos na ida e volta; no LibreOffice só sobram diferenças que ele mesmo tem com o original
  (recalculando o arquivo do Excel, `[Coluna]` na linha de total também dá #NOME? nele). Ficou para depois:
  `NÚM.CARACT(B1:B3)` e outras funções escalares não derramam como no Excel 365 (só SE/ANO/MÊS/DIA/DIA.DA.SEMANA
  levantam matriz, `LEVANTAM_MATRIZ`); nome de coluna com `'`, `[`, `]` (`[Column'']`) não é lido (lido desde 08/12).
- **`=SQL` com JOIN e `[@Coluna]` em 1 milhão de linhas (30/11/2026)**, `feathersheet-io/examples/medir_sql_join.rs`
  (Vendas 1 M × Produtos 10 mil, release, MemoryMax 6 G): JOIN + GROUP BY de 10 mil grupos 1,3 s (140 MB); LEFT JOIN
  com IS NULL 0,57 s; WHERE + SUM numa tabela 0,22 s. `=[@Preco]*[@Qtd]` na coluna inteira: **não cabe na coluna
  empacotada** (`pattern_check` recusa `Node::Name`, que precisa do grafo), vai uma fórmula por célula: preencher
  3,4 s, calcular 6,1 s, RSS 692 → 924 MB (a 100 mil: 0,3 s + 0,5 s). Resultado certo. Pendente para a 0.4.3:
  empacotar `[@Coluna]` (a coluna lida entra nas referências do padrão para invalidar certo).

## v0.4.2 — 30/11/2026

Lançada a pedido ("faça o 0.4.2", 30/11): `VERSOES` com 6 destaques (tabelas no `.xlsx`, `=SQL` com JOIN,
`[@Coluna]`, Agrupar iguais, grade do seu tamanho, mais robusto), README "New in v0.4.2". Respostas ao fadi123go
postadas (#164 fechada, #175, #182, #185, #186) e bugs #27, #166, #171–#174 fechados. Plano em `RUMO-0.4.2.md`.

- **`=SQL` com JOIN, apelidos e colunas qualificadas (#186, 30/11/2026)**: o fadi123go pediu `select aba.coluna
  where …` (sem FROM) para ligar drs por chave estrangeira; decidido manter SQL de verdade e dar o que o SQL já tem.
  `ler_fonte` lê o FROM inteiro (`partes_do_from`, `tirar_tipo_de_join`, `fonte_e_apelido`, `ler_uma`): fonte com
  apelido (`A1:C6 p`, `Vendas AS v`), `[INNER|LEFT [OUTER]] JOIN fonte [apelido] ON condição`. `Tabela::prefixos`
  diz por coluna quem a qualifica (apelido e nome da tabela/aba); `coluna()` aceita `v.preco`, e a coluna sem
  qualificar que existe nos dois lados dá erro dizendo para qualificar. `juntar`: igualdade entre uma coluna de cada
  lado vai por `HashMap` (chave com o tipo; lógico vale 1/0 como no `comparar`), outra condição linha a linha; LEFT
  completa com vazio. O nome do item `v.preco` sai como `preco`. Apontar com o mouse depois de JOIN já valia. Teste
  `join_nomes_qualificados_e_apelidos`. Ajuda: catálogo e Fórmulas nas quatro línguas. Não entrou: RIGHT/FULL JOIN,
  `v.*`, subconsulta.
- **Tabelas vão para o `.xlsx` e `[@Coluna]` vai e volta (30/11/2026)**, achado ao conferir o `[@…]` no LibreOffice:
  o gravador nunca escreveu tabela (Ctrl+T) no `.xlsx`, só um `<autoFilter>` da primeira da aba; no Excel o nome
  `Vendas` não existia (toda fórmula `Vendas[…]`, `Vendas[@…]`, `Vendas.dr` dava erro) e, ao reabrir aqui, a tabela
  sumia (o leitor só lê `tableN.xml`). Agora `xlsx_write_tabelas::tabela_xml`: um `xl/tables/tableN.xml` por tabela
  (id único na pasta, colunas com o texto do cabeçalho e nomes únicos, filtro da tabela dentro dela, estilo pelo tema:
  azul Medium2, laranja/vermelho Medium3, cinza Medium1, verde Medium7), `tableParts`, relação e tipo de conteúdo;
  o `<autoFilter>` da aba ficou só para o AutoFiltro sem tabela (`soFiltro`). Fórmulas: o Excel grava
  `Tabela1[[#This Row],[Preço]]` (o `@` é da tela): `formula_to_excel` troca `[@…]` por essa forma
  (`esta_linha_para_excel`) e `formula_from_excel` volta (`esta_linha_do_excel`); o leitor parava no primeiro `]` e
  trocava a vírgula de `[[#This Row],[X]]` por `;` (agora casa os colchetes aninhados, vale para `[[#Headers],…]`).
  Conferido: o LibreOffice 26.8 calcula `Vendas[@Preço]*10%` e `SOMA(Vendas[Imposto])` no arquivo gravado (antes
  `Erro:507`). Testes `esta_linha_da_tabela_ida_e_volta`, `tabela_com_cabecalho_colunas_unicas_e_estilo`. Limites
  (shortcut no código): vermelho e roxo saem como laranja e azul; a linha de totais da tabela não vai como `totalsRow`.
- **`[@Coluna]`, esta linha da tabela (#185, 30/11/2026)**: o `preço@(row)` do fadi123go na sintaxe do Excel.
  `Tabela1[@Preço]`, `[@Preço]` e `[@[Preço unit]]`. Tokenizer: `[@` no começo vira um nome até o colchete que fecha.
  `Evaluator::resolver_nome` (no lugar dos três `ctx.resolve_name`): resolve `Tabela[Coluna]` e corta na linha do
  `here`; fora das linhas da tabela não existe. Sem o nome da tabela, `nome_na_aba` qualifica com a aba da fórmula.
  Limite: com várias tabelas na aba, o `[@…]` sem nome não sabe qual (escrever o nome). Teste
  `referencia_estruturada_desta_linha` (também numa coluna empacotada). A sintaxe nova inteira (`C@(row)`, sem `$`,
  `aba.A1`) foi recusada: quebraria todo `.xlsx`.
- **Auditoria de 30/11/2026, segunda rodada (correções)**: com o salvamento automático ligado num `.fshz`, a cópia
  de recuperação era pulada (o arquivo "é a cópia") mesmo quando a gravação falhava (pendrive protegido, pasta sem
  permissão, disco cheio): um travamento perdia tudo desde a abertura. `recuperacao.gravacao_falhou` (ligado no `Err`
  de `gravacao_terminou`, desligado no `Ok`) devolve a cópia. Vínculo ao vivo: `publicar` relê a área assinada inteira
  na thread da janela (precisa: as fórmulas da área mudam sem ser tocadas, o rastro das células escritas não basta);
  agora espera 10× o custo da última publicação (`custo_publicar`, `publicou_em`). Testes
  `auto_salvar_que_falha_nao_desliga_a_recuperacao` e `publicacao_cara_espaca_a_seguinte`. Fica: a cópia completa dos
  valores enviados (`Assinante::enviados`) na memória enquanto o vínculo existe.
- **Auditoria de 30/11/2026 (correções)**: `LOCALIZAR`/`SEARCH` e o `LIKE` do `=SQL` tinham casadores recursivos que
  não terminavam com muitos curingas (`=LOCALIZAR("*a*a*a*a*a*a*a*a*b";REPT("a";60))` travava o cálculo); os dois usam
  agora o de dois ponteiros do `fn_helpers` (`compilar_curinga` + `combina_chars`, com `livre` = o curinga atravessa
  quebra de linha). `=SQL`: a coluna é achada no cabeçalho uma vez por consulta (`Expr::Indice`, `resolver`), o GROUP
  BY acha o grupo num `HashMap` (era uma busca na lista por linha) e `achar_palavra` usa `to_ascii_lowercase` (`İ`/`ẞ`
  mudavam o tamanho em bytes e o FROM saía cortado). Agrupar iguais numa tabela é um Ctrl+Z só (ordem + pseudo-mescla).
  Testes `like_com_muitos_curingas_ordem_por_coluna_e_letra_que_muda_de_tamanho`, `test_text_g20` e
  `agrupar_iguais_pseudo_mescla_e_trava_da_alca`. Mantido: o `=SQL` volátil (shortcut já anotado; tirá-lo pede
  reescrever o texto do FROM ao inserir linhas).
- **Agrupar iguais, Pseudo-mesclar e alça travada na classificação temporária (#182, 30/11/2026)**, comentários do
  fadi123go de 29/11 e as planilhas `sorting.xlsx`/`manupivot.xlsx`. Dados ▸ Classificar e filtrar ganhou uma pilha:
  **Agrupar iguais** (`Msg::AgruparIguais`, `ordem_agrupada` em `app/dados.rs`): grupos na ordem em que cada valor
  aparece primeiro, por `permutar_linhas` (então "Ordem original" volta); na tabela/AutoFiltro sob o cursor usa a área
  dela e liga a pseudo-mescla da coluna. **Pseudo-mesclar** (`Msg::PseudoMesclar`): `pseudo` no JSON da tabela, por
  coluna relativa como os `tipos` (`tabelas::alternar_pseudo`, um Ctrl+Z); a grade calcula os trechos de iguais a cada
  quadro (`grade/pseudo_mescla.rs`) e os junta às mesclas só no desenho (setas e seleção andam célula a célula; a
  seleção pinta só as linhas selecionadas). Alça/Ctrl+D/Puxar até/Série recusam destino dentro da área com
  `ordem_original` (`aplicar_preenchimento`). Teste `agrupar_iguais_pseudo_mescla_e_trava_da_alca`.
  Limites: coluna inserida dentro da tabela não desloca o `pseudo` (igual aos `tipos`); grupo com mais de 2000 linhas
  fora da tela centraliza pelo pedaço lido; o `pseudo` não vai ao `.xlsx`. Não feitos: número de linha "embaralhado"
  como id (referências seguem a posição na tela, mostrar outro número confundiria), um dr por aba, sintaxe `C@(row)`
  (#185) e o dr em modo consulta/dinâmica (já é a aba de saída do FeatherQuery com Atualizar Tudo, e a dinâmica com
  Atualizar).
- **Grade limitada do tamanho escolhido e encolhendo ao excluir (#184, 28/11/2026)**, reclamação do fadi123go ("A–K é
  largo demais e excluir colunas não as esconde"): `config.grade_minima` (colunas, linhas; padrão (11, 20)) em
  Configurações ▸ Planilha ▸ Tamanho inicial da grade limitada (A–E × 10, A–H × 15, A–K × 20, A–Z × 50).
  `limite_da_grade` deixou de ter `MINIMO` fixo: cada aba usa o `grade_extra` dela ou, sem ele, o tamanho escolhido.
  `encolher_grade` (em `estrutura` e `aplicar_celulas`, linhas/colunas inteiras): a borda volta N a partir do limite de
  antes, mesmo abaixo do tamanho inicial, e a célula ativa que ficou fora volta para a borda. Trocar o tamanho limpa o
  `grade_extra` de todas as abas. Os dados sempre cabem. Limite: a exclusão em segundo plano (lista filtrada grande,
  `excluir_trechos_em_fundo`) não encolhe. Teste `grade_limitada_usa_o_tamanho_escolhido_e_encolhe_ao_excluir`.
  Versão do código 0.4.2 (`VERSOES` começa nela).

## v0.4.1 — 28/11/2026

Lançada a pedido (28/11): versão 0.4.1, `VERSOES` com 6 destaques (barra lateral, =SQL, várias listas, eixo X em vários
níveis, várias formas, FeatherQuery com abas grandes), README "New in v0.4.1", feather-ui v0.3.17 e feather-charts
v0.3.6 por tag (sem `[patch]`), issues #175–#183 do fadi123go respondidas e fechadas. A feather-io v0.2.1 ainda puxa a
feather-charts v0.3.4 (duas versões no build). Carregar abas sob demanda (#179 fase 2) ficou no ROADMAP.

- **O que faltava das issues do fadi123go (28/11/2026)**:
  - **#182 modelo de grade sobre as Tabelas**: `Workbook::resolver_dr` (`Tabela.dr`, `.dr.Preço`/`.dr.2`/`.dr.F`) e
    `linha_da_tabela` (`.cabecalho`/`.ultima`/`.rodape`, também `.header`/`.last`/`.footer`, como número via
    `formula_do_nome`). Bug antigo achado: `extrair_tabelas_de_tb` cortava o JSON em cada `{` e perdia a tabela com
    `"nome"` antes de `"area"` (`objetos_de_topo`). Design da Tabela ▸ Congelar cabeçalho (`Msg::CongelarCabecalhoTabela`).
    Faixa de tipos sem número sob o cabeçalho congelado (`grade/banda_tipos.rs`: espaço depois das congeladas em
    `congelado::faixas(extra)`, desenho, clique) e `app/tipos_coluna.rs` (tipo → validação + `numFmt`; `tipos` no JSON
    da tabela; "Ligada a" = lista `=Clientes.dr.Nome` com busca e ↗ que vai à linha de origem). "Manter ordem"
    (`Msg::OrdemPermanente`). Captura `_TIPOS=1|dialogo`. Testes `modelo_dr_das_tabelas_colunas_e_linhas`,
    `tipo_vira_validacao_formato_e_coluna_ligada_vai_a_origem`.
    Limites: "Linhas de rodapé: N" não entrou (o rodapé é o que vem logo depois dos dados; inserir ali já estica a
    tabela); a faixa só aparece com o cabeçalho congelado.
  - **#179 fase 1**: `Sheet::grupo` (`gr` no .fshz, passa pelo `enxugar`; não vai ao .xlsx); painel Abas em árvore
    (`painel_abas`, `ramo_de_abas`), "Agrupar por letra", caixa do grupo + área usada (botão direito), "Pastas
    abertas" lendo o registro dos vínculos (`canal::abertos`, `memoria_do_processo` = RssAnon). Só a pasta desta
    janela tem o x (fechar a de outra janela daqui perderia o que não foi salvo). Carregar sob demanda: no ROADMAP.
  - **#178**: o botão A1 liga/desliga e a lista ao lado escolhe `$A$1`, `$A1` ou `A$1` (`tipo_trava`, `Msg::TipoTrava`).
  - ROADMAP: SQL feito, modo SQL experimental, #182, #179 e a nota do "ambiente work" (local ou VPS, internet não é o foco).
- **Interface com barra lateral (#177, 28/11/2026)**: Configurações ▸ Aparência ▸ Interface: Faixa | Barra lateral
  (`config.barra_lateral`). `app/lateral.rs`: trilho de ícones (Fórmula, Abas e os menus do `menu_nativo::catalogo`)
  e painel de 300 px que recolhe no mesmo ícone. Fórmula: endereço e fx na largura toda + "Estrutura"
  (`formula_indentada`, um argumento por linha). Comandos em lista (ícone, nome, atalho; submenu abre no lugar,
  `lateral_expandidos`); item sem `evento_menu` fica fora. A 1ª versão empilhava os grupos da faixa: o usuário achou
  feio (grupos são horizontais), trocada pela lista. No alto fica só Menu, Imprimir e a pesquisa.
  Captura `_LATERAL=formula|abas|menu:4[:3]`. Testes `interface_lateral_*`, `se_aninhado_*`.
  Borda arrastável (cursor ↔, `lateral::Borda`, `config.largura_lateral`, gravada ao soltar) e lado
  (`config.lateral_direita`, Configurações ▸ Aparência ▸ Lado da barra lateral), a pedido do usuário.
  Conferência com as issues: no alto Copiar, Colar e o botão A1/$ (pedido do fadi); as guias saem do rodapé e
  o nome da aba ativa vai para a barra de status (`texto_celula_abas`); "Expandir para editar" (`Msg::ExpandirFx`)
  abre o fx em várias linhas ocupando o painel. #175: "Intervalo do filtro…" também no popup do AutoFiltro.
- **SQL: apontar o FROM com o mouse e #REF! guardado (#183, 28/11/2026)**: dentro de `=SQL("… FROM `, o clique e o
  arrasto na grade escrevem o intervalo (`accepts_reference` → `depois_de_from_no_sql`). E a barra fx lia a célula com
  `sheet.get_value` (sem a pasta): a âncora de matriz que lê outra aba pelo texto (SQL com `!` no FROM, CATEGORIA)
  calculava #REF! e guardava. `le_de_fora` passa a vê-las (cálculo provisório) e `garantir_derramamentos` sem a pasta
  não marca como garantido enquanto houver âncora pendente. Testes `sql_aponta_o_from_arrastando_na_grade`,
  `from_com_aba_entre_aspas_simples_le_a_outra_aba`.
- **Várias listas na validação e CATEGORIA (#176, 28/11/2026)**: `Regra::Listas { grupos: Vec<GrupoLista> }` (nome,
  fonte `=…` ou itens com `;`, separador). `Workbook::grupos_da_lista`; validar aceita qualquer item. Seta em dois níveis
  (`montar_lista_navegavel`/`navegar_lista`: nomes com " ›", separador, "← Voltar"); a busca procura em todas.
  `=CATEGORIA(B8)`/`CATEGORY`: o motor não lê o `va`, então o app passa os grupos decodificados para
  `Sheet::listas_nomeadas` (`sincronizar_listas_nomeadas`, no fim de cada `update`, só quando o `va` muda) e o
  `SheetCtx::categoria_da_lista` procura (volátil; o cálculo paralelo devolve ao serial). No .xlsx vira uma lista só.
  Editor no diálogo de Validação (`editor_de_grupos`). Testes `varias_listas_*` (motor, app, formulário);
  capturas `_LISTAS='Pregos:a;b|-|Martelos:c'` (+`_GRUPO=1`) e `_DIALOGO=validacao_listas`.
  O ícone `arrow-down` da feather-ui sai errado em botão pequeno: trocado por `chevron-down` aqui e no Classificar.
- **Classificar e filtrar em abas (#175, 28/11/2026)**: `classificar.rs` ganhou `aba` (Classificar | Filtrar |
  Intervalo do filtro, `abas_classificar_filtrar`, também no topo do Filtro avançado; trocar de aba troca de diálogo).
  Intervalo: até a última linha com dados nas colunas da área, N antes dela, ou linha fixa (`aplicar_intervalo`):
  tabela usa `redimensionar`, AutoFiltro é desligado e religado na área nova. Vale na hora do OK (shortcut anotado).
  Teste `aba_intervalo_deixa_o_rodape_fora_do_autofiltro_e_troca_com_o_filtro_avancado`; `_DIALOGO=classificar_intervalo`.
- **=SQL (#183, 28/11/2026)**: `funcoes/fn_sql.rs`, sem dependência. `SELECT [DISTINCT] … FROM … WHERE … GROUP BY …
  ORDER BY … LIMIT`, agregadas SUM/COUNT/AVG/MIN/MAX (e SOMA/CONT/MEDIA), LIKE, IN, IS NULL, contas. FROM: intervalo,
  outra aba, nome/tabela, ou `t1`/`?` (intervalos passados depois); coluna pelo título (sem acento/maiúscula) ou `#3`;
  coluna inteira para na `ultima_linha_usada`. Forma curta do fadi123go (sem SELECT): `sum Valor where …` devolve o
  número, `Preco where …` o primeiro que casa. Em `DINAMICAS` (derrama), voláteis (`sheet_deps`, o FROM em texto não
  entra no grafo) e `FORA_DO_EXCEL` (o aviso do .xlsx lista). Testes `fn_sql::testes` (5). Ajuda F1 em Fórmulas.
- **Pedidos do fadi123go, os pequenos (28/11/2026)**: #180, o menu da letra e do número de linha ficou só com
  "Inserir colunas…"/"Inserir linhas…" (a caixa já tem o lado); botão direito no "+" da grade limitada abre a mesma
  caixa em `Modo::Crescer` (cresce N de uma vez). #178, botão "A1" ao lado de fx (`botao_travas`,
  `Msg::TrocarTravas`): troca o modo na ordem do F4, trava a referência sob o cursor, e as apontadas por clique
  entram com `EditorFormula::travas` (sobrevive ao `encerrar`; "A:A" fica sem cifrão). #181, botão direito na
  alça abre "Puxar até" (`Modo::PuxarAte`, `fill_target` até a célula digitada). Tudo em `app/inserir_varias.rs`.
  Testes `grade_limitada_tem_minimo_e_cresce_com_dados_selecao_e_mais`, `botao_cifrao_trava_a_apontada_e_a_proxima`,
  `puxar_ate_preenche_ate_a_celula_digitada`.
- **#176 e #182 do fadi123go (28/11/2026)**: lista suspensa com busca, digitar com ela aberta filtra
  (`App::lista_busca`, `Grade::lista_busca`, `lista_suspensa::filtrar` sem maiúsculas nem acentos; a linha da busca
  é desenhada no topo da lista, `cabeca_da_lista`). Teste `digitar_com_a_lista_aberta_filtra_os_itens`;
  `FEATHERSHEET_CAPTURAR_LISTA_BUSCA=pre` fotografa. Classificação temporária: `Sheet::ordem_original` (só na
  memória) compõe as permutações de `permutar_linhas` da mesma área; `voltar_ordem_original` aplica a inversa num
  Ctrl+Z. Inserir/excluir linhas, desfazer/refazer uma permutação e Excluir repetidas esquecem. Botão Dados ▸
  Classificar e filtrar ▸ Ordem original (apagado sem ordem guardada). Testes
  `voltar_a_ordem_original_depois_de_duas_classificacoes_e_uma_edicao` (motor) e
  `ordem_original_volta_depois_de_classificar`. Recusados por velocidade/privacidade/offline: #179 (nuvem, usuários),
  #177 (segunda interface), #183 (segunda linguagem de fórmulas); #175 e o resto da #182 já são a Tabela.
- **Auditoria de 28/11/2026 (correções)**: `ordem_original` também some em `insert_cols`/`delete_cols` e em
  `Workbook::mover_intervalo` (coluna inserida no meio ou "Inserir células ▸ para baixo" desalinhavam a volta;
  testes no motor e `deslocar_celulas_esquece_a_ordem_original_da_classificacao`). F4 e o botão A1 usam o mesmo
  `EditorFormula::travar`. A busca da lista é filtrada uma vez por tecla (`App::lista_filtrada`,
  `Grade::lista_filtrada`), não a cada quadro. "+" com N usa `crescer_grade(linha, n)` de uma vez.
  **Privacidade**: `procurar_atualizacoes` nasce `false`; o último passo dos Primeiros passos oferece o interruptor
  (`linha_avisar_versao`, o mesmo das Configurações). Quem já tinha preferências gravadas mantém o que escolheu.
- **Ajuda F1 com fotos (25/11/2026)**: cada um dos 20 tópicos de "Como usar" mostra uma foto do app na língua da
  interface, depois da primeira linha, com legenda (`ajuda.comoUsar.<tópico>.legenda`, quatro línguas). Fotos em
  `crates/feathersheet/ajuda_fotos/<língua>/<tópico>.png` (960×600, 256 cores, 5,4 MB as 80), feitas por
  `scripts/ajuda_fotos.sh` (modo de captura, perfil limpo, autor "Ana"; `SO="abas dados"` refaz só alguns) e
  embutidas em `app/ajuda.rs` (`FOTOS`; faltar uma não compila). Linha nova `feather_ui::ajuda::Linha::Imagem`
  (worktree `GitHub/.wt/feather-ui-ajuda`, ramo `ajuda-imagens`, `[patch]` provisório: trocar pela tag antes de
  lançar). `FEATHERSHEET_CAPTURAR_AJUDA=uso:dados` fotografa a Ajuda num tópico. Teste
  `fotos_da_ajuda_abrem_e_tem_legenda`. Tela mudou: rodar o script e conferir as fotos.
- **Ajuda F1: seção FeatherQuery, como a de Macros (25/11/2026)**: o tópico "Ferramentas de dados" tinha um item de
  4.223 caracteres sobre o FeatherQuery. Agora "Ferramentas de dados" fica com localizar, duplicados, dividir texto,
  validação (foto do diálogo) e subtotal, e o FeatherQuery virou seção (`topicos_featherquery` em `app/ajuda.rs`):
  visão geral com foto, um tópico por assunto (as linhas sem "• " de `comoUsar.featherquery` abrem tópico: Obter
  dados, Transformar, Dados grandes, Consultas salvas, Editor avançado e Power Query) e um por aba da faixa com cada
  botão e o que faz. As descrições moram em `openquery_ui/descricoes.rs` (`FAIXA`) e são também a dica de cada botão
  da faixa (`com_descricao`). Teste `todo_botao_da_faixa_tem_descricao_traduzida` (todo botão da faixa tem
  descrição, nas três línguas) e `secao_featherquery_tem_assuntos_e_todos_os_botoes`. "Fonte\ninicial" não passava
  pelo `tr!`. `_AJUDA=featherquery:fq-visao` fotografa a seção.
  Depois: a seção abre em cartões (como Funções) com ids fixos e ícone próprio (`fq-visao`, `fq-obter`…,
  `icone_topico` na feather-ui), cartão "Atalhos" do editor, e F1 dentro do editor abre a Ajuda nessa seção
  (`despacho_teclado`, teste `f1_no_editor_abre_a_ajuda_do_featherquery`).
  Foto em todo cartão (menos Dados grandes): `LEGENDAS_FQ` + `FOTOS` `fq-*`, capturas `openquery:menu|agrupar|
  dependencias|script|filtrar_lista|transformar|adicionar|exibir` (`:script` e `:exibir` novos); a faixa sai recortada
  (`RECORTE=x,y,l,a` no `scripts/ajuda_fotos.sh`). 116 fotos, 7,0 MB.
- FeatherQuery ("faça tudo", 25/11): **Cancelar** no rodapé durante a carga em fundo (`Processando.parar`, a leitura
  confere a cada lote; nada é gravado; CSV 817 MB cancelado no meio, app em 262 MB); **barra ƒx com o código da etapa**
  vista (`codigo_previa`, linha do `script::gerar`); **Parquet aos pedaços** (`ParquetEmLotes`, prévia = 1º lote, carga
  lote a lote; 3M linhas em 1,1 s, pico 121 MB; teste `em_lotes_igual_a_leitura_inteira`); erro do limite de linhas
  diz o que fazer; **Dados ▸ Atualizar Tudo** (`atualizar_consultas(false)`, teste `atualizar_tudo_atualiza_as_consultas_salvas`);
  **banco grande**: editor só com a prévia (`sql_previa`, `OrigemGrande::Banco`) e os filtros do começo viram `WHERE`
  (`banco::dobrar`: número em coluna numérica, igualdade de texto com `LOWER`; resto roda aqui). PostgreSQL 300 mil
  linhas: 26 ms com WHERE × 144 ms lendo tudo, mesmas 12.000 linhas (teste ignorado `banco_grande_previa_e_where`).
  Fonte do Mesclar/Acrescentar lida inteira na thread de fundo (`ler_item(.., inteira)`), não mais na da janela.
  Perfil da coluna na dica do título (`Estatistica::perfil`: válidos/vazios/erros, distintos e exclusivos na amostra).
  **Arrastar o cabeçalho** reordena (`arrasto` + `SoltarColuna` → `mover_para`); o título virou `mouse_area` porque o
  botão segurava o soltar. Conferido ao vivo (track_id para a 3ª posição). "Tipo alterado" automático ficou de fora:
  aqui a fonte já entra com tipo (CSV/Parquet/banco), a etapa seria só enfeite.
  **Classificar com disco** (`consulta/ordenar_em_disco.rs`, só std): blocos de 4M células ordenados e gravados em
  temporários, junção por heap estável; entra no `executar_linhas_para_aba` quando depois do Ordenar só há etapas de
  linha. 20M linhas → 100 (Ordenar + Limite) em 19 s, pico 233 MB, temporários apagados. A ordem do Classificar virou
  total como a do Power Query (vazio, número, texto, lógico, erro): a antiga podia dar pânico em coluna misturada (#174).
  `.fshz` com fórmula continua aberto inteiro na carga (a fórmula precisa da pasta para calcular).
  Teste no app (25/11): Parquet 3M → prévia 151 MB, Classificar decrescente + Fechar e Carregar 3M linhas em 4,4 s
  (pico 1,3 GB = a aba de saída), ordem conferida no topo e no fim. PostgreSQL pelo formulário: prévia `LIMIT 1000`,
  carga com `WHERE "regiao" IN ('Sul')` no log do servidor, 60.000 linhas. Daí: o filtro da lista (`FiltrarValores`,
  o mais usado) também vira `IN (...)`, e todas as etapas rodam de novo aqui (o WHERE só corta; MySQL/SQL Server
  comparam sem maiúscula). Atualizar Tudo e ↻ não releem fonte de fora da pasta (regra: nada de leitura silenciosa
  de caminho do disco; banco pede senha): mensagem agora cita arquivo ou banco. Dica do perfil não aparece na foto
  do MCP (o pelicano só desenha dica com cursor real), nem a dos botões da faixa.
  **Os N do topo**: Classificar seguido de Manter primeiras (até 1 milhão) usa `OrdenacaoEmDisco::com_limite`: guarda
  até 2N, ordena e corta em N (estável), sem disco. 20M linhas → 100: 19 s/233 MB → 6,1 s/4 MB.
  Bancos de verdade (contêineres locais, 300 mil linhas, teste ignorado `banco_grande_previa_e_where` com filtro por
  condição e pela lista/IN): PostgreSQL 16 28 ms × 145 ms, MariaDB 11 58 × 112, SQL Server 2022 36 × 229 (WHERE ×
  ler tudo), mesmas linhas nos três. MySQL de verdade (Oracle) não testado: só a MariaDB.
- **"=", seta e "+" davam "=+F11" (#173; 25/11/2026)**: depois de apontar a referência (seta, Shift+seta, clique, F4,
  cabeçalho, função da lista) o campo fx só ganhava o foco e o caret ficava depois do "="; agora os sete lugares usam
  `campo_fx::posicionar` (o mesmo do Tab da sugestão). Conferido no app com o roteiro: seta, várias setas, Shift+seta,
  segunda referência, dentro de SOMA( e cinco repetições sem pausa entre as teclas.
- **FeatherQuery com fontes grandes, como o Power Query (#172; 25/11/2026)**: importar o `planilha-4M-EA.fshz`
  (4 M linhas × 131 colunas) subia a 25 GB sem aviso. Agora:
  - **Prévia**: o editor trabalha nas primeiras 1000 linhas (`LINHAS_PREVIA_EDITOR`). Aba desta pasta: `ler_previa`.
    `.fshz`: `fshz_read::ler_fshz_previa` lê só os primeiros lotes Arrow de cada aba (o resto é descomprimido e
    jogado fora) e devolve o total de linhas; CSV: `csv_workbook::importar_csv_tsv_previa` lê as primeiras linhas e só
    conta o resto. Rodapé como o do Power Query: "131 COLUNAS, 1.000+ LINHAS · Perfil das colunas com base nas 1.000
    primeiras linhas; a fonte tem 4.000.000". Medido: 4M `.fshz` 179 MB / 5 s (era 25 GB); CSV de 817 MB 170 MB / 1,8 s.
  - **Carregar**: `FonteGrande` (pasta aberta ou arquivo a reabrir) e, para consulta nova em aba nova:
    só colunas (escolher/ordenar/renomear) → `sheet_query::preparar_copia` copia os blocos colunares (Arc,
    sem duplicar; formato por faixa com `styles.inserir_faixa`): 1M × 13 de 6,7 s/2 GB para 0,5 s/137 MB; o resto →
    `sheet_query::executar_para_aba` numa thread de fundo (`carga_em_fundo_openquery`, barra "Processando: N de M
    linhas lidas…"): etapas de linha uma linha por vez direto na aba, filtros do começo olham só a coluna
    (`teste_de_filtro`; 4M × 131 com filtro de 126 s para 11,7 s), Agrupar com acumuladores por grupo
    (`AgrupamentoEmFluxo`, memória pelo nº de grupos), e só depois de uma etapa global vira tabela. Arquivo só com
    a prévia é aberto inteiro na thread ao carregar (+1,2 GB no 4M, o tamanho de abrir).
  - **Consulta salva sobre arquivo grande** guarda só o cabeçalho (`_feather.fonteGrande`) e recusa atualizar sem
    reimportar (antes, rodaria vazia e apagaria o resultado anterior célula a célula, 524 M de `apply`, travando a
    janela); `Sheet::limpar_area` apaga em bloco. Leitura com a vigia de memória (`ler_intervalo_vigiado`).
  - Testes: `vigia_interrompe_a_leitura`, `copia_de_colunas_igual_a_leitura`, `executar_para_aba_igual_ao_caminho_da_tabela`
    (todas as contas do Agrupar), `previa_le_so_as_primeiras_linhas` (io), `previa_le_o_comeco_e_conta_o_resto` (io),
    `aba_grande_edita_na_previa_e_carrega_inteira` (app); medição `medir_memoria_featherquery` (ignorado).
  - **CSV aos pedaços no carregar**: `csv_workbook::CsvEmLotes` (pedaços de 16.384 registros, corte só entre
    registros, cada pedaço importado como a importação inteira) + `sheet_query::executar_linhas_para_aba` (qualquer
    fonte de linhas). CSV de 817 MB (spotify, 1,18 M linhas × 83) filtrado: 4,7 s, pico 270 MB; sem etapa: 14,6 s e
    o resultado de 1,6 GB. Teste `em_lotes_igual_a_importacao_inteira` (io).
  - **Agrupar sobre o CSV grande** (por artista, 69.414 grupos): 8,8 s, pico 369 MB.
  - **Nomes como os do Power Query**: "Fechar e Carregar", "Fechar e Carregar Para…", "Atualizar visualização" (o
    "Atualizar fonte" não passava pelo `tr!`); Ajuda F1 (`dados`) reescrita nas quatro línguas.
  - **"↻" da consulta salva em segundo plano**: `AtualizarSalva` usa a mesma carga em fundo (`instalar_resultado_grande`
    reaproveita id, aba e área de antes, apaga a área com `limpar_area` e recusa se a aba tem dados fora dela).
    1M × 13: 1,9 s, pico 526 MB, a mesma aba. Teste `limpar_area_deixa_a_aba_vazia_para_o_resultado_novo` (core).
  - **Painel Consultas como o do Power Query**: a linha mostra só o nome, o "↻" e o menu (o relógio só quando
    "Atualizar ao abrir" está ligado); ligar/desligar e Desvincular foram para o menu. O ícone "dots-vertical" não
    existia (aparecia "+"): teste `icones_dos_botoes_do_editor_existem`.
  - **`.fshz` lote a lote no carregar**: `fshz_read::ler_fshz_em_lotes` (cada `RecordBatch` gravado vira uma pasta de
    uma aba, montada pelo mesmo `montar_aba_lida`; o lote leva só os textos do dicionário que usa) numa thread que
    entrega um lote por vez pelo canal (`carregar_fshz_em_lotes`; CSV e `.fshz` dividem `carregar_em_lotes`).
    Arquivo de 4M × 131 gravado pela versão de hoje (lotes de 64 mil linhas): ler tudo 78 MB/9,7 s; filtro "H*"
    12,5 s, pico +330 MB (antes 19 s e 1,6 GB). Fica inteiro: aba com fórmula, FSH2 e arquivo antigo com lote de
    mais de 262 mil linhas (`MAX_LINHAS_POR_LOTE`; o `planilha-4M-EA.fshz` de outubro é um lote só — salvar de
    novo resolve). Teste `em_lotes_igual_a_abrir_inteiro` (io).
  - **Só as colunas que a consulta usa** (como o Power Query): filtros do começo + Agrupar/Escolher colunas leem só
    as colunas citadas (`sheet_query::colunas_usadas`; linha vazia nelas ainda conta se tem algo nas outras). Agrupar
    4M × 131 por uma coluna (1.000 grupos, soma 4.000.000 conferida): 88 s → 11 s no arquivo antigo (aberto inteiro,
    pico 1,8 GB); no regravado em lotes, 11,2 s e pico 330 MB. Rodapé sem "0 COLUNAS, 0 LINHAS" enquanto carrega.
  - Teste como usuário (25/11, app + roteiro MCP): CSV de 817 MB no editor 1,2 s/180 MB; filtro "Love*" carregado
    4,3 s/389 MB (6.671 linhas); 4M no editor 314 MB. Diferença do Power Query anotada: a setinha do cabeçalho abre o
    menu da coluna; no Power Query abre o painel de filtro (o menu é no botão direito). Feito: a setinha abre o
    Filtrar já em "Por lista de valores" da coluna (`Evento::FiltrarColuna`), o botão direito no título ou na setinha
    abre o menu; Ajuda F1 nas quatro línguas. Teste `setinha_do_cabecalho_abre_o_filtro_pela_lista_de_valores`
    (o roteiro não tem clique direito: o botão direito não foi conferido ao vivo).
  - Resta: atualizar consulta salva e
    "Aba atual" ainda passam pela tabela inteira (com a vigia); XLSX sem prévia leve. (26/11: a prévia do CSV
    respeita aspas: quebra de linha dentro delas não corta a prévia nem conta no total.)

- **Eixo X em vários níveis, como o Power BI (25/11/2026)**: `ChartConfig::category_levels` (colunas de fora, a mais
  de fora primeiro; a de dentro segue em `category_column_index`; `categoryLevels` no JSON só quando há). O motor junta
  os níveis com `SEP_NIVEL` (U+001F) e `agrupar_niveis` deixa juntos os pontos de cada grupo; resumir junta pela
  combinação. feather-charts (`formatado.rs`): rótulo de dentro no eixo e uma faixa por nível de fora com traços;
  barras deitadas e dicas usam `categoria_legivel` (" › "). Painel: uma lista por nível, × tira, "+ Adicionar nível",
  escolher a coluna de outro nível troca os dois. `.xlsx` sai com o rótulo unido e valores literais
  (`shortcut:` no `xlsx_write_graficos.rs`; sem `multiLvlStrRef`). Fica de fora: drill do Power BI, séries em linhas.
  **`[patch]` local da feather-charts no `crates/feathersheet/Cargo.toml`: lançar a v0.3.6 e trocar pela tag.**
  Testes: `eixo_x_em_dois_niveis` (core), `eixo_x_em_dois_niveis_mostra_o_de_dentro_e_uma_faixa_do_de_fora`
  (feather-charts), `eixo_x_em_varios_niveis` (app), `eixo_x_em_niveis_sai_em_rotulo_unido_e_xml_valido` (io).

- **Seleção de várias formas (#171; 25/11/2026)**: Ctrl+clique junta como o Shift+clique (camada `objetos/camada.rs`);
  arrastar uma das marcadas leva a seleção inteira e os grupos dela (`App::formas_que_movem_com`, também nas setas);
  Delete exclui todas num Ctrl+Z; "Agrupar" do botão direito deixou de ser "Em breve". Teste
  `selecao_de_varias_move_e_exclui_junto`. Durante o arraste só a forma puxada se desenha andando (as outras pulam ao
  soltar, como já era no grupo). Fica de fora: laço de seleção (Selecionar objetos do Excel). Novidade a pôr em
  `VERSOES` quando a 0.4.1 ganhar a entrada dela.

## v0.4.0 (24/11/2026)

Lançada a pedido ("Lançar 0.4.0 inteira", 24/11): versão 0.4.0 no `Cargo.toml`, `VERSOES` com 6 destaques (gravar
macro, macros de volta ao VBA, `.xlsb`, temas, janelas, linha do tempo) e as correções, README "New in v0.4.0" e as
tabelas da Planilha Pesada com a coluna v0.4.0. A 0.3.6 foi pulada (decisão de 24/11). Ficaram para a 0.4.1: linha do
tempo no `.xlsx` e a corrente de segmentações ligadas (#145), o resto do VBA (#143), botões de campo do gráfico
dinâmico, dinâmica refazendo só o grupo que mudou, recálculo (#142) e o #166 (sem reproduzir).


- **Planilha Pesada `.xlsx` × `.fshz` remedida (24/11/2026)**, `medir_abrir_calcular`, 16 núcleos, mediana de 3:
  `.xlsx` lê 3,4 s + calcula 1,5 s = 4,9 s (pico 0,82 GB; no app ~5 s e 312 MB pronta). O `.fshz` estava em 2,4 s
  (v0.2.0: 0,9 s): o texto do `.xlsx` de Data e Preço (`textos`, #138) ia como 2 milhões de avulsas ao lado das
  colunas, e a carga analisava e registrava cada uma para jogar fora. Agora `da_workbook` não grava o texto que é o
  próprio número ("157.99") e `para_workbook` deixa para depois das colunas a avulsa sem estilo de coluna numérica
  (só confere se o texto volta ao `textos`). `.fshz` novo: 31,3 MB, 1,1 s + 0,4 s = 1,5 s, pico 0,49 GB; os antigos
  abrem em 1,85 s. `comparar_xlsx_fshz`: 0 diferenças em 13 mi de células. Resta: a data vai como texto (o
  `textos` guarda "06/05/2026"), por isso o `.fshz` não volta aos 0,9 s. README com a coluna v0.4.0 nas duas tabelas.

- **Desempenho medido com 1 milhão de linhas (pedido de 24/11/2026: "teste a parte de desempenho")**.
  Dinâmica (`feathersheet-core/examples/medir_dinamica.rs`, mediana de 5): o layout compacto (o padrão do app) levava
  o dobro do tabular (2 campos de linha + valor: 350 ms × 166 ms) porque `montar_estruturado` montava o caminho em
  texto e procurava 3–4 tabelas por texto a cada linha e nível. Agora cada item vira um número uma vez por nível e o
  grupo é achado pelo par (pai, item) (`Agrupador` em `dinamica_layout.rs`); os textos e a árvore saem no fim, uma vez
  por grupo. A soma segue linha a linha na ordem da origem (mesmo resultado bit a bit; os 1029 testes do motor
  passam). 2 campos 350 → 183 ms (meta ≤ 200 ms cumprida), 1 campo 147 → 92 ms, 2 linhas + 1 coluna 571 → 333 ms.
  Arrastar um campo não trava a janela: a origem é lida aos pedaços (`ORCAMENTO`) e guardada, e a conta vai para o
  fundo. Recálculo (#142, `examples/medir_recalculo.rs`, 3 milhões de fórmulas e uma soma acumulada de 1 milhão):
  tudo 1,6 s; editar no meio 289 ms; editar A1 550 ms; célula sem dependentes 0 ms. Limite visto: escrever 4
  milhões de células uma a uma por `escrever_celula` leva 46 s (abrir arquivo e colar usam o caminho em lote).
  Novidade para o `VERSOES` da 0.4.0: "Tabela dinâmica com 1 milhão de linhas duas vezes mais rápida".

- **Gravar macro (pedido de 24/11/2026: "gravar as minhas iterações e virar macro")**, como o gravador do Excel.
  Macros ▸ Executar ▸ Gravar macro (e Referências relativas), também no menu clássico Macros ▸ Gravar macro…: a caixa
  (`app/gravador_macro.rs`, no molde do `inserir_varias`) pede o nome (`Macro1`…, só letras, números e `_`) e as
  referências relativas; o rodapé mostra "● Gravando Macro1 · Parar". Como funciona: depois de cada mensagem
  (`App::update`) o app colhe as transações novas de cada aba (`Sheet::edicoes_novas` + o novo
  `Sheet::transacoes_para_gravar`, que lê o histórico do Ctrl+Z: célula a célula, inclusive colagem compacta, troca
  de estilo de faixa e regravação de literais) e o `feathersheet_macros::gravador::traduzir` escreve a API das
  macros: `set`/`setFormula`/`clearContents`, um setter por campo de estilo que mudou (`setBold`, `setBackground`,
  `setNumberFormat` pelo `numFmt`…), `setColumnWidth`/`setRowHeight`; células com a mesma mudança numa chamada só
  (`"A1:C1"` ou várias áreas). Inserir/excluir linhas ou colunas entram à parte (`App::gravar_estrutura`, chamado
  em `edicao_formatacao.rs`), porque trocam o histórico pela foto da pasta. Outra aba sai como `sheets("Nome")`.
  Relativas: a macro guarda a célula ativa ao rodar e escreve `aqui(l, c, a, b)`. Ao parar, vira módulo novo e abre
  no editor. Limites (`shortcut:` nos dois módulos): classificar, mesclar, tabela, dinâmica, gráfico e objetos viram
  comentário; criar/renomear aba, seleção, filtro e zoom não entram; transação com mais de 500 células diferentes
  vira comentário. Testes: `tests/gravar_macro.rs` (core), `gravador::testes` (a macro gravada, rodada numa pasta
  limpa, deixa as mesmas células e estilos) e `gravador_macro::testes` (caixa, nome inválido, gravar, parar, módulo).
  Novidade para o `VERSOES` da 0.4.0: "Gravar macro: o que você faz vira macro, como no Excel".

- **Segmentação de dados no `.xlsx` (#145, 24/11/2026)**: a segmentação de uma dinâmica vai e volta. Gravar
  (`xlsx_write_segmentacao.rs`): `xl/slicerCaches/slicerCacheK.xml` (campo, dinâmica por `tabId` + nome, itens pela
  posição no `sharedItems` com `s="1"` nos escolhidos), `xl/slicers/slicerN.xml` da aba, o `graphicFrame` `sle:slicer`
  no desenho (à direita do resultado; com a forma reserva em `mc:Fallback`), o nome `Slicer_<campo>` = `#N/A`, o
  `x14:slicerCaches` do livro, o `x14:slicerList` da aba (no mesmo `extLst` dos minigráficos) e o
  `x14:pivotCacheDefinition pivotCacheId` no cache da dinâmica (o mesmo `n` do `cacheId`). Os campos da segmentação
  passam a ter os itens no cache. Ler (`xlsx_read/segmentacoes.rs`): o cache casa com a dinâmica pelo `tabId` + nome;
  a primeira dinâmica citada fica com a segmentação, as outras vão em `liga`. Segmentação de dinâmica sai do aviso
  de "não convertido" (a de tabela comum fica), e a forma reserva dela não conta como forma. Conferido: teste
  `segmentacao_vai_e_volta` (`tests/dinamica_xlsx.rs`), LibreOffice abre e refaz a dinâmica com o filtro, e os nomes e
  atributos obrigatórios batem com o XSD do MS-XLSX (Apêndice A; o `lxml` não carrega o conjunto de esquemas, então
  a conferência foi por leitura). Limites (`shortcut:` no módulo): as dinâmicas ligadas vão com o filtro mas sem a
  corrente (o Excel exige cache comum, e cada dinâmica grava o seu); a linha do tempo (`x15:timeline`) ainda não vai.
  Sem Excel para abrir de verdade.
  Novidade para o `VERSOES` da 0.4.0: "Segmentação de dados de tabela dinâmica vai e volta no .xlsx".

- **Documentação conferida com o código (24/11/2026)**: `PARIDADE-EXCEL.md` recontado lendo o rótulo de cada botão
  da faixa (250 / 290, 86,2%; botão "Em breve" não conta; por funcionalidade 32 feitas, 49 parciais, 36 faltando),
  `ROADMAP.md` da raiz com as caixas feitas desde a 0.2.0 marcadas, README com v0.3.4, v0.3.5 e o que vem na 0.4.0,
  índice `docs/README.md` apontando para os planos atuais. "Imprimir títulos" do Excel (repetir linhas em cada página)
  continua faltando: `titulos_linhas` só vai e volta no `.xlsx`, não há onde escolher nem a impressão repete; o botão
  "Imprimir títulos (A, B, 1, 2)" é o de cabeçalhos. Ajuda F1: de 199 botões, 75 não eram citados; entraram os que
  são recurso de verdade (Gráfico dinâmico, Repetir rótulos, Subtotal, Região atual, Quebras de página, Imprimir
  títulos A/B/1/2, Travar proporção, Efeitos da imagem, Duplicar aba, Pintar linha/coluna, AutoSoma, Trazer para
  frente/Enviar para trás, Atribuir macro) nas quatro línguas; o
  resto é alinhamento (Centro, Topo), ocultar/reexibir e botões "Em breve".

- **Faixa recolhida como no Excel (pedido de 24/11/2026: "o ribbon minimizado muda os títulos e as posições de
  lugar")**: recolhida, a linha das abas era trocada pelos menus clássicos (ARQUIVO, EDITAR…). Agora as abas ficam as
  mesmas e no mesmo lugar; clicar numa abre a faixa por cima da planilha (opaca, com sombra; `App::faixa_temporaria`),
  outra aba troca, e clicar fora, Esc, a mesma aba ou Expandir fecha. Os menus clássicos ficam no modo micro e no
  botão Menu. Foto `FEATHERSHEET_CAPTURAR_FAIXA=recolhida` e `=recolhida:inserir`. Teste
  `faixa_recolhida_abre_a_aba_por_cima_como_no_excel`. Ajuda F1 (Começar) nas quatro línguas.
  Novidade para o `VERSOES` da 0.4.0: "Faixa recolhida como no Excel: as abas não mudam e abrem a faixa por cima".

- **Bateria de `.xlsm` reais (#143; 24/11/2026)**, sem o usuário: `scripts/bateria-xlsm/` baixa 54 `.xlsm` de
  repositórios públicos do GitHub (`fontes.txt`, um por repositório), converte cada um com o `converter_vba` e resume
  por motivo. **Só converte**: rodar macro de terceiros foi barrado pela permissão (código alheio), então a meta "95%
  rodando igual" é medida pela conversão. Achados: (1) projetos em GBK e 1254 não convertiam (#169: nome do módulo
  pela página de código errada; agora pelos registros Unicode e `encoding_rs` para o fonte e a volta); (2) **módulos
  de classe** eram a maior fatia do que não convertia → `gerar/classe.rs`: objeto JS com os campos, métodos como
  `Classe_metodo($eu, …)` pela fila da macro, `novo_Classe()` com `Class_Initialize`, Get/Let/Set como
  `Classe_get_x`/`Classe_set_x`, `Me` é `$eu`; formulário (também classe no VBA) fica de fora (`Programa::e_classe`).
  Placar: 76,0% → 80,2% das instruções convertidas (15.913 → 18.989), 54 de 54 arquivos convertem. Testes
  `modulo_de_classe_vira_objeto_com_metodos` e `modulo_de_classe_roda_no_motor` (roda no Falcão).
  Novidade para o `VERSOES` da 0.4.0: "Macros VBA com módulos de classe e em qualquer página de código convertem".
  **Segunda rodada (mesmo dia)**: `Enum` vira constantes (`sintaxe/instr.rs::enumeracao`, valores dobrados para
  número; `Enum.Membro` em `expr.rs::membro`), constante pública de outro módulo comum é achada (`Gerador::global`),
  e a compilação condicional (`sintaxe/precompilar.rs`: `#If/#ElseIf/#Else/#End If/#Const`, ramo do Windows 64 bits,
  linhas descartadas em branco). Placar 80,2% → 82,9% (20.225 convertidas). Teste
  `enum_constante_de_outro_modulo_e_if_de_compilacao_rodam`.
  **Terceira rodada**: `GoTo trata` de dentro do `try` (o rótulo do `On Error GoTo trata`) vira
  `throw { number: 0, message: '' }` e cai no `catch` com `Err.Number` 0, como no VBA (`Gerador::tratador`).
  Placar 82,9% → 84,1%. Teste `goto_para_o_tratador_de_erro_roda`. Fica: rótulo do tratador dentro de `With`/`If`.
  **Quarta rodada**: `Type … End Type` vira módulo de classe sintético só com campos (`InfoModulo::registro`,
  `Modulo::registros`); a variável (local, de módulo ou campo) já nasce com o objeto (`Gerador::inicial`).
  `shortcut:` cópia por referência e sem matriz de registros. Placar 84,1% → 84,7%. Teste `type_do_vba_roda_no_motor`.
  **Quinta rodada**: objeto que vem de função do próprio VBA (`Set json = JsonConverter.ParseJson(t)`, o VBA-JSON)
  vira objeto dinâmico (`gerar/dinamico.rs`): `x(k)` → `vba.item`, `x.Count`/`x.Exists(k)` → `vba.membro`, e
  `Variant` com chave de texto (`v("nome")`) também. Corrigido junto: `Set NomeDaFuncao = objeto` virava variável local
  em vez do retorno. Placar 84,7% → 87,2%. Teste `objeto_de_funcao_do_projeto_roda_como_dicionario`.
  **Sexta rodada**: `On Error GoTo trata` dentro de um `If` do topo (`If DEPURAR Then On Error GoTo 0 Else On Error
  GoTo trata`) abre o `try`, e outro `On Error GoTo trata` dentro dele vira nada (11 dos 54 arquivos tinham);
  o teto do analisador de expressões passou a ser de **profundidade** (512, o que protege a pilha da #129) e não de
  nós (agora 20 mil): matriz de 17 `Array(…)` de 31 números numa linha com `_` converte; `m(1)(2)` num `Variant`
  vira item de item. Placar 87,2% → 87,3%. Testes `on_error_goto_dentro_de_if_e_repetido_roda`,
  `matriz_de_matrizes_larga_converte`; `vba_aninhado_demais_nao_derruba_e_o_normal_continua` segue passando.
  **Sétima rodada**: `ListObjects` (tabelas): API nova das macros `sheet.tableRange(nome|posição, parte)`
  (`feathersheet-macros/src/tabelas.rs`: `range`, `data`, `header`, `totals`, `col:N`, `datacol:N`, `rows`; a linha de
  totais fica fora da área, em `r1 + 1`) e `gerar/tabela.rs` liga `.Range`, `.DataBodyRange`, `.HeaderRowRange`,
  `.TotalsRowRange`, `.ListColumns(n).Range/.DataBodyRange` e `.ListRows.Count` a intervalos com endereço lido ao
  rodar; variável `As ListObject` guarda o nome e a aba. Corrigido junto: `Cells(l, c)` sobre um intervalo de várias
  células devolvia o intervalo deslocado inteiro (agora uma célula, `resize(…, 1, 1)`). Ajuda das macros com
  `tableRange`. Testes `partes_da_tabela_pelo_nome_e_pela_posicao`, `listobjects_le_as_partes_da_tabela`.

- **Gráfico dinâmico vai e volta no `.xlsx` (24/11/2026)**: o `pivotSource` do gráfico (id da dinâmica) sai como
  `<c:pivotSource><c:name>Aba!Nome</c:name><c:fmtId val="0"/></c:pivotSource>` (`xlsx_write_graficos::chart_space`,
  nome pelo `xlsx_write_dinamica::nomes_por_id`, que usa a mesma numeração das partes) e, na leitura, o nome
  (`[Arquivo]Aba!Nome`) acha a dinâmica lida e o gráfico volta ligado ao id dela. `shortcut:` sem o nome do arquivo
  entre colchetes e sem conferir no Excel. Teste `grafico_dinamico_vai_e_volta_ligado_a_dinamica`.

- **`.fshz` antigos voltam a abrir (#168; 24/11/2026)**: o apache-arrow do app TypeScript gravava o esquema só no
  rodapé do bloco; o leitor em fluxo (`arrow_fluxo.rs`) via o lote antes do esquema e recusava. Agora, lote sem
  esquema remonta o bloco na memória e lê pelo rodapé (`ler_pelo_rodape`, `FileReader` do arrow). O exemplo
  `exemplos/planilha-pesada.fshz` era um desses e os testes que o usam se pulavam calados (`.ok()?`): agora falham.
  Novidade para o `VERSOES` da 0.4.0: "Arquivos .fshz das primeiras versões voltam a abrir".

- **Nova janela, Organizar tudo, Alternar janelas (#83; 24/11/2026)**, decidido sem o usuário: Exibir ▸ Janela.
  A Nova janela (`Auxiliar::NovaJanela`, `app/nova_janela.rs`) é uma vista da pasta noutra janela do sistema: abas
  no alto, a grade da aba escolhida com rolagem própria, imagens/formas/gráficos/tinta, ao vivo; reaproveita o
  `Painel` e o `desenhar_outro_painel` da janela dividida. Roda rola a vista; clique leva a principal à aba e
  célula e a traz para a frente (`Msg::NaNovaJanela`). Organizar tudo: as duas lado a lado com metade da largura
  da principal (Wayland não deixa mover). Alternar janelas: foco numa e noutra. `shortcut:` a nova janela não
  edita no lugar. Teste `nova_janela_mostra_outra_aba_e_clique_leva_a_principal`. Ajuda F1 nas quatro línguas.
  Com a divisão em quatro, a #83 está completa.
  Novidade para o `VERSOES` da 0.4.0: "Nova janela da mesma pasta (para outro monitor), Organizar tudo e Alternar
  janelas".

- **Dividir em quatro (#83, parte; 24/11/2026)**: Exibir ▸ Janela ▸ Em quatro, grade 2×2. `painel_dividido.rs` passou
  de um painel extra para `outros: Vec<Painel>`, cada um com o seu `lugar` (0..3), e o ativo com `lugar_ativo`;
  clicar num outro troca os dois de papel e de lugar (`Msg::NoOutroPainel(i, …)`, `Msg::Dividir(Divisao)`). Mudar
  de modo sobra ou completa painéis (`arrumar`). Foto `FEATHERSHEET_CAPTURAR_DIVIDIR=quatro`. Teste
  `dividir_em_quatro_e_voltar_para_dois`. Ajuda F1 nas quatro línguas. Falta: Nova janela, Organizar tudo,
  Alternar janelas.
  Novidade para o `VERSOES` da 0.4.0: "Dividir janela em quatro painéis, cada um com a sua aba".

- **Temas da pasta (#80; 24/11/2026)**, tela decidida sem o usuário, referência Layout da Página ▸ Temas do Excel:
  grupo Temas no começo da aba (Temas ▾, Cores ▾, Fontes ▾ no menu suspenso da faixa; Efeitos fica de fora). Tema =
  12 cores na ordem do `theme="n"` + fonte de título e de corpo, em `Workbook::tema` (JSON; `tm` no `.fshz`). Como
  células e formas guardam a cor e não o índice, trocar o tema remapeia em todas as abas cada cor do tema antigo e
  os tons 80/60/40% mais claros e 25/50% mais escuros (o mesmo `aplicar_tint` da leitura do `.xlsx`) para as da
  mesma posição no novo, e as fontes título/corpo (`Sheet::remapear_estilos` no motor; formas: preenchimento,
  contorno, cor e família do texto). Um Ctrl+Z pela foto da pasta. `.xlsx`: `theme1.xml` gravado só quando a pasta
  tem tema ("Padrão" vira Calibri) e lido de volta (`cores::tema_da_pasta`). Seis temas prontos com nomes e paletas
  próprios; o primeiro tem as cores do Office. Testes `troca_cores_e_fontes_de_todos_os_estilos` (motor),
  `tons_como_o_excel`, `trocar_o_tema_recolore_celulas_e_formas`, `tema_da_pasta_vai_e_volta_no_xlsx`. Foto
  `FEATHERSHEET_CAPTURAR_JANELA=menu_temas`. Ajuda F1 nas quatro línguas. Limite: célula sem fonte própria usa a
  da interface (não muda com a fonte de corpo do tema).
  Novidade para o `VERSOES` da 0.4.0: "Temas da pasta: troque cores e fontes de tudo de uma vez (Layout da Página)".

- **Grupo de formas estica e gira inteiro (#79; 24/11/2026)**: esticar uma forma do grupo pelas alças escala as
  outras na mesma proporção a partir da borda que ficou parada (`esticar_grupo`); girar pela alça ou por Girar 90°
  roda cada forma em volta do centro do grupo e dá a elas o mesmo giro (`girar_grupo`). Sai o `shortcut:` antigo.
  Teste `grupo_estica_e_gira_inteiro`. Ajuda F1 nas quatro línguas. Com o `grpSp` no `.xlsx` (já feito), a #79 está completa.
  Novidade para o `VERSOES` da 0.4.0: "Esticar ou girar uma forma de um grupo leva o grupo inteiro".

- **Linha do tempo da dinâmica (#145, parte; 24/11/2026)**, referência a Linha do Tempo do Excel: Inserir → Filtros →
  Linha do tempo (o botão era "em breve") e Ferramentas na aba Tabela Dinâmica. Escolhe um campo de data (formato
  data na 1ª linha de dados) e mostra um cartão com níveis Anos/Trimestres/Meses/Dias e a fileira de períodos
  (até 400, começando dois antes da escolha). Clique escolhe; outro clique estende a partir de um período sozinho;
  o mesmo de novo limpa. O período vira `dinamica_layout::Periodo` nas opções (o motor compara o dia da data,
  então vale para milhões de linhas; texto/vazio saem). Os três lugares que testavam filtros passaram a usar
  `Opcoes::passa`. JSON `linhasTempo` (col, nivel, min, max, de, ate); a extensão das datas é lida ao inserir
  (amostra acima de 50 mil linhas, `shortcut:` em `extensao`). `dinamica_importada` também aplica o período.
  Foto `FEATHERSHEET_CAPTURAR_DINAMICA=tempo`. Testes `periodo_da_linha_do_tempo_filtra_pela_data` (motor),
  `periodos_por_nivel_e_clique_que_estende`, `linha_do_tempo_filtra_a_dinamica_pelo_periodo`. Ajuda F1 nas quatro
  línguas. Falta da #145: gravar/ler segmentação e linha do tempo no `.xlsx`.
  Novidade para o `VERSOES` da 0.4.0: "Linha do tempo: filtre a tabela dinâmica por anos, trimestres, meses ou dias".

- **Conexões de relatório da segmentação (#145, parte; 24/11/2026)**, referência o "Conexões de Relatório" do Excel:
  botão de corrente no cartão da segmentação abre a lista das outras dinâmicas com a mesma origem (`fonte` igual),
  cada uma marcável. A segmentação guarda `liga` (ids) no JSON da dinâmica (`dinamica_ui::Segmentacao`); escolher
  ou limpar itens filtra as ligadas no mesmo campo (e o cartão delas acompanha), desligar ou apagar a segmentação
  devolve a ligada inteira. A conta de fundo (origem grande) ganhou fila: uma dinâmica por vez, a mesma pedida de
  novo recomeça (`Fundo::fila`, `proxima_da_fila`). Limite: o id da dinâmica é único só por aba (`shortcut:` em
  `localizar_por_id`). Foto `FEATHERSHEET_CAPTURAR_DINAMICA=conexoes`. Testes
  `segmentacao_ligada_filtra_outra_dinamica_da_mesma_origem`, `segunda_dinamica_espera_na_fila_da_conta_de_fundo`.
  Ajuda F1 (tabelas) nas quatro línguas. Falta da #145: linha do tempo e `.xlsx` (precisa de arquivo do Excel).
  Novidade para o `VERSOES` da 0.4.0: "Segmentação de dados filtra várias tabelas dinâmicas da mesma origem
  (Conexões de relatório)".

- **Relatório da conversão do VBA (24/11/2026)**, tela decidida sem o usuário, referência o Verificador de
  Compatibilidade do Excel: diálogo comum por cima do editor de macros (`app/relatorio_vba.rs`) com o resumo
  (macros, eventos, formulários, pendências) e duas seções, "Não convertido" e "Pode agir diferente", cada item com
  módulo · linha, motivo e até 4 linhas do VBA. Botões: Copiar relatório (texto inteiro), Abrir no editor (o módulo
  `VBA_pendencias_<arquivo>`), Fechar. Abre sozinho depois de Importar VBA com pendência; abrir um `.xlsm` só guarda.
  Entradas: Macros → Editor → Relatório do VBA (também Importar VBA, que só existia no menu do editor) e Arquivo →
  Relatório da conversão do VBA no editor; pedido da janela principal abre o editor. Foto
  `FEATHERSHEET_CAPTURAR_JANELA=relatorio_vba`. Teste `relatorio_da_conversao_lista_pendencias_e_abre_o_modulo`.
  Ajuda F1 (tópico vba) nas quatro línguas.
  Novidade para o `VERSOES` da 0.4.0: "Relatório da conversão do VBA: o que não converteu e o que pode agir
  diferente, com o trecho original".

- **Auditoria de 24/11/2026 (correções)**: (1) o roteiro de atualização do macOS apagava `/Applications/FeatherSheet.app`
  antes de copiar o novo; cópia que falhasse (disco cheio) deixava a pessoa sem programa. Agora copia para
  `FeatherSheet.app.novo`, depois apaga e renomeia (`atualizacao.rs`, teste `roteiros_mostram_e_conferem_antes_de_instalar`).
  (2) O tracejado "formigueiro" da área copiada não andava: o `LineDash::offset` era jogado fora porque o pelicano
  não recebe deslocamento. `compat::tracejado_deslocado` gira o padrão (teste `tracejado_anda_com_o_deslocamento`);
  quando a pelicano ganhar deslocamento no `Stroke`, passar direto. (3) `AGORA()`/`HOJE()` relêem o fuso do sistema a
  cada pulso de 1 s (`MonitorPulso`): o horário de verão mudava com o app aberto e ficava 1 h fora. (4) Apagados
  `estilo_de_json` (só um teste usava) e o que sobrava sem uso do `compat.rs` (o `allow(dead_code)` justificado pela
  GUI do Iced, já aposentada). Conferido sem o Excel: a extensão do `exportPdf`/`docs.fill` já era cobrada no
  `feathersheet-macros/src/pasta.rs` (`com_extensao`).
  Novidade para o `VERSOES` da 0.4.0: "A borda tracejada da área copiada volta a se mover" e "Atualizar no Mac não
  apaga o programa se a cópia falhar".

- **FeatherQuery: arquivo como segunda fonte de Mesclar/Acrescentar (24/11/2026)**: botão "Arquivo…" na Fonte
  secundária do assistente (`Evento::ArquivoComoFonte` marca `importar_como_fonte`; a leitura é a mesma da fonte
  principal, em tarefa separada, e a tabela entra em `fontes` como "Arquivo: nome" e já fica escolhida). A foto vai
  no registro (`_feather.fontesArquivo`, `registro::gravar_fontes_de_arquivo`/`fonte_de_arquivo`) e Atualizar relê
  dela, nunca o disco sem pedir. Foto `_JANELA=openquery:juntar`. Teste
  `arquivo_como_segunda_fonte_vai_e_volta_na_consulta_salva`. Ajuda F1 nas quatro línguas.
  Novidade para o `VERSOES` da 0.4.0: "FeatherQuery: mescle ou acrescente direto com um arquivo, sem passar por uma aba".

- **Escopo ao criar um nome (24/11/2026)**, tela decidida sem o usuário (pedido dele: "não quero que nada dependa de
  mim"), referência o "Novo nome" do Excel: no formulário Novo do Gerenciador, a lista Escopo (Pasta de trabalho e as
  abas; aba chamada "Pasta de trabalho" vai entre aspas); editar mostra o escopo sem trocar, como o Excel.
  `nomes_ui::Estado::escopo`, `Evento::Escopo(posição)`, conferido por foto (`_DIALOGO=nomes_novo`). Teste
  `novo_nome_com_escopo_de_uma_aba` (=Taxa vale 0,1 na aba do escopo e 0,2 no resto). Ajuda F1 nas quatro línguas.
  Novidade para o `VERSOES` da 0.4.0: "Gerenciador de nomes: escolha a aba (Escopo) ao criar um nome".

- **Itens de filtro e segmentação em origem grande (24/11/2026)**: a lista lia só as primeiras 20 mil linhas; no
  2026_03 a segmentação LINHA mostrava 1 de 13 itens (1, 2, 3, 30KM, LOCOM…). Ler a coluna inteira leva 0,66 s,
  então `dinamica_ui/itens.rs` lê aos poucos (25 ms por pulso, `Evento::ItensPasso`, assinatura só enquanto lê),
  guardado por (id da aba, versão, área, coluna); enquanto lê, a lista conta como cortada (sem filtro inclusivo) e,
  ao terminar, a segmentação e o filtro aberto recebem a lista inteira. "Mostrar páginas de filtro" durante a
  leitura diz que ainda está lendo (antes dizia "itens demais" com 3 itens). Conferido por foto no arquivo real.
  Teste `item_depois_da_amostra_aparece_quando_a_leitura_termina`.
  Novidade para o `VERSOES` da 0.4.0: "Segmentação e filtro de tabela dinâmica com milhões de linhas mostram todos os itens".

- **#166 investigado sem o usuário (24/11/2026)**, com o próprio `2026_03 tabela dinamica.fshz` (13,7 mi de linhas,
  53 colunas; dinâmica de 12.664 linhas, 5 campos em Linhas, desvio padrão). Medido: conta inteira 7,3 s; gravar o
  resultado vindo do fundo 80 ms; criar vazia µs; prévia do gráfico (SVG) 6–9 ms. Pela janela (captura + roteiro +
  vídeo + `perf` + `gdb` com o app como filho): trocar de aba, Campos, Atualizar, Gráfico dinâmico e as opções do
  gráfico não prendem a janela (o gdb mostrou a thread principal parada no laço de eventos; o "travamento" do
  roteiro era a pergunta de salvar no `sair`). O caminho que prende: o **MCP ao vivo** recalculava na thread da
  janela (`dinamica_ui/mcp.rs`), 7 s por pedido; agora `atualizar_pelo_mcp` manda a origem grande para a conta de
  fundo (criar = vazia + fundo; atualizar todas = uma no fundo, as outras grandes esperam; com uma conta andando,
  recusa com o motivo) e responde na hora. Teste `origem_grande_pelo_mcp_vai_para_o_fundo`. `FEATHERSHEET_VIGIA_STDERR=1`
  manda as linhas `[tela] presa` também para o terminal. A trava de 1,5 s no `Aberto` não se repetiu medida por partes
  (10,7 ms na janela; foi a máquina gravando vídeo e em swap). "Mostrar páginas de filtro" com origem grande é
  recusado antes de calcular (a lista de itens fica cortada), então não chega a prender a janela.

- **`.xlsm` gravado conferido sem Excel (24/11/2026)**: `scripts/conferir-xlsm/` (LibreOffice snap, perfil isolado em
  `~/snap/libreoffice/common`, Basic que abre o arquivo, lista os módulos importados, roda a macro e lê as células)
  e o `olevba` (oletools, num venv) como segundo leitor do `vbaProject.bin`. Arquivos de prova:
  `gerar_xlsm_para_conferir_fora` (`--ignored`, `FEATHERSHEET_XLSM_SAIDA`). Resultado: os dois leem o projeto
  (os 23 módulos da planilha real); a macro roda igual em pt-BR e en-US ("Total: 30.85", `Math.round(2.5)` = 3,
  `toFixed`, `=SUM`). Achados e corrigidos:
  1. `.length` de vetor virava `Len(vetor)` (erro no VBA) → `JsTamanho` (UBound−LBound+1 ou Len).
  2. `!x`/`&&`/`||`/`if (x)` com valor não lógico: `Not 10.5` é -11 (verdadeiro) e `If "texto"` dá erro →
     `JsVerdade` (falso: vazio, "", 0, False), comparação e `Not` seguem direto (`Tipo::Logico`).
  3. **Grave**: macro convertida e editada voltava inteira; na planilha real, acrescentar um procedimento trocava o
     `Botão1_Clique` (procuração no Word) por uma tradução com o Word comentado. Agora `traduzir_mudancas` compara
     com a conversão original (`App::macros_vba_originais`, guardada ao instalar) e só volta função nova ou com texto
     diferente, e o código solto se mudou; o módulo fica byte a byte com o original mais o procedimento novo.
  Recuo das ajudas `JsTexto` corrigido (o `\` de continuação do Rust comia os espaços). Evento VBA não dispara no
  LibreOffice por mudança feita pela API: os eventos foram conferidos só pela leitura (os dois leitores).
  Testes `tamanho_de_vetor_e_verdadeiro_como_no_js`, `so_o_que_mudou_volta_para_o_vba` e a planilha real agora
  exige o módulo igual ao original mais o procedimento novo.

- **Atualização no Mac (#167, 24/11/2026)**: o roteiro baixava `FeatherSheet-macos.dmg` (404 desde a v0.3.3, que publica
  `FeatherSheet-<versão>-macos-intel.dmg` e `…-apple-silicon.dmg`) e conferia no `SHA256SUMS`, que não traz os
  `.dmg`. Agora `Instalacao::arquivo(versao)` monta o nome pela versão e pelo `target_arch` desta cópia e o Mac
  confere pelo `<arquivo>.dmg.sha256`. Teste em `roteiros_mostram_e_conferem_antes_de_instalar`. Quem está numa
  versão antiga no Mac continua sem atualizar sozinho: precisa baixar a 0.4.0 à mão uma vez.

- **FeatherQuery: tipos Moeda e Percentual (#94, 24/11/2026)**: o menu do 123/ABC ganhou Moeda e Percentual
  (`TIPOS` em `openquery_ui/janela.rs`); o motor (`consulta/query.rs::converter`) lê dinheiro de qualquer língua
  com `celulas::input::numero_de_moeda` (símbolo R$/US$/$/€/£ antes ou depois, espaço ou nbsp de milhar, sinal ou
  parênteses; com ponto e vírgula o último é o decimal; um separador só é milhar se repete ou tem 3 algarismos
  depois). Percentual: "15,5%" → 0,155; número sem "%" fica como está (como o Power Query). O cabeçalho mostra
  `$`/`%`; M: `Currency.Type`/`Percentage.Type` nos dois sentidos. A aba carregada agora recebe também os formatos
  das etapas de tipo (`formatos_das_etapas`; antes só os da fonte: data tipada na consulta chegava como 46322).
  **Bug de dinheiro corrigido**: `parse_literal("$1,234.56")` dava 1,23456 (a vírgula virava decimal); com os dois
  separadores, o último é o decimal. Testes `dinheiro_nas_quatro_linguas`, `tipar_moeda_e_percentual_le_as_quatro_linguas`,
  `tipo_moeda_e_percentual_leem_as_linguas_e_a_aba_fica_formatada`. Ajuda F1 (FeatherQuery) nas quatro línguas.
  Teste instável notado: `formato_personalizado::digitos_milhar_casas_e_texto_fixo` falhou 1 em 3 na suíte do
  core (corrida com a língua global); sozinho passa.
  Novidade para o `VERSOES` da 0.4.0: "FeatherQuery: tipos Moeda e Percentual, que leem valores escritos em qualquer língua".

- **Eventos voltam para o VBA** (24/11/2026): `js_para_vba::traduzir_evento` (aoMudar, aoSelecionar, aoAtivar,
  aoAbrir, antesDeSalvar, antesDeFechar) com a assinatura do Excel; o evento convertido (função `Worksheet_Change`
  + chamada no fim + caixa `$cancelar`/`{ $ref, v }`) volta à forma de antes; `valores.intervalo` → `Target`,
  `valores.comoSalvar` → `SaveAsUI`, `wb.cancelSave/cancelClose()` → `Cancel = True`. O app põe o evento no
  módulo de documento (o da pasta ou o da aba pelo codinome; pasta sem VBA ganha projeto novo antes). O tradutor
  também entende as ajudas `vba.*` que o conversor de ida mais usa (celula, cint, eq, faixa, n, mid, cat, str,
  len, soma, mod, msgBox, trim, cmp, replace, split, round bancário…) e `sheet.value`. Testes
  `evento_convertido_volta_com_a_assinatura_do_excel`, `evento_escrito_aqui_vira_o_corpo`,
  `evento_editado_vai_para_o_modulo_da_aba_e_da_pasta`.

- **Caminho de volta JS → VBA, etapa 5: Salvar `.xlsm`** (24/11/2026, `app/macros_para_vba.rs`): antes do
  retrato, as macros fora do VBA (`macros_fora_do_excel`) são traduzidas; a editada troca só os procedimentos dela
  no módulo VBA de origem (`// Convertida do VBA de X (módulo M).`); a criada aqui vira módulo novo (nome sem `/`,
  31 letras, único); pasta sem VBA ganha `projeto_novo` (codinomes `EstaPasta_de_trabalho`/`PlanilhaN`); eventos
  editados ainda ficam de fora, com aviso. Pendências da tradução vão para o monitor (F12) e o status resume.
  O tradutor não cria mais um Sub para o `Ola();` solto que só chama a própria função. Ajuda F1 (tópico VBA) nas
  quatro línguas reescrita. Testes `salvar_xlsm_leva_a_editada_e_a_nova_para_o_vba` e, com a planilha real
  (`--ignored`), `planilha_real_editada_vai_e_volta_pelo_xlsm` (o procedimento novo no módulo de origem, todos os
  outros módulos e formulários iguais, o `.xlsm` reabre). **Conferir no Excel de verdade: com o usuário.**
  Novidade para o `VERSOES` da 0.4.0: "Macros editadas ou criadas no FeatherSheet voltam para o VBA ao salvar em .xlsm".

- **Caminho de volta JS → VBA, etapa 4: o tradutor** (24/11/2026, `feathersheet_vba::js_para_vba`, lê o JS com
  o `falcao-sintaxe`, mesma tag do motor): funções (Sub/Function), `let/const`, `if/else if`, `for` simples →
  `For…To…Step`, outros → `Do While`, `for…of`, `while`, `do…while`, `switch` → `Select Case`, `break` →
  `Exit For/Do`, `sheet.get/set/range/cell/getText/getLastRow/setFormula/setNumberFormat/clear…`, `wb.sheet`,
  matriz literal no `set` (uma célula por linha), `alert/confirm/prompt/log`, `Math.*`, métodos de texto e o
  `docs.fill` (vira o Word por `CreateObject`). Cuidados de língua: número no código com ponto; fórmula fixa pelo
  `.Formula` em inglês (a conversão do `.xlsx`, passada por quem chama), calculada pelo `.FormulaLocal` com aviso;
  `Math.round` como `Int(x + 0.5)` (o `Round` do VBA é bancário); número juntado a texto pela função `JsTexto`
  do próprio módulo (ponto em qualquer Windows, como o JS; o `&` do VBA poria vírgula em pt-BR); `toFixed`
  idem. O que não converte vira `' JS não convertido` + pendência. Testes: 6 de unidade e a **ida e volta**
  `tests/ida_e_volta_js_vba.rs` (JS → VBA → JS pelo conversor, os dois rodados no motor dão as mesmas células;
  foi ela que achou o `Total: 8641,5` × `8641.5`). Falta a etapa 5 (ligar no Salvar `.xlsm`) e traduzir os
  motivos das pendências.

- **Caminho de volta JS → VBA, etapas 1 a 3** (24/11/2026; o usuário escolheu "gerar VBA de verdade"):
  `ovba_gravar::comprimir` (MS-OVBA §2.4.1.3; volta igual pelo descompressor; o exemplo da especificação sai do
  mesmo tamanho, mas não byte a byte: num empate de três candidatos o exemplo usou outro critério, e o Excel só
  descomprime) e `ovba_projeto`: `projeto_novo` (pasta, abas e módulos padrão, referência stdole, `PROJECT` com
  `CMG`/`DPB`/`GC` pela cifra do §2.4.3) e `alterar_projeto` (troca o código de módulos existentes guardando as
  linhas `Attribute`, acrescenta módulos padrão, `_VBA_PROJECT` 0xFFFF para o Excel recompilar, tira o `__SRP_*`).
  Testes de unidade e dois com o `.xlsm` real do usuário (`--ignored`): a cifra decifra o que o Excel gravou e
  alterar o projeto real deixa todos os outros módulos e os formulários iguais. Falta: o tradutor JS → VBA
  (etapa 4) e ligar no Salvar `.xlsm` (etapa 5); conferir no Excel de verdade fica com o usuário.

- **Aviso: macro JavaScript não vai no `.xlsx`/`.xlsm`** (24/11/2026; furo achado ao olhar o "caminho de volta
  JS → VBA"): o `.xlsm` regrava o `vbaProject.bin` original e o JavaScript só vive no `.fshz`, então macro criada
  ou editada aqui sumia calada ao reabrir o `.xlsm`. Agora a conversão guarda a marca de cada módulo
  (`App::macros_do_vba`, só na sessão) e o salvar em formato do Excel diz quantas não vão
  (`macros_fora_do_excel`). Ajuda F1 (tópico VBA) nas quatro línguas. Teste
  `macro_editada_ou_nova_nao_vai_para_o_excel_e_avisa`. O caminho de volta de verdade (gerar VBA a partir do JS e
  gravar um `vbaProject.bin` novo) continua aberto: é decisão de escopo do usuário.

- **MCP: PDF da aba** (24/11/2026, `sheet_impressao` acao `pdf`, ao vivo): a página da aba (papel, orientação,
  escala, margens, áreas) vira `ConfigPagina` como no Salvar PDF; gravação atômica; `shortcut:` gera na thread da
  janela, por isso o teto de 300 mil células (acima, a IA é mandada para Arquivo ▸ Imprimir). Teste `pdf_pelo_mcp`.

- **MCP `sheet_imagem`** (24/11/2026, ao vivo): listar, inserir de arquivo (o mesmo `importar` do Inserir ▸
  Imagem: PNG/JPEG, 16 MiB conferidos antes de ler, 64 por aba) e remover. Teste `imagem_pelo_mcp`.

- **MCP `sheet_tabela`** (24/11/2026, ao vivo): listar, criar (nome sugerido se faltar), renomear, estilo,
  total por coluna (pela letra ou pelo título; liga a linha de totais e grava a conta num Ctrl+Z, como o botão),
  redimensionar e converter. `Hospede::tabela` (avulso explica que precisa do app); `tabelas::listar` virou
  `pub(super)`. Teste `tabela_pelo_mcp` (soma 31,75 na linha de totais). MCP também ganhou bloquear/desbloquear
  células no `sheet_proteger`.

- **MCP respeita a proteção** (24/11/2026; furo achado ao fazer o "proteger a pasta"): o `chamar` ganhou o portão da
  tela (marca o histórico das abas protegidas, roda, `examinar_protecao`; se tocou no proibido, `desfazer_ate` e a IA
  recebe o erro). Antes o avulso escrevia em célula bloqueada e o ao vivo respondia "feito" do que a tela desfazia.
  `sheet_estrutura` confere a permissão antes (inserir/excluir não entram no desfazer); `sheet_aba`
  criar/renomear/excluir recusa com a pasta protegida; `sheet_proteger` ganhou `alvo: "pasta"`. Teste
  `protecao_vale_para_a_ia`. Fica como está: as macros escrevem em aba protegida de propósito (o
  Unprotect → escrever → Protect do VBA convertido é aplicado no fim), e (mesmo dia) o portão também desfaz aba criada ou
  renomeada por outra ferramenta (`sheet_consulta` com destino novo, dinâmica) com a pasta protegida.

- **Dinâmica: botão direito no campo de uma área abre o menu dele** (#165, 24/11/2026; antes só a setinha ▾ abria):
  `Evento::MenuItemEm` com o ponto do `on_right_press_at`, que segura o clique (o painel de fora não o recebe).
  Teste `botao_direito_no_campo_abre_o_menu_onde_clicou`. Aberto junto: #166, a janela travou ~30 s no
  `2026_03 tabela dinamica.fshz` (esperando o registro do vigia, F12, para saber qual mensagem segurou a tela).

- **MCP `sheet_impressao`** (24/11/2026): listar/definir área de impressão (`""` limpa; coluna além da XFD é
  recusada), títulos que repetem, orientação, papel (A4, Carta, Ofício…) e ajustar a N páginas, no `pg` da aba (o
  mesmo que o `.xlsx` grava). Teste `configurar_pagina_pelo_mcp`.

- **MCP ao vivo: `zoom` e `grade`** (24/11/2026) no `sheet_comando` (o `congelar` já existia; o `MCP-PENDENTE`
  estava desatualizado). Zoom respeita os limites das Configurações. Teste `zoom_e_grade_pelo_mcp`.

- **VBA `Word.Application` → `docs.fill`** (24/11/2026): `CreateObject("Word.Application")`, `Documents.Open`/
  `Add(Template:=)`, `Content`/`Range.Find.Execute FindText:=, ReplaceWith:=` e o bloco `With .Find` (`.Text`,
  `.Replacement.Text`, `.Execute`), `SaveAs`/`SaveAs2`; `Visible`, `Close`, `Quit`, `ClearFormatting` e as opções da
  busca não fazem nada. Ajuda `vba.wordDoc` junta as trocas; o `SaveAs` chama `docs.fill`. O texto da troca passa
  pelo CStr do VBA (`vba.str`: vírgula em português). O resto do Word continua pendência. Teste
  `word_localizar_substituir_vira_docs_fill`; o exemplo de "não converte" do `converter.rs` passou a ser o Outlook.

- **Macro `docs.fill(modelo, trocas, destino)`** (24/11/2026, primeiro passo da integração com o FeatherDocs): um
  `.docx` novo a partir de um modelo do Word, trocando marcadores (`#NOME#`) como o Localizar e Substituir. A troca é
  no XML (`feathersheet_io::docx_modelo`): corpo, cabeçalhos, rodapés e notas; marcador que o Word quebrou em vários
  `<w:t>` é achado (dentro do parágrafo); o resto do arquivo sai byte a byte; teto de 64 MB. Modelo e destino na pasta
  da planilha (mesma gaiola do `exportPdf`), conta no aviso "Ativar macros" (`fill` em `GRAVA`). Moeda/data: a Ajuda
  manda usar `sheet.getText()` (o valor passado direto vira `String()`, com ponto). Ajuda F1 nas quatro línguas.
  Testes `docx_modelo::*`, `preencher_docx_fica_anotado_e_recusa_fora_da_pasta`, `macro_preenche_modelo_docx_na_pasta`.
  Falta: o conversor do `Word.Application` do VBA para `docs.fill` e o caso da "Planilha de Informações".
  Novidade para o `VERSOES` da 0.4.0: "Macros geram documentos do Word a partir de um modelo (docs.fill)".

- **MCP `sheet_link`** (24/11/2026): listar, definir (com texto, num Ctrl+Z) e remover hiperlinks de célula. A regra
  do que vira link (`normalizar_link`, `link_do_estilo`: só web, `mailto:` e `#Aba!A1`) saiu do app para
  `feathersheet_io::links`, para a IA não gravar `javascript:` nem `file:`. Testes `links_pelo_mcp`,
  `so_web_mailto_e_lugar_da_pasta`.

- **MCP `sheet_proteger`** (24/11/2026): listar, proteger a aba (senha opcional, permissões pelo nome do Excel:
  `sort`, `autoFilter`…; permissão desconhecida é recusada com a lista) e desproteger conferindo a senha. O hash da
  senha (SHA-512 com sal e giros do Excel) saiu do app para `feathersheet_io::senha_planilha` (o app reexporta; tirou
  `sha2`/`getrandom` do `Cargo.toml` dele). Teste `proteger_e_desproteger_pelo_mcp`. Nome de aba excluída: some da
  lista de nomes e do arquivo, volta com a aba no desfazer (`nome_de_aba_excluida_some_e_volta_com_a_aba`).

- **Excluir linhas com filtro em fundo** (24/11/2026; o "fica para depois" da 0.3.5, que parava a janela 2,5 s com
  5000 trechos): com 200 trechos ou mais (`TRECHOS_EM_FUNDO`), a exclusão vai para outra thread com a pasta, como o
  cálculo em fundo (espelho na tela, diálogo "Excluindo as linhas visíveis" com o andamento, sem Parar); a foto do
  Ctrl+Z é tirada antes, na janela. O laço dos trechos virou `celulas_dialogo::aplicar_trechos` (o mesmo na janela e
  na thread), e o reflow dos minigráficos, `refluir_minigraficos_na_pasta`. Teste
  `excluir_muitos_trechos_filtrados_vai_em_fundo_e_desfaz`. Continua um `excluir_linhas` por trecho (lento numa pasta
  enorme, mas sem travar); cortar várias faixas numa operação do motor fica anotado como `shortcut:`.

- **FeatherQuery: consulta que mescla/acrescenta outra consulta** (24/11/2026): a fonte adicional "Consulta: X" (o
  `mesclarConsultas` do Power Query importado) funcionava no editor, mas reabrir ou atualizar a consulta gravada dava
  "A fonte adicional 'Consulta: X' não existe mais": `fontes_extra_da_salva` só conhecia "Tabela: X" e abas. Agora
  calcula X na hora (`resultado_da_salva`, mesmo limite de profundidade). Teste
  `consulta_que_le_outra_consulta_reabre_e_atualiza`.
- **MCP `sheet_nomes`** (24/11/2026): lista os nomes de valor/fórmula e os de uma aba; `definir` com `formula` (pt-BR,
  conferida pelo parser) e `escopo`; `remover` com `escopo` tira o da aba. Teste `nomes_de_formula_e_de_aba_pelo_mcp`.

- **Grupo de formas no `.xlsx`** (24/11/2026; sobra da #79, "as formas saem soltas"): formas com o mesmo `grupo`
  vão num `xdr:grpSp` numa âncora só, a caixa do grupo cobrindo todas e cada forma com o `xfrm` dela em EMU (o espaço
  dos filhos igual ao da caixa); a leitura já desfazia o `grpSp`. `xlsx_write_graficos::grupo_xml`, teste
  `grupo_de_formas_vai_e_volta_pelo_xlsx`. Fica de fora (#79): girar e esticar o grupo como um todo no app.

- **Nomes de valor/fórmula e nomes de uma aba só** (24/11/2026; era limite anotado na 0.3.5, "o `Nomeado` só tem
  `area: Rect`"). Motor: `Workbook::nomes_formula` (`NomeFormula`: nome, fórmula na forma das células, aba de escopo,
  árvore compilada); `Hospedeiro::nome_na_aba`/`formula_do_nome` e `EvalContext::resolve_name_formula`, o nome da aba
  vence o da pasta; nome que é só referência (`=Plan2!$A$1:$A$3`) serve onde se pede referência (ÍNDICE, SUBTOTAL);
  nome que depende dele mesmo dá `#NOME?` (limite de 64, `NOMES_ABERTOS`). Recálculo: quem usa nome já era sujo a cada
  mudança (`sujar_externas_de`), então vale para os novos. Renomear aba e inserir/excluir linhas/colunas reescrevem o
  texto (`reescrever_aba`, `adjust_for_structure`); intervalo e fórmula da pasta com o mesmo nome não convivem.
  `.xlsx`: `read_formula_names` (o `read_names` deixou de ler os de `localSheetId`, que sobrescreviam o da pasta) e a
  gravação com `localSheetId`; saíram do `nao_convertidos` (o Ctrl+S não pede mais "Salvar como" por eles). `.fshz`:
  itens `{name, formula, scope}` na lista `names` (versão antiga ignora). `.xlsb`: os de fórmula entram (o calamine não
  diz o escopo). Gerenciador de nomes: lista os dois tipos com a coluna **Escopo** (como no Excel), "Refere-se a"
  aceita conta (`=0,1`, na língua da interface: `=0.1` em inglês), Aplicar mantém o escopo. A coluna Valor
  trocava ponto por vírgula sempre (em inglês saía `0,12`): agora segue a língua. A caixa de nome digitando um nome
  de fórmula ("Taxa") trocava-o por um intervalo da seleção: agora vai para o nome. Testes: `tests/nomes_formula.rs`
  (6), `nomes_de_formula_e_de_aba_vao_e_voltam` (io), `nome_guarda_a_aba_do_intervalo`, três em `nomes_ui`. Fica de
  fora: criar um nome de aba pelo Gerenciador (só os que vêm do Excel; editar mantém), referência relativa num nome
  (vale como absoluta), referência sem aba num nome da pasta não anda ao inserir linhas. **Achado para decidir:** o
  texto interno guarda o decimal como digitado (`=SUM(1,2,3.5)` → `=SUM(1;2;3.5)`, teste em `locale.rs`), e o
  português mostra `3.5` com ponto; vale para células e nomes. Novidade para o `VERSOES`: "Nomes com valor ou fórmula
  (Taxa = 0,1) e nomes de uma aba só, como no Excel: calculam, aparecem no Gerenciador e vão e voltam no .xlsx."
- **Largura de antes de ocultar no `.fshz`** (24/11/2026; limite anotado na 0.3.5): campo `dh` da aba
  (`(coluna?, índice, px)`), lido e gravado; reexibir depois de reabrir devolve a medida. Teste
  `medida_de_antes_de_ocultar_sobrevive_ao_fshz`. O `enxugar.rs` (leitor dos `.fshz` antigos) não conhecia `oc`, `wp`,
  `tp`, `pt`, `cm`, `lo` nem `co` e recusava esses arquivos (caíam no leitor lento, sem perda): entraram, com `dh`.

- **Eventos da pasta: Workbook_Open e Workbook_BeforeSave** (24/11/2026, item da v0.4 das metas). `aoAbrir` roda quando
  a pessoa clica em "Ativar macros" no arquivo recém-aberto (uma vez; a cópia de recuperação não conta,
  `App::ao_abrir_pendente`), seguido dos módulos "Executar ao abrir" (`auto`), que **antes não rodavam nunca** apesar
  de a tela e a Ajuda dizerem que sim. `antesDeSalvar` roda no começo do Salvar e do Salvar como
  (`valores.comoSalvar`); `wb.cancelSave()` (novo na API, `Resultado::cancelar_salvar`) não deixa gravar. Pergunta
  Sim/Não no evento: o Salvar espera e volta sozinho no "Sim" (`salvar_apos_pergunta`/`salvar_sem_evento`). O conversor
  VBA leva `Workbook_BeforeSave(SaveAsUI, Cancel)` para esse evento, com o `Cancel` numa caixa ByRef. Os eventos
  ficam em módulos `Eventos/<evento>` (pasta) e `Eventos/<aba>/<evento>`; o VBA importado agora usa esses nomes, então
  **o evento continua valendo depois de salvar e reabrir** (antes era `Evento_…`, ligado só na sessão da importação).
  No editor de macros, "Esta pasta de trabalho" deixou de ser um "Em breve" com seletor morto: é o editor dos dois
  eventos, como o das abas. Captura `FEATHERSHEET_CAPTURAR_JANELA=eventos_pasta`. Testes:
  `cancel_save_chega_ao_app` (macros), `before_save_com_cancel_cancela_a_gravacao` (vba),
  `ao_abrir_roda_ao_ativar_macros_uma_vez_e_depois_os_automaticos`, `antes_de_salvar_pode_cancelar_a_gravacao`,
  `antes_de_salvar_com_pergunta_salva_depois_da_resposta` (app). Fica de fora: Salvar cópia, o salvar do MCP e a
  cópia de recuperação não disparam o evento (o Excel também não dispara no SaveCopyAs). **BeforeClose** (mesmo dia):
  `antesDeFechar` roda em `App::proteger` (sair, Novo, abrir outro, modelo, recuperar) antes do "salvar alterações?";
  `wb.cancelClose()` mantém a pasta; com pergunta, fecha sozinho no "Sim"; a segunda passagem depois de gravar não
  roda de novo (`fechar_sem_evento`). O campo do motor virou `Resultado::cancelar` (vale para os dois). Testes
  `antes_de_fechar_pode_impedir_e_espera_a_resposta`, `before_close_com_cancel_impede_fechar`.
  Novidade para o `VERSOES` da 0.4.0: "Macros ao abrir, antes de salvar e antes de fechar — o Workbook_Open, o
  Workbook_BeforeSave e o Workbook_BeforeClose do Excel rodam aqui; Cancel = True não deixa gravar nem fechar."

- **Revisão do que entrou na 0.3.5** (23/11/2026, agente revisor): colar uma cópia filtrada deslocava as fórmulas
  e o "Colar vínculo" pela posição na cópia, não pela linha de onde vieram (`AreaCopiada.linhas`); valor derramado
  com a âncora numa linha escondida ia em branco; matriz bloqueada (#DESPEJO!) salva em `.xlsx` voltava embrulhada em
  SINGLE (agora vai com `cm`, e o `metadata.xml` sai também só com bloqueadas: `Sheet::tem_derrame_bloqueado`);
  `INT` voltou ao piso, só "encosta" no inteiro quando está a ~4 ulp dele (o arredondamento a 15 algarismos errava
  123456789012345,6); data com ponto sai só na digitação/colagem (`sem_milhar_digitado`), não no `parse_literal`, para
  um "05.03.2026" antigo do `.fshz` seguir texto; MCP ao vivo: o token tem teto de 256 bytes e a mensagem grande
  demais recebe erro -32600; excluir linhas com filtro: falha no meio deixa o Ctrl+Z, status conta as visíveis, tudo
  escondido não faz nada; o filtro barato da interseção legada exige ":" fora de parênteses. `.xlsb` refeito:
  leitura por streaming (`worksheet_cells_reader`, sem a grade densa que estourava a memória), aba de gráfico vem
  vazia, fórmula ilegível é contada (status) e não leva as outras, nome de aba ganha aspas, bits de "relativo"
  que o calamine deixa na coluna (`$BTRM$1` = A1) desfeitos, duração `[h]:mm` e data negativa ficam número,
  `sem_user` não corta `GetUser(`, pânico do calamine vira erro. Fica para depois: excluir milhares de trechos
  filtrados numa operação só (medido: 5000 trechos em 10 mil linhas com fórmulas = 2,5 s com a janela parada;
  pede `mover_estrutura` com vários cortes, que mexe em fórmulas, nomes, tabelas e mesclas de uma vez).
- **Revisão do que saiu sem revisão na 0.3.5** (23/11/2026): Recalcular tudo era N² (uma cascata por fórmula;
  `sujar_celulas` agora faz uma só) e rodava na janela (agora `sujar_tudo` + `calcular_em_fundo`, recusado com cálculo em
  fundo rodando); inserir que empurraria célula para fora (XFD) é recusado no `mover_estrutura` (a chave caía na linha de
  baixo); "Inserir linhas…" abaixo de um bloco entra depois dele todo, não no meio; grade limitada: coluna/linha inteira
  selecionada não a faz infinita (`ponta_da_selecao_para_a_grade`), o "+" pula linha/coluna oculta, clique direito depois
  do fim não abre menu; foto girada pelo EXIF guarda o perfil RGB, cai de qualidade antes de passar de 16 MiB e, a
  flutuante, gira fora da janela; fuso do Windows arredondado a 15 min (a virada do minuto entre as duas leituras dava
  UTC−03:01).
- **Revisão das correções de 23/11** (agente revisor): `.xlsb` cortado (sem `BrtEndSheetData`) girava para sempre no
  `next_formula` (erro de E/S agora encerra a aba); a aspa no nome da aba trocava `Vendas2024!` por `Vendas'2024'!`
  (`com_aspas_no_nome` só troca no começo da referência e fora de aspas); o filtro barato do ":" deixava `(A1:A3)*10`
  derramar (só parêntese de chamada conta); data com ponto voltou ao DATAVALOR, com hora (`05.03.2026 14:30`) e no CSV
  sem língua detectada (`input::data_com_ponto` público).
- **Interseção legada dentro de SE/ANO/MÊS/DIA/DIA.DA.SEMANA** (23/11/2026): `=SE(A1:A10>5;…)` de `.xlsx` antigo vale a
  linha da fórmula, como no Excel de antes do 365 (`functions::intersecao_nos_argumentos`; MAIOR/MENOR ficam de fora,
  querem o intervalo inteiro). O filtro barato da leitura deixa passar `IF(`/`YEAR(`… com ":".

- **Abrir `.xlsb`** (23/11/2026): `feathersheet-io/src/xlsb_read.rs` pelo crate `calamine` 0.38 (Rust puro, sem os
  recursos padrão). Vêm valores, datas (base 1904 convertida; entram como digitadas, com formato de data),
  fórmulas (convertidas pelo `formula_from_excel` do `.xlsx`; o `User(nome,…)` que o calamine escreve para função
  que não conhece volta a `nome(…)`) e nomes definidos (`Aba!$A$1:$B$2`, também de uma célula). Não vêm formatação,
  mesclas, larguras, gráficos nem imagens (o calamine não lê isso no `.xlsb`); o status diz isso ao abrir. Gravar
  `.xlsb` não existe: como o `.csv`, abre sem `caminho` e o Ctrl+S pede onde salvar. Filtro na janela de abrir,
  "Abrir com" no `.desktop` e no instalador do Windows, Ajuda F1. Teste `tests/xlsb_xlsx.rs` com três arquivos dos
  testes do calamine (MIT, `tests/arquivos/xlsb/LEIA-ME.md`); exemplo `examples/ver_xlsb.rs`.

## v0.3.5 (23/11/2026)

- O resto do relatório das issues do GridCraft (23/11/2026, entrou na 0.3.5 a pedido):
  **Limites do Excel na fórmula digitada** (`parser::fora_dos_limites_do_excel`, cobrado no `confirmar`, que
  mantém a edição e diz o motivo no status): mais de 64 funções uma dentro da outra, mais de 255 argumentos,
  texto entre aspas acima de 255 caracteres e número fora de 2,2E-308…9,99E+307. Arquivo aberto não passa por
  ela (o LibreOffice grava texto longo). Teste `recusa_o_que_o_excel_nao_abre`.
  **Excluir linhas inteiras com filtro** (Ctrl+- com linhas selecionadas) apaga só as visíveis, faixa por faixa
  de baixo para cima, num Ctrl+Z, como o Excel numa lista filtrada (`celulas_dialogo::aplicar_celulas`). Teste
  `excluir_linhas_com_filtro_apaga_so_as_visiveis`.
  **CSV**: a amostra que decide separador, codificação, decimal e ordem dia/mês passou de 64 KiB para 1 MiB
  (`csv_colunas::AMOSTRA_CSV`; umas 15 mil linhas em vez de 200). Teste
  `datas_mes_dia_decididas_mais_embaixo_que_os_64_kib_antigos`. Ler o arquivo duas vezes seria a correção completa.


- Comparação com o GridCraft (notas da 0.12 à 0.19 e títulos das 1.350 issues abertas), 23/11/2026, quatro correções:
  **Copiar com filtro** leva só as linhas que aparecem, como no Excel (`copiar_area(so_visiveis)`; o Recortar
  continua levando tudo, porque limpa a origem inteira; com linhas puladas a validação não vai junto, `shortcut:`);
  **Ctrl+Enter** não escreve nas linhas que o filtro escondeu (o mesmo `puladas_pelo_filtro` do Delete);
  **fórmula antiga do `.xlsx`** (sem `cm` nem `t="array"`, do Excel antes do 365 e do LibreOffice) com intervalo
  solto ou numa conta (`=A:A*2`) é embrulhada em `_xlfn.SINGLE` ao abrir e faz a interseção implícita (linha 5
  → `A5*2`) em vez de derramar; a função `SINGLE` (o `@` do Excel 365, que antes abria como `#NOME?`) existe no
  motor e volta como `_xlfn.SINGLE` no `.xlsx` (`fn_info::fn_single`, `xlsx_read/sheet.rs::intersecao_legada`;
  teste `tests/intersecao_legada_xlsx.rs`); **MCP** recusa mensagem acima de 16 MB sem guardá-la (`ler_linha`, stdio
  e conexão ao vivo). E o nome de aba conta o limite de 31 em UTF-16, como o Excel (emoji vale 2; passava e o
  Excel não abria o arquivo). Do mesmo relatório, feitos no dia: INT passa o número por 15 algarismos antes do piso (`=INT(0,1*3*10)` dava
  2; teste `int_logo_abaixo_de_inteiro_e_o_inteiro_como_no_excel`); data digitada com ponto e ano de 4 dígitos
  (`05.03.2026`, `input::parse_date_text`; `1.234.567` segue número); nome definido com cara de R1C1 (`R`, `RC`,
  `R1C1`, `R1x`, `C1_`) recusado em `nomes_ui::parece_r1c1`. Ficaram para depois: aninhamento acima de 64 no
  salvar, mais de 255 argumentos/caracteres em literal, excluir linhas de seleção filtrada (conferir o Excel), CSV
  que decide a ordem da data só pelo começo, literal 1E+308.
- AGORA()/HOJE() no Windows usam o fuso do sistema (hora local menos UTC por `GetLocalTime`/`GetSystemTime`, `app/fuso.rs`); antes era UTC e no Brasil o dia virava às 21 h. Conferido com `cargo check --target x86_64-pc-windows-gnu`, sem rodar num Windows.
- Auditoria do código de 14 a 23/11 (23/11/2026), oito correções:
  MCP não grava por cima do `.xlsx` aberto com partes não convertidas também quando o caminho vem escrito de
  outro jeito (`./a.xlsx`, atalho: `conferir_sobrescrita` compara o caminho real); ícones só do Excel 2010+
  (3 estrelas, 3 triângulos, 5 caixas) contam como não convertidos (sumiam no Ctrl+S) e o `trechos` pega o bloco
  `x14:conditionalFormattings` inteiro (o nome mais curto ganhava o empate); letra de 15 px volta 15 do `.xlsx`
  (saía 11 pt, que a leitura toma por padrão; o 11 saiu de `pt_da_fonte`); reexibir depois do Ctrl+Z ainda devolve
  a largura (`dimensoes_ocultadas` não é mais apagado ao reexibir); Grade limitada calcula o limite do outro
  painel pela aba dele (`limite_da_grade`); Colar vínculo recusa quando a aba copiada foi excluída (virava `=A1`
  desta aba); filtro avançado no lugar não mostra as linhas ocultas encostadas fora da lista
  (`Sheet::reexibir_somente`); o aviso de ícones ao salvar `.xlsx` não apaga mais o das macros VBA.
- Botão direito no número da linha ▸ "Inserir linhas…" (ou na letra da coluna ▸ "Inserir colunas…"): uma caixa pede
  quantas (1 a 10.000, vem com o tamanho da seleção) e onde (acima/abaixo, esquerda/direita), num Ctrl+Z
  (`app/inserir_varias.rs`, `inserir_menu_n`). Ideia do fadi123go (#164, discussão #790 do IronCalc). Teste
  `insere_quantas_linhas_pedir_abaixo_da_celula`; respeita a proteção da aba como o "Inserir linha".
- Exibir ▸ Grade limitada (#164, pedido do fadi123go, refeita no mesmo dia para bater com o desenho dele): a grade
  acaba na última linha/coluna, com fundo liso e sem letras nem números depois; um "+" no fim das letras e outro
  embaixo dos números acrescentam coluna/linha (`Msg::GradeCrescer`, `App::grade_extra`, só da tela); começa em
  A–K × 20 (o tamanho que ele propôs na discussão #790 do IronCalc) e cresce com os dados e com a seleção (Enter ou
  seta além da borda). Clique no vazio não seleciona nada (`Grade::clique_fora_da_grade`). Escolha também nos
  Primeiros passos (Aparência ▸ Grade: Infinita/Limitada) e em Configurações. Preferência da pessoa
  (`grade_limitada`), não do arquivo. Teste `grade_limitada_tem_minimo_e_cresce_com_dados_selecao_e_mais`; fotos
  conferidas (`FEATHERSHEET_CAPTURAR_GRADE_LIMITADA=1`). Limite: a rolagem continua livre além do fim (só fundo). Ajuste do mesmo dia (pedido do usuário): as barras de letras e de números seguem escuras até a borda, o "+" na cor de destaque do cabeçalho, e depois do fim não há borda para arrastar nem cursor de célula (`Grade::existe`; teste `grade_limitada_nao_tem_borda_depois_do_fim`).
- Reexibir coluna/linha devolve a largura/altura de antes de ocultar (voltava ao padrão; só o Ctrl+Z recuperava).
  `Sheet::dimensoes_ocultadas` (só na memória: inserir/excluir linhas ou colunas esquece; não vai para o `.fshz`,
  `// shortcut:`). No `.xlsx`, a coluna oculta sai com `hidden="1"` e a largura própria (saía `width="0"`), e a lida
  guarda a largura (`SheetJson::larguras_ocultas`). Testes `reexibir_devolve_a_largura_e_a_altura_de_antes` e
  `tests/coluna_oculta_xlsx.rs`.
- MCP (avulso e ao vivo) não grava `.xlsx` por cima do arquivo aberto quando ele tem `nao_convertidos`
  (`arquivo::conferir_sobrescrita`; a mensagem lista o que se perderia e pede outro `caminho`), como o Ctrl+S do app.
  O ao vivo passa as vistas da tela (`vistas_das_abas`) ao exportar `.xlsx`. Teste
  `nao_grava_por_cima_do_xlsx_com_parte_nao_convertida`. Conserta também a compilação do app, que a mudança de
  `arquivo::salvar` (vistas) da entrega anterior tinha quebrado no `mcp_vivo.rs`.
- `.xlsx` com nome definido que o motor não guarda (valor ou fórmula, `=0,1`, `=Vendas!A1*2`; ou o mesmo nome em duas
  abas pelo `localSheetId`): a leitura deixava de fora e o Ctrl+S gravava por cima sem avisar. Agora entram nos
  `nao_convertidos` ("Nome definido com valor ou fórmula", "Nome definido repetido em outra aba"); `#REF!` não conta.
  Suportar esses nomes de verdade fica para depois (o `Nomeado` só tem `area: Rect`).
- CSV com datas mês/dia (o americano): `02/13/2026` ficava texto e `01/02/2026` virava 1º de fevereiro. A amostra
  marca a coluna `mes_primeiro` quando algum segundo número passa de 12 e nenhum primeiro passa
  (`csv_colunas::ColunaCsv`); a data sai trocada para dia/mês nos dois caminhos. Teste
  `coluna_de_datas_mes_dia_vira_data_certa`; Ajuda F1 nas quatro línguas.
- MCP avulso: salvar `.xlsx` perdia o painel congelado, as linhas de grade e os zeros ocultos (o app guarda o
  `<sheetView>` ao abrir e devolve com `xlsx_write::com_vistas`; o MCP gravava sem). `Avulso::vistas` guarda pelo id
  da aba e `arquivo::salvar` passa por `com_vistas`. Teste `salvar_xlsx_pelo_mcp_mantem_painel_congelado_e_linhas_de_grade`.
- Formato personalizado (`0000` do CEP, `"Total: "0`) era ignorado na exportação CSV, na impressão em PDF e no
  texto do `.xlsx_write::texto_formatado`: os três usavam `format_number` (só o `format`), a grade usa
  `format_value` (o `code` manda). Agora os três passam por `format_value`. Teste
  `formato_personalizado_sai_no_csv_como_na_grade`. Os códigos em si já iam e voltavam iguais no `.xlsx`.
  Também o ajuste automático da largura (`operacoes/autoajuste.rs`, a coluna de `"Total: "0` ficava estreita) e o
  quadro (`planilha/frame.rs`); teste `formato_personalizado_conta_na_largura`.
- **Recalcular tudo (Ctrl+Alt+F9)**, em Fórmulas → Opções de cálculo: `Workbook::calcular_tudo` marca todas as
  fórmulas (`for_each_formula` + `sujar_celulas`) e calcula. O F9 só refaz o que está marcado: o valor guardado
  errado de um arquivo de outro programa (um `#NAME?` do LibreOffice) ficava até mexer na célula. Teste
  `tests/calcular_tudo.rs`; Ajuda F1 (atalhos F9/Shift+F9/Ctrl+Alt+F9 e o parágrafo de Nomes/Cálculo) nas quatro línguas.
- Salvar por um atalho (symlink) trocava o atalho por um arquivo comum e o original ficava velho:
  `arquivo::gravar_atomico_com` resolve o caminho real (`canonicalize`) antes. Teste
  `gravar_por_um_atalho_grava_no_original_e_o_atalho_continua`.
- Foto de celular entrava deitada (a orientação fica no EXIF e quem desenha só olha os pixels): ao inserir
  imagem solta (`imagens_importadas::importar`) ou na célula, o JPEG com orientação é regravado em pé
  (`girada_pelo_exif`, qualidade 92, sem EXIF). Só JPEG. Teste `foto_com_orientacao_no_exif_entra_em_pe`.
- CSV: código só de dígitos que começa com 0 (`007`, CEP, telefone) entra como texto e guarda o zero
  (`csv_colunas::codigo_com_zero`, nos três caminhos de importação; o `classificar` continua igual ao
  `parse_literal`, a regra fica no `campo`). `0`, `0.5` e `0,5` seguem número. Teste
  `codigo_com_zero_a_esquerda_fica_texto`; Ajuda F1 nas quatro línguas.
- MCP (`feathersheet-mcp/src/arquivo.rs`): salvar `.xlsx`/`.csv`/`.tsv` pelo `sheet_save` passou a ser atômico
  (`feathersheet_io::arquivo::gravar_atomico`), como o `.fshz` já era.
- Formas desenhadas no app iam embora ao salvar `.xlsx`, sem aviso (o aviso do Ctrl+S só olha o arquivo
  original). Agora `xlsx_write_graficos::forma_xml` grava cada forma como `xdr:sp`: `prstGeom` pelo
  `feather_shapes::TipoForma::prst` (dependência nova do `-io`), preenchimento, contorno, giro, espelho, texto
  com alinhamento e letra, macro e nome. Não vão: degradê, sombra, ajustes (o retângulo com cantos vira
  `roundRect`) e grupo (as formas saem soltas). Conferido no LibreOffice. Teste `forma_desenhada_vai_e_volta_pelo_xlsx`.
- Ícone, WordArt e SmartArt desenhados no app ainda não vão para o `.xlsx`: depois de salvar, o status avisa
  quantos ficaram de fora e sugere salvar também em `.fshz` (`App::objetos_sem_xlsx`).
- Ida e volta de um `.xlsx` do LibreOffice (20/11): a borda `hair` (0,5 pt contínua) voltava tracejada (agora
  fica Fina) e a letra encolhia (10 pt → 13 px → 9,75 pt): `xlsx_write::pt_da_fonte` leva ao tamanho padrão do
  Office a até 0,375 pt. O motor segue guardando px inteiros.

## v0.3.4 — 20/11/2026: Dividir janela, Inspecionar documento, Filtro avançado, cálculo mais rápido

Junta a seção "Depois da v0.3.3" abaixo: Dividir janela/Lado a lado (#83), Agrupar formas (#79), Inspecionar
documento, Filtro avançado, Exibir ▸ Zeros, Colar vínculo/Comentários/Validação, texto alternativo, alça de célula
vazia, copiar a conta do rodapé, avisos do Ctrl+S no `.xlsx`, ordenar 1 milhão de linhas (27 → 0,3 s), abas ligadas
3× mais rápidas, `.xlsx` ~40% menor. Novidades nas quatro línguas (traduções sem revisão humana). Mesmo pelicano
0.1.34 e feather-ui v0.3.16. `.exe` sem VirusTotal, como nas anteriores.

## Depois da v0.3.3 (entrou na 0.3.4)

**Dividir janela (#83, 16/11).** Exibir ▸ Janela ▸ Dividir janela / Lado a lado (`Msg::Dividir(lado)`,
`app/painel_dividido.rs`): dois painéis, um em cima do outro ou lado a lado, cada um com a sua aba e rolagem
(o outro botão muda só o sentido; o mesmo de novo desfaz). Só um é o ativo (o estado de sempre: `folha`,
`linha_inicio`, seleção); o outro fica em `App::painel_dividido` (id da aba, rolagem, célula e uma `EstadoEixos`
própria, trocada com `eixos_grade` por `RefCell::swap`). Ele é desenhado com as mesmas camadas da grade ativa
(`imagens_sobre`, `objetos_sobre`, `botoes_macro_sobre`, `tinta_sobre`), que recebem um `PainelVista` (aba,
rolagem, `ativo`); no inativo não há alças, seleção, inserção nem edição no lugar, e a tinta só desenha.
Segmentações de dados ficam só no ativo. Os objetos da aba do outro painel são relidos a cada quadro (o cache
de `objetos_de` guarda só a aba ativa). A grade do outro painel
é mapeada para `Msg::NoOutroPainel`: qualquer clique ou roda nele troca os papéis (por `Msg::Aba`, que confirma a
edição; recusa = nada muda) e repassa a mensagem; com fórmula aberta o clique aponta a referência na outra aba.
Os painéis não mudam de lugar (`ativo_embaixo`: o ativo é o segundo, embaixo ou à direita). **Não feito:**
divisão em quatro; Nova janela, Organizar tudo e Alternar janelas.
Teste: `painel_dividido::testes`. Foto: `FEATHERSHEET_CAPTURAR_DIVIDIR=1` (em cima/embaixo) e `=lado` (lado a
lado, com as formas de exemplo no painel inativo). "Lado a lado" é botão grande (ícone + rótulo) como os vizinhos
do grupo Janela (19/11; antes saía como botão pequeno solto, conferido por foto `FEATHERSHEET_CAPTURAR_FAIXA=exibir`).
Novidade: "Dividir janela (Exibir ▸ Janela): duas abas à vista, uma em cima da outra ou lado a lado, cada uma com
a sua rolagem, imagens e gráficos."

**Reduzir para caber e texto vertical no `.xlsx` (19/11).** O app já tinha os dois em Formatar células ▸ Alinhamento
(`shrinkToFit` e `textVertical` no `EstiloParcial`, desenhados pela grade), mas o `.xlsx` não lia nem gravava: o arquivo
do Excel perdia o efeito, e o vertical do Excel (`textRotation="255"`) virava giro de -165°. Agora `xlsx_read/styles.rs`
lê `shrinkToFit` e o 255 como `textVertical`, e o `xlsx_write` grava os dois. Testes: `reduzir_para_caber_e_texto_vertical`
(leitor) e `reduzir_para_caber_e_texto_vertical_voltam_do_xlsx` (`da_workbook`). Mesmo caminho para sobrescrito e
subscrito (`superscript`/`subscript` ↔ `<vertAlign>` da fonte; teste `sobrescrito_e_subscrito_da_fonte`). Novidade:
"Reduzir para caber, texto vertical, sobrescrito e subscrito do Excel agora abrem e salvam no .xlsx."

**Centralizar na seleção e outros alinhamentos do Excel guardados (19/11).** `horizontal` = `centerContinuous`,
`distributed`, `fill` ou `justify` era descartado ao ler o `.xlsx` (a célula ficava no Geral e o Ctrl+S apagava). Agora a
leitura põe o mais próximo em `align` (centro para os dois primeiros, esquerda para os outros) e guarda o original em
`alignExcel`; o `xlsx_write` devolve o original só se o `align` ainda é o que ele virou (trocado no app, vale o novo).
**Na tela** Centralizar na seleção centraliza só dentro da célula (`shortcut:` em `styles.rs`). Testes:
`centralizar_na_selecao_fica_guardado` e `centralizar_na_selecao_volta_ao_xlsx_so_se_nao_mudou`. Novidade: "Centralizar
na seleção, Preencher, Justificar e Distribuído do Excel não se perdem mais ao abrir e salvar o .xlsx."

**Cor da guia no `.xlsx` (19/11).** `Sheet::tab_color` ia e voltava do `.fshz`, mas o `.xlsx` não lia nem gravava o
`sheetPr/tabColor`: a aba colorida no Excel chegava sem cor e a colorida aqui saía sem cor. Leitura em `xlsx_read/sheet.rs`
(`cor_aba`, pelo `styles::cor_de`, que entende tema e tint) e gravação no `<sheetPr>` antes do `pageSetUpPr`. Teste
`cor_da_guia_vai_e_volta_do_xlsx`. Novidade: "A cor das guias das abas abre e salva no .xlsx do Excel."

**Degradê, borda diagonal e hachura avisados (19/11).** O estilo do app guarda só cor sólida e uma linha por lado:
`gradientFill`, `diagonalUp/Down` e `patternType` de hachura no `xl/styles.xml` sumiam no Ctrl+S calados. Agora entram no
`nao_convertidos` (do arquivo inteiro, contados pelo texto do `styles.xml`, `abre` aceita prefixo), então o F12 lista e o
Ctrl+S num `.xlsx` com eles pede "Salvar como" dizendo o que se perderia. Texto com parte formatada (`<rPr>` dentro de um `<si>` do
`sharedStrings.xml`: negrito numa palavra, cor num trecho) entrou no mesmo aviso, porque a célula guarda um formato só e
o trecho formatado sairia liso. Validação de tipo sem equivalente no motor (tamanho do texto, personalizada qualquer), que a leitura
deixava de fora só com nota no diário, também entra ("Validação de dados sem equivalente", por aba): `trechos` lê o XML da aba
aos pedaços e guarda só os blocos `<dataValidations>`/`<x14:dataValidations>`, passados ao `validacoes::ler` de sempre. O mesmo trecho traz a formatação condicional (`conditionalFormatting` e o
`x14:conditionalFormattings`): as regras que o `condicional::ler` deixa de fora (conjuntos de ícones, período de datas,
desvio padrão, 10% primeiros, barra de dados do x14) contam como "Formatação condicional sem equivalente". E o `<autoFilter>` da aba fora de tabela (o app só filtra tabela; os botões
sumiam e o Ctrl+S apagava) conta como "Filtro da planilha (fora de tabela)". Comentário em conversa do Excel 365 (`xl/threadedComments/`) também: o texto
não se perde (as respostas entram na nota), mas a conversa vira "anotação simples" ao gravar. O `trechos` trata `<tag …/>` sem fecho. Pode dar aviso por estilo definido e não usado
por célula nenhuma (fica do lado seguro). Novidade: "Salvar por cima de um .xlsx com degradê, borda diagonal ou hachura
avisa antes, em vez de perder esses formatos."

**Exibir ▸ Zeros, por aba (19/11).** O `showZeros="0"` do `<sheetView>` era ignorado (as células com zero apareciam)
e o Ctrl+S apagava. Agora `VistaAba::zeros` (lido em `vistas.rs`, gravado no `vista_xml`), `App::zeros_ocultos` (ids, como o
`grade_oculta`; só estado da janela, não vai no `.fshz`), `Grade::mostrar_zeros` e `Grade::e_zero` (só número 0; o "0" texto e a
célula em digitação aparecem). Botão Exibir ▸ Mostrar ▸ Zeros (`Msg::MostrarZeros`, marca alterado); o Monitor foi para a
mesma pilha nova (saía cortado embaixo da lista do Tema). Novidade: "Exibir ▸ Zeros: deixe em branco as células com zero
numa aba, como no Excel; a opção vem e volta no .xlsx." Foto: `FEATHERSHEET_CAPTURAR_ZEROS=0` (conferida: 0 digitado e fórmula que dá 0 em
branco, texto "0" aparece). Teste `testes_zeros` e `zeros_ocultos_vao_e_voltam_do_xlsx`.

**Colar vínculo (19/11).** Colar especial ganhou "Colar vínculo" (`QueColar::Vinculo`) e o menu Colar ▾ também
(`Evento::ColarVinculo`, executa direto): cada célula do destino vira `=A1` (mesma aba) ou `='Aba'!A1` (outra), relativa,
apontando para a célula copiada; o estilo do destino fica. Pede cópia feita no FeatherSheet (`AreaCopiada::aba_origem`,
novo). "Ignorar em branco" e "Transpor" valem; a operação não. Teste `colar_vinculo_aponta_para_a_origem_e_cita_a_outra_aba`.
Na mesma janela, "Comentários" (`QueColar::Comentarios`): só os comentários da cópia (`AreaCopiada::comentarios`, pela posição
na área) vão para o destino, que fica com o conteúdo e o formato; destino sem comentário na origem não muda. Teste
`colar_so_comentarios_mantem_o_conteudo_do_destino`. Foto da janela conferida (`FEATHERSHEET_CAPTURAR_DIALOGO=colar_especial`).
E "Validação" (`QueColar::Validacao`): a cópia guarda as regras recortadas na área (`AreaCopiada::validacoes`, pela posição);
colar tira o destino das regras dele (`caixas::subtrair`, agora `pub(crate)`) e põe as copiadas, num Ctrl+Z
(`alterar_validacoes`). **Limites** (`shortcut:` no código): vai uma vez no canto do destino, sem repetir pela área maior nem
transpor; fórmula personalizada não desloca as referências. Teste `colar_validacao_troca_a_do_destino_e_mantem_o_conteudo`.
De passagem, Limpar formatos passou a tirar também sobrescrito, subscrito, sublinhado duplo e o `alignExcel`.
Novidade: "Colar especial com Colar vínculo, Comentários e Validação, como no Excel."

**Texto alternativo nas imagens (19/11).** Botão direito na imagem ▸ Texto alternativo… (`Evento::TextoAlt*`, diálogo
`dialogo_texto_alt`, estado `EstadoObjetos::texto_alt`). Fica em `ImagemObjeto::texto_alt` (aparado; em branco = `None`),
vira `descr` no `cNvPr` do `xdr:pic` e é lido de volta (`desenho_objetos.rs`). Um Ctrl+Z. Só imagens: formas e
gráficos não (gráfico tem o seu no painel; controle no Formatar controle). A imagem inserida no app (bloco `im`) tem o campo no painel Formatar imagem (`Evento::TextoAlt`, chave `alt`, grava a cada tecla).
Testes `texto_alternativo_da_imagem` e `imagens_da_aba_vao_para_o_desenho_e_voltam`. Novidade: "Texto alternativo nas
imagens, para leitores de tela."

**Gráfico de colunas separadas com Ctrl (19/11, pedido do pai).** Coluna A e coluna D marcadas (`selecoes_extras`)
com as mesmas linhas e sem se cruzar: o intervalo é o texto `A1:A3;D1:D3`, como o Excel mostra (`intervalo_da_selecao`;
digitar assim também vale). `areas_do_intervalo`/`retangulo_do_intervalo` (graficos.rs) leem o texto em todo lugar
que lia o intervalo; o motor recebe o bloco A:D e `ocultar_colunas_fora` põe B e C em `ocultas`, na numeração que o
desenho usa (sem resumir, coluna sem número não conta). O texto vai no JSON como `_featherAreas` e volta ao reabrir;
a moldura na grade sai das referências do texto, então são duas caixas (antes uma A1:D3, pegando B e C, foto do pai).
O `.xlsx` filtra `hiddenSeries`, então o Excel recebe só A e D. Áreas de linhas diferentes: só a ativa. Teste
`colunas_separadas_com_ctrl_viram_categoria_e_serie`. Novidade: "Gráfico com colunas separadas (A e D com Ctrl), como no Excel."

**Nome da série sem cabeçalho como no Excel (19/11, pedido do pai depois de abrir no LibreOffice).** Era "Série 3"
(espaço e a posição da coluna). Agora o motor deixa o nome vazio e, depois de tirar as ocultas, dá
`nome_padrao_da_serie(i)` = "Série1", "Série2"… pela ordem no gráfico (também nos caminhos 3D e resumido). No `.xlsx` a
série sem cabeçalho e com o nome padrão sai sem `c:tx`, como o Excel grava (o LibreOffice/Excel dão o próprio nome).
Teste `serie_sem_cabecalho_se_chama_serie1_e_nao_vai_no_xlsx`.

**Pasta com abas ligadas (19/11).** 24 meses × 2 mil linhas (cada mês faz PROCV no anterior),
Cadastro, Parametros com o nome `Taxa`, Resumo com 3D (`Mes_01:Mes_24!`) e SOMARPRODUTO: 288.126 fórmulas, conferidas
por um verificador externo no arquivo que nós salvamos. Achou três erros nossos:
1. **Nome definido virava função ao salvar:** `Taxa` saía como `RATE` (`formula_to_excel` traduzia todo identificador);
   agora só o que vem antes de `(` e VERDADEIRO/FALSO.
2. **Cadeia entre abas de dois saltos ficava velha ao editar:** `depois_de_mudar_em` sujava só quem lia a célula escrita;
   agora repete com a aba suja inteira até parar (cada aba uma vez). Testes `cadeia_entre_abas_de_dois_saltos_recalcula`
   e `mudar_a_celula_do_nome_recalcula_quem_usa_o_nome`.
3. **Achar a aba pelo nome a cada célula era metade do cálculo:** memória de uma entrada em `SheetCtx::alvo` e
   `Contexto::indice` (8,4 → 2,8 s).

**Desempenho (19/11).** `.xlsx` neutro gerado à mão (fórmulas sem valor guardado: Total = Qtd×Preço, SE,
SOMA/SOMASE/CONT.SE no topo), `taskset -c 0-7`, pelo exemplo `comparar_desempenho`. Abrir+calcular 1 milhão de linhas:
1,8 s e 0,23 GB; gravar: 3,8 s; 50 mil PROCV+CONT.SE: 1,1 s. Abrir CSV de 1 milhão de linhas: 1,7 s e 0,2 GB. Ordenar
1 milhão de linhas levava 27 s só para mover: `permutar_sem_registro` tirava e punha o estilo célula por célula, partindo
a faixa do `EstilosCelula` a cada vez (memmove, quadrático; a coluna de datas do CSV tem estilo em toda célula). Agora
remonta as faixas por coluna: 0,3 s (abrir+ordenar 3,5 s). 100 abas × 10 mil linhas com resumo: 0,45 s e 130 MB. Editar
B2 em 1 milhão de linhas e recalcular: 0,21 s. Fórmula com aba de nome que parece endereço sem aspas (`S1!C2`, `ABA1!C2`)
dava #NOME?: o `tokenizer` pulava o `!` quando o nome `parece_referencia`; agora endereço seguido de `!` é aba
(teste `aba_com_nome_de_endereco_sem_aspas`; ao gravar sai `'S1'!`). O `.xlsx` saía grande (zip `fast`): `zip_write`
passou ao nível 4 (1 milhão de linhas: 71 → 44 MB, gravar 2,0 → 2,9 s). Novidade: ".xlsx salvo cerca de 40% menor."

**Conferência externa das contas (19/11)** sobre a `amostra_ouro.xlsx` (refaz as contas pelo valor guardado e testa ida
e volta). Achou a normal imprecisa: `fn_stats.rs` tinha cópia própria de `erf`/`norm_inv` (Abramowitz-Stegun, erro na
7ª casa); agora usa as de `fn_dist.rs` (teste `normal_com_precisao_do_excel`). E o `pt_name.rs` mandava NORM.S.DIST para
DIST.NORMP (= NORMSDIST); teste `todo_nome_portugues_volta_a_mesma_funcao` confere a tabela inteira. Novidade:
"Distribuição normal com a precisão do Excel."

**Alça de célula vazia apaga, cursor da alça (19/11, relato do pai).** Arrastar a alça a partir de origem sem
conteúdo limpa o conteúdo do destino como o Delete (formatação fica; `limpar_pela_alca`, um Ctrl+Z, só a parte
usada); antes recusava com "A origem está vazia". Ctrl+D/R de origem vazia continua recusando. Cursor: `Cell`
(cruz grossa) sobre as células e `Crosshair` (cruz fina) sobre a alça ou arrastando por ela (`icone_do_mouse`).
Testes `alca_de_celula_vazia_apaga_o_destino_como_no_excel` e `arrastar_divisoria_do_cabecalho_muda_a_largura_com_zoom`;
conferido no app por `PELICANO_ROTEIRO` gravado (B2 vazia arrastada sobre a A2). Novidade: "A alça de preenchimento
funciona como no Excel: cruz fina ao passar o mouse e, arrastada de uma célula vazia, apaga as células por onde passa."

**Clicar na conta do rodapé copia o valor (19/11).** `barra_status::pecas_contas` devolve as contas que cabem com a chave;
`view_resumo_selecao` faz de cada uma um botão sem moldura (dica "Clique para copiar") com `Evento::Copiar(chave)`, que
copia o valor como aparece (`1.234,5`). Somando ou fora da área continua texto. Teste `testes_copiar`; foto conferida
(`FEATHERSHEET_CAPTURAR_MODELO=queda-tensao FEATHERSHEET_CAPTURAR_CELULA=B5:D9`). Novidade: "Clique na soma, média ou
contagem do rodapé para copiar o valor."

**Inspecionar documento (19/11).** ☰ Menu ▸ Informações, acima das propriedades (`app/inspetor_documento.rs`,
`Msg::InspetorDocumento`): no clique (não a cada quadro) lista comentários, dados pessoais, abas ocultas, linhas/colunas
ocultas, cabeçalho e rodapé (texto de cada aba, do `pg`; só apontado, porque a página não tem Ctrl+Z), formas e imagens ocultas (`extras.oculto`), nomes,
vínculos externos (`areas_citadas`) e macros/VBA. Remove só o que é seguro: comentários (um Ctrl+Z por
aba, `shortcut:`) e dados pessoais (limpa autor, modificado por, empresa, gerente e o autor de cada comentário, e liga
`Propriedades::sem_dados_pessoais`, que faz `carimbar_propriedades` não pôr o nome de volta; "Voltar a gravar" desliga).
A marca vai no `.fshz` (`pr.semDadosPessoais`) e no `.xlsx` (`<workbookPr removePersonalInformation="1"/>`, junto do
`codeName` no `.xlsm`, um `workbookPr` só); com ela, comentário novo nasce sem autor. Abas e linhas ocultas são só
apontadas (Reexibir… abre o diálogo existente). Testes `inspetor_documento::tests`,
`testes_sem_dados_pessoais`; foto `FEATHERSHEET_CAPTURAR_JANELA=informacoes` conferida. Novidade: "Menu ▸ Informações ▸
Inspecionar documento: veja comentários, seu nome, abas ocultas e vínculos antes de mandar a planilha, e remova o que não
deve ir."

**Filtro avançado na faixa (19/11).** Dados ▸ Classificar e filtrar ▸ Avançado (`app/filtro_avancado_ui.rs`,
`Msg::FiltroAvancado`): lista (proposta pela região da célula ativa), critérios opcionais, filtrar no lugar (oculta as linhas
que não passam, `alterar_visibilidade_dimensoes`, num Ctrl+Z) ou copiar para (cabeçalho + linhas que passam; recusa destino
com dados ou em cima da lista/critérios: nada é sobrescrito), e somente registros exclusivos. A regra dos critérios é a das
macros (`feathersheet_macros::filtro_avancado::linhas_que_passam`, agora `pub`). **Limites:** lista e critérios só desta aba;
a cópia leva o valor das fórmulas (`shortcut:`); filtrar no lugar não grava o `_xlnm._FilterDatabase` (reexibir pelas linhas
ocultas ou Ctrl+Z). Testes `filtro_avancado_ui::testes`; foto `FEATHERSHEET_CAPTURAR_DIALOGO=filtro_avancado` conferida.
Novidade: "Filtro avançado do Excel em Dados ▸ Avançado: critérios E/OU na planilha, copiar o resultado e só registros exclusivos."

**Agrupar formas (#79, 19/11).** Shift+clique numa forma (`Evento::SelecionarMais`, só no gesto de mover; a camada não
arrasta) junta-a em `EstadoObjetos::mais`; Organizar ▸ Agrupar (`Evento::Agrupar`, ícone `link`, ativo com ≥2) grava
`extras.grupo` = número novo (maior da aba + 1) em todos, e quem já era de grupo leva o grupo inteiro; com forma de grupo
selecionada o botão vira Desagrupar (`link-off`). Sem campo novo: `extras` vai e volta no `.fshz`. Mover uma forma do
grupo (`Evento::Transformar` com gesto "mover") anda as outras pelo mesmo tanto; **girar e redimensionar mexem só na
forma** (`shortcut:` no código; o Excel estica o grupo inteiro). As outras do grupo e do Shift+clique ganham contorno
tracejado (`Camada::marcados`, `App::marcados`). Colar/duplicar tira o `grupo` da cópia. `.xlsx`: o `grpSp` lido marca os
filhos com o mesmo número (grupo dentro de grupo vira o de fora; `Leitura::grupos`); **gravar `.xlsx` não escreve o
`grpSp`** (as formas saem soltas). Testes: `objetos::testes::agrupar_move_junto_e_desagrupar_solta` e o do
`desenho_objetos`. Novidade: "Agrupar formas: Shift+clique para escolher várias e Organizar ▸ Agrupar para movê-las
juntas; grupos do Excel chegam agrupados." Com isto o #79 fica completo (menos girar/esticar o grupo inteiro).

## Depois da v0.3.2 (13/11/2026): auditoria de fórmulas, arquivos e do app

Três leituras do código acharam 31 problemas com caso concreto; a lista, com o que foi feito e o que
falta, está em `docs/planejamento/AUDITORIA-2026-11-13.md`. Feitos e testados (testes novos em
`feathersheet-core/src/planilha/workbook/tests_auditoria.rs` e `app/excluir_aba.rs`):
- **Fórmulas como no Excel:** número vira texto com a vírgula da língua; fórmula que aponta célula
  vazia vale 0 (antes "vazio": MÉDIA e CONT.NÚM erravam); `SOMA(A1;B1)` ignora texto e lógico da
  célula; curinga no critério só casa texto e vale com `<>`; critério 0 não casa vazia; erro na faixa
  de SOMASE/SOMASES/MÉDIASE(S)/MÁXIMOSES/MÍNIMOSES é o resultado; SEERRO sobre matriz; ÍNDICE com
  linha ou coluna 0; datas em texto e NÚMSEMANA com tipo; TEXTO com seções e 15 algarismos.
- **App:** Ctrl+Z depois de abrir outro arquivo não traz mais a pasta anterior; macro e cálculo em
  fundo esperam a gravação (o "salvando" ficava preso); a cópia de recuperação não sai mais vazia
  durante macro; Ctrl+C em coluna inteira copia só até a área usada; "Excluir aba" com dados pede
  confirmação (e não exclui com fórmula em edição); o Ctrl+Z de inserir linha não leva a macro salva
  depois; nome de aba que o Excel recusa é recusado ao renomear.
- **Arquivos:** intervalo de coluna inteira para no limite do Excel (antes linha 100 milhões e o
  Excel consertava o arquivo); `#CIRCULAR!`/`#ERROR!` vão só como fórmula; CSV grava data, % e moeda
  como a célula mostra; `_x000D_` do Excel vira a quebra de linha; linha ou célula sem `r` não some.
- **Ctrl+S de `.xlsx` sem perder:** formato de coluna inteira (cada célula com o estilo combinado,
  `<col style>` nas vazias), painéis congelados e linhas de grade (`xlsx_write::com_vistas`, a vista
  mora no app); imagens e formas do arquivo entram no aviso de "Salvar como" (`nao_convertidos`).
Depois (mesmo dia): M7 (copiar fórmula desloca `B:B`), M9 (PROCX com linha inteira, do fim e curinga) e
P9 (Delete na tabela filtrada não apaga as escondidas), A1 (formato da linha e da aba inteira no `.xlsx`), A2 (imagens gravadas no `.xlsx`), P7 (renomear aba esquece o Ctrl+Z das abas
reescritas) e A10 (link para dentro da pasta, `#Aba!A1`, lido, gravado e seguido pelo clique); e o cursor do Claude (`sheet_mouse`) agora tem
liga/desliga em Configurações ▸ IA (MCP) ▸ "Cursor da IA na tela" (`config.mcp_cursor`, desligado de fábrica).
Ficou de fora (anotado): `ANO(vazia)` dá 1899 porque o motor não tem o 29/02/1900 falso do Excel.
Novidades: "Fórmulas mais fiéis ao Excel: célula vazia vale 0, curingas e critério 0 nos CONT.SE e SOMASE, ÍNDICE com linha 0, TEXTO com seções."
"Ctrl+Z depois de abrir outro arquivo não traz mais o anterior; excluir aba com dados pede confirmação."
"CSV exportado com datas e porcentagens como aparecem na célula; .xlsx com coluna inteira abre no Excel sem reparo."
"Salvar .xlsx mantém o formato da coluna inteira, os painéis congelados, as linhas de grade e as imagens."
"PROCX traz a linha inteira, procura do fim e aceita curinga; copiar fórmula com B:B anda para C:C."
"Delete numa tabela filtrada só apaga as linhas visíveis, como no Excel."
"Links para outra aba do .xlsx funcionam e voltam para o Excel; no Inserir link, #Aba!A1 leva a uma célula da pasta."
"Cursor da IA na tela: liga e desliga em Configurações ▸ IA (MCP)."

**Cascata e histograma no `.xlsx` (#27, 16/11).** O Excel descartava o desenho inteiro da aba ("Parte removida:
drawingN.xml") porque o `cx:f` do `chartExN.xml` levava o intervalo direto (`'Aba'!$A$1:$A$5`); o Excel só aceita ali
um nome oculto `_xlchart.v1.N` (conferido num `.xlsx` gravado pelo Excel 16, que usa `_xlchart.v5.N`). Agora
`xlsx_write_graficos::nome_xlchart` junta os intervalos da pasta inteira e o `workbook.xml` declara cada um com
`hidden="1"`; o leitor já resolvia esses nomes. **Sem conferir num Excel de verdade.** Diferenças que ficaram (o
Excel grava, nós não): `style`/`colors` do chartEx e a reserva como forma de texto em vez de gráfico clássico.
Novidade: "Gráficos de cascata e histograma salvos em .xlsx abrem no Excel sem sumir o desenho da aba."

**FeatherQuery: renomear consulta (#93, 13/11).** Lápis na lista de consultas abre o campo do nome
(`Evento::PedirRenomear`, `Estado::renomeando`); `registro::renomear` recusa vazio e repetido e troca o
`Consulta: nome` em todo registro que lê a renomeada (origem, fontes extras, `fonte` das etapas). Pastas
(grupos) entraram depois, no mesmo dia: o ⋮ (ou botão direito) da consulta abre Renomear e Mover para pasta
(`Evento::AcoesConsulta`/`MoverParaPasta`); a pasta mora no registro (`_feather.pasta`, `registro::mover_para_pasta`,
mantida pelo `preparar_gravacao`) e o painel agrupa ao desenhar; pasta criada e ainda vazia não vai para o arquivo.
Etapas (#94): botão direito dá nome e descrição (`Estado::etapas_info`, `_feather.etapas`; acompanham remover e mover,
não o Ctrl+Z das etapas). Novidade: "FeatherQuery: renomeie consultas, organize em pastas e dê nome e descrição às etapas."

**SQL Server no FeatherQuery (#70, 13/11).** Terceiro tipo do mesmo modal. Crate `tiberius` (Rust puro, `rustls`; sem
`winauth`, só login do SQL Server; porta explícita, sem instância nomeada), assíncrono: `Cliente::Ms` leva um runtime
`current_thread` próprio. Sem sessão só de leitura no SQL Server: `SET IMPLICIT_TRANSACTIONS ON` na conexão e `IF @@TRANCOUNT >
0 ROLLBACK` depois de cada consulta (o DDL também volta), e `sql_da_pessoa` recusa `COMMIT`/`IMPLICIT_TRANSACTIONS` fora de
aspas (o T-SQL junta comandos sem `;`). Garantia de verdade só com usuário de leitura no servidor. Prévia com `TOP 8`
(`previa`), catálogo pelo `sys.objects` + `sys.partitions`, datas pelo `FromSql` do chrono (`valor_ms`). M: `Sql.Database("servidor,porta",
"banco")`. Testado num `mssql/server:2022` do podman, com e sem `?ssl`. Novidade: "FeatherQuery também lê do SQL Server."

**MySQL/MariaDB no FeatherQuery (#70, 13/11).** Mesmo formulário, escolha do tipo (`banco::Tipo`, `Evento::BancoTipo`; troca
porta e usuário se ainda estão no padrão do outro). Crate `mysql` (Rust puro, `rustls-tls-ring`), como o `mysql_banco.rs` do
FeatherDB; catálogo pelo `information_schema.tables` (só o banco escolhido, ou todos menos os do sistema). Só leitura pela
sessão (`SET SESSION TRANSACTION READ ONLY`): no MySQL o DDL fecha a transação sozinho. O SQL escrito vale para os dois
bancos só com um comando (`um_comando`; um `COMMIT; DROP` escaparia do modo leitura). Origem `Banco: mysql://…`, M
`MySQL.Database`. Testado num `mariadb:11` do podman (o mesmo teste `postgres_de_verdade` com `FEATHERSHEET_TESTE_PG=mysql://…`).
Novidade: "FeatherQuery também conecta no MySQL e no MariaDB."

**PostgreSQL no FeatherQuery (#70, 13/11).** `app/openquery_ui/banco.rs`, Obter dados ▸ Banco de dados PostgreSQL…
(`Evento::MostrarBanco`, formulário `Estado::banco`, num modal `janela::painel_banco`: configurar nunca vai para o centro onde ficam os dados, pedido do usuário; o endereço do "Da Web" também virou modal, `janela::painel_web`, e o centro só mostra a escolha de tabelas). Conexão igual à do FeatherDB (`featherdb-core/src/postgres_banco.rs`):
crate `postgres`, protocolo simples, tipo pela `prepare` (números, lógico; inteiro acima de 2^53 e datas como texto), SSL =
`sslmode=require` com `rustls` (criptografa, não confere o servidor). Copiado, não dependência: o `featherdb-core` traz
`rusqlite` com C, MySQL, Mongo e SSH. Tudo em `BEGIN TRANSACTION READ ONLY` … `ROLLBACK`. Navegador: até 200 tabelas/views
(`pg_class`, contagem estimada pelo `reltuples`), prévia `LIMIT 8` cada; com SQL escrito, um item "SQL: …". Teto de
1.048.576 linhas (`shortcut:` sem levar filtros ao servidor). Origem `Banco: postgres://usuario@servidor:porta/banco[?ssl] ▸
item` (sem senha), guardada como o Web (cópia na consulta; "Atualizar fonte" = `ReimportarBanco`, pega a senha do cofre ou
pede). Senha no cofre (`keyring` com `async-secret-service` pelo zbus, sem `libdbus`; chamado numa thread própria). Script
`lerBanco("postgres://…")` + `fonte.navegar(item)`; M: `PostgreSQL.Database("servidor:porta", "banco")` com
`[Schema, Item]` ou `[Query = …]`. Testes de verdade (ignorados): `FEATHERSHEET_TESTE_PG=postgres://u:s@h:p/db cargo test --
--ignored postgres_de_verdade` (passou num `postgres:16-alpine` do podman) e `cofre_ida_e_volta`. SSL não testado contra
servidor. Foto: `FEATHERSHEET_CAPTURAR_JANELA=openquery:banco`. Novidade: "FeatherQuery conecta no PostgreSQL: escolha a
tabela ou escreva um SQL; a senha fica no cofre do sistema."

**SQLite no FeatherQuery (#70, 13/11).** `feathersheet-io/src/sqlite_read.rs`: leitor próprio, só leitura, sem C (o
`rusqlite` traz C): cabeçalho, B-tree de tabela (folha 0x0d, interior 0x05), transbordo, registro (tipos 0–9, texto,
blob vira "[binário, N bytes]", inteiro acima de 2^53 vira texto), UTF-16, `INTEGER PRIMARY KEY` pelo rowid, colunas do
`CREATE TABLE` (`colunas_do_create`). Fora: views, `WITHOUT ROWID`, o que está só no `-wal`; lê o arquivo inteiro na memória
(`shortcut:`). No importador é "De arquivo" (`.sqlite`, `.sqlite3`, `.db`; fora do "Da pasta" por causa do `Thumbs.db`),
uma opção do Navegador por tabela (`FonteItem::Sqlite`). M exportado: `Odbc.DataSource` com o SQLite3 ODBC Driver.
Arquivo de teste `feathersheet-io/tests/arquivos/vendas.sqlite` (feito com o `sqlite3` do Python, páginas de 1 KB).
Novidade: "FeatherQuery lê bancos SQLite: escolha a tabela no Navegador." Parquet já estava no importador.

**Mostrar alterações (#82, 13/11).** O motor registra, ao fechar cada transação (`Historico::alteracoes`,
`Sheet::alteracoes`), o texto antes/depois das células que mudaram (estilo sozinho não conta); transação com mais de 50
células vira um registro com a área e a contagem; teto de 5000 (`shortcut:`). Desfazer/refazer, inserir/excluir linhas e
ordenar não entram. Só na sessão. Painel `app/alteracoes_ui.rs` (`alteracoes_painel: Option<bool>`, `Some(true)` = só a
seleção), Revisão ▸ Alterações. Foto: `FEATHERSHEET_CAPTURAR_ALTERACOES=1`. Novidade: "Revisão ▸ Mostrar alterações: veja o
que mudou em cada célula desde que abriu o arquivo." Com isto o #82 fica completo.

**Verificar Ortografia (#82, 13/11).** `app/ortografia_ui.rs`, Revisão ▸ Revisão de texto, F7 e Ferramentas ▸ Ortografia…
(`spellCheck`). Confere o bruto das células sem `=` a partir da ativa (só a seleção se tiver mais de uma célula), dá a volta
uma vez. Palavras: sem algarismo, e-mail, web, sigla e letra solta (`palavras`). Dicionário = `/usr/share/dict` do idioma
mais `dicionario-<idioma>.txt` e `dicionario-pessoal.txt` na pasta das preferências (`configuracao::caminho_config`), lido
uma vez por sessão; sem lista, avisa onde pôr (Windows e macOS não têm lista: `shortcut:` no módulo). Sugestões por
distância de edição ≤2 (≤1 até 4 letras). Alterar/Alterar todas numa transação (um Ctrl+Z). Foto:
`FEATHERSHEET_CAPTURAR_ORTOGRAFIA="texto"`. Novidade: "Revisão ▸ Ortografia (F7): ache e corrija palavras erradas, com
sugestões e dicionário pessoal." Ícones: `lock-open` e `abc` não existem no feather-ui (viram "+"); conferir com
`feather_ui::icones::existe`.

**Modo micro (#68, 13/11).** `config.faixa_micro` (Exibir ▸ Janela ou Configurações ▸ Planilha, `Msg::FaixaMicro`) vale com a
faixa recolhida (`App::faixa_micro`): `interface_editor::barra_micro` monta a barra de título (emblema, 5 ações, menus
clássicos com título de 88 px, nome do arquivo só com ≥1500 px, pesquisa, Expandir faixa, Configurações) e a linha das abas
some. Expandir volta às abas; recolher volta ao micro. Toda conta de "abaixo das abas" usa `App::topo_abaixo_abas` (43 ou
95), nunca `43.0 + 52.0`. Os resultados da pesquisa flutuam (`sobrepor_busca_micro`). Foto:
`FEATHERSHEET_CAPTURAR_FAIXA=micro` (`micro+mais` abre o menu Editar). Novidade: "Modo micro: menus e pesquisa na barra
de título, a planilha ganha a altura das abas."

**Permitir edição de intervalos (#82, 13/11).** Revisão ▸ Proteger: `app/intervalos_ui.rs` guarda os intervalos no `pr`
da aba (o campo antigo do TS, agora com a senha no formato do Excel: `{alg,hash,sal,giros}`), `.xlsx` em `<protectedRanges>`.
O motor só vê `Sheet::areas_liberadas` (não vai para o arquivo), posto por `App::liberar_areas` antes de cada ação conferida;
`celula_travada` = bloqueada no estilo e fora delas. Digitar em célula travada de intervalo com senha abre a caixa da senha
(`senha_intervalo`); a certa vale até fechar o arquivo (`intervalos_abertos`). Mudar a lista só com a aba desprotegida. Senha
PBKDF2 do app antigo não confere e não vai para o `.xlsx`. Novidade: "Revisão ▸ Permitir edição de intervalos: partes da
planilha protegida continuam editáveis, com senha se quiser; vai e volta do Excel."

**Organizar e Painel de Seleção (#79, 13/11).** `App::grupo_organizar` (Formato da forma e Layout da Página): trazer/
enviar, alinhar e girar o objeto selecionado (sem seleção ficam apagados) e o Painel de Seleção (`objetos.painel_selecao`,
encostado à direita): lista os objetos da aba (o da frente em cima), clique seleciona, olho oculta (`extras.oculto`, o
mesmo da macro), setas mudam a ordem (`Evento::OrdemDe`). Agrupar não entrou: pede seleção de vários objetos. Novidade:
"Layout da Página ▸ Organizar e Painel de Seleção: veja, oculte e reordene as formas e imagens da aba."

**Autocompletar no editor de macros (#8, 13/11).** `app/macros/autocompletar.rs`: o catálogo sai das assinaturas do
`ajuda_macros::GUIA` (o objeto antes do ponto: `sheet`, `range`, `wb`, `app`; solto a partir de 2 letras; depois de `)` vale
o intervalo; variável desconhecida mostra intervalo e aba). Lista abaixo do cursor (acima, sem espaço), 8 à vista, com a
assinatura e o exemplo; ↑/↓, Tab/Enter, Esc pelo `on_key` do editor. Não abre dentro de aspas nem de `//`. Foto:
`FEATHERSHEET_CAPTURAR_JANELA=busca_macros FEATHERSHEET_CAPTURAR_COMPLETAR=sheet.se`. Novidade: "Editor de macros com
autocompletar: digite sheet. e escolha o método, com a forma de usar e um exemplo."

**`.iqy` do Excel no FeatherQuery (13/11).** Obter dados ▾ ▸ Arquivo ▸ Consulta Web do Excel (`importador::ler_iqy`):
o endereço vira a fonte Web de sempre e o `Selection=N` escolhe a tabela sozinho (`Estado::selecao_iqy`). Recusa com aviso
o `.iqy` com POST e com parâmetros (`["Cidade","…"]`); formatação da página não vem. Não abre pelo Abrir do app, só pelo
FeatherQuery. Novidade: "Abra no FeatherQuery as consultas Web (.iqy) salvas pelo Excel."

## Depois da v0.3.2 (13/11/2026): o .dmg do macOS volta

O job `macos.yml` não gerava `.dmg` desde a v0.2.0: as máquinas `macos-13` e `macos-14` do GitHub foram
aposentadas (o job ficava na fila ou era cancelado sem rodar) e o `libc` só estava declarado para Linux,
mas o `app/fuso.rs` o usa também no macOS. Agora as duas entradas rodam em `macos-latest` (a Intel sai
dela com o alvo `x86_64-apple-darwin`) e o `libc` vale para Linux e macOS. Rodado à mão em 13/11: os dois
`.dmg` saíram (Intel 22 MB, Apple Silicon 20 MB), **sem abrir num Mac**. Na próxima tag eles anexam à
release sozinhos. Novidade: "Instalador para macOS de volta (Intel e Apple Silicon)."

## v0.3.3 — 16/11/2026: FeatherQuery em bancos de dados, Revisão completa, autocompletar nas macros

Junta o que entrou depois da v0.3.2: FeatherQuery lê SQLite, PostgreSQL, MySQL/MariaDB e SQL Server (#70), com a
conexão num modal, pastas e renomear consultas, nome e descrição nas etapas (#93, #94) e a consulta Web `.iqy`;
Revisão ▸ Ortografia (F7), Mostrar alterações e Permitir edição de intervalos (#82); Organizar e Painel de Seleção
(#79); modo micro (#68); autocompletar no editor de macros (#8); cursor da IA liga/desliga (#9); auditoria de 13/11
(fórmulas e arquivos); cascata e histograma por nomes `_xlchart` (#27, **sem conferir no Excel**); `.dmg` do macOS
de volta. Novidades da 0.3.3 nas quatro línguas. Mesmo pelicano 0.1.34 e feather-ui v0.3.16.

## v0.3.2 — 12/11/2026: abre em placa de vídeo antiga, cálculo iterativo, números como no Excel

Junta o que entrou depois da v0.3.1 (itens de 11/11 e 12/11 da "Fila de trabalho" abaixo): cálculo iterativo, milhar
digitado e colagem/CSV por coluna, textos do motor e códigos de erro na língua do app, Feather Sans. **pelicano 0.1.34**
(crates.io; feather-ui continua na v0.3.16): o app não fecha mais ao iniciar em placa sem Vulkan/OpenGL utilizável pelo
wgpu (Intel HD 4000 / Ivy Bridge, #163, relato de quem instalou pelo Snap): a janela abre desenhada pela CPU; e se a
placa falha com o app aberto, as janelas passam para a CPU. Conferido numa máquina real com HD 4000 rodando o binário
do `main` com o pelicano novo (abriu e desenhou a tela inicial). **Sem conferir:** o Snap naquela máquina e o Windows.
Release publicada em 12/11 (`.deb`, `.tar.gz`, `.exe`, `SHA256SUMS`); o `.exe` de novo **sem VirusTotal** (mesma decisão
da 0.3.1). Snap 0.3.2 publicado no canal estável da Snap Store (revisão 6), com o mesmo binário do `.deb`, sem o teste de
instalar aqui (pede `sudo`). O binário do `.deb` abriu nesta máquina (foto pelo `FEATHERSHEET_CAPTURAR`).

## v0.3.1 — 11/11/2026: Excel com senha, dinâmica mais completa, francês, FeatherQuery

Junta o "Lote de 10/11/2026" e as entregas de 11/11 (seção "Fila de trabalho" abaixo, item a item). Destaques no
`VERSOES`: `.xlsx` com senha, tabela dinâmica mais completa, Consolidar e referências 3D, interface em francês. O
editor de consultas passa a se chamar **FeatherQuery** em todo texto visível. **feather-charts por `tag = "v0.3.5"`**
(a tag foi publicada em 11/11; é o mesmo commit do `rev` de antes). Telas novas conferidas por foto (faixa de Exibir,
Dados, Inserir, Configurações ▸ Planilha, Revisão em francês, dinâmica, janela do FeatherQuery); o arrasto do campo para
duas áreas e o filtro que fecha ao clicar fora foram conferidos pelo usuário na tela. **Sem conferir:** a atualização
sem PowerShell numa máquina Windows e um `.xlsx` cifrado pelo Excel de verdade.
Release publicada em 11/11 (`.deb`, `.tar.gz`, `.exe`, `SHA256SUMS`); o `.exe` **não passou pelo VirusTotal** (decisão do usuário:
publicar sem conferir; se um antivírus acusar o PowerShell escondido da atualização, corrigir numa 0.3.2). Snap 0.3.1
publicado no canal estável da Snap Store (revisão 5), sem o teste de instalar aqui (pede `sudo`).

## v0.3.0 — 08/11/2026: Power Query, dinâmica, Gantt, página e propriedades no arquivo

Junta as seções "Depois da v0.2.9" abaixo (o que entrou desde 04/11). Destaques no `VERSOES`: Power Query no
OpenQuery, dinâmica mais esperta (recomendadas, distintos/mediana/quartis, data como data), Gantt com o dia de
hoje, página e propriedades no arquivo. Plano e o que ficou para a 0.4.0: `docs/planejamento/ATIVIDADES-0.3.0.md`
(corte de 08/11). Pacote Linux compilado num Debian 12 (o binário pede no máximo a glibc 2.35). **feather-charts por `rev = "02bead2…"`**
(a v0.3.5 está no main dela; falta a tag). Sem resolver nesta versão: ROB-1 (fórmulas trocadas de coluna, visto
gravado na Planilha Pesada), segmentação completa, número como texto, autocompletar das macros.

## Depois da v0.2.9 (04/11/2026): pedidos de quem vem do Excel — entram na próxima versão (lote)

Alça com Ctrl inverte cópia/sequência como no Excel (`plan_fill_ctrl`, `Sheet::preencher_com`;
`preencher_pela_alca` lê `ctrl_pressionado`; Ctrl+D e Série seguem sem inverter). Botão direito da
célula ganhou "Formatar células…" (aba Número) acima de "Limpar formatação". **Novidades da próxima
versão** (pôr em `VERSOES`): também "Ctrl ao arrastar a alça conta 7, 8, 9; sem Ctrl o número é
copiado, como no Excel." e "Formatar células… no botão direito da célula.".

Macros (06/11/2026): `SpecialCells` do VBA converte (visíveis, vazias, constantes, fórmulas, erros, última
célula) pela API nova `specialAreas` e pelo intervalo de várias áreas (`feathersheet-macros/src/varias_areas.rs`);
as visíveis já enxergam o AutoFiltro pedido na mesma macro (`visiveis.rs`); `AutoFilter` com `xlAnd`/`xlOr` de
comparação (`Criterio::Duas`, JSON `{op:"e"|"ou"}`). `feathersheet-macros` passou a depender do
`feathersheet-io` (só o `filtro_json`). Novidade: "Macros do Excel com SpecialCells (copiar só as linhas
visíveis do filtro, excluir as filtradas) e AutoFilter com duas condições agora convertem." Na mesma leva: `prompt` não existia
no motor (o `InputBox` convertido quebrava ao rodar); agora a pergunta de texto segue o esquema do
`confirm` (`Contexto::textos`, `Resultado::entrada`, campo na caixa da pergunta, `Msg::MacroDigitar`).
`Application.InputBox` com `Type:=`, instrução `Mid(...) = x`, `Foo (x)` por valor, `As New Collection` no
módulo, `CompareMode`/`Key` do Dictionary e ler `.Left/.Top` da forma (`objetos_aba::ReguaSimples`; as
medidas padrão da grade moram no `objetos_aba`). Novidade: "InputBox das macros do Excel volta a
funcionar, com caixa para digitar." Número vira texto pelo CStr (vírgula decimal, 15 algarismos: `"Total: " & 0,1+0,2` dá `Total: 0,3`; `app.decimalSeparator`). Novidade: "Macros do Excel escrevem número com vírgula ao juntar texto, como no Excel em português." `AdvancedFilter` (copiar e no lugar, `filtro_avancado.rs`, marca `_xlnm._FilterDatabase`; o `.xlsx` grava `_xlnm.*` com `localSheetId`). Novidade: "Filtro Avançado das macros do Excel (copiar para outro lugar e filtrar no lugar)." Formulário da macro: Tab/Shift+Tab na ordem do `TabIndex` (`Controle::ordem`, `Formulario::ordem_do_tab`, `Evento::Tab`) e foco no primeiro campo ao abrir. Novidade: "Tab passa pelos campos dos formulários das macros na ordem do Excel." `CopyPicture` → `sheet.pastePicture` (`impressao_pdf::svg_da_area` com o `trait Pincel` comum ao PDF; `PedidoImagem` aplicado no `concluir_macro` por `objetos::aplicar_imagens_da_macro`) e botão direito ▸ "Copiar como imagem" (`imagens_importadas::gravar_png_na_area_de_transferencia`, fora da thread da janela). Novidade: "Copiar como imagem no botão direito e CopyPicture das macros do Excel."

## Depois da v0.2.9 (08/11/2026): pelicano 0.1.30 do crates.io, feather-ui v0.3.15

O pelicano deixou de vir por git/tag: `pelicano = "0.1.30"` (crates.io, travado na 0.1.30 no Cargo.lock;
a 0.1.31 muda o Tab entre campos, conferir na grade antes de subir). feather-ui v0.3.15 é a v0.3.14 com
esse pelicano. Com isso o editor da célula usa o alinhamento horizontal dela (`TextInput::align_x`, #90):
centralizada edita no centro, à direita edita à direita. Novidade: "Editar uma célula centralizada mantém o
texto no centro, como no Excel."

AutoConclusão (como no Excel/Sheets): `App::completar_valor` (`entrada_rapida.rs`) acha o único texto do bloco
contínuo da coluna (até 10 mil linhas para cada lado, `valores_do_bloco`, o mesmo do Alt+↓) que começa com o
digitado; `sugestao_valor` (digitado, completo) é refeito no `Msg::Editar`/`Digitar` só quando o texto cresce,
mostrado embaixo da célula (editor na célula) ou da fx (digitando direto), e aceito no `confirmar` (Enter, Tab,
clique fora). Esc e o duplo clique limpam. shortcut: etiqueta embaixo, não o resto selecionado dentro da célula
como no Excel — o pelicano 0.1.30 não seleciona trecho por tarefa (a 0.1.31 tem `Task::select_range`).
Novidade: "AutoConclusão: ao digitar, o valor que já existe na coluna aparece e o Enter completa."

Ctrl+Z de inserir/excluir linhas e colunas (#65): ver "Cuidados ao mexer". Novidade: "Ctrl+Z desfaz
inserir e excluir linhas e colunas, com as fórmulas que liam a área."

Configuração de página no arquivo: campo `pg` da aba (JSON, `feathersheet-io/src/pagina_aba.rs`: papel pelo
código `paperSize` do Excel, orientação, escala/Dimensionar para Ajustar, margens em mm com as de
cabeçalho/rodapé, grade, títulos A/1, cabeçalho/rodapé, áreas de impressão, linhas/colunas que repetem).
O app (`impressao_ui.rs`) lê e grava só o `pg` (`pagina_aba`/`mudar_pagina_aba`, sem desfazer, marca
alterado); margem do arquivo que não bate com Normal/Estreita/Larga fica exata (`Pagina::margens`). `.xlsx`:
`xlsx_read/pagina.rs` (`printOptions`, `pageMargins`, `pageSetup`, `headerFooter`, `sheetPr/pageSetUpPr`) e
`_xlnm.Print_Area`/`Print_Titles` pelo `localSheetId` (`sheet::pagina_dos_nomes`; não viram nome da pasta);
o gravador escreve os mesmos (`pagina_aba::xml_da_aba`) e tira nome antigo igual da mesma aba. O cabeçalho do
Excel com códigos (`&C&P`) vira texto simples na tela e volta como veio se o texto não mudou
(`xlsx_cabecalho`). Campo novo na aba: lembrar do `enxugar.rs`. Novidade: "Margens, papel, área de
impressão e cabeçalho ficam salvos no arquivo e vêm do .xlsx do Excel."

Configurações ▸ "Salvar planilha nova como .xlsx" (`config.salvar_xlsx`, `Msg::SalvarXlsx`): o Salvar como…
de planilha sem arquivo (ou vinda de .csv/.parquet) sugere `.xlsx` (`App::formato_sugerido`). Novidade:
"Opção para o Salvar como… sugerir .xlsx, para quem troca arquivo com o Excel."

Configurações ▸ "Seus dados" (seção 2; `SECAO_MCP`/`SECAO_SOBRE` andaram para 8/9): nome, iniciais e organização,
os mesmos de Primeiros passos (`Msg::PrimeirosPassos(Evento::Nome…)`). Novidade: "Nome e empresa que vão nos
arquivos agora também em Configurações ▸ Seus dados."

Propriedades da planilha (☰ Menu ▸ Informações, como Arquivo ▸ Informações do Excel): `Workbook::propriedades`
ganhou título, assunto, palavras-chave, categoria, comentários, gerente, criado e modificado (W3CDTF UTC);
`.fshz` no `pr` (chaves só quando preenchidas), `.xlsx` no `docProps/core.xml`/`app.xml` (leitura e escrita).
`Msg::Propriedade(i, texto)` edita (marca alterado, sem desfazer, como no Excel); `carimbar_propriedades` põe
criado (se vazio) e modificado ao salvar. Foto: `FEATHERSHEET_CAPTURAR_JANELA=informacoes`. Novidade:
"Propriedades da planilha (título, assunto, autor, empresa, palavras-chave, comentários) em Menu ▸ Informações,
lidas e gravadas no .xlsx."

Salvar `.xlsx` mais rápido (08/11/2026, `medir_exportar` na Planilha Pesada, 13 mi de células): montar o XML
18,5 → 6,4 s, arquivo idêntico byte a byte. Três causas no `xlsx_write.rs`: fórmula empacotada com estilo direto
saía do atalho do padrão (agora o `xf` vem do estilo da célula, `Padrao::implicito`); padrão cuja primeira célula
tem `#REF!` montava o atalho errado e a conferência desligava o atalho para a coluna inteira
(`esperando_celula_valida`); `padroes` virou `Vec` pelo id (o `HashMap` custava 13%). Novidade: "Salvar em .xlsx
até 3 vezes mais rápido em planilhas grandes."

Itens do plano da 0.3.0 (08/11/2026): SEG-2 pânico de macro não derruba o app (`macro_dialogo::sem_derrubar`,
também no `em_fundo`); SEG-3 teto de 512 MB na fonte Web do OpenQuery (`importador::ler_com_teto`); DIN-5
Dinâmicas recomendadas de verdade (`feathersheet_core::dinamica::campos::sugestoes`, `Estado::sugestoes`,
`Evento::Sugestao`). Novidade: "Dinâmicas recomendadas: sugestões prontas (soma por região, contagem…) com um
clique." e "Uma macro com defeito não fecha mais o FeatherSheet."
ROB-8: SOMASES/CONT.SES/MÍNIMOSES… com critério zero, `""` ou célula vazia usam o agregado
(`ChaveCriterio::alternativas` + `Agregado::grupo_de`: vazia, texto vazio e FALSO viram chaves; o trecho além
das linhas lidas, `Agregado::fora`, conta quando todo critério aceita vazia) e o agregado para na última linha
das colunas lidas (`Sheet::agregado`, sem matriz derramada na aba). DIN-1: rótulo de data na dinâmica sai com
o formato de data da origem (`config_campo::formatos_de_data`). Novidades: "Fórmulas SES com critério em
branco ou zero muito mais rápidas em planilhas grandes." e "Datas na tabela dinâmica aparecem como data, não
como número."
DIN-12: a dinâmica ganhou Contagem de distintos, Mediana e Percentil (`AgregacaoOp::Distintos/Mediana/
Percentil(p)`, `acumulador::percentil`; no `.xlsx` vão como soma, como a Moda). Novidade: "Tabela dinâmica
com contagem de distintos, mediana e quartis."
Gantt (#133, GRA-1): linha do dia de hoje e barras pela situação (concluída/em andamento/futura) pela data de
hoje (`filtro_extra::serial_de_hoje`, passada no `PedidoAvancado::hoje`); painel Séries ▸ Cronograma
(`Mudanca::GanttHoje/GanttSituacao`, `AlvoCor::Gantt(k)`), MCP `sheet_grafico` com `gantt {…}`, estilo em
`_featherNative.estilo.gantt`. **feather-charts por `rev = "02bead2…"`** (a v0.3.5 está no main dela; falta
publicar a tag e trocar o `rev` pela tag antes do lançamento; a feather-io v0.2.1 ainda puxa a feather-charts v0.3.4, e as duas entram no binário até a feather-io subir de versão). Novidade: "Gantt com a linha de hoje e as tarefas
pintadas como concluídas, em andamento ou futuras."

Corte da 0.3.0 (08/11/2026): 51 itens do `ATIVIDADES-0.3.0.md` marcados ⏭️ 0.4.0 (memória, dinâmica avançada,
interface grande, Windows, Feather Sans…). INT-13: `feathersheet --version`/`-V`. INT-7: em teste o `tr` anota as
chaves sem tradução (`idioma::tirar_faltas`); o teste `com_ingles_as_telas_principais_nao_pedem_texto_sem_traducao`
desenha as telas principais em inglês. Novidade: "Interface em inglês e espanhol sem sobras de português na faixa."
MEM-10: F12 ▸ Métricas mostra "Memória própria" (`RssAnon`, o número do Monitor do GNOME) e a parte compartilhada
(`VmRSS − RssAnon`). Novidade: "O F12 mostra a mesma memória do Monitor do sistema."
MEM-9: salvar não copia mais as colunas de texto (`ColunaTxtBruta::blocos`, ids do pool pelos blocos da coluna viva
e a tabela id → índice local; id fora de `2×linhas+1024` volta à cópia). 2026_03.fshz: +605 → +134 MB ao salvar,
arquivo idêntico. MEM-6 medido (ver o plano): vazio 43 MB própria, 2026_03.fshz 2.064 MB. Novidade: "Salvar planilha
grande gasta bem menos memória."
Conferência da 0.3.0 (08/11/2026): o arquivo `porta token` do MCP nasce 0600 (`ao_vivo::gravar_so_do_dono`);
testes novos travam o "Ativar macros?" ao reabrir .fshz/.xlsm, nenhum item de menu clássico sem ação
(`nenhum_item_dos_menus_fica_sem_acao`, com as exceções do momento), a barra de abertura (montar ≤ 80%,
`porcentagem_de`) e um Ctrl+Z por ação do painel da dinâmica. METAS com a numeração real no topo.

## Depois da v0.2.9 (06/11/2026): OpenQuery (FeatherQuery) mais completo — entra na próxima versão (lote)

Motor (`feathersheet-core/src/consulta/query/extras.rs`): `Formatar`, `Preencher`, `RemoverLinhas`,
`Transpor`, `Inverter`, `DividirPosicoes`, `Personalizada` (os dados vão para uma `Sheet` de rascunho e a
fórmula é preenchida para baixo com `preencher_formula_faixa_vazia`; `[Coluna]` vira `B1` em
`traduzir_formula`), `Juntar.semelhanca` (chave normalizada + Levenshtein, teto de 20 mi de comparações),
`Tipar.erros` (o que não converte vira `#VALOR!`). Campos lógicos aceitam `null` (`bool_ou_nulo`: o script
corta argumento nulo no fim). Tela: modais no `feather_ui::dialogo` com prévia (`etapa::previa`, 200
linhas de amostra), Ctrl+Z das etapas (`historico`/`refazer` em JSON), Duplicar/Referenciar
(`Consulta: nome` como origem; `fonte_da_salva`/`resultado_da_salva`, ciclo até 8), aviso de tipo
(`aviso_tipo`), Da pasta (`importador::ler_pasta`, relida só pelo botão), `.fshz/.xlsm/.parquet` pelo
`App::decodificar_caminho`, Exibir ▸ Dependências (`registro::dependencias`), "Atualizar ao abrir"
(`_feather.atualizarAoAbrir`). A origem gravada não é mais traduzida (#151; `origem_interna` lê as antigas).
Foto: `FEATHERSHEET_CAPTURAR_JANELA=openquery[:etapa|transformar|adicionar|dependencias]`.
Novidades: "OpenQuery com os passos do Power Query que faltavam: substituir, preencher, formatar texto,
remover linhas, transpor, dividir por posição, coluna personalizada com fórmula, agrupar com várias contas."
e "Consultas: Ctrl+Z nas etapas, duplicar e referenciar, juntar arquivos de uma pasta e nomes parecidos,
atualizar ao abrir o arquivo."

**Power Query ↔ FeatherQuery (08/11/2026).** `openquery_ui/power_query.rs`: léxico e leitor do M
(`let … in`, `each`, `if`, `is`, registros, `#"nomes"`, `#(lf)`), cada etapa do `let` lida sozinha
(`ligacoes`: a que não entende vira `// M não convertido:` e não estraga as outras). `de_m` → linhas do
script (colunas pelo nome) que o `script::ler` de sempre confere; `para_m` → M com os nomes de etapa do
Power Query na língua do app. Cobre 39 `Table.*` (as que os botões do Excel geram), as fontes (Excel/CSV/
Parquet/pasta/Web/tabela da pasta/#table) e ~45 funções internas; coluna personalizada vai e volta pela
fórmula (`formula`/`de_formula`, só funções de `FUNCOES`). Atalhos novos no script, resolvidos pelo
cabeçalho daquele ponto: `removerColunas`, `pivotarColuna`, `despivotarSelecionadas`; `mesclarConsultas`
aceita a coluna da outra consulta pelo nome. Tela: colar M no Editor avançado e Aplicar converte (com
etapa sem equivalente, para e mostra o script comentado); "Copiar como Power Query" no rodapé. Limites:
a fonte do M vira comentário (a da consulta continua a de Obter dados); `contagem` (só números) vai como
`List.Count(List.Select(…, each _ is number))` e `Table.RowCount(_)` volta como contar valores da chave.
Consultas guardadas no `.xlsx`: `feathersheet-io/src/power_query.rs` tira o `Section1.m` do DataMashup
(`customXml/item*.xml`, UTF-16 ou UTF-8, base64 → u32 versão + u32 tamanho + zip OPC; teto de 32 MiB por
parte) e `consultas_da_secao` separa cada `shared Nome = …;`. Obter dados ▾ ▸ "Consultas do Power Query
deste arquivo…" (só com a pasta vinda de `.xlsx`/`.xlsm`, `App::arquivo_xlsx_aberto`) lista e abre a
escolhida no Editor avançado. Etapa que é só um valor (`col = "x"`) vira constante nas seguintes. Conferir
com arquivo real: `FEATHERSHEET_PQ_XLSX=x.xlsx cargo test consultas_de_um_xlsx_real -- --ignored --nocapture`
(nos dois `.xlsx` com Power Query desta máquina, o que sobra é M avançado: tabela dentro de agrupamento,
JSON em registros, `Table.TransformColumns` com função por subtabela).
Novidades: "Power Query do Excel no OpenQuery: cole o M e as etapas aparecem; Copiar como Power Query
leva de volta para o Excel." e "Abra as consultas do Power Query que o Excel guardou no .xlsx."

## v0.2.9 — 04/11/2026: minigráficos, desfazer exato, auditoria

Inserir ▸ Minigráficos (Linha, Coluna, Ganhos/Perdas): modelo e contas em
`feathersheet-core/src/operacoes/minigraficos.rs` (`criar`, `refluir`, `desenhar` em frações da
célula), campo `mg` da aba (JSON; `feathersheet-io/src/minigraficos_aba.rs`), `Passo::Minigraficos`
(um Ctrl+Z, `alterar_minigraficos`). `.xlsx`: `xlsx_read/minigraficos.rs` e
`xlsx_write_minigraficos.rs` (`extLst` x14 `sparklineGroups`; saíram do `nao_convertidos`).
Tela: `minigraficos_visual.rs` (desenho na célula, valores ao vivo) e `app/minigraficos_ui.rs`
(diálogo Criar Minigráficos, aba contextual Minigráfico, `refluir_minigraficos` nos 4 lugares de
inserir/excluir). Limites: cor por tema no `.xlsx` vira a padrão; faixa de dados de outra aba não
anda com inserir/excluir feito lá; eixo mín/máx personalizado e "vazias como zero" não existem.
F1 ▸ "Exportar como Markdown" (`ajuda::markdown`, #71). `.fshz` guarda texto com espaço nas pontas e
o texto do número (`tem_texto_ambiguo`, #138). Auditoria (ponytail-audit de 04/11): a foto do
desfazer (`snapshot`) guarda o número inteiro (`to_js_string`) e marca com `MARCA_TEXTO` o texto que o
analisador leria como outra coisa; `.xlsx` lido com formato guarda o `<v>` exato; Ctrl+S com erro ao
conferir o arquivo pede "Salvar como"; `de_rede` aceita `/\` misturados; parser rápido de XML com
teto de 64 MB e de profundidade; teto de células do `.fshz` vale para o arquivo inteiro; atualizador
em pasta privada (0700) e link de novidades só do repositório; VBA importado com eventos começa
bloqueado; parciais velhos de salvamento apagados; `//` dentro de aspas não é comentário nos riscos de
macro; inserir/excluir esquece o desfazer de todas as abas; MCP `sheet_mouse` recusa com aviso de
segurança aberto; aviso de cópia automática desligada; textos cortados no `.xlsx` contados
(`xlsx_write::textos_cortados`); tabela de alturas por impressão digital, não por mensagem; desfazer
com teto de 512 MB (`LIMITE_DO_DESFAZER_BYTES`); `bloco.rs` ficou só com `texto_formatado`.
SUBTOTAL/AGREGAR recalculam quando uma linha aparece ou some (`Sheet::visibilidade_mudou`, marcado em
`aplicar_dimensao`/`aplicar_ocultas_desde` e no filtro de tabela; consumido por `sujar_subtotais_se_mudou`
no fim da transação, no desfazer/refazer e no `editar`): o total de tabela com filtro somava as escondidas
desde o rastro de células do #136.
Não feito: compactar o `StringPool` na sessão (o arquivo já grava dicionário por coluna) e gerar o
`.xlsx` direto da pasta viva (travaria a tela).

## v0.2.8 — 03/11/2026: controles de formulário, texto que transborda, auditoria

Controles de formulário do Excel ligados na camada de objetos (`app/objetos/controles.rs`): botão
direito próprio, Formatar controle com as abas de cada tipo (`formatar_controle.rs`: Fonte,
Alinhamento, Cores e linhas, Tamanho, Proteção, Propriedades, Texto Alt., Controle) gravadas no
VML (`xlsx_write_controles.rs`/`xlsx_read/controles.rs`), grupo Controles na aba Macros, arrastar a
caixa da barra de rolagem. F12 lista o que o .xlsx tem e não foi convertido
(`xlsx_read/nao_convertidos.rs`); Ctrl+S num .xlsx com essas partes pede "Salvar como". Texto
comprido invade as vizinhas vazias (`grade.rs`, `transbordos`, desenhado depois das células).
Auditoria: fechar durante gravação/exportação volta a perguntar (`gravacao_terminou`/
`exportacao_terminou` chamam `proteger`); .xlsx acima de 1.048.576 linhas dá erro (`cabe_no_excel`);
texto >32.767 e número >9,99E+307 cortados; recuperar órfã só apaga depois de abrir; formulário de
macro respeita `macros_liberadas`; caminho de rede (`canal::de_rede`) não é tocado antes da
permissão; pasta de canais sem XDG_RUNTIME_DIR em `~/.cache`; cache de agregados com teto
(`LIMITE_GRUPOS`); PROCV/CORRESP cortam na última linha usada; PERCENTIL/MED/MAIOR/MENOR usam
`FaixaLida::numeros_ordenados`; `.fshz` não declara mais de `MAX_CELULAS_DECLARADAS`. Motor:
`compare` iguala números até 15 dígitos (finitos), `compare_exato` para ordenar; argumento em
branco vale 0 em `collect`; CONT.VALORES conta texto vazio. CSV regravado mantém o separador do
arquivo. Exemplo: `cargo run --release --example exemplo_controles -- saida.xlsx` no
`feathersheet-io`.

## v0.2.7 — 03/11/2026: .xlsm com o VBA original, pelicano v0.1.27

Salvar como `.xlsm` mantém o projeto VBA do arquivo original; `.xlsx`/`.xlsm` abrem como o arquivo
de trabalho. Instalador do Windows em Program Files\FeatherWorks\FeatherSheet para todos os usuários.
pelicano v0.1.27 e feather-ui v0.3.12 (no Windows sem pintura na placa, o quadro da CPU vai direto
para a janela).

## v0.2.6 — 02/11/2026: abrir sem pico de memória, "…" que não calculava, macros mais completas

`.fshz` aberto pelo app (`fshz_read::ler_fshz_arquivo_compacto`): colunas de número e texto em
blocos de 65.536 linhas compactados na hora (`arrow_fluxo::Plano`/`Montador`, `ChunkedColumn::
compactar_bloco`), textos direto no pool da aba (os dicionários estão nos metadados, lidos antes
do Arrow); `AbaLida::prontas` só vale com `para_workbook_soltando`. planilha-4M-EA (131 colunas de
texto × 4 M): pico 2,2 → 1,07 GB, abrir 12,7 → 7,5 s (`dicionario_local` sem SipHash: 28% do tempo).
"…" na tela: a grade anota em `CacheGrade::pendentes` as células que desenhou pendentes e o pulso
calcula essas primeiro (`calcular_visiveis`; para se não houver progresso, `vistos_parados`); a
estimativa por zoom pula linhas/colunas ocultas pelo eixo em cache (`EstadoEixos::visiveis_desde`, #140).
Conversor VBA: `Collection`/`Scripting.Dictionary` (`gerar/colecao.rs`, `vba.colecao()`/`vba.dicionario()`),
ByRef, MsgBox com todos os botões, AutoFilter, formas, `WScript.Shell`, evento Ao selecionar células.
Instalador: `.xlsm` no "Abrir com" e `EstimatedSize`. Padrão da suíte para o que aparece fora da
janela: `FeatherOffice/docs/PADRAO-SISTEMA-OPERACIONAL.md`.

## Depois da v0.2.5 (01/11/2026): vínculo externo empacotado e "Atualizar valores" em paralelo

Fórmula que lê outro arquivo (`[Arq.xlsx]Aba!A1`) passa no `pattern_check` e vai para a coluna
empacotada: no `.xlsx` do #136, 1,29 mi → 92 mil avulsas, abrir 4,4 → 2,3 s e 1,66 GB → 320 MB.
Quem acha essas fórmulas: `FormulaTable::padroes_com_vinculo` (por padrão: col, 1ª e última linha) e
`Sheet::vinculos_empacotados(_por_padrao)` (área pela análise da 1ª e da última linha);
`sujar_vinculo` suja a coluna (padrão ≥ 1.000 linhas) ou as linhas; `geracao_externas` mistura a
`assinatura_vinculos`. O cálculo paralelo lê as abas de fora (`Vista::com_nome`). **Planejador por
linha** (`calculo_paralelo::planejar`): avulsa só exclui quem lê a linha dela, e uma coluna só espera
outra se ler linha suja dela (totais na linha 2 lendo os dados e dados lendo a coluna dos totais na
própria linha era ciclo por coluna); avulsas já calculadas vão às threads por cópia
(`Sheet::avulsas_prontas`); `Workbook::calcular_em_paralelo` calcula até 1.000 avulsas sujas entre
rodadas (até 3). "Atualizar valores" nesse arquivo: 1,75 mi de fórmulas em paralelo, ~6 s (antes ~3 s
+ ~12 s sob demanda); conferido célula a célula, e na ida e volta `.xlsx`/`.fshz`. Seleção de colunas:
`SheetCtx::varrer` percorre as posições quando o retângulo é menor que as avulsas.

## v0.2.5 — 01/11/2026: .xlsx com milhões de fórmulas e vínculo externo (#136)

Um `.xlsx` de 54 mil linhas com 2,3 milhões de `{=SOMA(CONT.SE($O$8:$AC$8;…))}` lendo `[1]FILTROS!`
não abria (>10 min); agora 4,4 s (4 núcleos) e 1,4 GB. `DependencyGraph::range_index` é por (bloco de linhas,
bloco de 16 colunas) e agrupado pela faixa (`[r0, c0, r1, c1]`): milhões de fórmulas lendo a mesma
faixa custam uma conferência. `step_pattern_dependents` recebe o `columns_in_use()` montado uma vez
por cascata. A troca `[N]` → arquivo na leitura (`trocar_origem_externa_na_leitura`) não guarda
desfazer, e ela, `sujar_vinculo` e `sujar_externas(_de)` fazem uma cascata só (`adiar_cascata`).
**Abertura sem recálculo:** `[N]` vira o nome do arquivo no texto da fórmula ao ler a aba
(`xlsx_read/vinculos::trocar_numeros`; os livros são lidos antes das abas), e os valores guardados
dos vínculos (`instalar_externos_na_leitura`) e os nomes definidos (`definir_nome_na_leitura`) entram
sem sujar nada: o resultado que o Excel gravou vale (37,8 → 4,4 s; conferido célula a célula contra o
recálculo). `SUBTOTAL(3;DESLOC(faixa;LIN(faixa)-LIN(x);0;1))` dá um valor por linha
(`fn_subtotal::desloc_por_item`), como no Excel.
**Na janela, com a mesma pasta:** largura de coluna não suja nada (`sujar_externas_de` sai com
`rects` vazio: 360 → 0 ms); a lista de arquivos citados (`Workbook::areas_citadas`) fica guardada
pela `Sheet::geracao_externas` (sobe quando uma fórmula de vínculo entra ou sai) e é montada na
thread da abertura; o scroll usa a soma acumulada das alturas (`grade::modelo::alturas_proprias`,
refeita a cada `update`); recém-aberta não ganha cópia de recuperação, e a cópia automática só vale
até 1 milhão de células (`LIMITE_CELULAS_COPIA_AUTOMATICA`: a fotografia ainda é feita na thread da
janela, 2,8 s e +3 GB nessa pasta). Texto girado corta pela altura, não pela largura.
Medir: `cargo run --release --example medir_abrir_calcular -- arquivo.xlsx` no `feathersheet-io`.
**Aviso de versão nova** (`app/atualizacao.rs`): ao abrir, no máximo uma vez por dia
(`procurar_atualizacoes`/`ultima_procura_atualizacao` na configuração), lê `releases?per_page=15`
(pré-lançamentos inclusive, rascunho não) e mostra o cartão no meio da grade (Novidades / Depois /
Atualizar e reiniciar, que roda o roteiro de sempre e fecha o app no Windows/macOS). Foto:
`FEATHERSHEET_CAPTURAR_ATUALIZACAO=0.2.6`.

## v0.2.4 — 01/11/2026: janela certa no Windows 10 (#135)

pelicano v0.1.22 e feather-ui v0.3.10: no Windows, sem DX12/Vulkan (Intel HD 2500 no Windows 10),
o pelicano não cai mais no OpenGL, que desenhava a imagem deslocada com faixa preta; a janela
mostra pela CPU (o mesmo que `PELICANO_GPU=nenhuma`, conferido na máquina do #135). Diagnóstico
de janela sem o pelicano: `examples/janela_diag.rs` (só local, no repositório do pelicano).
Traduções en/es das novidades da 0.2.3, que tinham saído sem.

## v0.2.3 — 01/11/2026: paridade do VBA e manifesto do Windows

Conversor VBA com ~99% das funções (lista e medição em `docs/planejamento/PARIDADE-VBA-FUNCOES.md`;
`examples/rodar_xlsm.rs` e `rodar_bas.rs` rodam as macros convertidas). Novos na API das macros:
`app.shell` (pergunta "Rodar?" e acusa binário escondido, `riscos::binario_escondido`),
`app.openUrl`, `sheet.protect/unprotect`, `sheet.showGridlines`, `sheet.shape(nome)` (o `.xlsx`
guarda o nome da forma em `nome`; nome padrão vale em pt/en/es) e `range.getFormat()`.
`.exe` com manifesto (`pacote/feathersheet.manifest`: Windows 10/11, PerMonitorV2) — tentativa
para o #135 (Windows 10 + Intel HD 2500: imagem deslocada de onde os cliques caem; não é a GPU:
`PELICANO_GPU=0`/`nenhuma` dão igual). Mesmas bibliotecas da v0.2.2 (pelicano v0.1.19,
feather-ui v0.3.8); a Feather Sans (feather-ui 0.3.10) ficou para a próxima.

## v0.2.2 — 29/10/2026: menos memória e macros mais seguras

Colunas numéricas compactadas ao abrir (`ChunkedColumn::compactar`, `Bloco::Compacto`: base +
escala + 1/2/4 bytes, só quando volta bit a bit igual; blocos crus crescem de 64 a 65.536) e
`malloc_trim` (`paralelismo::devolver_memoria_ao_sistema`) depois de cada coluna, da abertura e dos
gráficos; rasters de gráfico só da aba aberta (`objetos::esquecer_rasteres` ao trocar). "Ativar
macros?" para todo arquivo com macro (`feathersheet-macros/src/riscos.rs`). Tetos de segurança
#123–#130; `MAX_OPERACOES` 4.096 no release (1.024 no debug, pilha menor); preencher/colar acima de
250 milhões de células avisa (`TETO_CELULAS_EM_BLOCO`). Mesmas bibliotecas da v0.2.1.

## v0.2.1 — 29/10/2026: correções

pelicano v0.1.19 (o evento usa o tamanho da janela que o recebe: a lista suspensa perto do
pé da janela perdia o clique, #122), feather-ui v0.3.8, feather-charts v0.3.4, todos por tag.
Salvar sem copiar as colunas de número, fórmula em milhões de linhas calculada em fundo
(`app/calculo_em_fundo.rs`), segmentação de dados ancorada na grade
(`grade_com_segmentacoes`). `FEATHERSHEET_CAPTURAR_FICAR=1` deixa a janela aberta depois
da foto para um `PELICANO_ROTEIRO` clicar (assim o #122 foi reproduzido).

## v0.2.0 — 27/10/2026: macros do Excel

- **Motor das macros: Falcão** (`feather-works/falcao`, tag v0.1.1; repositório próprio desde
  27/10, extraído de `FeatherOffice/falcao`), pelo feather-io v0.2.0 (opção `falcao`, padrão no
  `feathersheet-macros`; sem ela volta o Boa). Ponte direta Valor↔JSON, prazo e Parar
  (`Motor::interromper`), pilha com `api:L:C`/`macro:L:C` (a coluna do Falcão é a do começo da
  expressão; os testes de `posicoes.rs` marcam a diferença por `cfg!(feature = "falcao")`).
  Não tirar as checagens de limite da gaiola nem da pilha: são a segurança do FeatherWeb.
- **Conversor VBA**: matrizes com limite de baixo (`lb`), `Range.Value` em blocos, datas como
  série, `RemoveDuplicates`, `FormatConditions`, `On Error Resume Next`, várias áreas,
  `Worksheets.Add`; prelúdio `vba` com caminhos rápidos (cache de máscara, memo).
- **Macro do botão noutra thread** (`app/macro_dialogo/em_fundo.rs`): "Executando… N s" e Parar,
  prazo de 10 min; a tela usa um espelho vazio da pasta enquanto ela roda.
- **Escrita em lote** (macro de 200 mil linhas, `docs/planejamento/video-v0.2/Fechamento.bas`:
  30 s no Boa → 7,9 s no app; Excel 25 s): `Sheet::gravar_bloco_vazio`/`gravar_bloco_literais`
  (`Passo::Divisao`/`Passo::Regravacao`, só o que havia vai para o desfazer, análise do texto em
  paralelo por coluna), `formatar_faixa` (`Passo::Estilos`, só índices de estilo),
  `RemoveDuplicates` por permutação. Medir: `medir_fechamento` no `feathersheet-vba`
  (`FEATHERSHEET_XLSX` aceita `.xlsx` e `.fshz`; com LTO, como o app).

## v0.1.5 — 26/10/2026

Primeira versão só no pelicano depois do Iced apagado: formulários das macros
(e o UserForm do `.xlsm`, #67), `Módulo.função`, formatação condicional em
janela própria, e as correções da auditoria (#45–#64). Dependências: feather-io
v0.1.4 (prazo de 30 s nas macros), feather-charts v0.3.2, feather-ui v0.3.2,
pelicano v0.1.11.

## v0.1.0 lançada — 17/10/2026

- **Dependências só por tag:** feather-io v0.1.1, feather-charts v0.3.1,
  feather-ui v0.2.9 (mais feather-draw/feather-shapes). Nenhum `[patch]` nem
  caminho `../../../`: o repositório compila sozinho (o job do macOS depende
  disso). Para mexer numa biblioteca junto, `[patch]` local provisório e
  trocar pela tag nova antes de lançar.
- **Medir velocidade:** perfil `medir` na GUI (release sem LTO, incremental:
  ~1,5 min por mudança contra ~6 do release). Bancada da dinâmica:
  `FEATHERSHEET_PESADO=…_1M.fshz FEATHERSHEET_ABA=1 FEATHERSHEET_CAMPOS="2,3;6"
  cargo test --profile medir --bin feathersheet medir_etapas_da_troca -- --ignored --nocapture`
  (`FEATHERSHEET_COMPACTO=1` mede o caminho da árvore de grupos).
- **Dinâmica:** o caminho rápido (`pivot::montar_dinamica_com_chaves`) agrupa
  por códigos e devolve as chaves; `montar_com_extras` monta `caminhos` nos
  dois caminhos; Detalhes usa o atalho guardado (`avancado::caminhos_guardados`)
  e grava a aba por coluna. Nasce vazia; origem > 100 mil linhas adia a conta
  para a barra mostrar "Atualizando…". F12 anota o tempo de cada ação.
- **Colar até o fim:** valor simples em ≥ 100 mil linhas vai em blocos
  (`Sheet::preencher_faixa_vazia`, Ctrl+Z por `Passo::Divisao`); fórmula,
  data, estilo, validação e bloco de várias linhas ainda param na última
  linha com dados.

## Interface no pelicano (22/10/2026); Iced aposentado em 26/10/2026

- `crates/feathersheet` (binário `feathersheet`; até 26/10/2026 se chamava `feathersheet-pelicano`) é a interface, portada
  1 pra 1 do antigo `feathersheet-gui` (Iced) para o pelicano v0.1.11 + feather-ui v0.3.2
  (por git + tag). `pacote/gerar.sh` e o CI do macOS montam o pacote a partir dela,
  instalando o binário como `feathersheet`. **O `feathersheet-gui` (Iced) foi apagado em
  26/10/2026** (fica no histórico do git); referências a ele abaixo são registro histórico.
- Pacote: gerar de uma cópia limpa do commit (`git worktree`), porque o crate usa o
  `feathersheet-core` por caminho e pegaria mudança não commitada.
- `src/compat.rs` imita o canvas do Iced 0.13 (`Frame`, `Text`, `Path`, `Stroke`,
  `with_clip`…) e os módulos `keyboard`/`mouse`/`window` sobre o pelicano, para o desenho
  ficar linha a linha igual ao do Iced. `compat::pick_list_vec` é o `pick_list` com a lista
  por valor (o do pelicano só empresta). O `listen_with` do Iced virou `App::evento_janela`.
- Compila (`cargo check` e `check --tests`); **ainda não foi rodado nem comparado na tela**.
  Os limites ficaram como `// shortcut:` (31). Os que pedem versão nova do pelicano: pôr o
  cursor ou selecionar tudo num `text_input` por tarefa (inserir referência na barra fx,
  F4, renomear aba), cor de seleção e modo só leitura no `text_editor`, `align_x` no
  `text_input`, cor do trilho na `progress_bar`, tamanho da letra na dica do `tooltip`.

## Verificação antes do commit geral — 07/10/2026

As alterações existentes de macros foram preservadas no commit geral pedido
pelo usuário. Corrigidos o fechamento da ação de limpar breakpoints e a ordem
de fechamento dos blocos gerados na instrumentação do depurador. O guia da
API agora descreve as propriedades de valor/texto do intervalo e os aliases
de células e acesso a abas. Essas correções estabilizam o trabalho existente;
o foco da suíte continua no FeatherSlide.

**Direção atual — 07/10/2026: motor e interface 100% Rust, com Iced.**
Prioridade: **FeatherSlide → FeatherDocs → FeatherSheet**; FeatherCAD
depois, se houver tempo. O inventário abaixo registra funcionalidades e
decisões anteriores; a migração da interface deste aplicativo ainda deve
ser conferida no código, sem presumir que os recursos já existem em Iced.

**Renomeado de OpenSheet para FeatherSheet em 28/09/2026** (registro completo
em `/CLAUDE.md` da raiz, seção "Renomeação para FeatherOffice"): pasta
`opensheet/` → `feathersheet/`, crates `sheet-core`/`sheet-io`/`sheet-ponte` →
`feathersheet-core`/`feathersheet-io`/`feathersheet-ponte`, extensão `.oplz` →
`.fshz`. Os relatos de sessão abaixo, de antes dessa data, continuam citando
os nomes antigos — são registro histórico, não o estado atual.

## Biblioteca de UI do FeatherOffice (08/10/2026)

O crate compartilhado `/feather-ui/` contém os estilos do FeatherSlide e
componentes Iced independentes de motor. A interface atual do FeatherSheet
ainda é TypeScript/Tauri; não adicionar Iced ao `src-tauri` só para fazer
o link do tema. Quando iniciar `feathersheet-gui` nativo, ele consumirá
`feather-ui` e manterá seu motor de planilhas Rust separado.

## Comandos

```bash
cd crates/feathersheet-core
cargo test       # o motor novo, sozinho (compila em segundos: não tem dependência)
cargo clippy --all-targets
```

## Regras de trabalho neste projeto

1. **Responder em português.** Toda a interface, os comentários e as mensagens
   de erro são em pt-BR.
3. **Nada de item de menu morto.** Se não está implementado, não entra no menu.
8. **Conferir que a função existe** antes de usá-la numa fórmula gerada por
   código. "Cores alternadas" nasceu morto usando `=ÉPAR(LIN())` com a `ÉPAR`
   inexistente: regra que não analisa não pinta e **não dá erro**.
9. O usuário roda Firefox no Linux — atenção a diferenças (área de
   transferência, limite de altura de elemento).
11. **O `sheet-core` não ganha dependência.** Ele compila em segundos porque
    não tem nenhuma, e é isso que faz rodar o teste a cada mudança ser
    barato. O que precisa de crate (Arrow, `zip`, `quick-xml`) vai para o
    `sheet-io` ou para a camada de comandos.
14. **Ao final de cada entrega/tarefa concluída, realizar o commit no Git com o prefixo obrigatorio `gemini: <descrição do que foi feito>`.**
20. **Passo de consolidação depois de mesclar trabalho de agente.** Um
    agente que termina isolado (testes verdes na própria worktree) não viu o
    conjunto: nomes inconsistentes entre módulos parecidos, lógica duplicada
    entre dois agentes que não se enxergaram, doc que um atualizou e outro
    não. Antes de considerar uma leva "pronta", uma revisão dedicada ao
    conjunto mesclado — não mais um teste isolado — checando duplicação,
    inconsistência de nome/padrão e documentação desatualizada.
21. **Modelo de detalhamento, antes de construir qualquer tela nova**
    (28/09/2026, depois de entregar um diálogo genérico demais e fora do
    padrão visual do resto do app):
    1. **Tem referência?** Já existe em algum programa conhecido (Excel,
       Sheets, Word) ou algo parecido dentro do próprio OpenSheet? Se sim,
       mirar nessa referência, não numa leitura mínima do pedido.
    2. **Nível de acabamento**: sempre o padrão de qualidade do que já está
       construído no app. Não é uma escolha por tarefa — não existe "faz
       simples por agora".
    3. **Buscar semelhante antes de construir**: olhar o que já existe de
       parecido — dentro do app ou fora (Excel, Sheets, outro programa
       conhecido) — para trazer ideia a mais, não só atender o pedido ao pé
       da letra.
    4. **O que reaproveitar do app**: qual o diálogo/painel mais parecido
       que já existe, para puxar o mesmo padrão visual em vez de inventar
       um novo do zero.
    5. **Descrever antes de construir**: 2-3 frases do que vai ser feito,
       o usuário confirma ou ajusta, só depois vem o código.

23. **Bug reportado vira issue** (19/10/2026) em `feather-works/feathersheet`
    (`gh issue create`, label `bug`/`enhancement`). A correção fica com a issue
    aberta até o commit (`Fixes #N`). **Versões só em lote**; correção avulsa
    só quando algo crasha.

24. **Toda funcionalidade nova ou mudada atualiza a Ajuda F1** (30/10/2026, pedido do
    usuário). Na mesma entrega: o tópico de "Como usar" (`ajuda.comoUsar` em
    `src/idiomas/pt-BR.json`, `en-US.json` e `es-ES.json`; lista em `TOPICOS` de
    `app/ajuda.rs`), com o caminho de menu conferido na faixa (`app/faixa_nativa_grupos.rs`).
    Função de fórmula vai no catálogo de funções; API de macro, em `ajuda_macros.rs`;
    atalho, em `ajuda_atalhos.rs`. Recurso que sai ou muda de lugar também sai/muda na ajuda.

## Editor de macros (Alt+F11) — 05/10/2026

- `sheet.showComponent("nome", dados?)` abre o componente num iframe
  `sandbox="allow-scripts"`; `data-macro="modulo"` roda o módulo ao clicar
  (campos com `name` chegam em `valores`), `data-fechar` fecha.
- Também no editor: seletores Objeto/Procedimento acima do código,
  Propriedades em tabela (alfabética/por categoria), Janela de Inspeção
  (avalia expressões na planilha), Depurar → Verificar sintaxe, Ferramentas →
  Opções do editor. **Não existem (precisam de decisão):** pausar/parar,
  passo a passo, breakpoints, Locais e Pilha de chamadas — exigem controlar a
  execução do JavaScript.

## Decisões que não são óbvias

- **Layout em coluna flexível**, não grid: com `grid-template-rows` seria
  preciso uma faixa por filho, e acrescentar uma barra roubava a altura da
  grade. Só `.grid-host` cresce. Há teste travando isso.
- **CSS injetado por JavaScript** (`injectStyles`): um `.css` separado depende
  do bundler entregar o arquivo, e na máquina do usuário isso falhou — a página
  aparecia crua.
- **Campo invisível `.grid-keyboard`** recebe o foco: o Firefox só dispara
  copiar/colar em elemento editável. O `mousedown` da grade faz
  `preventDefault()` para não perder esse foco (era a causa das setas paradas).
- **Recálculo preguiçoso** com propagação de "sujo" e poda; fórmulas de matriz
  são a exceção: precisam ser avaliadas na frente (`arrayCells`), porque uma
  célula vizinha pode ser lida antes da âncora. Mas só as que têm motivo —
  sujas, em `#SPILL!`, ou com a área derramada mexida (`spillNeedsReview`).
  Recalcular todas a cada tecla custava 8,7 ms na pasta de exemplo, contra
  0,7 ms agora.
- **Fórmula não guarda árvore nem texto** (19/09/2026): uma coluna preenchida
  para baixo é *um* padrão, não um milhão de fórmulas. O que fica por célula
  são 12 bytes — número do padrão e valor calculado. A árvore é solta assim
  que a célula calcula e reparseia sob demanda; o texto se reconstrói do
  padrão. Detalhe e números em `docs/planejamento/ROADMAP.md` → "Fórmula por padrão".
- **O grafo de dependências das fórmulas colunares não existe**: é deduzido.
  Se a coluna D lê "mesma linha, duas colunas à esquerda", quem lê B7 é D7 —
  uma subtração (`stepPatternDependents`). Eram 309 MB de `Set` e array.
- **Eixos com padrão + exceções**: 1.048.576 linhas sem alocar nada por linha.
- **Escala da barra de rolagem**: acima de 15 milhões de px o navegador trunca
  o elemento, então a barra passa a trabalhar em escala e a roda do mouse rola
  em pixels reais.
- **Referências entre abas** são revalidadas a cada mudança (são poucas), em
  vez de entrar no grafo de dependências.
- **Vírgula é decimal** quando está entre dígitos (`0,5`); fora disso separa
  argumentos. `;` é o separador recomendado.
- **O Rust escreve número como o JavaScript escrevia** (`crates/sheet-core/
  src/number.rs`, 21/09/2026): quem decidia como um número aparece na célula
  era o `String(n)`, e isso está em planilha que já existe no disco de quem
  usa. Trocar pelo `{}` do Rust mudaria resultado calado — `1e21` viraria
  `1000000000000000000000` e `0,0000001` viraria `0.0000001`. Então a regra do
  ECMAScript veio junto: `to_js_string` escolhe entre notação comum e
  científica nos mesmos limites (abaixo de 1e-6, a partir de 1e21), e
  `from_js_string` recusa o que o `Number()` recusava e o `parse` do Rust
  aceitaria (`inf`, `nan`, `1_0`).

## O que já funciona

Motor: fórmulas com todos os operadores, ~130 funções (nomes em inglês e
português), referências entre abas (`Dados!A1`, `'Meu Plano'!B2`), intervalos
nomeados, detecção de referência circular, funções voláteis, **matrizes
dinâmicas com derramamento** (FILTRO, ÚNICO, CLASSIFICAR, TRANSPOR, SEQUÊNCIA,
#SPILL!), literais de matriz (`{1;2;3}`), trigonometria, `LIN()`/`COL()` sem
argumento, álgebra de matrizes (MATRIZ.MULT,
MATRIZ.INVERSO, MATRIZ.DETERM), estatística completa (família SES, correlação, tendência, percentis),
datas de verdade (`DATADIF`, data digitada vira serial com formato).

Interface: 8 menus com submenus e ícones, barra de ferramentas completa com
busca de comandos, menu de botão direito por alvo, abas, zoom, congelar
painéis, bordas, formatação de texto, alça de preenchimento, seleção de
referência pelas setas (modo Excel), macros em JavaScript, `.plz`, `.csv`,
`.json`, tema claro/escuro, **analisador de erro de fórmula** (aviso no rodapé
e "Explicar este erro" no botão direito), **gráficos** (17 tipos, camada
flutuante sobre a grade, editor lateral) e **formatação condicional** (20
operadores, fórmula personalizada, escala de cor e barra de dados).

**Documentos (19/09/2026):** página inicial com recentes, arquivos `.plz` de
verdade no disco, salvamento automático com tempo escolhível, recuperação
depois de travar, `Ctrl+S` / `Ctrl+Shift+S`, configurações em modal central
(tema, 6 esquemas de cor, cor de destaque, letra da grade, zoom, salvamento,
planilha), confirmações em modal próprio (nada de `confirm()` do navegador).

Inventário completo, item a item: **`docs/planejamento/ROADMAP.md`**.

## Fila de trabalho

### Lote de 10/11/2026 (depois da v0.3.0, entra na 0.4.0) — commitado em 11/11

Detalhe item a item em `docs/planejamento/ATIVIDADES-0.3.0.md` (linhas `Situação (10/11)`), `PARIDADE-EXCEL.md` e `MCP-PENDENTE.md`.

- **Francês** (`Lingua::Fr`, `src/idiomas/*.fr-FR.json`): quarta língua da interface. Texto novo sai em pt-BR, en-US, es-ES **e fr-FR**; o teste das novidades cobra as três traduções.
- **`.xlsx` com senha** (`feathersheet-io/src/xlsx_senha.rs`): abre Standard e Agile, grava Agile; Revisão › Proteger › Criptografar com senha. Falta conferir com arquivo cifrado pelo Excel de verdade.
- **Memória com teto nos testes** (`teste_memoria.rs`, `tetos_de_memoria.rs`): alocador de teste que recusa pedido acima do teto. Achou `Bloco::Constante` (fórmula até a linha 100 milhões: 403 MB → 43 KB por coluna) e a máscara de presença que cresce sob demanda.
- **Dinâmica**: itens agrupados à mão, itens calculados, subtotais em cima/embaixo, recolher/expandir nível, páginas do filtro, adiar atualização, origem em outra aba ou tabela, tema gravado no `.xlsx`.
- **Consolidar** (`operacoes/consolidar.rs`, `app/consolidar_ui.rs`), **referências 3D** (`Jan:Dez!B5`; renomear uma ponta reescreve a fórmula, `pontas_3d`; nome de aba não aceita `:`), **datas 1904** só na leitura do `.xlsx`.
- **Faixa**: fora da Página Inicial os grupos que não cabem viram um botão que abre o grupo (`plano_recolhido`).
- **Windows**: `.github/workflows/windows.yml` compila a cada push no `main`.
- **Senha e `.fshz` (11/11)**: com `senha_documento`, `formato_sugerido` dá `.xlsx` e o `Msg::Salvar` num caminho que não é `.xlsx/.xlsm` abre o Salvar como em vez de gravar em claro. Novidade: "Pasta com senha não é mais gravada em .fshz sem aviso: o Salvar sugere .xlsx."
- **Atualizar no Windows sem console (#159, 11/11)**: o `.ps1` roda com `CREATE_NO_WINDOW`; erro vira `MessageBox`, sem `Read-Host`. Só conferido por teste do texto do roteiro e pelo job de Windows no CI; falta ver numa máquina Windows. Novidade: "Atualizar no Windows não abre mais a janela do PowerShell."
- **Listas próprias da alça (11/11)**: Configurações ▸ Planilha ▸ "Listas personalizadas da alça" (nome trocado em 13/11; `config.listas_alca`, itens com `;`, listas com `|`; `Msg::ListasAlca`). São globais no motor (`ordenacao_ext::definir_listas_do_usuario`, como o idioma) e a `SerieDeLista` procura nelas depois das prontas; teste em `tests/lista_da_alca.rs` (arquivo à parte por ser global). Novidade: "Crie suas listas para a alça de preenchimento (P, M, G, GG) em Configurações ▸ Planilha."
- **Feather Sans, a letra da interface (11/11, PUB-4 a 8)**: `feather_ui::fonte::usar_na_interface()` no `main.rs`, antes de abrir a janela (feather-ui **v0.3.16**; pelicano **0.1.33** do crates.io, com `set_default_family` e `Font::SYSTEM_SANS`). A interface inteira usa a Feather Sans; **as células continuam com a letra do sistema** (`Some("sans-serif")` em `grade.rs` e `estilos_comuns.rs`, que o pelicano resolve para a sem serifa que o sistema tinha antes da troca), porque o texto da célula segue o arquivo, não a interface. A fonte é gerada por `feather-ui/assets/fontes/feather_sans.py` (precisa de `fonttools` e `shapely`); o D foi redesenhado a pedido do usuário (trecho reto e semicírculo, versão 1.001), só esse glifo mudou. Conferido por foto no Linux. **Sem conferir:** o Windows, e o Tab entre campos na grade (o pelicano 0.1.31 mudou isso; só os testes rodaram). Novidade: "Letra nova na interface: Feather Sans."
- **Cálculo iterativo (11/11, GRI-2)**: Configurações ▸ Planilha ▸ "Cálculo iterativo" (`config.calculo_iterativo`, `iteracoes_maximo` 100, `iteracoes_diferenca` 0,001; `Msg::CalculoIterativo`/`IteracoesMaximo`/`IteracoesDiferenca`, que chamam `calcular_agora`). Global no motor (`planilha::iterativo::definir`, como o idioma): desligado, o ciclo dá `#CIRCULAR!`; ligado, a célula a que a conta voltou devolve o valor da rodada anterior (`Sheet::valor_da_volta`, zero na primeira) e `fechar_ciclo` repete o ciclo até o máximo ou até mudar menos que a diferença. `CalcCache` guarda as cabeças do ciclo, quem calculou com o ciclo aberto (`no_ciclo`, sujado a cada iteração), as células de ciclo já vistas (`em_ciclo`, que o F9 e a troca da opção sujam por `sujar_ciclos`) e o último valor (`anterior`, porque sujar apaga o cache e o F9 continua de onde parou, como no Excel). Teste em `tests/iterativo.rs` (arquivo à parte e uma função só, por ser global). **Limites**: ciclo que passa por outra aba anda uma iteração por recálculo; ciclo mais comprido que a corrente adiada continua `#CIRCULAR!`; a opção não é lida nem gravada no `.xlsx` (`calcPr iterate`). Novidade: "Cálculo iterativo: fórmula que depende dela mesma repete a conta em vez de dar #CIRCULAR! (Configurações ▸ Planilha)."
- **Zoom na seleção (11/11)**: Exibir ▸ Zoom ▸ "Zoom na seleção" (`Msg::ZoomSelecao`, `Grade::zoom_para_area`: usa o `tamanho_canvas` do último desenho e o `Eixo::inicio`, sem percorrer linhas; respeita os limites de zoom das Configurações e leva a seleção ao canto). Novidade: "Zoom na seleção: a área selecionada passa a encher a tela."
- **Mesmo campo em Filtros e em Linhas/Colunas (#160, 11/11)**: arrastar da **lista** um campo que já está numa área o deixa nas duas (`por_em_posicao(.., manter)`, `pagina_tambem`); arrastar de uma área para outra e o "Mover para ›" continuam movendo. Novidade: "Tabela dinâmica: o mesmo campo pode ficar em Filtros e em Linhas ou Colunas, arrastando da lista."
- **Lista do filtro da dinâmica fecha ao clicar fora (#161, 11/11)**: área de clique atrás da lista em `dinamica_ui/fluxo.rs` manda `FiltroOk` (fica com o que foi marcado, porque a tabela já mostrou cada marcação). Sem teste automático: é só desenho; conferir na tela.
- **Faixa, acabamento (11/11, conferido por foto)**: o botão do grupo recolhido usa o ícone do primeiro botão grande do grupo (`notar_icone`/`guardar_icone_do_grupo`, anotado enquanto o grupo é montado; sem botão, `layout-grid`); com aba contextual em janela abaixo de 1300 px a busca encolhe para 92 px e o texto vira "Pesquisar", para o nome da aba (Tabela Dinâmica) não ficar cortado.
- **O nome é FeatherQuery, não OpenQuery (11/11, pedido enfático do usuário)**: todo texto visível (faixa, janela, mensagens, Ajuda, novidades, README, descrições do MCP, chaves de tradução) foi trocado. Ficaram com o nome antigo só os identificadores do código (`openquery_ui`, `Auxiliar::OpenQuery`, `Msg::OpenQuery`, `EventoOpenQuery`) e o id de ação `openOpenQuery`, que pode estar gravado nos atalhos de quem usa. As seções antigas deste arquivo e os planos em `docs/` ainda dizem OpenQuery: são registro histórico. Texto novo: sempre FeatherQuery.
- **Valor lógico na língua do app (depois da v0.3.1, 11/11; ideia do PR #158 de ash-171)**: a célula, a barra fx, o Mostrar fórmulas e a impressão mostram TRUE/FALSE, VERDADERO/FALSO, VRAI/FAUX. As palavras **vêm do dicionário de funções** (`nomes["TRUE"]`/`["FALSE"]` de `funcoes.<idioma>.json`, `idioma::logicos_de`), entregues ao motor por `locale::definir_logicos` em `idioma::definir`: língua nova não pede código novo. A entrada (`parse_literal` → `locale::logico_digitado`) aceita a palavra da língua em uso além de VERDADEIRO/TRUE, para F2+Enter não virar texto. **Dentro de fórmula também** (pedido do usuário no mesmo dia): `=A1&""`, CONCAT, ESQUERDA e as demais funções de texto usam `values::to_text_formula` (o `Evaluator::text`, o `&`, `fn_helpers::texto_de` e todo o `fn_text.rs`), e `to_boolean` aceita de volta a palavra da língua (`=SE("VRAI";…)`). O `to_text` continua em português **de propósito**: a coluna guarda o lógico por esse texto e os filtros/dinâmicas salvos usam essa chave; por isso a lista do AutoFiltro e os rótulos da dinâmica ainda mostram VERDADEIRO em outras línguas. Um arquivo salvo em português com `=A1&""` recalcula para TRUE quando aberto em inglês, como no Excel. Conferido por foto em francês. Novidade: "VERDADEIRO e FALSO aparecem na língua da interface (TRUE, VRAI…)."
- **Textos prontos do motor no dicionário (11/11, pedido do usuário: "todos os textos prontos devem ser extraídos")**: o motor não carrega dicionário (regra 11), então o app entrega o seu em `feathersheet_core::idioma::definir_tradutor` (chamado em `idioma::definir`), e todo texto pronto do core, io, macros e vba passa por `feathersheet_core::tr!("…")` / `trf!("… {x}")` (no core, `crate::tr!`). A chave é o texto em português, no mesmo `interface.<idioma>.json` da interface. Sem tradutor (testes, MCP avulso) sai o português. Foram ~690 mensagens: erros de fórmula e do leitor (`ParseError`), a tabela de explicações (`explicar::significado`), abrir/salvar arquivo, macros, e os motivos do conversor de VBA (`Motivo::novo`); o `feathersheet-vba` passou a depender do core fora dos testes. A explicação de erro reconhece o motivo por `idioma::veio_de(texto, modelo_pt)` (trechos fixos do modelo traduzido), não mais por palavra em português. **Regra nova: mensagem nova no motor nasce com `tr!`/`trf!`** — o teste `todo_texto_pronto_do_motor_esta_nos_dicionarios` (app) varre as fontes dos quatro crates e falha se a chave faltar em en, es ou fr. As 686 traduções vieram de agentes Haiku e foram conferidas por script (chaves e marcadores iguais), e depois **lidas uma a uma** (as 875 de todas as levas, 11/11): 34 corrigidas, quase todas nome de função que não batia com `funcoes.<idioma>.json` (ID.REGISTRO, IMPORTAR.DATOS, FONCTION.APPELANTE…), "pasta" traduzida como "dossier" em francês e concordância. Mensagem que cita função usa o nome de `nomes` da língua. **Segunda leva (mesmo dia)**: nomes de meses e dias pelo dicionário (`formato_personalizado` com `MESES_CURTOS`/`DIAS_CURTOS`, agrupar por mês na dinâmica, `consulta/query`, e os itens de `ordenacao_ext::listas_prontas` que a alça continua: em inglês a alça passa a continuar Jan → Feb); mensagens de expressão regular (`regex::erro`), do Preenchimento relâmpago (`ErroRelampago::mensagem` agora devolve `String`), funções sem serviço (cubo OLAP), fonte Web, ZIP, "há N minutos" dos recentes, "Página N de T" do PDF; e, traduzidos na tela pelo app com `tr!`, os rótulos das permissões de proteção e os nomes e descrições dos modelos. **Chave passada por variável (`tr!(x)`) não é vista pelo teste de guarda**, só `tr!("literal")`: nesses casos confira o dicionário à mão. **Terceira leva (mesmo dia)**: rótulos que o motor escreve na planilha — dinâmica ("Total Geral", "Total Geral ({nome})", "Rótulos de Linha", "{nome} Total", nome da aba "Dinâmica{n}") e Dados › Subtotal (uma frase inteira por função: `subtotais::rotulo_do_grupo`/`rotulo_geral`, porque a chave solta "Total" já existia com outro sentido). Quem compara pelo rótulo usa `dinamica::e_total_geral(texto)`, que aceita a língua do app **e** o português (dinâmica montada antes de trocar a língua fica com o rótulo antigo até atualizar): gráfico dinâmico, `graficos.rs` e a INFODADOSTABELADINÂMICA. Conferido por foto em inglês. **Cuidado com chave curta**: antes de criar uma chave de uma palavra, veja se ela já existe no dicionário com outro sentido. **Códigos de erro (mesmo dia, o usuário mandou fazer tudo)**: a célula, a barra fx, a impressão, a explicação de erro e o lógico-para-texto em fórmula mostram o código na língua (`#VALOR!`, `#NOME?`, `#N/D` em português; `#¡VALOR!` em espanhol; `#VALEUR!` em francês), por `ErrorCode::na_lingua()`. As palavras vêm do bloco `erros` de `funcoes.<idioma>.json` (inclusive o pt-BR), entregues por `locale::definir_codigos_de_erro`; `ErrorCode::from_code` aceita o código da língua em uso. `as_str()` e `to_text` continuam com o canônico em inglês (arquivo, chaves, comparações). **Última leva (11/11)**: "Série {n}", "Gráfico {n}" e "(vazio)" dos gráficos e consultas; rótulos das listas de filtro (dinâmica em `avancado::opcoes_de_filtro`, AutoFiltro de tabela em `rotulo_valor_lista`) — **a chave do filtro não muda**, só o que aparece; e as frases do roteiro do atualizador (`FRASES_DO_ROTEIRO` + `roteiro_na_lingua`, que tira aspas da tradução para não quebrar o bash nem o PowerShell; teste `roteiro_sai_na_lingua_do_app_sem_aspas_novas`). **Foto da última leva (11/11, francês)** achou títulos em maiúsculas escritos direto no código: FILTROS/COLUNAS/LINHAS/VALORES do painel da dinâmica (`dinamica_ui/fluxo.rs`, agora `tr!("Filtros").to_uppercase()`), COLAR (Colar especial), ESPECIAL (Ir para) e PERSONALIZADOS (estilos de tabela). O teste de guarda da interface não vê literal passado a um ajudante (`grupo("…")`, `area("…")`, `secao("…")`): título novo em maiúsculas leva `tr!` na chamada. **Varredura do mesmo dia**: mais 13 títulos (VALORES dos cenários; HORA/RESULTADO/MACRO/GATILHO do histórico de macros; FECHAR/CONSULTA/COLUNAS/LINHAS/COMBINAR/ORDENAR/CONSULTAS da faixa do FeatherQuery; "(Geral)" do editor de macros) e a mensagem "A aba não tem a forma" de `objetos.rs`. Para repetir: procurar literal com acento ou em maiúsculas em linha sem `tr!` cujo texto não é chave do dicionário. **Fica em português de propósito**: o conteúdo do modelo de queda de tensão (as fórmulas dele comparam esses textos), os comentários que o conversor de VBA escreve no JavaScript gerado (a primeira linha "// Convertida do VBA de…" é lida de volta para reconhecer o módulo), `bloco::texto_formatado` (alimenta a gravação do `.xlsx` e o Preenchimento relâmpago), e as respostas do MCP para a IA.
- **Vírgula de milhar ao digitar em inglês (12/11; ideia e casos de teste do PR #162 de ash-171)**: em inglês `1,234` virava 1,234 e `$1,234.50` virava 1,2345. A correção fica **só na digitação e na colagem de texto de fora** (`input::sem_milhar_digitado`, chamada em `formula_para_gravar` e no `colar_modo`): o separador de milhar da língua sai antes de o texto chegar ao `parse_literal`, nas quatro línguas: vírgula em inglês, ponto em português e espanhol, espaço em francês (comum ou o que não quebra, que vem na colagem) (`1.234` digitado em português passou a ser 1234, como no Excel; pedido do usuário em 12/11, "tem que ser igual no Excel"). Cada separador pede ao menos três dígitos depois dele (`1,2345` é 12345), e o agrupamento indiano continua aceito. **O `parse_literal` não pode mudar com a língua**: o `.fshz` guarda o texto digitado (avulsas e `textos`) e é relido por ele, e macros, MCP e CSV mandam número com ponto; o PR, que trocava o analisador, fazia `0.169` de arquivo antigo virar 169 e `1.5` virar texto em português. No analisador mudou uma regra, igual em toda língua: ponto sozinho que não é milhar é decimal na porcentagem (`15.5%` era 155%). **Auditoria do mesmo dia (cinco achados, todos corrigidos)**: (1) a barra de edição mostrava o número como guardado (`1234.5` em português, `2,575` em inglês) e editar um dígito caía na regra de milhar (1234.567 gravava 1234567): a barra mostra agora o decimal da língua (`input::numero_na_lingua`, no `recarregar_barra_fx`, só para célula de valor numérico; ordenar, aparar espaços, AutoSoma e Esc passaram a chamar o `recarregar_barra_fx` em vez de ler o `get_raw`), e o `formula_para_gravar` devolve o original também quando o texto é esse; (2) **colagem de fora lê cada coluna pelo decimal que ela mostra** (`input::decimal_da_coluna`: `3.14`, `0.5`, `12345.678`, `1,234.50` e `1,234,567` são ponto decimal; o espelho é vírgula): `3.142` ao lado de `3.14` não vira mais 3142; coluna sem sinal vale a língua do app; (3) **o CSV faz o mesmo** na abertura (`csv_colunas::linguas_da_amostra`, pelos primeiros 64 KiB; `"12,345"` numa coluna de ponto decimal é 12345, `1.234` numa de vírgula é 1234), nos dois caminhos (disco por colunas e bytes); coluna sem sinal é lida como sempre foi, e o caminho de separador fora do ASCII (só biblioteca) não tem a regra; (4) o `parse_number_str` consultava a língua do app para aceitar espaço como milhar, e o arquivo com o código `01 310` virava 1310 aberto em francês: o espaço comum não é mais milhar no analisador em língua nenhuma (o que não quebra continua valendo; em francês a digitação e a colagem tiram o espaço antes), então **número com espaço comum gravado como texto digitado em arquivo francês antigo reabre como texto**; (5) o percentual lê o número como o número puro (`1.234%` no analisador é 1,234%, antes 1234%; digitado em português continua 1234% pela regra de milhar). **A moeda ficou como era** (`R$ 1.234` e `$2.500` leem o ponto como milhar): mudar o analisador mudaria o valor de arquivo antigo com `R$ 1.234` guardado como texto digitado. **Limites** (a regra do Excel aqui é de memória, não foi conferida num Excel de verdade): em inglês `12,34` e `1,5` continuam número com a vírgula decimal (o Excel daria texto; não há como forçar texto na camada de digitação); em português `1.5` e `12.34` continuam decimais e `0.169` também (primeiro grupo "0" nunca é milhar); na digitação célula a célula `12345.678` em português é 12345678 (sem coluna para decidir). Localizar e substituir, preenchimento e formulário de dados não passam pela regra de milhar. Novidades: "O separador de milhar digitado ou colado é entendido como no Excel: 1,234 em inglês e 1.234 em português entram como mil duzentos e trinta e quatro." e "Dados colados ou abertos de CSV em formato americano (1,234.50) ou brasileiro (1.234,50) são lidos certo, coluna por coluna, em qualquer língua do app."
- **Auditoria de 11/11** (ponytail-audit no código novo): espaço comum só é milhar ao digitar na língua que separa assim (`01 310` fica texto em português; o espaço que não quebra vale sempre); rótulos do Consolidar por índice (`Rotulos`, antes busca linear).

### Referência entre arquivos abertos (v0.1.0, 16/10/2026) — feita e testada com duas janelas

`=[Vendas.fshz]Dados!A1`, `=SOMA([Vendas.fshz]Dados!A1:A10)` e
`='/home/x/[Vendas.fshz]Dados'!A1`. Motor em `planilha/vinculo.rs` e
`planilha/workbook/vinculos.rs` (mapa de valores externos na `Workbook`,
recálculo só de quem lê a célula que mudou); valores guardados no `.fshz`
(`ex`, `feathersheet-io/src/externos_guardados.rs`, contrato no `FORMATO.md`
da suíte); canal entre janelas, faixa "Valores de […] de …" e Editar links
em `feathersheet-gui/src/app/vinculos*`. **Para depois:** autocompletar o
nome do arquivo na fórmula; "clicar na outra janela para apontar" a
referência. **No `.xlsx` (19/10/2026):** `xlsx_write_vinculos.rs` grava `[N]Aba!A1` +
`xl/externalLinks/` com os valores guardados; `xlsx_read/vinculos.rs` lê de volta pelo
`trocar_origem_externa` (só o leitor nativo; o `ler_xlsx_bytes` em JSON não).

### Bugs e melhorias anotados em 19/10/2026 (montando o "Painel de Vendas" pelo MCP ao vivo)

**Pedidos do usuário:** feitos em 26/10/2026 — formatação condicional em janela própria
(`Auxiliar::Condicional`, aberta e fechada pelo `condicional_aberto` no `update` do `pelicano::App`),
cor só pela amostra, campo "Aplica-se a" com "Selecionar" pela grade e filtro "Esta planilha /
Seleção atual". O texto "em breve" do seletor de gráfico já tinha saído.

**Motor (achados pelo MCP):** resolvidos — nome de outra aba em `SOMASES`/`CORRESP` e
`SOMARPRODUTO` com matriz por dentro (testes no `1577c18`); `toLocaleString` nas macros (#7).

**Dificuldades com o MCP:**
1. Gráfico: `sheet_grafico` (26/10/2026) cria, edita e remove. Antes não havia jeito (nem `sheet_comando`, nem API das
   macros). O menu "Gráfico…" só abre o seletor, que pede clique.
2. Validação de dados: `sheet_validacao`; botão de macro: `sheet_botao`; formulário: `sheet_formulario` (26/10/2026).

**Formulários das macros (26/10/2026, o UserForm do VBA):** modelo em `feathersheet-macros/src/formularios.rs`
(10 tipos de controle, guardados em `Workbook::formularios` = `fm` no `.fshz`); `sheet.showComponent("nome", dados)`
abre a janela `Auxiliar::Formulario` (`app/formulario_macro.rs`); o botão roda a macro dele com `valores`
(`Contexto::valores`), e pode limpar/fechar. Designer no Alt+F11 (`app/macros/designer_formulario.rs`: caixa de
ferramentas, arrastar/redimensionar com grade de 4 px, propriedades, Guardar/Testar). A janela soma a barra de título
própria (`cromo::BARRA_ALTURA`) ao tamanho. Na macro, `sheet.field("nome").value/enabled/visible`
mexe no formulário aberto e `sheet.hideComponent()` fecha (`Resultado::campos`/`fechar_formulario`, aplicados depois
da execução); `macro` num campo roda ao mudar (texto/número: no Enter); botão `padrao` (Enter) e `cancelar` (Esc);
`desativado` esmaece, `oculto` some. Tipo `intervalo` = RefEdit (botão pega a seleção, valor `Aba!A1:B5`); lista com `fonte` = RowSource (lida ao abrir
pelo `opcoes_da_lista` da validação). `listagem` = ListBox (`multipla`: caixas de seleção, valor = lista de textos;
uma escolha: item em destaque sólido); lista com `livre` = ComboBox (campo + setinha). `sheet_tela` descreve o formulário aberto. **Falta para a paridade com o
UserForm** (levantamento de 26/10): ordem de tabulação; importar `.frm` solto. **UserForm do `.xlsm` (#67, 26/10):** `feathersheet-vba/src/formulario.rs` lê o desenho (fluxos `f`/`o` do MS-OFORMS, molduras em `i<ID>`) e o gerador converte o código do formulário: `UserForm1.Show` → `showComponent`, `TextBox1.Value` → `sheet.field`, `Unload Me` → `hideComponent`, `Controle_Click/_Change` → macro do controle (`UserForm1.função`), `AddItem`/valores fixos do `UserForm_Initialize` → opções e valores do desenho; `importar_vba.rs::formulario_da_conversao` grava em `Workbook::formularios`. Testado com os UserForms dos arquivos de teste do LibreOffice (`CheckOptionToggleValue.xls`, `MiscControlTests.xls`); falta um `.xlsm` real do usuário. **Aparência (26/10):** `fundo`/`cor`/`borda`
(#rrggbb), `raio`, `letra`, `negrito`/`italico`, `familia`, `alinhar` por controle e `fundo` do formulário
(`formulario_macro::aparencia`, usado pela janela e pela prévia do designer: painel APARÊNCIA com paleta); `max`,
`multilinha` (`text_editor` sobre `FormularioAberto::editores`), `dica` (balão); tipos `moldura` (arrastar no designer
leva junto o que está dentro) e `imagem` (base64; foto acima de 1,4 MB vira JPEG de 1024 px); `field(n).backColor/
foreColor/caption`. **Várias funções num módulo (26/10):** `Módulo.função` (ex. `macro_1.gravar`) roda o
módulo e chama só a função, como as Sub do VBA (`feathersheet_macros::procedimentos::codigo_da_macro`; botão,
forma, formulário e `sheet_macro executar`); as listas de escolha mostram cada módulo e cada função (`executaveis`).
3. Congelar painéis: `sheet_comando congelar {linhas, colunas}` (26/10/2026); os rótulos dos menus
   saem do `sheet_comando menus {filtro}`.
4. `sheet_tela` **não mostra os painéis abertos** (seletor de gráfico, diálogo de formatação
   condicional) — só descobri pela foto do `sheet_ver`.
5. `sheet_condicional` ao vivo **abriu o diálogo** de formatação condicional na tela.
6. Parâmetros inconsistentes entre ferramentas: `sheet_filtrar` só aceita letra em `coluna` e o
   erro fala em "Cada chave precisa de `coluna`" (mensagem do ordenar); `sheet_estatistica`
   recusa `coluna: "G"` (quer `G:G`); `sheet_substituir` usa `texto`/`por`; `sheet_consulta`
   descreve os passos como `agrupar{…}` mas exige `{"tipo":"agrupar",…}`.
7. Claude Code só carrega as ferramentas `sheet_*` numa sessão nova depois do `claude mcp add`;
   nesta sessão o MCP foi usado por stdio com um script (JSON-RPC à mão).

### Conversor de macro VBA → JavaScript (pedido do usuário, 07/10/2026) — motor pronto, falta a interface

Rascunho original (07/10, antes de começar):

Quem vem do Excel traz macro em VBA (`.xlsm`/`.xlsb`); as macros do FeatherSheet são
JavaScript com a API `sheet` em inglês (seção "API das macros em inglês" abaixo). O
conversor leva o VBA para essa API. Rascunho do desenho, para confirmar ao começar:

- **No Rust** (regra 2: tradução é lógica, não desenho), num crate próprio — candidato a
  comum se o FeatherDocs um dia importar macro do Word.
- **De onde vem o VBA:** o `xl/vbaProject.bin` do `.xlsm` é um arquivo composto OLE (CFB)
  com os módulos comprimidos (MS-OVBA, compressão RLE própria). Ler em Rust puro (o crate
  `cfb` é Rust puro; a descompressão do MS-OVBA é pequena, escrever à mão). Também aceitar
  o VBA colado como texto e os `.bas`/`.cls`/`.frm` exportados do editor do Excel.
- **O que traduzir primeiro (o que a macro gravada e a do dia a dia usam):** `Sub`/
  `Function`, `Dim`, `If`/`Select Case`, `For`/`For Each`/`Do While`, `Range("A1").Value`,
  `Cells(l, c)`, `Worksheets("x")`/`Sheets("x").Activate` → `goToSheet`, `.Formula`,
  `ClearContents` → `clear`, `End(xlUp).Row` → `lastRow`, `MsgBox`, `InputBox`,
  `Application.ScreenUpdating` (ignorar), `Worksheet_Change` → evento *Ao mudar células*.
  **UserForm (`.frm`) → componente HTML+CSS** (o editor já tem o designer; gerar pelo
  desenho dele).
- **O que não der para traduzir não some calado:** vira comentário `// VBA não convertido:`
  com a linha original, e o conversor devolve a lista do que ficou para trás (API do
  Windows, `CreateObject`, Outlook, `Declare`, acesso a arquivo). O resultado abre no
  editor (Alt+F11) para a pessoa revisar — nunca roda sozinho na conversão.
- **Liga com o MCP abaixo:** o conversor faz a parte mecânica; o que ficar marcado como
  não convertido a IA pode terminar pelo MCP.
- Testes com macros VBA reais (pedir ao usuário um `.xlsm` dele) — sintética esconde o
  que pega (regra "medir com os arquivos do usuário").

### MCP do FeatherSheet — feito em 14/10/2026 (`crates/feathersheet-mcp`)

Ferramentas `sheet_*` (resumo, ler com teto de 2000 células, escrever/preencher fórmula com um
Ctrl+Z por chamada, limpar, abas, nomes, desfazer, fórmula/auditoria, estatística, amostra,
localizar, consulta OpenQuery, macros, abrir/salvar) sobre o trait `Hospede`: `Avulso` (arquivo,
sem o app) ou `HospedeApp` (`feathersheet-gui/src/app/mcp_vivo.rs`, ao vivo). Ao vivo o app escuta
em `$XDG_RUNTIME_DIR/feathersheet/mcp.sock`; a thread do canal entrega o pedido ao `update` por
`Subscription::run` e espera a resposta. Só ao vivo: `sheet_selecionar`, `sheet_comando` (faixa,
tecla de atalho, menu por rótulo, editar pela barra fx, comandos da aba Fórmulas…), `sheet_tela`
(estado em texto) e `sheet_ver` (PNG da janela). `sheet_mouse` (26/10/2026, pelicano v0.1.11 + feather-ui v0.3.2) manda um roteiro do pelicano
(`mover x y`/`mover "rótulo"`, `clicar`, `duplo`, `apertar`/`soltar`, `digitar`, `tecla`, `rolar`, `esperar`)
para a janela principal ou uma auxiliar pelo `WindowCmd::Roteiro`: o cursor "Claude" anda e clica de verdade;
a resposta volta antes de o roteiro terminar. Rótulos da faixa são achados pelo nome; teclas F1–F12 ainda não. `FEATHERSHEET_MCP=0` desliga o canal; o modo de
captura não o abre. Registrado no Claude Code com `claude mcp add feathersheet --scope local`
apontando para `target/release/feathersheet-mcp`; **mudou ferramenta, recompilar o MCP e o app**
(o app embute a mesma biblioteca). Dívida (regra 3 da raiz): `ao_vivo.rs` é cópia adaptada do
`feathercad-mcp`; o transporte deve virar crate comum da suíte.

**A FAZER — "cursor do Claude" ao vivo (ideia do usuário, 19/10/2026; desenho proposto, falta
confirmar antes de construir):** mostrar na tela o que a IA está fazendo pelo MCP. Referência:
cursor de colaborador do Google Sheets/Figma. O `mcp_vivo.rs` já recebe cada pedido no `update`,
então o app sabe a ferramenta e o intervalo na hora.
1. Borda colorida (cor própria, ex. laranja) no intervalo que a IA mexe, com etiqueta "Claude"
   no canto; anda a cada pedido.
2. Balão de uma linha ao lado da etiqueta ("Escrevendo fórmula em C2:C200", "Rodando a macro
   Relatório"), some alguns segundos depois do último pedido.
3. `sheet_comando` (faixa/menu): o botão acionado pisca rapidamente.
4. Histórico das ações da IA no Console F12 (hora, ação, intervalo) — cada uma é um Ctrl+Z.
Fica de fora (proposto): seta de mouse animada voando pela tela — a IA não move o mouse, e
fingir só atrasaria e cobriria a grade. Perguntado ao usuário se quer mesmo a seta; sem resposta.

Rascunho original (07/10, antes de começar):

O usuário perguntou se o Sheet era o único app em que MCP não fazia sentido; a conclusão
(aprovada para anotar) é que **vale a pena**, mas desenhado diferente do MCP do FeatherCAD
e do FeatherSlide (`feathercad/crates/feathercad-mcp`, modelo para o resto):

- **Por que vale:** é onde mais se pede ajuda a uma IA (fórmula, duplicados, tabela
  dinâmica, "por que dá #N/D"); o OpenQuery combina — a IA monta os passos
  (filtrar/agrupar/mesclar) e a pessoa vê e edita depois; e é a peça que liga a suíte:
  fórmula e processamento só no FeatherSheet (decisão de 07/10, ver
  `featherslide/docs/arquitetura/ARQUITETURA.md`, "Editar os dados de gráfico e tabela"), então
  "atualiza o gráfico do slide com outubro" precisa do MCP do Sheet para calcular.
- **Volume — a regra central:** nunca despejar a planilha para a IA (a `planilha_2m` tem
  2 milhões de linhas). O MCP entrega estrutura (abas, colunas, tipos, nº de linhas),
  **amostra** e **estatística de coluna**; filtrar/agrupar/somar é do motor Rust, e a IA
  recebe só o resultado. O MCP do CAD manda o desenho inteiro — aqui isso não serve.
- **Privacidade (regra 5):** planilha costuma ter dado sensível. O app não manda nada; quem
  liga a IA é a pessoa. Mas o padrão é mandar resumo, e linhas de verdade só quando a IA
  pedir amostra explicitamente.
- **Desfazer:** cada ferramenta da IA = um Ctrl+Z, como no CAD (fórmula arrastada errada
  estraga muito sem ninguém ver).
- **O MCP também escreve macro** (o usuário apontou, 07/10): "faça uma macro que, ao
  clicar no botão, abre um formulário de cadastro e insere os dados em outra aba". Macro e
  MCP não são caminhos separados — o MCP é quem *gera* a automação que fica no arquivo e
  roda sem a IA depois. As peças já existem no editor (seção "Editor de macros" acima):
  módulo JS, componente HTML+CSS (o formulário; `data-macro`, campos com `name` →
  `valores`, `data-limpar` para cadastro em série), botão de macro, e o designer já sabe
  "Criar o módulo que grava na planilha". Ferramentas que o MCP precisa: listar/ler/
  escrever módulo, escrever componente (de preferência pelo **desenho** do designer, que
  gera HTML/CSS — menos erro que HTML solto), criar o botão ligado à macro, rodar a macro
  e ler o log/erro (para a IA corrigir sozinha). Pontos práticos:
  - **onde as macros moram:** hoje em `localStorage` (`office.macros.v1`,
    `office.componentes.v1`) — o MCP isolado (sem o app) não alcança; ou se resolve antes
    a pendência de levar macros/componentes para dentro do `.fshz` (decisão de formato,
    já anotada acima), ou essa parte só funciona **ao vivo**, com o app aberto;
  - **código que a IA escreveu roda na máquina da pessoa:** a macro gerada aparece no
    editor (Alt+F11) para ser lida, e não roda sozinha na criação — roda quando a pessoa
    clicar no botão (ou quando a IA pedir "rodar" e o app confirmar com a pessoa).
- **Macro/Python × MCP pedindo direto:** a IA pode fazer a tarefa uma vez (escrever nas
  células) ou deixar uma macro para repetir — perguntar qual a pessoa quer quando não
  estiver claro.

### Idiomas: migração do texto fixo (começou em 28/09/2026)

Pedido do usuário: o app inteiro em N línguas ("o aplicativo todo está em
pt-BR hardcode"). Formato: JSON, um arquivo por língua (regra 22). Fases,
um commit cada, o app funcionando entre elas:

4. Barras, painéis e caixas de diálogo (`src/ui/**`).
5. Mensagens que saem do Rust (erros, `explicar_erro`) e as descrições das
   funções da planilha (`function_help.rs`), hoje só em português.
6. Os nomes das funções de fórmula por língua (hoje: inglês + apelidos em
   português) — é motor, decidir com o usuário antes.

### A FAZER: abrir CSV grande ainda é lento (anotado em 28/09/2026)

Pedido do usuário: melhorar a leitura do CSV. **No app**, 1 milhão de linhas
levou ~74 s (log de 19:42 → 19:43; `vinculos_atualizar` esperando ~1,5 s
pela ponte a cada lote). Já consertado e commitado: a janela não congela
mais (`pasta://` assíncrono, a ponte solta entre lotes — `5411fe6`).

Medido fora do app com CSV sintético de 400 MB (3 M linhas × 20 colunas,
`crates/feathersheet-ponte/examples/medir_csv_partes.rs` no ramo abaixo):
ler 0,3 s, cortar 3,2 s, **colar 36 s** (~600 ns por célula no
`Sheet::paste`, `edicao.rs`), pico 1,2 GB. A primeira rodada de otimização
está no ramo **`csv-rapido`** (commit PARADO, sem testes): colar 36 → 24 s,
pulando mapas vazios no `soltar_para_literal` (~12 hashes SipHash por
célula à toa) e analisando cada literal uma vez só. Falta testar (colar
com data, %, moeda, " 5", "true", "="), medir no app, e atacar os 24 s que
sobram — candidatos: o `pool` do texto, o `set_cell_value` por célula,
colar por coluna em vez de célula a célula, e cortar/colar em paralelo
(cortar o lote seguinte enquanto o anterior cola).

### API das macros em inglês + guia por localidade (28/09/2026)

Decisão do usuário: **os nomes das funções das macros são em inglês** (fixos,
são código) e **o manual segue a localidade do app** (pt-BR / en-US). O objeto
é `sheet` (o `planilha` continua existindo como o mesmo objeto, mas os métodos
em português saíram, sem apelido: `value`, `formula`, `set`, `clear`,
`style`, `range`, `selection`, `select`, `lastRow`, `lastColumn`, `address`,
`defineFunction`, `log`, `status`, `name`, `sheets`, `goToSheet`; no
intervalo, `values`, `formulas`, `set`, `forEach`, `map`, `style`, `clear`,
`address`, `rows`, `columns`). Macro gravada com os nomes antigos precisa ser
reescrita. `goToSheet` é novo (pedido: botão de macro que navega entre abas).

### Botão de gatilho de macro — primeira fatia do item 5 (28/09/2026)

O item 5 da fila ("em Inserir faltam botões: gatilho de macro, e card de HTML
com macro; modo grid finito") tinha três pedaços. Este trabalho fez só o
**botão de gatilho de macro** — os outros dois (card de HTML personalizável,
modo grid finito para relatório) continuam pendentes, sem começar.

Menu Inserir → "Botão de macro…": cria um botão flutuante na grade (padrão do
Excel/Sheets, e o começo do UserForm do VBA, item 7 do `ROADMAP.md`). Clique
roda a macro escolhida; arrastar move o botão (o gesto decide pelo
deslocamento acumulado, não por um modo separado); alças de 8 pontos
redimensionam quando selecionado (botão direito → "Editar botão…" também
seleciona, para dar acesso às alças sem rodar a macro à toa).

- **Rust**: `crates/feathersheet-core/src/planilha/sheet.rs` (campo `bt`) e
  os pontos de round-trip que todo campo opaco precisa tocar —
  `feathersheet-ponte/src/lib.rs` (`metadados_para_json`/`definir_metadados`)
  e `feathersheet-io/src/{fshz_read,fshz_write,da_workbook,para_workbook,
  enxugar}.rs`. O `enxugar.rs` é o ponto crítico: `deny_unknown_fields` faz
  qualquer campo novo esquecido ali falhar alto ao abrir um arquivo real (é o
  comportamento de propósito, para não perder dado calado) — `bt` foi
  acrescentado lá também, com teste (`o_resto_dos_metadados_sobrevive`).

### Sessão de 23/09/2026 — a ponte revisada, e o `.plz` passa a morar no Rust

2. **`da_workbook` não gravava a coluna de fórmula empacotada**
   (`colunas_formula: vec![]`): abrir e salvar apagava as fórmulas.

### Abrir CSV grande: 8 GB -> ~1,8 GB (23/09/2026, noite)

Um CSV de 800 MB estourou 8 GB ao abrir. Duas causas, as duas no Rust:
o `dividir_csv` montava o arquivo inteiro num `Vec<Vec<String>>` antes de
colar (cada célula um `String`, 3 a 5 GB), e o colar rápido do `edicao.rs`
sujava CADA literal (`mark_dirty_cascade` duas vezes por célula, o conjunto
`dirty` com uma chave por célula). Agora corta e cola em lotes de 50 mil
linhas (`csv::dividir_csv_em_lotes`, `Ponte::inserir_aba_de_csv`) e só suja
quando existe fórmula que leia a célula. Medido com um CSV sintético de
200 MB (1,3 M linhas × 20 colunas, `crates/sheet-ponte/examples/medir_csv.rs`
com `/usr/bin/time -v`): 21,7 s e 2,29 GB de pico -> 8,8 s e 454 MB. Ainda não
medido no app com o arquivo do usuário. O texto do arquivo inteiro ainda fica
na memória durante a abertura (ler em fluxo seria o próximo passo).

### Migração, passo 1 — pronto (23/09/2026, noite)

Ordem combinada com o usuário (regra 15): 1) o que agarra vira comando Rust;
2) formatação condicional no Rust; 3) `PlanilhaRust` deixa de herdar do
`Sheet`; 4) `src/io/` para o `sheet-io`; 5) apagar o `src/core/`.

- a busca vê a coluna de fórmulas empacotadas;
- número escrito como o JS;
- substituir com desfazer;
- `replace_every` sem pânico.

`fill.rs` ganhou estilo, série de 12 algarismos e `Sheet::preencher`.
`regiao_da_tabela` (Ctrl+T, filtro, dinâmica). Ponte: `localizar`,
`substituir`, `estatisticas_coluna`, `regiao_atual`, `regiao_da_tabela`,
`autosoma`, `preencher`. **Na interface:**
- `grid.applyFill`, `app.autoSoma` e `app-dialogs.showColumnStats` chamam o
  Rust;
- o nome das séries no editor do gráfico vem do `grafico_dados`.

Todos com `sheet instanceof PlanilhaRust ? rust : antigo` até o passo 3.
Testes de interface novos: localizar/substituir, alça + estatísticas.

- a fórmula personalizada caía em `_ => false`, e as "Cores alternadas" nunca
  pintavam;
- o valor da regra era lido com o `parse` do Rust, e "1,5" e data não
  comparavam;
- texto vazio não contava como vazio.

`Sheet::avaliar_em`/`Workbook::avaliar_em` são o `evalAt`. A ponte tem o
`condicional_bloco` (retângulo visível → `[[l, c, formato]]`), com as
estatísticas em cache enquanto as regras e as versões das abas não mudam.
`PlanilhaRust.formatosCondicionais` manda as regras antes quando elas mudaram
(compara o JSON). A grade usa isso com a planilha no Rust. Medido em 1,3 M
linhas (`examples/medir_condicional.rs`): 2,8 ms por quadro, ~50 ms quando
uma edição refaz a escala. `serde_json` entrou no `sheet-core` só como
`dev-dependency`, para os testes montarem regra em JSON.

**Passo 3, terceira parte — pronto (23/09/2026, noite): a `PlanilhaRust`
não herda mais do `Sheet`.** Duas bases novas em `src/modelo/` (fora do
`core`, porque ficam depois do passo 5):

**Busca e ordenar na planilha de 2 milhões (23/09/2026, noite)** — relato do
usuário: "busca muito lerda", e ordenar pelo menu do filtro travou o app.
Medido com `examples/medir_busca_ordenar.rs` no `planilha_2m.plz`:

- **Localizar: 4 s -> 0,09 s** (texto) e **0,23 s** (número) na `planilha_2m`;
  no `spotify_full.plz` do usuário (1,18 M × 82, ~97 M células), "s" em
  fórmulas 18 s -> 0,64 s e "123" 13 s -> 1,4 s. O "Próxima" seguinte, 0 ms
  (a ponte guarda a última lista por aba e versão). Cada texto distinto do
  pool é conferido uma vez; a fórmula já calculada entrega o resultado cru
  (`FormulaTable::cru_at`); número só é escrito quando a consulta poderia
  bater num número; e as colunas são varridas em paralelo, uma thread por
  núcleo (`ops.rs::por_coluna` — só `std::thread::scope`, sem dependência;
  no `.wasm` roda em série). As threads só leem `DataTable`, `FormulaTable`,
  pool e `textos`: o `Sheet` tem o cálculo num `RefCell` e não atravessa
  thread, então a fórmula suja é calculada depois, em série.

**Próximo: passo 4, o resto** (`src/io/` para o `sheet-io`).

5. macros (projeto próprio no ROADMAP: "Macros executadas no Rust");

**Alça e tabela — prontos (27/09/2026)**, eram os itens 2 e 3 desta lista:

**Mover célula arrastando pela borda (24/09/2026, só no Rust).**
`crates/sheet-core/src/planilha/mover.rs` (a regra de reescrita, sensível a
intervalo) e `Workbook::mover_intervalo`; comando `mover_intervalo` na ponte
(sem `substituir`, destino com dado responde `ocupado` e a grade pergunta);
na grade, `hitBordaDaSelecao`/`concluirMover` e o arrasto `move-block`. As
fórmulas da pasta que liam o bloco acompanham, a referência ao destino
sobrescrito vira `#REF!`, e intervalo só anda inteiro (mover `A1` não
transforma `A1:A10` em `C1:A10` — o Excel estica, aqui fica). Um Ctrl+Z na
aba mexida. **Falta:** Ctrl+arrastar para copiar; mesclas, tabelas,
gráficos e regras não acompanham o bloco.

### Fila pedida pelo usuário em 23/09/2026 (tarde) — a fazer

Na numeração e nas palavras dele. Tudo testado na `planilha_2m` (2 milhões
de linhas) — "estou testando a ferramenta mesmo".

- [x] **(1) Tabela dinâmica ainda demora para pôr os valores** (23/09: agrupamento numa passada, 555 → 107 ms em 500 mil linhas — medir no app) com 2 milhões:
  "eu gostaria que fosse um pouco mais rápido na hora de remover e adicionar".
- [x] **(2) "Dá para melhorar mais ainda"** (ver 1) — a referência é o gráfico: "a
  parte de gráfico está quase instantânea, as trocas". A dinâmica tem que
  chegar lá.
- [x] **(4) Bolinha de loading na barra inferior** (23/09: bolinha girando; acende no filtro, na dinâmica e no salvamento automático) "em coisas que forem demorar
  muito mesmo".
- [x] **(5) Ajuste de visualização: os nomes das visões no menu estão comidos** (resolvido em 23/09: nome dos grupos da faixa)
  — "eu consigo ver OpenQuery e Tabela dinâmica, Consulta, mas em outras está
  comido".
- [x] **(6) Botão direito na coluna ou na linha: opção de ocultar** (23/09: Ocultar e Reexibir) (e
  reexibir).
- [x] **(7) Lag ao selecionar várias colunas arrastando** (resolvido em 23/09: a soma do rodapé espera o gesto parar) (de G até K, por
  exemplo): "ele força ir visualmente até os 10 milhões lá embaixo; os 10
  milhões no frontend não deveriam acontecer, só no backend, que é mais rápido;
  forçar isso graficamente é perda de desempenho".
- [x] **(8) Ainda há lag para trocar de aba quando a aba é muito pesada** (23/09: o filtro era reaplicado a cada troca e o eixo das linhas remontado a cada redesenho — medir no app):
  "forçar 10 milhões de dados é ineficiente; temos que mandar pro visual uma
  visão resumida — a tela vê 20, a gente faz +30 para conseguir ficar
  carregando — mas se eu quero somar tudo vai naturalmente, como se a gente
  tivesse carregado tudo; é só o visual que está limitado, o backend vai estar
  com tudo na memória e conseguindo fazer sem travar".
- [x] **(9) Formatação condicional** (resolvido em 23/09): "a parte de aplicar o intervalo está
  bugada"; "quando seleciona a coluna toda tem que mostrar só as letras"
  (`A:A`); "essa pré-seleção rápida tem que estar num dropdown, tipo para
  pintar as linhas, as células, aparecer as opções; ou criar uma regra
  específica; e gerenciar as regras da planilha; e a última, gerenciar regras
  da seleção".
- [x] **(10) Em Exibir, uma forma de tirar a formatação de cor alternada das
  células**, igual à linha de grade (liga/desliga).
- [x] **(11) Colar imagem via Ctrl+V não está funcionando mais.** (23/09: imagem não ia para o PLZ2; texto junto ganhava da imagem — conferir no app)
- [x] **(12) Fórmulas de imagem e base64** (23/09: =IMAGEM, =IMAGEM.BASE64, imagem na célula, botão direito na imagem): uma para converter imagem para
  base64, e vice-versa; uma para gerar imagem a partir de base64.
- [x] **(13) Acrescentar mais atalhos** (de teclado). (23/09: 17 atalhos + F4 na fórmula)
- [x] **(14) Juntar o monitor de memória com o que o F12 mostra** ("o atalho do
  F12 de ver as coisas") numa **página nova, igual ao OpenQuery**. (24/09:
  página Monitor, `monitor.html` + `src/monitor/`, janela própria pelo
  `abrir_janela_monitor`; abas Memória, Console e Métricas — o `[motor]` do
  Rust entra pelo `metricas_do_motor`. F12, Ctrl+Shift+M e o menu abrem ela
  no app; no navegador ficam os painéis de antes.)
- [ ] **(17) Em Inserir faltam botões**: para gatilho de macro, e para inserir
  card de HTML para personalização, que dê para usar macro também.
- [ ] **(18) Ativar um modo grid com página finita** para criação de
  relatório, com grade e guias de alinhamento.

- [ ] **(21) Macros executadas no Rust** (ideia do usuário, 24/09/2026 —
  só anotada): o JS da macro analisado em Rust, loops de coluna viram
  operação vetorizada, o resto num motor embutido (Boa/QuickJS) ou
  bytecode próprio. Detalhe e notas em `docs/planejamento/ROADMAP.md` → "Macros executadas
  no Rust".

- [ ] **(22) A "planilha analítica"** (ideias do usuário, 24/09/2026 — só
  anotadas): fórmula `=SQL(...)` com engine embutida, histórico/ramificações
  por Copy-on-Write, perfil automático da coluna (histograma, nulos,
  outliers), modo "zero RAM" com `mmap`, e gravador de macro em JS com
  vetorização. Detalhe e notas em `docs/planejamento/ROADMAP.md` → "Ideias do usuário para a
  planilha analítica". O perfil de coluna é o mais perto de sair; o
  histórico e o `mmap` dependem do `.plz` deixar de ser um gzip único.

**Pendentes de antes, na mesma sessão:**
- [ ] O `.xlsx` do usuário (`Custos_Armarios.xlsx`) ainda não traz o **painel
  congelado** (4 linhas fixas) nem o **gráfico** da aba Resumo.
- [ ] **Salvamento automático**: ele disse "salvamento automático é para
  recuperação caso seja fechado forçadamente". Pergunta aberta: num arquivo que
  já tem nome, o automático deve gravar só numa cópia de recuperação (como o
  Excel), e o arquivo mudar só no Ctrl+S? Hoje grava no próprio arquivo.
- [x] Salvamento automático pesado — medido (23/09): o retrato que segura a
  ponte leva ~50 ms; o resto roda fora da janela. O "pico de 2,3 GB" do log era
  o `VmHWM`, o maior pico DESDE QUE O APP ABRIU (da abertura), não da gravação,
  que fica em ~370 MB; o log agora diz isso. A compressão passou ao nível
  rápido: 1.987 → 371 ms para 2 milhões de linhas, mesmo tamanho no disco.
- [ ] Mesclar/desmesclar não entram no Ctrl+Z (como as tabelas).
- [x] O teste "formatação de planilha inteira / coluna inteira" (23/09: era
  bug de verdade; ver passo 3 acima).
- [ ] Gerar os pacotes (`.deb`/`.AppImage`/`.rpm`) com o app fechado — os de
  12:05 não têm o gráfico no Rust nem as caixas novas da dinâmica — e medir no
  app a troca de aba e a dinâmica depois dessas mudanças.

### Sessão de 22/09/2026 — memória, gráficos e filtros (✅ 12 itens)

Resumo para quem chega depois de um `/clear`. **Tudo medido no aplicativo
rodando**, não em teste sintético — foi a lição que fez esta sessão funcionar
onde a de 21/09 falhou.

| Problema | Antes | Agora |
|---|---|---|
| Abrir o `.plz` de 2 M linhas | 7.736 MB | **3.111 MB** |
| Salvar | triplicava (~3,6 GB) | **1,5 GB** |
| Gráfico sobre 2 M linhas | 9 GB, travava | teto + aviso |

Os consertos, e o que cada um ensinou:

2. **Células fantasma** — 9.999.881 células vazias numa coluna só, dizendo
   "coluna H é moeda". `crates/sheet-io/src/enxugar.rs` colapsa em `colStyles`
   antes de atravessar a ponte, e o gunzip saiu do JavaScript.
4. **`colStyles` não era gravado por gravador nenhum** — abrir e salvar
   apagava a formatação de coluna. Agora está nos dois gravadores PLZ2.
5. **`SOMA`/`PROCX` congelavam.** NÃO era o motor: a grade guarda o texto
   formatado no objeto da célula, e a fórmula que mora no `Map` é devolvida
   como o MESMO objeto quadro após quadro. Fórmula com intervalo é recusada
   pelo `patternCheck` e fica no `Map`; sem intervalo vai para a coluna
   empacotada, onde a célula é remontada sempre. Daí a assimetria.
   O `markDirty` agora limpa o cache.
7. **Gráfico agregado somava 489× menos** — agregava sobre a amostra. Agora
   quem agrega lê tudo e ACUMULA (soma por categoria, não entrada por linha).
8. Rodapé somava linha escondida; eixo Y cortado; séries escondidas ignoradas
   no agrupamento; seletor Soma/Média/Contagem/Mín/Máx/Desvio padrão.

**O que ficou aberto:**

- o **filtro reabrindo**: o critério agora sobrevive (conferido no arquivo do
  usuário: `criterio: ["NORMAL"]`, 1.747.769 linhas com altura 0), mas o
  usuário ainda relata comportamento estranho ao reabrir. É o próximo item;
- o gráfico **plota linha escondida** pelo filtro — Excel e Sheets não fazem
  isso. Não mexi porque mudaria todo gráfico existente;
- a **vírgula decimal na barra `fx`**: `getRaw` reconstrói número com
  `String(n)`, que usa ponto sempre — `1,1` digitado volta como `1.1`;
- o **autocompletar** deve seguir o ajuste de idioma (as duas grafias
  continuam válidas; só muda o que é EXIBIDO);

**Como medir, para não repetir o erro de 21/09:** abrir um arquivo imprime no
terminal `[abrir] etapa — total (app X · web Y) · pico Z · N ms`, e cada edição
imprime `[mudou] N célula(s): A1 C1`. Rodar com teto do sistema para não travar
a máquina:

### Sessão de 22/09/2026 (tarde) — o front travando: quatro causas medidas

4. **A legenda saía por cima do desenho**: era uma fileira só, sem quebra de
   linha. Com 5 séries de nome comprido num gráfico de 480 px, o último item
   ia de 386 a 547 px. Agora quebra linha (teto de 3 fileiras, o resto vira
   "+N"), e a legenda de pé também para de descer por baixo do gráfico.
5. **Cabeçalho de tabela no lugar da letra**, como no Excel: dentro de uma
   tabela com cabeçalho, quando a linha de cabeçalho já saiu da tela por
   cima, o nome do campo toma o lugar do `A`, `B`, `C`. Enquanto o cabeçalho
   está à vista (ou congelado), a letra fica.

**A grade É virtualizada**, respondendo à pergunta do usuário: medido numa
aba de 400 mil células roladas até a linha 25.000, um quadro lê **76**
células. O que travava nunca foi o desenho — eram as varreduras de planilha
inteira acima, em caminhos que ninguém imaginava caros (medir uma coluna,
listar o nome de uma série).

**O que ficou aberto:** "personalizar um pouco mais as tabelas" ainda não tem
escopo definido — falta o usuário dizer o que quer (estilo por faixa, linha de
totais, referência estruturada?).

### Sessão de 22/09/2026 (tarde, parte 2) — as tabelas, os quatro itens

- **Alça de redimensionar** no canto de baixo à direita, com prévia
  tracejada, e a tabela **cresce sozinha** quando se digita na linha logo
  abaixo. Para cima e para a esquerda não cresce: ali a linha nova seria o
  cabeçalho.
- **Referência estruturada** `=SOMA(Tabela1[Valor])`, com `[#Tudo]`,
  `[#Dados]` e `[#Cabeçalhos]`. Resolvida na hora, a cada avaliação — por isso
  acompanha a tabela crescendo e **não precisa** entrar no `mapReferences`.

⚠ **Duas dívidas com a regra "ninguém acrescenta funcionalidade em
`src/core/`"**, as duas conscientes e anotadas aqui para o lado Rust não ser
pego de surpresa:

Dois bugs da mesma família do `px()` foram consertados de passagem: o acerto
do **botão de filtro** no cabeçalho da tabela (errava até uma coluna quando
rolado) e, na parte 1 da sessão, a letra da coluna.

**Aberto:** o gráfico **pisca em branco ao arrastar** — diagnóstico conferido
e tarefa escrita para o Gemini no fim de `docs/planejamento/TAREFAS-GEMINI.md` (`setupDrag`
chama `render()`, que faz `replaceChildren()`, a cada `mousemove`).

### Decidido: um módulo de consulta, compartilhado

Ele é o meio do caminho entre "um intervalo de células" e "o que a pessoa quer
ver": uma **sequência de passos declarada em dados** (filtrar, ordenar,
agrupar, somar/contar/média, renomear, tipar coluna, remover repetidas,
dividir texto, juntar duas fontes), guardada no arquivo e executável de novo
quando os dados mudam.

Quem vai consumir, e por isso ele não pode nascer amarrado a nenhum:

- **Tabela dinâmica** (item 4): agrupar por campo e somar valores é um
  encadeamento desses passos; a interface só escolhe os campos.
- **Converter para tabela** (item 2): filtro e ordenação por coluna.
- **As matrizes dinâmicas** já existentes (`FILTRO`, `ÚNICO`, `CLASSIFICAR`)
  podem passar a compartilhar a mesma execução, em vez de cada função ter a
  sua.

Como fazer, para não repetir erros já cometidos aqui:

- **Puro, testável no Node, sem tocar em `Sheet`**: recebe linhas e devolve
  linhas. Quem lê da planilha e quem escreve o resultado é de fora.
- **Preguiçoso e ciente da área usada**: com o teto em 100 milhões de linhas,
  um passo que varra o intervalo declarado em vez dos dados existentes
  inutiliza o módulo inteiro. Ver o item da área usada nos cuidados abaixo.

### Fila do usuário, o que sobrou

1. **Validação de célula** — lista suspensa, faixa, data, caixa. Gravada no `.xlsx` em 14/10/2026 (`f9a9e485`), exceto caixa, e-mail e URL.
2. **Converter para tabela** — chip do Sheets, faixas, nome, referência
   estruturada.
4. **Tabela dinâmica** — campos em linhas/colunas/valores, agrupar por data.
5. **Janelas nas macros** — o UserForm do VBA.
6. **Células mescladas** — o desenho precisa tratar regiões mescladas.

### Git local (21/09/2026)

O projeto passou a ter `git` local. Eu (Claude) **não tenho terminal na
máquina** nesta sessão — só leio e escrevo arquivo por arquivo pela ponte —
então não consigo rodar `git commit` sozinho. O combinado: toda vez que eu
terminar uma mudança, devolvo a mensagem de commit pronta, sempre começando
com `claude:` e explicando o que foi feito e por quê, e o usuário (ou o
Gemini, que tem terminal) roda o commit. Serve pra distinguir no histórico o
que veio de mim do que veio do Gemini ou do usuário.

## Cuidados ao mexer

- **Nas macros, o objeto de aba guarda o id, não o índice** (27/10/2026): `__sheet(i)` troca o
  índice pelo id (`idAba`) e o hospedeiro traduz de volta em cada chamada, porque
  `wb.addSheet`/`deleteSheet` mudam os índices. Quem guarda índice no `Estado` (`alteradas`,
  `aba_ativa`, `ativou`) anda junto no `deslocar_indices`; se a macro dá erro, `desfazer_estrutura`
  volta as abas (a apagada volta inteira, `Workbook::devolver_aba`) antes de reverter as transações.
- **Inserir/excluir linhas ou colunas esquece o histórico** das abas mexidas
  (`Sheet::esquecer_historico`, auditoria de 26/10/2026, #46): o deslocamento
  não é um passo do desfazer, e um Ctrl+Z velho apagava a célula errada. Quem
  reajusta tabelas/mesclas depois (`refluir`) esquece de novo. **O Ctrl+Z da
  operação (#65, 08/11/2026)** é do app (`app/desfazer_estrutura.rs`): antes, a
  pasta vira foto `.fshz` na memória e os históricos de todas as abas são
  tirados (`Sheet::tirar_historico`); o Ctrl+Z, quando a aba não tem mais nada
  no próprio histórico, devolve a foto (`Workbook::restaurar_foto`, mantém o
  `id` das abas) e os históricos. Recusa se outra aba mudou depois; o Ctrl+Y
  exige que nenhuma edição nova tenha entrado (`Sheet::edicoes_novas`). Novo
  lugar que insere/exclui: chamar `foto_antes_da_estrutura` antes e
  `guardar_foto_da_estrutura` depois. Pasta acima de 5 milhões de células na área
  usada não ganha foto (avisa). Medido: 200 mil linhas × 3, inserir 68 ms,
  desfazer 34 ms, foto 237 KB (`medir_foto_da_estrutura`, `--ignored`).
- **Vínculo externo de pasta aberta do disco não lê nada sozinho** (#50): nem do
  disco nem de outra janela, até "Atualizar valores" (`aguardando_permissao`).
- **Texto do `.xlsx` entra com a `MARCA_TEXTO`** (#48) e não passa pelo
  `parse_literal`; o texto "VERDADEIRO"/"FALSO" ainda volta lógico porque a
  coluna de dados guarda o lógico como esse texto no pool.
- Ao acrescentar uma barra na tela, conferir que `.grid-host` continua sendo o
  único item flexível.
- Ao acrescentar função que devolve matriz, incluir o nome em
  `DYNAMIC_FUNCTIONS` (senão o derramamento não aparece até a âncora ser lida).
  Se ela só vira matriz quando o argumento é matriz (como `SE` e `ANO`), o
  lugar é `ARRAY_LIFTING`, e o corpo usa `lift()` ou `broadcastAll()`.
- `forEachValue` entrega um segundo parâmetro dizendo se o valor veio de uma
  coleção (intervalo ou matriz). Texto e lógicos de dentro de coleção não
  viram número — é o que faz `MAIOR(SE(...))` ignorar os `FALSO`.
- A formatação condicional **não grava estilo em célula**: a grade consulta
  `sheet.conditionalAt(linha, coluna)` ao desenhar, uma vez por quadro, e
  guarda a resposta em `condFormats`. Quem mexer no laço de desenho precisa
  manter essa consulta única — chamá-la no fundo e de novo no texto dobra o
  custo.
- **Fórmula: quatro estados de `ast`, e a pergunta certa é pelo `raw`.**
  `Node` = árvore em mãos; `undefined` = **solta** (já calculou, `value` tem o
  resultado, reparseia quando sujar); `null` = não compila, o `#ERROR!` final
  está em `value`. Como célula literal guardada como objeto também tem `ast`
  indefinido, **nunca pergunte ao `ast` se aquilo é fórmula** — use
  `isFormulaRaw(raw)`. Foi exatamente isso que quebrou o `markDirty` na
  primeira tentativa: a célula deixava de ser sujada e congelava no valor
  antigo.
- **Fórmula nova que devolve matriz precisa entrar em `DYNAMIC_FUNCTIONS`** —
  a regra antiga, agora com uma segunda rede. O `patternCheck` usa o
  `maybeMatrix`, que só enxerga o que está na lista; se passar batido, a
  célula vai para a coluna empacotada e o derramamento se perderia. Hoje o
  `columnarValue` percebe a matriz na hora do cálculo, **migra a célula para o
  `Map`** e reprova o padrão para as irmãs dela. Funciona, mas é conserto de
  emergência: quem acrescenta função de matriz continua devendo a lista.
- **Quem decide se a fórmula vai para a coluna empacotada é o `patternCheck`**,
  e ele roda **uma vez por padrão**, não por célula. Recusa intervalo, outra
  aba, intervalo nomeado, matriz, volátil e fórmula com estilo — esses
  continuam como objeto no `Map`, com o grafo de sempre. Ao acrescentar um
  motivo novo de recusa, lembre que o padrão reprovado fica lembrado
  (`rejeitados`): a decisão vale para a coluna inteira.
- **`forEachInRange` escolhe entre dois caminhos** e isso importa: percorrer
  o `Map` inteiro é o certo para um pedido grande, mas custa `cells.size` *por
  chamada*. Quem pede em blocos pequenos (o rodapé soma de 512 em 512) fazia o
  `Map` de 96 mil células virar dezenas de milhões de iterações para ler 500.
  Hoje ele percorre o retângulo quando o retângulo é menor que o `Map`.
- **Nada de tocar na grade no construtor da `StatusBar`**: o campo `status` é
  criado antes do `grid`, e pedir `this.grid.zoom` ali derruba o app inteiro.
  O valor do zoom só é lido no primeiro `syncBars`. O teste "a interface monta
  sem lançar exceção" pega isso.
- **Fora da aba de origem, a caixa da célula some e a barra de fórmulas vira o
  editor** (como no Sheets). A caixa flutuando sobre outra planilha confunde, e
  simplesmente escondê-la deixava a fórmula sem lugar para digitar: o `;` não
  entrava e qualquer tecla caía no `startEdit`, que **reinicia a edição com
  aquela tecla** — era o "limpa tudo" relatado. Agora o `onEdit` da barra chama
  `grid.updateEditingText(texto, cursor)`, o editor escondido continua sendo a
  fonte da verdade (cursor e referências saem dele), e o `setFormulaWhileEditing`
  escreve na barra mesmo com o foco dentro, para a referência clicada aparecer
  na hora. O foco é pedido de novo no quadro seguinte, porque o clique na aba
  devolve o foco ao botão depois do nosso.
- **A barra de fórmulas espelha o editor durante a edição** (`onEditingChange`
  -> `syncBars`), em vez de mostrar o conteúdo da célula ativa. Sem isso,
  trocar de aba no meio de uma fórmula esvaziava a `fx`, porque a célula ativa
  da outra aba é outra.
- **O retângulo tracejado aparece na aba a que a referência pertence.** O
  `referenceBoxes` guarda o nome da aba do prefixo (`Dados!A1`, `'Meu
  Plano'!A1`) e o `boxesForSheet` escolhe o que cada aba mostra: as que citam
  essa aba, mais as sem prefixo quando a fórmula está sendo escrita nela. A cor
  é a mesma nas duas abas, porque a coloração acontece antes do filtro.
- **No jsdom o `requestAnimationFrame` falso devolve 0, não 1.** Ele chama a
  função na hora, e o id só é guardado depois; devolver um id verdadeiro
  deixava `this.frame` preso e a grade **nunca mais redesenhava** no teste. O
  canvas de mentira anota `strokeStyle`/`setLineDash`/`strokeRect` em
  `window.__DESENHO__`, que é como se testa o que foi desenhado.
- **As abas são recriadas a cada `renderTabs()`**: em teste, consultar `.tab`
  na hora do clique, senão o clique cai num nó solto do documento. O nome
  limpo está no `.tab-name`.
- **Trocar de aba no meio de uma fórmula não encerra a edição.** A grade
  guarda `editSheet`/`editCell` (onde a fórmula começou), o `setSheet` só
  comita se não houver fórmula aberta, o `writeReference` põe
  `quoteSheet(aba)!` quando a referência vem de outra aba, e o
  `commitEdit`/`cancelEdit` gravam na aba de origem e pedem a volta pelo
  `onReturnToSheet`. Era bug relatado em 19/09/2026.
- **Escape no editor é em dois tempos**: o primeiro fecha o autocompletar, o
  segundo fecha a edição. Teste que fecha com um Escape só deixa a edição
  aberta, e a tecla seguinte não faz nada (`if (this.editing) return`).
- **O tokenizador do motor não lê fórmula em inglês.** Ele é pt-BR: em
  `SUM(A1:A3,2.5)` a vírgula entre dígitos vira decimal e o texto vira
  `A30,20,5`. Por isso o `formulaFromExcel` tem varredor próprio, e só a ida
  (`formulaToExcel`) usa o `tokenize`. Na ida é preciso devolver o espaço em
  branco que o tokenizador engole, senão `=SOMA(A1; B1)` volta grudado.
- **Matriz troca de pontuação no `.xlsx`.** Aqui a mesma linha é `{1\2}`
  (porque `{1,2}` seria o número 1,2); no Excel é `{1,2}`. O `;` de mudar de
  linha é igual nos dois lados.
- **`.xlsx` aberto não vira o arquivo de trabalho**: o `caminho` fica nulo de
  propósito, senão o salvamento automático gravaria um `.plz` dentro de um
  arquivo com cara de Excel.
- **Uma dependência de execução, e só uma: o `apache-arrow`** (19/09/2026,
  decisão do usuário — "arrow é vida"). Entrou porque o `.plz` passa a ser
  colunar binário, e Arrow dá de graça o que a gente já tinha à mão (dicionário
  para a tabela de padrões, *validity bitmap* idêntico à nossa máscara de
  presença, bloco de 65.536 linhas) **mais** interoperabilidade com pandas,
  polars, DuckDB e Parquet — que é o que os itens "Python" e "Fonte de dados"
  do `docs/planejamento/ROADMAP.md` vão precisar. Custo medido: +223 kB no pacote, +52 kB
  gzipado. Não é porta aberta: continua valendo não acrescentar dependência
  sem medir o custo e sem um ganho desta ordem.
- **O valor calculado das fórmulas mora no arquivo, e a ordem de carga importa.**
  No `carregarV2`, as células avulsas entram **antes** das colunas Arrow: cada
  `applyLoose` passa pelo `apply`, que invalida quem depende da célula, e
  carregá-las depois sujava as fórmulas das mesmas linhas — jogando fora o valor
  recém-lido (91.298 por coluna, no arquivo de teste). Quem mexer no
  `carregarV2` precisa manter essa ordem; o teste "abrir um PLZ2 não recalcula
  fórmula nenhuma" trava isso.
- **Quem abre um arquivo chama `aquecerFormulas()`.** Um `.plz` pode vir sem os
  valores (versão antiga, ou gravado antes de a planilha calcular algo), e aí a
  primeira soma de uma coluna de fórmula paga tudo de uma vez. O aquecimento faz
  essa conta em segundo plano, e a próxima gravação a leva para o arquivo. Ao
  acrescentar um caminho novo de abertura, lembrar de chamá-lo — são os mesmos
  lugares que chamam `entrarNaPlanilha`.
- **Fórmula que gera texto ou erro não pode ir crua para o arquivo**: o
  `payload` dela guarda um id do pool global de strings (ou um índice na tabela
  de erros da aba), e os dois só existem nesta execução. O `saveColumn` os
  troca por índice num dicionário local que vai junto — se alguém acrescentar um
  tipo de valor novo, precisa fazer o mesmo.
- **Gravação de arquivo é atômica** (`gravar_arquivo` no Rust): escreve num
  `.parcial` e renomeia por cima. O salvamento automático dispara o tempo todo;
  uma queda no meio deixaria o arquivo da pessoa pela metade.
- **Dois salvamentos com ritmos diferentes**: a cópia de segurança vai para o
  `localStorage` a cada 0,8 s com um carimbo (qual arquivo, quando); o disco é
  gravado no intervalo escolhido. Se o carimbo for mais novo que o `mtime` do
  arquivo, sobrou trabalho — é assim que a recuperação sabe.

## Conferir a tela sem o usuário (14/10/2026)

`FEATHERSHEET_CAPTURAR=/caminho/tela.png ./target/release/feathersheet` abre uma planilha em
branco, fotografa a janela principal (1280×800) e fecha. `FEATHERSHEET_CAPTURAR_CELULA=XFD1`
seleciona a célula antes da foto. Usar antes de devolver mudança visual ao usuário.
`FEATHERSHEET_CAPTURAR_CELULAS='A1==SEQUÊNCIA(5)|E1=30'` escreve células antes da foto
(endereço, `=`, conteúdo; itens separados por `|`). `FEATHERSHEET_CAPTURAR_MENU_CLASSICO=2` recolhe a faixa e abre esse menu clássico; `FEATHERSHEET_CAPTURAR_JANELA=condicional` cria uma regra de exemplo e fotografa a janela de formatação condicional; `=dividir` abre o Dividir texto na etapa do formato com 30 colunas e 3 a 8 selecionadas. `FEATHERSHEET_CAPTURAR_ABA=2` mostra essa aba (índice a partir de 0; só no app, útil com um arquivo na linha de comando). `FEATHERSHEET_CAPTURAR_CAIXAS=1` põe caixas de seleção (Inserir > Checkbox) na seleção de
`FEATHERSHEET_CAPTURAR_CELULA`, uma sim, uma não marcada. `FEATHERSHEET_CAPTURAR_FAIXA=formulas` abre
essa aba da faixa; `FEATHERSHEET_CAPTURAR_RASTREIO=ppd` traça níveis de precedentes (`p`) e
dependentes (`d`) na célula ativa; `FEATHERSHEET_CAPTURAR_MENU=Lógica` abre o menu dessa categoria
(ou `Mais`, `Recentes`, `Nomes`, `Cálculo`; `Criar` abre Criar a partir da seleção). A célula aceita
intervalo (`FEATHERSHEET_CAPTURAR_CELULA=A1:C3`). `FEATHERSHEET_CAPTURAR_JANELA=inspecao` põe a seleção na
Janela de inspeção e fotografa essa janela. `FEATHERSHEET_CAPTURAR_JANELA=historico_macros` roda seis macros de exemplo (à mão, botão,
evento aoMudar/aoAtivar, uma com erro, uma respondida com Não) e fotografa o editor Alt+F11 com o
Histórico aberto e a linha de erro escolhida. `FEATHERSHEET_CAPTURAR_JANELA=busca_macros` abre o editor com um
módulo de exemplo só na memória, a busca do Explorador com "TOTAL", Ctrl+H com "sheet" → "planilha" e a
calha de números; `FEATHERSHEET_CAPTURAR_BUSCA=total` troca o termo (`*total` liga "Todos os módulos",
`-` deixa a barra fechada). **Limite da foto:** o `window::screenshot` do Iced 0.13 não desenha o texto do
`text_editor` (vale também para o editor antigo, sem calha): a foto mostra calha, destaques e barra, mas o
código em branco. `FEATHERSHEET_CAPTURAR_AJUDA=SOMA` abre a Ajuda F1 na página
do primeiro tópico com exemplo contendo esse termo (função ou macro, ex. `sheet.set`) e fotografa a janela
da ajuda; `SOMA+copiado` mostra também o retorno "Copiado" do primeiro botão Copiar.
`FEATHERSHEET_CAPTURAR_INICIO='celula:A1,duplo,celula:B5:D6,grade,menu:bordas'` prepara a Página Inicial
(`app/desenho_borda_ui.rs`): `duplo`/`simples` (sublinhado na seleção), `recuo`, `grade`/`contorno`/`apagar`
(traço da caneta de borda), `modo` (caneta ligada), `menu:bordas|limpar|classificar|sublinhado|formatar`, `celula:B3[:D6]`.
`FEATHERSHEET_CAPTURAR_ZOOM=75` muda o zoom só nessa execução; `FEATHERSHEET_CAPTURAR_CLIQUE=ultima`
(ou um endereço; `ultima+seta` ainda aperta ↓ e →) clica depois do primeiro desenho da grade, e a barra
de status mostra zoom, célula e origem. `FEATHERSHEET_CAPTURAR_TINTA=1` abre a aba Desenhar com a
caneta ativa e traços de exemplo (à mão, marca-texto, e retângulo/elipse/seta pela "Tinta para forma");
`FEATHERSHEET_CAPTURAR_TINTA=menu` deixa aberto o menu de cor/espessura da Caneta 2.
`FEATHERSHEET_CAPTURAR_COMENTARIOS='B3=texto|D6!=à mostra\nsegunda linha|sobre:B3|todos|editor'` põe comentários (`!` = sempre à mostra), o balão do mouse, Mostrar todos ou abre o editor na célula ativa (o texto do `text_editor` não sai na foto).
`FEATHERSHEET_CAPTURAR_DIALOGO=nomes|nomes_exemplo|nomes_novo|erro|estatisticas|perfil|link|cenarios|ir_para|colar_especial|classificar|atingir_meta|tabela_dados|avaliar|celulas|dimensao|protecao|subtotal|novo_estilo|macro|serie|serie_data|validacao|validacao_entrada|validacao_alerta_aba|validacao_parar|validacao_aviso|validacao_info|validacao_balao|validacao_circulos|validacao_menu` abre esse diálogo interno (`app/dialogo_interno.rs`) antes da foto. Diálogo novo usa `App::dialogo(titulo, corpo)` (`feather_ui::dialogo`, guia em `feather-ui/GUIA-JANELAS.md` seção 5.1).
`FEATHERSHEET_CAPTURAR_GRAFICO=painel:<tipo>` (ou `painel-fim:`/`personalizar:`; tipos `pizza`, `colunas`, `dispersao`,
`velas`, `gantt`, `linha3d`, `calor`, `histograma`, `bolhas`, `radar`, `cascata`…) monta um gráfico de exemplo e abre o
painel daquele tipo. `FEATHERSHEET_CAPTURAR_DINAMICA=filtro|menu|resumir` monta uma dinâmica de exemplo (STATUS em
Filtros e Linhas) e abre a lista do filtro de B1, o submenu "Mover para ›" ou o "Resumir por ›".

**Aba Desenhar (14/10/2026):** `app/desenhar.rs` só liga a planilha às peças comuns — motor em
`feather-draw::tinta`, camada e controles em `feather_ui::tinta`, âncoras/`.fshz`/`.xlsx` em
`feathersheet_io::tinta_aba`. A tinta mora no campo opaco `tn` da aba (JSON com âncora por traço +
texto `FTINTA`), gravado por `Sheet::alterar_tinta` (um Ctrl+Z). Campo novo na aba: lembrar do
`enxugar.rs` (`deny_unknown_fields`), como foi feito para o `tn`.

**Pressão da caneta (14/10/2026, ainda sem teste com a mesa real):**
- *Por que por fora do Iced:* Iced 0.13/winit 0.30 entregam a caneta como mouse, sem força, e
  o winit 0.30 não fala o protocolo tablet-v2 do Wayland. Decidido com o usuário: **não** ler
  `/dev/input` (exigiria o grupo `input` = todos os teclados) e **não** fazer fork do winit.
- *Camadas:* motor `feather-draw::tinta::pressao` (curva `CurvaPressao`, pressão
  sintética pela velocidade, `contorno_largura_variavel` = polígonos preenchidos que tela, PDF,
  SVG e `.xlsx` desenham igual; `Traco::pressao_sintetica`, gravado como `v` no texto
  `FTINTA`); `feather_ui::caneta` (`FontePressao`, casamento ponto↔pressão por tempo,
  XInput2 pelo `x11rb` em Rust puro lendo só os eventos crus dos dispositivos com eixo
  "Abs Pressure", WM_POINTER no Windows, diário de diagnóstico); `feather_ui::tinta::Camada`
  (campos `fonte_pressao`, `curva_previa`, `velocidade_previa`, `mostrar_pressao`;
  `TracoTela::contorno`; a ponta que chega como `mouse::Button::Other(n)` também risca).
- *Curva:* a pressão crua passa pela curva da pessoa **ao capturar** (gama das Configurações,
  padrão 0,75) e o arquivo guarda essa "pressão de resposta"; todo desenho usa
  `CurvaPressao::PADRAO` (mínimo 0,2, gama 1): espessura × (0,2 + 0,8 × pressão).
  Marca-texto não usa pressão. Sem mesa, com "espessura pela velocidade" (ligado por
  padrão), a pressão sintética fica entre 0,3 e 1 e o traço é marcado `v`.
- *Janela no Linux/Wayland (relato do usuário, 14/10):* numa janela Wayland nativa a ponta da
  XP-Pen move o cursor mas **não clica em nada** (nem botões, células ou menus): o winit 0.30
  não fala tablet-v2. Por isso `main.rs` decide antes de criar a janela: com **mesa
  conectada** (modo automático, padrão) a janela abre pelo **XWayland** (tira
  `WAYLAND_DISPLAY`/`WAYLAND_SOCKET`; o winit usa `DISPLAY`), e a caneta vira mouse no app
  inteiro. A mesa é detectada por `feather_ui::caneta::mesas_conectadas()`: só lê nome e
  capacidades em `/sys/class/input/input*/` (ABS_PRESSURE + BTN_TOOL_PEN), nunca abre
  `/dev/input`. Configurações > Planilha > "Janela no Linux (Wayland)": Automático / Sempre
  X11 / Sempre Wayland (`janela_linux` = `auto|x11|wayland`); teste sem mexer nas
  preferências: `FEATHERSHEET_JANELA=auto|x11|wayland`. O Console F12 diz onde a janela abriu
  e avisa se ficou no Wayland com mesa. O XWayland desta máquina tem `xwayland-native-scaling`
  ligado no mutter, então a janela X deve ficar nítida — **conferir na primeira execução**
  (a foto do modo captura sai do renderizador e não mostra a escala do compositor).
- *Clique da ponta (19/10/2026, testado com a mesa):* o winit descarta a maioria dos cliques da
  caneta no XWayland (13 de 15 no log). O widget `feather_ui::clique_caneta` embrulha a raiz da
  janela principal (`App::view`) e entrega o toque lido pelo XInput2 fora da tinta como
  `ButtonPressed`/`ButtonReleased(Left)` por dentro do app (arrasto incluso; clique do próprio Iced
  vence, sem duplicar). **Não voltar ao XTest:** simular mouse no sistema faz o GNOME pedir a
  permissão de área de trabalho remota, e o toque se perde enquanto ela não é dada.
- *Pressão:* Configurações > Planilha > "Caneta: usar pressão da mesa" (`caneta_pressao`,
  ligada por padrão; vale na próxima abertura). Só funciona com a janela em X11/XWayland
  (ou no Windows). `FEATHERSHEET_CANETA_X11=1` força pressão + X11; `=0` desliga a pressão.
- *Diagnóstico:* `FEATHERSHEET_CANETA_DIAG=1` lista os dispositivos XInput, anota os eventos
  crus de mouse/toque da camada e do XInput2 no Console F12 **e no terminal**, e liga o
  indicador "pressão 0,63" no canto da grade durante o traço. Cada traço sempre deixa uma
  linha `[caneta]` no Console F12 (pressão mín–máx, média, origem). Diagnóstico sem o app:
  `cargo run --example caneta_diag -- 15` no `feather-ui`.
- *Conferido aqui:* o XWayland desta máquina expõe `xwayland-tablet stylus` com
  `Abs Pressure 0..65535` e aceita a seleção dos eventos crus. Windows: só `cargo check
  --target x86_64-pc-windows-gnu` do `feather-ui` (sem rodar).
- *Histórico:* o `[patch]` provisório do `feather-ui` saiu; desde a v0.1.0 tudo vem por tag.
- *Roteiro de teste com a mesa:*
  1. Clique da caneta no app inteiro: `FEATHERSHEET_CANETA_DIAG=1 cargo run --release`
     (manifesto da GUI). O terminal deve mostrar `[janela] Janela pelo XWayland (preferência
     auto); mesa: UGTABLET Deco 01 V3 Pen.` Tocar com a ponta num botão da faixa (ex.: aba
     Fórmulas) e numa célula: devem responder como clique de mouse.
  2. Riscar: aba Desenhar, Caneta 1, encostar e arrastar. O terminal mostra
     `[camada] mouse ButtonPressed(…)` (qual botão chegou) e `[camada] fim do gesto …`.
     Se nada riscar, mandar essas linhas. Para comparar com o Wayland nativo:
     `FEATHERSHEET_JANELA=wayland FEATHERSHEET_CANETA_DIAG=1 cargo run --release`.
  3. Pressão: no mesmo traço, o canto da grade mostra "pressão 0,xx" mudando com a força, o
     traço engrossa apertando mais, e o terminal mostra `[caneta-x11] … pressão bruta N -> 0,xxx`
     e `fim do gesto … pressão em N de M pontos`. Se o fim do gesto disser "sem pressão real",
     mandar a saída (sinal de que os eventos crus do XInput2 não chegaram).
  4. Sem mesa (mouse): risco rápido sai mais fino que o lento.


## Matriz dinâmica no motor Rust (14/10/2026)

Até 14/10 o motor Rust calculava a matriz e mostrava só o primeiro item: o
`SpillManager` (tradução do TS, `sheet_spill.rs`) nunca tinha sido ligado. A
ligação é `planilha/sheet/derramamento.rs`:
- âncora = fórmula avulsa com `maybe_matrix` (`deps.link` a põe em
  `deps.array_cells`, que já anda com inserir/excluir linhas);
- vizinha vazia lê a matriz pelo índice (`vazia_ou_derramada`, função fria);
- leitura de FORA do avaliador (profundidade 0) garante as âncoras sujas antes
  (`garantir_derramamentos`) — dentro de outra conta, não, para não acusar
  circular onde não há;
- matriz que muda faz a cascata de "sujo" nas vizinhas; escrever na área
  (derramada ou bloqueada) suja a âncora; o `.fshz` guarda só a âncora, que
  recalcula ao abrir;
- o cálculo paralelo calcula as âncoras antes e deixa as colunas derramadas fora
  das threads (como as avulsas).
Medido nos arquivos do usuário (Planilha Pesada .fshz/.xlsx): abrir, Resumo e
calcular tudo iguais; a corrente de 1 milhão do .xlsx ficou 2–4% mais lenta
(8,85 → ~9,1 s), sem perf disponível para achar o resto.
