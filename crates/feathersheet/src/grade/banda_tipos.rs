//! A faixa de tipos sob o cabeçalho congelado de uma tabela (#182): uma linha sem número, só da grade,
//! com o tipo de cada coluna (Texto, Número, Data…). Clicar abre a escolha; coluna ligada a outra
//! tabela mostra ↗ nas células, que leva à linha de origem. O estado mora no app (`tipos_coluna`).
use super::*;
use crate::app::tipos_coluna::{Banda, Evento};

/// Altura da faixa, em pixels lógicos.
pub(crate) const ALTURA: f32 = 22.0;
/// Largura da área do ↗ na borda direita da célula ligada.
const SETA: f32 = 16.0;

impl Grade<'_> {
    /// A faixa vale quando o congelamento vai até o cabeçalho da tabela.
    pub(super) fn banda_ativa(&self) -> Option<&Banda> {
        self.banda_tipos.as_ref().filter(|b| self.congelar_linhas == b.linha + 1)
    }

    pub(super) fn desenhar_banda(&self, f: &mut Frame, colunas: &[congelado::Faixa], divisor_y: f32, largura: f32) {
        let Some(b) = self.banda_ativa() else { return };
        let y = divisor_y - ALTURA;
        let fundo = if self.escuro { Color::rgb8(0x26, 0x2b, 0x31) } else { Color::rgb8(0xf1, 0xf5, 0xf9) };
        let texto = if self.escuro { Color::rgb8(0xc8, 0xd0, 0xd8) } else { Color::rgb8(0x45, 0x52, 0x60) };
        f.fill_rectangle(Point::new(0.0, y), Size::new(largura, ALTURA), fundo);
        for &(c, x, w) in colunas.iter().filter(|(c, _, _)| (b.c0..=b.c1).contains(c)) {
            let i = (c - b.c0) as usize;
            let rotulo = b.rotulos.get(i).cloned().unwrap_or_default();
            let ligada = b.ligadas.get(i).is_some_and(Option::is_some);
            f.fill_text(Text {
                content: format!("{}{rotulo}", if ligada { "↗ " } else { "" }),
                position: Point::new(x + 6.0, y + ALTURA / 2.0),
                color: texto,
                size: crate::compat::Pixels(11.0),
                vertical_alignment: pelicano::Align::Center,
                ..Text::default()
            });
            f.fill_rectangle(Point::new(x + w - 0.5, y), Size::new(1.0, ALTURA), divisoria_banda(self.escuro));
        }
    }

    /// ↗ nas células das colunas ligadas (só as linhas de dados à vista).
    pub(super) fn desenhar_setas_ligadas(&self, f: &mut Frame, colunas: &[congelado::Faixa], linhas: &[congelado::Faixa]) {
        let Some(b) = self.banda_ativa() else { return };
        let cor = if self.escuro { Color::rgb8(0x6f, 0xb7, 0xff) } else { Color::rgb8(0x1f, 0x6f, 0xc4) };
        for &(_, x, w) in colunas.iter().filter(|(c, _, _)| b.ligadas.get(c.wrapping_sub(b.c0) as usize).is_some_and(Option::is_some)) {
            for &(_, y, h) in linhas.iter().filter(|(r, _, _)| *r > b.linha && *r <= b.r1) {
                f.fill_text(Text {
                    content: "↗".into(),
                    position: Point::new(x + w - SETA / 2.0, y + h / 2.0),
                    color: cor,
                    size: crate::compat::Pixels(12.0),
                    horizontal_alignment: pelicano::Align::Center,
                    vertical_alignment: pelicano::Align::Center,
                    ..Text::default()
                });
            }
        }
    }

    /// Clique na faixa (escolher o tipo) ou no ↗ de uma célula ligada (ir à origem).
    pub(super) fn clique_na_banda(&self, p: Point, tamanho: Size) -> Option<Msg> {
        let b = self.banda_ativa()?;
        let p = Point::new(p.x / self.zoom, p.y / self.zoom);
        let (colunas, divisor_y) = (self.colunas_visiveis(tamanho.width / self.zoom).0, self.linhas_visiveis(tamanho.height / self.zoom).1);
        let &(c, x, w) = colunas.iter().find(|(c, x, w)| (b.c0..=b.c1).contains(c) && p.x >= *x && p.x < x + w)?;
        if p.y >= divisor_y - ALTURA && p.y < divisor_y {
            return Some(Msg::TipoColuna(Evento::Abrir(c)));
        }
        let ligada = b.ligadas.get((c - b.c0) as usize).is_some_and(Option::is_some);
        if ligada && p.x >= x + w - SETA {
            let linhas = self.linhas_visiveis(tamanho.height / self.zoom).0;
            let &(r, _, _) = linhas.iter().find(|(r, y, h)| *r > b.linha && *r <= b.r1 && p.y >= *y && p.y < y + h)?;
            return Some(Msg::TipoColuna(Evento::IrOrigem(r, c)));
        }
        None
    }
}

fn divisoria_banda(escuro: bool) -> Color {
    if escuro { Color::rgb8(0x3a, 0x41, 0x49) } else { Color::rgb8(0xd5, 0xdc, 0xe3) }
}
