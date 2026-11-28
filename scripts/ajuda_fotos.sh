#!/bin/bash
# Fotos da Ajuda F1 (uma por tópico de "Como usar", nas quatro línguas; a lista de tópicos é a FOTOS do app/ajuda.rs).
# Uso: [SO="tópico ..."] scripts/ajuda_fotos.sh [binário] [línguas...]
#   binário: padrão target/release/feathersheet (o perfil `medir` serve).
#   línguas: padrão pt-BR en-US es-ES fr-FR.
# Cada foto sai do modo de captura (FEATHERSHEET_CAPTURAR, 1280×800), com um perfil limpo
# (nada da configuração do usuário), e é reduzida para 960×600 em 256 cores (PNG pequeno).
# Grava em crates/feathersheet/ajuda_fotos/<língua>/<tópico>.png; o app embute as fotos
# (app/ajuda.rs, FOTOS). Tela mudou: rodar de novo e conferir as fotos.
set -euo pipefail
raiz=$(cd "$(dirname "$0")/.." && pwd)
bin=${1:-$raiz/crates/feathersheet/target/release/feathersheet}
shift || true
linguas=${*:-pt-BR en-US es-ES fr-FR}
destino=$raiz/crates/feathersheet/ajuda_fotos
temp=$(mktemp -d)
trap 'rm -rf "$temp"' EXIT

# tópico | variáveis da captura (separadas por espaço; valores sem espaço)
fotos=(
  "comecar|FEATHERSHEET_CAPTURAR_MODELO=vendas"
  "formulas|FEATHERSHEET_CAPTURAR_MODELO=vendas FEATHERSHEET_CAPTURAR_FAIXA=formulas"
  "preencher|FEATHERSHEET_CAPTURAR_MODELO=vendas FEATHERSHEET_CAPTURAR_CELULA=B5:B9"
  "abas|FEATHERSHEET_CAPTURAR_MODELO=orcamento-domestico FEATHERSHEET_CAPTURAR_MENU_ABA=1"
  "formatar|FEATHERSHEET_CAPTURAR_MODELO=controle-gastos"
  "tabelas|FEATHERSHEET_CAPTURAR_MODELO=controle-gastos FEATHERSHEET_CAPTURAR_FAIXA=inserir"
  "celulas|FEATHERSHEET_CAPTURAR_MODELO=vendas FEATHERSHEET_CAPTURAR_DIALOGO=celulas"
  "auditoria|FEATHERSHEET_CAPTURAR_CELULAS=A1=10|A2=20|A3=5|B4==A1+A2+A3 FEATHERSHEET_CAPTURAR_CELULA=B4 FEATHERSHEET_CAPTURAR_RASTREIO=p"
  "previsao|FEATHERSHEET_CAPTURAR_MODELO=vendas FEATHERSHEET_CAPTURAR_DIALOGO=atingir_meta"
  "vinculos|FEATHERSHEET_CAPTURAR_MODELO=vendas FEATHERSHEET_CAPTURAR_DIALOGO=link"
  "objetos|FEATHERSHEET_CAPTURAR_OBJETOS=1"
  "graficos|FEATHERSHEET_CAPTURAR_MODELO=vendas FEATHERSHEET_CAPTURAR_GRAFICO=painel:colunas"
  "comentarios|FEATHERSHEET_CAPTURAR_MODELO=vendas FEATHERSHEET_CAPTURAR_COMENTARIOS=E12!=Conferir"
  "desenhar|FEATHERSHEET_CAPTURAR_TINTA=1"
  "impressao|FEATHERSHEET_CAPTURAR_MODELO=vendas FEATHERSHEET_CAPTURAR_FAIXA=layout"
  "dados|FEATHERSHEET_CAPTURAR_MODELO=vendas FEATHERSHEET_CAPTURAR_CELULA=C8 FEATHERSHEET_CAPTURAR_DIALOGO=validacao"
  "featherquery|FEATHERSHEET_CAPTURAR_MODELO=vendas FEATHERSHEET_CAPTURAR_JANELA=openquery"
  "fq-obter|FEATHERSHEET_CAPTURAR_JANELA=openquery:menu"
  "fq-transformar|FEATHERSHEET_CAPTURAR_JANELA=openquery:agrupar"
  "fq-salvas|FEATHERSHEET_CAPTURAR_JANELA=openquery:dependencias"
  "fq-editor|FEATHERSHEET_CAPTURAR_JANELA=openquery:script"
  "fq-faixa-inicio|FEATHERSHEET_CAPTURAR_JANELA=openquery RECORTE=0,0,1280,215"
  "fq-faixa-transformar|FEATHERSHEET_CAPTURAR_JANELA=openquery:transformar RECORTE=0,0,1280,215"
  "fq-faixa-adicionar|FEATHERSHEET_CAPTURAR_JANELA=openquery:adicionar RECORTE=0,0,1280,215"
  "fq-faixa-exibir|FEATHERSHEET_CAPTURAR_JANELA=openquery:exibir RECORTE=0,0,1280,215"
  "fq-atalhos|FEATHERSHEET_CAPTURAR_JANELA=openquery:filtrar_lista"
  "macros|FEATHERSHEET_CAPTURAR_MODELO=vendas FEATHERSHEET_CAPTURAR_FAIXA=macros"
  "vba|FEATHERSHEET_CAPTURAR_JANELA=relatorio_vba"
  "arquivos|FEATHERSHEET_CAPTURAR_JANELA=faixa_salvamento"
  "config|FEATHERSHEET_CAPTURAR_JANELA=config"
)

for lingua in $linguas; do
  mkdir -p "$destino/$lingua"
  for item in "${fotos[@]}"; do
    topico=${item%%|*}
    vars=${item#*|}
    # RECORTE=x,y,largura,altura (do 1280×800): só esse pedaço da tela (a faixa de uma aba, por exemplo).
    recorte=""; if [[ " $vars " == *" RECORTE="* ]]; then recorte=${vars##*RECORTE=}; recorte=${recorte%% *}; vars=${vars/RECORTE=$recorte/}; fi
    # SO="abas dados": refaz só esses tópicos.
    if [ -n "${SO:-}" ] && [[ " $SO " != *" $topico "* ]]; then continue; fi
    foto=$temp/$lingua-$topico.png
    rm -rf "$temp/perfil"; mkdir -p "$temp/perfil"
    # shellcheck disable=SC2086
    # Autor dos comentários genérico: as fotos vão dentro do programa publicado.
    env XDG_CONFIG_HOME="$temp/perfil" USER=Ana LOGNAME=Ana USERNAME=Ana FEATHERSHEET_MCP=0 FEATHERSHEET_CAPTURAR="$foto" \
      FEATHERSHEET_CAPTURAR_IDIOMA="$lingua" $vars timeout 60 "$bin" >/dev/null 2>&1 || true
    if [ ! -s "$foto" ]; then echo "FALHOU: $lingua $topico" >&2; continue; fi
    python3 - "$foto" "$destino/$lingua/$topico.png" "$recorte" <<'EOF'
import sys
from PIL import Image
im = Image.open(sys.argv[1]).convert("RGB")
if sys.argv[3]:
    x, y, w, h = map(int, sys.argv[3].split(","))
    im = im.crop((x, y, x + w, y + h))
im = im.resize((960, round(im.height * 960 / im.width)), Image.LANCZOS)
im.quantize(colors=256, method=Image.Quantize.MEDIANCUT, dither=Image.Dither.NONE).save(sys.argv[2], optimize=True)
EOF
    echo "ok: $lingua $topico"
  done
done
