# Rumo à 0.5.0: fórmulas como no Excel 365 (intensivão até 14/12/2026)

Pedido de 01/12/2026: "faça um intensivão para finalizar ele até dia 14 de dezembro".
Lançar (tag, release, snap) continua só com ordem do usuário; o plano deixa tudo pronto para o dia 14.

## Feito

1. Função escalar derrama sobre intervalo (`LEVANTA_POR_ITEM`), 4babab7.
2. LAMBDA com nome (`=IMPOSTO(A2)`), 66891a3.

## Calendário

| Dias | Item | Pronto quando |
|---|---|---|
| 01–03/12 | **3a. Respostas que chegam depois.** O app nunca atende o `Assincronos`: IMPORTARDADOS, IMPORTARJSON e BUSCARTEXTO ficam em #CALCULANDO! para sempre (issue). Pulso que pega `tomar_pendentes`, busca fora da janela (`reqwest`, teto e tempo limite do FeatherQuery), `web::interpretar`, `resolver` e recalcula quem pediu. | `=BUSCARTEXTO("https://…")` mostra o texto; janela nunca trava |
| 02–03/12 | **3b. Barra de permissão** antes da primeira busca na rede de um arquivo aberto (como o "Habilitar conteúdo" do Excel). Tela nova: precisa do sim do usuário (regra 10). | arquivo de fora não busca nada sem o clique |
| 04–05/12 | **3c. Função de macro na fórmula** (`sheet.defineFunction`, VBA `Function` convertida): chave `macro:NOME`, roda no Falcão fora da janela, só com macros ativadas. | `=DOBRO(A1)` depois da macro rodar; convertido do VBA vale |
| 01/12 (feito) | **5. `[@Coluna]` na coluna empacotada**: a coluna lida entra nas referências do padrão. | 1 M linhas abaixo de ~700 MB, resultado igual |
| 08/12 | **4. `=CONSULTA("nome")`** devolve a consulta do FeatherQuery derramada (se couber sem tela nova). | teste no motor |
| 01/12 (feito) | Sobras dos itens 1–2: LAMBDA com nome derramar (`=IMPOSTO(A2:A9)`) e aparecer no autocompletar. | |
| 01/12 (bateria 954/956 como antes; clippy só avisos antigos) | Robustez: bateria de `.xlsx` de novo, clippy, testes do core/io, medir 1 M linhas do que mudou. | nada pior que a 0.4.2 |
| 01/12 (feito, sem fotos novas) | Ajuda F1 nas quatro línguas, `VERSOES`, fotos da Ajuda (`scripts/ajuda_fotos.sh`). | |
| 13/12 | Revisão do conjunto (regra 11), README "New in v0.5.0", notas da versão. | |
| 14/12 | Lançamento, se o usuário mandar. | |

Atrasou: cortar de baixo para cima (4, depois 9/12). 3a e 3c são o centro e não saem.
