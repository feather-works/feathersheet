//! Cálculo de viewport, posição, seleção e validação da grade.
use super::*;

impl Grade<'_> {

    /// Opções da lista válida na célula ativa. Faz leitura sob demanda para
    /// refletir mudanças nas células de origem sem manter cache obsoleto.
    /// Itens da lista suspensa da célula ativa: a validação manda; sem ela,
    /// os valores da coluna pedidos com Alt+↓.
    pub(super) fn opcoes_lista(&self) -> Option<Vec<String>> {
        if self.lista_propria || !self.lista_busca.is_empty() { return Some(self.lista_filtrada.to_vec()); }
        self.opcoes_validacao().or_else(|| self.opcoes_coluna.map(<[String]>::to_vec))
    }

    /// As opções da lista de validação da célula ativa: fixas, de um
    /// intervalo (desta ou de outra aba), de um nome ou de `INDIRETO`. A
    /// regra mora no motor (`planilha::lista_validacao`).
    pub(super) fn opcoes_validacao(&self) -> Option<Vec<String>> {
        lista_suspensa::opcoes_validacao(self.workbook, self.aba, self.selecionada.0, self.selecionada.1)
    }

    /// Valores do checkbox, se a regra ativa da seleção for Caixa.
    /// A célula cuja caixa de seleção está sob `p` (unidades da grade, sem
    /// zoom), com uma folga de 3 em volta da caixa; fora dela o clique
    /// seleciona a célula normalmente.
    pub(super) fn caixa_no_ponto(&self, p: Point, viewport: Size) -> Option<(u32, u32)> {
        if self.mostrar_formulas || self.rascunho.is_some() { return None; }
        let aba = self.workbook.aba(self.aba)?;
        let regras = crate::caixas::Regras::da(&aba.sheet);
        if !regras.tem_caixa() { return None; }
        let (colunas, _) = self.colunas_visiveis(viewport.width);
        let (linhas, _) = self.linhas_visiveis(viewport.height);
        let &(c, x, w) = colunas.iter().find(|(_, x, w)| p.x >= *x && p.x < *x + *w)?;
        let &(r, y, h) = linhas.iter().find(|(_, y, h)| p.y >= *y && p.y < *y + *h)?;
        let (m, d) = regras.caixa_em(r, c)?;
        crate::caixas::estado(&aba.sheet, r, c, m, d)?;
        let (cx, cy) = (x + w / 2.0, y + h / 2.0);
        let meio = super::LADO_CAIXA / 2.0 + 3.0;
        ((p.x - cx).abs() <= meio && (p.y - cy).abs() <= meio).then_some((r, c))
    }

    /// Retorna a posição lógica da célula selecionada, limitada ao viewport
    /// visível. Usa larguras/alturas reais, inclusive linhas e colunas ocultas.
    /// O botão de raio da expansão automática de tabela (#195): canto (x, y) e lado, logo à
    /// direita da célula digitada, como o do Excel.
    pub(super) fn botao_expansao(&self, viewport: Size) -> Option<(f32, f32, f32)> {
        let (r, c) = self.expansao?;
        let (x, y, w, h) = self.posicao_da_celula(r, c, viewport)?;
        let lado = 18.0;
        Some((x + w + 2.0, y + (h - lado) / 2.0, lado))
    }

    pub(super) fn retangulo_celula_ativa(&self, viewport: Size) -> Option<(f32, f32, f32, f32)> {
        let (r,c) = self.selecionada;
        // Célula mesclada: o retângulo é o da área inteira, para a seta da lista
        // ficar na borda direita dela (#91), não no meio.
        let mescla = self.workbook.aba(self.aba).and_then(|a|
            crate::app::mesclas::ler(&a.sheet).into_iter().find(|m| m.contains(r, c)));
        let (r0, c0, r1, c1) = mescla.map(|m| (m.r0, m.c0, m.r1, m.c1)).unwrap_or((r, c, r, c));
        let (x,y,w,h) = self.posicao_da_celula(r0,c0,viewport)?;
        // Só as faixas visíveis: mescla grande não percorre milhões de linhas.
        let w = if c1 > c0 {
            self.colunas_visiveis(viewport.width).0.iter()
                .filter(|(c, _, _)| *c >= c0 && *c <= c1).map(|(_, _, v)| *v).sum::<f32>().max(w)
        } else { w };
        let h = if r1 > r0 {
            self.linhas_visiveis(viewport.height).0.iter()
                .filter(|(r, _, _)| *r >= r0 && *r <= r1).map(|(_, _, v)| *v).sum::<f32>().max(h)
        } else { h };
        // A linha padrão do Excel (15 pt) tem ~18 px: a seta precisa caber nela.
        if w < 24.0 || h < 10.0 { return None; }
        Some((x,y,w,h))
    }

    /// Maior primeira linha que ainda mantém as linhas do final da planilha
    /// na área visível. A altura do Canvas vem em pixels físicos e considera
    /// zoom, cabeçalho e altura de linhas congeladas.
    ///
    /// Antes: varredura reversa (até 10 milhões de leituras se o fim da
    /// planilha estivesse oculto). Agora: busca por prefixos de alturas no
    /// mesmo índice esparso usado pela renderização/hit-test da grade.
    pub(super) fn limite_inferior_rolagem(&self, altura_canvas: f32) -> u32 {
        let zoom = self.zoom.max(0.01);
        // A barra de rolagem horizontal tem faixa própria: a última linha
        // encosta nela, sem ficar por baixo (como a XFD na vertical).
        let mut disponivel = (altura_canvas / zoom - CABECALHO_COLUNA
            - super::barras::ESPESSURA / zoom).max(0.0);
        let altura_fixa = (0..self.congelar_linhas.min(30))
            .map(|r| altura(self.workbook, self.aba, r).max(0.0))
            .sum::<f32>().min(disponivel * 0.70);
        disponivel = (disponivel - altura_fixa).max(0.0);
        if disponivel <= 0.0 {
            return MAX_ROWS - 1;
        }
        let mut cache = self.eixos.borrow_mut();
        cache.para(
            self.workbook, self.aba, MAX_ROWS, MAX_COLS,
            ALTURA_PADRAO, LARGURA_PADRAO,
        ).map(|(linhas, _)| linhas.inicio_da_cauda(f64::from(disponivel)))
            .unwrap_or(MAX_ROWS - 1)
    }

    /// Largura lógica onde as colunas roláveis cabem: tira o cabeçalho das
    /// linhas, as colunas congeladas e a barra de rolagem vertical.
    fn largura_rolavel(&self, largura_canvas: f32) -> f32 {
        let zoom = self.zoom.max(0.01);
        let disponivel = (largura_canvas / zoom - cabecalho_linha()).max(0.0);
        let largura_fixa = (0..self.congelar_colunas.min(30))
            .map(|c| largura(self.workbook, self.aba, c).max(0.0))
            .sum::<f32>().min(disponivel * 0.70);
        (disponivel - largura_fixa - super::barras::ESPESSURA / zoom).max(0.0)
    }

    /// A coluna mais à direita que pode ser a origem: com ela, a ÚLTIMA (XFD)
    /// encosta na barra de rolagem. Se a cauda não cabe certinha, a origem é a
    /// coluna que vai aparecer cortada (ver [`Self::corte_da_origem`]), como no Excel.
    pub(super) fn limite_direito_rolagem(&self, largura_canvas: f32) -> u32 {
        let disponivel = self.largura_rolavel(largura_canvas);
        if disponivel <= 0.0 {
            return MAX_COLS - 1;
        }
        let mut cache = self.eixos.borrow_mut();
        cache.para(
            self.workbook, self.aba, MAX_ROWS, MAX_COLS,
            ALTURA_PADRAO, LARGURA_PADRAO,
        ).map(|(_, colunas)| {
            let inicio = colunas.inicio_da_cauda(f64::from(disponivel));
            let cauda = colunas.total() - colunas.inicio(inicio);
            if inicio > self.congelar_colunas && cauda + 0.5 < f64::from(disponivel) {
                colunas.anterior_visivel(inicio - 1).filter(|c| *c >= self.congelar_colunas).unwrap_or(inicio)
            } else {
                inicio
            }
        }).unwrap_or(MAX_COLS - 1)
    }

    /// Quanto da coluna de origem fica escondido à esquerda (px lógicos): só no
    /// fim da planilha, para a XFD encostar na barra sem sobrar área vazia.
    pub(super) fn corte_da_origem(&self, largura_canvas: f32, origem: u32) -> f32 {
        if origem != self.limite_direito_rolagem(largura_canvas) {
            return 0.0;
        }
        let disponivel = f64::from(self.largura_rolavel(largura_canvas));
        let mut cache = self.eixos.borrow_mut();
        cache.para(
            self.workbook, self.aba, MAX_ROWS, MAX_COLS,
            ALTURA_PADRAO, LARGURA_PADRAO,
        ).map(|(_, colunas)| {
            let cauda = colunas.total() - colunas.inicio(origem);
            (cauda - disponivel).clamp(0.0, f64::from(colunas.tamanho(origem)) - 1.0) as f32
        }).unwrap_or(0.0).max(0.0)
    }

    /// A coluna de origem de fato desenhada (ver [`Self::limite_direito_rolagem`]).
    pub(super) fn primeira_coluna_visivel(&self, largura_canvas: f32) -> u32 {
        self.coluna_inicio.max(self.congelar_colunas)
            .min(self.limite_direito_rolagem(largura_canvas).max(self.congelar_colunas))
    }

    /// Posição normalizada em qualquer rota: desenho, hit-test ou scroll.
    pub(super) fn primeira_linha_visivel(&self, altura_canvas: f32) -> u32 {
        self.linha_inicio.max(self.congelar_linhas)
            .min(self.limite_inferior_rolagem(altura_canvas).max(self.congelar_linhas))
    }

    /// A roda do mouse usa a origem real e salta as faixas ocultas.
    /// Sem isso, cada giro avançava três índices lógicos, mesmo que um
    /// milhão de linhas seguidas estivesse invisível (altura zero).
    pub(crate) fn origem_apos_rolar(&self, altura_canvas: f32, delta: i32) -> u32 {
        let inferior = self.limite_inferior_rolagem(altura_canvas)
            .max(self.congelar_linhas);
        let partida = self.linha_inicio.max(self.congelar_linhas).min(inferior);
        let destino = (i64::from(partida) + i64::from(delta))
            .clamp(i64::from(self.congelar_linhas), i64::from(inferior)) as u32;
        if delta == 0 { return destino; }
        let mut cache = self.eixos.borrow_mut();
        let Some((linhas, _)) = cache.para(
            self.workbook, self.aba, MAX_ROWS, MAX_COLS,
            ALTURA_PADRAO, LARGURA_PADRAO,
        ) else { return destino; };
        if delta > 0 {
            // Não caminhar por um bloco oculto até a próxima linha visível.
            linhas.proximo_visivel(destino).unwrap_or(inferior)
                .min(inferior)
        } else {
            // Respeitar o começo da região rolável e não voltar à faixa fixa.
            let primeiro = linhas.proximo_visivel(self.congelar_linhas)
                .unwrap_or(self.congelar_linhas).min(inferior);
            linhas.anterior_visivel(destino).unwrap_or(primeiro)
                .clamp(primeiro, inferior)
        }
    }

    /// Origem (linha, coluna) que deixa sob `p` (pixels da tela) o mesmo ponto da planilha
    /// depois de passar ao `novo_zoom`. `None` no eixo em que `p` está no cabeçalho ou na
    /// faixa congelada: ali o zoom não mexe na rolagem.
    pub fn origem_para_zoom(&self, p: Point, tela: Size, novo_zoom: f32) -> (Option<u32>, Option<u32>) {
        let origem = (self.primeira_linha_visivel(tela.height), self.primeira_coluna_visivel(tela.width));
        let mut cache = self.eixos.borrow_mut();
        let Some((linhas, colunas)) = cache.para(self.workbook, self.aba, MAX_ROWS, MAX_COLS, ALTURA_PADRAO, LARGURA_PADRAO)
            else { return (None, None) };
        let eixo = |e: &crate::grade::eixos::Eixo, cabecalho: f32, congeladas: u32, origem: u32, cursor: f32| {
            // A região que rola começa depois do cabeçalho e das faixas congeladas (pixels lógicos).
            let topo = f64::from(cabecalho) + e.inicio(congeladas);
            let antes = f64::from(cursor / self.zoom) - topo;
            if antes < 0.0 { return None; }
            let ponto = e.inicio(origem) + antes;
            let depois = f64::from(cursor / novo_zoom) - topo;
            // Linha inteira mais perto do lugar exato (a origem não tem fração).
            let alvo = (ponto - depois).max(e.inicio(congeladas));
            let i = e.indice_em(alvo)?;
            let i = if alvo - e.inicio(i) > f64::from(e.tamanho(i)) / 2.0 { i + 1 } else { i };
            Some(e.proximo_visivel(i).unwrap_or(i).max(congeladas))
        };
        (eixo(linhas, CABECALHO_COLUNA, self.congelar_linhas, origem.0, p.y),
         eixo(colunas, cabecalho_linha(), self.congelar_colunas, origem.1, p.x))
    }

    /// Zoom (em %) que faz a área (r0, c0, r1, c1) caber na tela, como o "Zoom na Seleção" do
    /// Excel. `None` antes do primeiro desenho (a tela ainda não foi medida).
    pub fn zoom_para_area(&self, (r0, c0, r1, c1): (u32, u32, u32, u32)) -> Option<u16> {
        let mut cache = self.eixos.borrow_mut();
        let tela = cache.tamanho_canvas?;
        let (linhas, colunas) = cache.para(self.workbook, self.aba, MAX_ROWS, MAX_COLS, ALTURA_PADRAO, LARGURA_PADRAO)?;
        let alto = linhas.inicio(r1.saturating_add(1)) - linhas.inicio(r0) + f64::from(CABECALHO_COLUNA);
        let largo = colunas.inicio(c1.saturating_add(1)) - colunas.inicio(c0) + f64::from(cabecalho_linha());
        // 18 px: as barras de rolagem da borda.
        let z = ((f64::from(tela.width) - 18.0) / largo).min((f64::from(tela.height) - 18.0) / alto);
        (z.is_finite() && z > 0.0).then(|| (z * 100.0).floor().clamp(1.0, 1000.0) as u16)
    }

    /// Mapeia ponto do viewport para célula absoluta, respeitando alturas
    /// e larguras configuradas em Rust, inclusive rolagem horizontal.
    pub fn celula_no_ponto(&self, p: Point, tamanho: Size) -> Option<(u32, u32)> {
        // O Sheet usa pixels LÓGICOS; índices de linha/coluna continuam
        // pertencendo exclusivamente ao motor de planilhas.
        let viewport = feather_draw::Viewport::de_escala_logica(
            feather_draw::Unidade::PixelLogico,
            self.zoom,
            feather_draw::Ponto::novo(0.0, 0.0),
            feather_draw::Ponto::novo(0.0, 0.0),
            1.0,
        ).ok()?;
        let local = viewport.documento(feather_draw::Ponto::novo(p.x, p.y));
        let p = Point::new(local.x, local.y);
        let tamanho = Size::new(tamanho.width / viewport.escala(),
                                tamanho.height / viewport.escala());
        if p.x < cabecalho_linha() || p.y < CABECALHO_COLUNA ||
            p.x >= tamanho.width || p.y >= tamanho.height { return None; }
        self.ponto_para_celula(p,tamanho)
    }

    /// A célula vale exatamente zero (número, não texto "0"); a que está sendo digitada não conta.
    pub(super) fn e_zero(&self, r: u32, c: u32) -> bool {
        !((r, c) == self.selecionada && self.rascunho.is_some())
            && matches!(self.workbook.valor(self.aba, r, c), feathersheet_core::Value::Number(n) if n == 0.0)
    }

    pub(super) fn texto(&self, r: u32, c: u32) -> String {
        if (r,c)==self.selecionada {
            if let Some(t)=self.rascunho {return t.to_owned();}
        }
        // Mesmo contrato do _showFormulas do TypeScript: texto bruto para
        // cada célula, sem avaliar fórmulas, converter números ou aplicar formato.
        if self.mostrar_formulas {
            return self.workbook.aba(self.aba)
                .map(|aba| {
                    let raw = aba.sheet.get_raw(r, c);
                    match aba.sheet.get_value(r, c) {
                        feathersheet_core::Value::Bool(b) if !raw.starts_with('=') =>
                            feathersheet_core::celulas::locale::texto_logico(b),
                        _ => feathersheet_core::celulas::locale::apresentar_formula(
                            &crate::idioma::mostrar_formula(&raw), &feathersheet_core::get_locale_config()),
                    }
                })
                .unwrap_or_default();
        }
        // O desenho nunca calcula: conta pendente aparece como "…" e o app
        // calcula fora daqui (`App::calcular_visiveis`).
        if self.workbook.calculo_pendente(self.aba, r, c) {
            let mut vistos = self.cache.pendentes.borrow_mut();
            if vistos.len() < 20_000 { vistos.push((self.aba, r, c)); }
            return "…".into();
        }
        let estilo = self.workbook.aba(self.aba).and_then(|a|a.sheet.estilo_resolvido(r,c));
        let valor = self.workbook.valor(self.aba, r, c);
        format_value(&valor, estilo.as_ref())
    }

    /// Cor da seção e preenchimento do `*` do formato personalizado da
    /// célula (`[Vermelho]`, `* #,##0`). O texto continua vindo de `texto`.
    pub(super) fn formato_extra(&self, r: u32, c: u32,
        estilo: Option<&feathersheet_core::celulas::style::Style>)
        -> Option<feathersheet_core::celulas::formato_personalizado::Formatado>
    {
        let codigo = estilo?.code.as_deref()?;
        if self.mostrar_formulas || ((r, c) == self.selecionada && self.rascunho.is_some())
            || self.workbook.calculo_pendente(self.aba, r, c) { return None; }
        // `-0` já cai na seção do zero no motor (-0.0 < 0.0 é falso).
        let valor = self.workbook.valor(self.aba, r, c);
        feathersheet_core::celulas::formato_personalizado::formatar_completo(&valor, codigo)
            .filter(|f| f.cor.is_some() || f.preencher.is_some())
    }

    pub(super) fn alinhar(&self, r:u32,c:u32) -> alignment::Horizontal {
        // O modo de inspeção sempre alinha a fórmula à esquerda, tal qual TS.
        if self.mostrar_formulas { return pelicano::Align::Start; }
        if self.workbook.calculo_pendente(self.aba, r, c) { return pelicano::Align::Start; }
        let valor = self.workbook.valor(self.aba,r,c);
        let estilo = self.workbook.aba(self.aba).and_then(|a|a.sheet.estilo_resolvido(r,c));
        match effective_align(&valor,estilo.as_ref()) {
            Align::Right => pelicano::Align::End,
            Align::Center => pelicano::Align::Center,
            _ => pelicano::Align::Start,
        }
    }
}
