//! `sheet_ver` sem o aplicativo: o intervalo desenhado como na impressão (`impressao_pdf::svg_da_area`, o mesmo
//! do `CopyPicture`) e rasterizado em PNG, para a IA conferir o visual também no modo arquivo.
use feathersheet_core::celulas::refs::Rect;
use serde_json::{json, Value as Json};

use crate::ferramentas::Saida;
use crate::hospede::Hospede;
use crate::texto::*;

/// Sem `intervalo`, a área usada até este tamanho (o canto de cima à esquerda, como a tela abre).
const LINHAS: u32 = 40;
const COLUNAS: u32 = 15;

pub fn ver(h: &mut dyn Hospede, args: &Json) -> Saida {
    let (aba, area) = if arg_texto(args, "intervalo").is_some() {
        intervalo(h, args, "intervalo")?
    } else {
        let aba = aba_do_arg(h, args)?;
        let u = h.pasta().aba(aba).ok_or("Aba inexistente")?.sheet.used_rect();
        (aba, Rect { r0: 0, c0: 0, r1: u.r1.min(LINHAS - 1), c1: u.c1.min(COLUNAS - 1), ..u })
    };
    // `A:A` montava 100 milhões de linhas no plano antes do teto de 8000 px do desenho.
    if area.r1 - area.r0 >= 1000 || area.c1 - area.c0 >= 200 {
        return Err(format!("{} é grande demais para uma imagem; peça até 1000 linhas e 200 colunas.", nome_area(&area)));
    }
    let (svg, l, a) = feathersheet_io::impressao_pdf::svg_da_area(h.pasta(), aba, area.clone(), arg_bool(args, "grade", true))?;
    let png = png_do_svg(&svg, l, a).ok_or("Não consegui desenhar a imagem.")?;
    Ok(vec![
        json!({ "type": "image", "mimeType": "image/png", "data": feathersheet_io::base64::codificar(&png) }),
        json!({ "type": "text", "text": format!("{} da aba {} ({l}×{a} px), desenhado como na impressão.", nome_area(&area),
            h.pasta().nomes().get(aba).cloned().unwrap_or_default()) }),
    ])
}

fn png_do_svg(svg: &str, l: u32, a: u32) -> Option<Vec<u8>> {
    static FONTES: std::sync::OnceLock<std::sync::Arc<resvg::usvg::fontdb::Database>> = std::sync::OnceLock::new();
    let fontdb = FONTES.get_or_init(|| {
        let mut db = resvg::usvg::fontdb::Database::new();
        db.load_system_fonts();
        std::sync::Arc::new(db)
    }).clone();
    let arvore = resvg::usvg::Tree::from_str(svg, &resvg::usvg::Options { fontdb, ..Default::default() }).ok()?;
    let mut img = resvg::tiny_skia::Pixmap::new(l.max(1), a.max(1))?;
    let t = arvore.size();
    resvg::render(&arvore, resvg::tiny_skia::Transform::from_scale(l as f32 / t.width(), a as f32 / t.height()), &mut img.as_mut());
    img.encode_png().ok()
}
