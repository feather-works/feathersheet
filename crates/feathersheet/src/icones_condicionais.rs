//! Os ícones da formatação condicional (conjuntos de ícones do Excel): uma geometria só, numa caixa de
//! 16×16, desenhada na grade (`desenhar`) e na janela de regras (`svg`). O índice 0 é o ícone do menor valor.
use crate::compat::canvas::{self, Frame};
use feathersheet_core::operacoes::rules::icones_do_conjunto;
use pelicano::{Color, Point};

const VERMELHO: &str = "#e0383e";
const AMARELO: &str = "#f2c12e";
const VERDE: &str = "#39a845";
const CINZA: &str = "#8c8c8c";
const CINZA_CLARO: &str = "#d0d0d0";
const PRETO: &str = "#3a3a3a";
const ROSA: &str = "#e89a9a";
const AZUL: &str = "#4a7ebb";
const OURO: &str = "#f2b530";
const BRANCO: &str = "#ffffff";

enum Forma {
    Poligono(Vec<(f32, f32)>, &'static str),
    Circulo(f32, f32, f32, &'static str),
    Linha(Vec<(f32, f32)>, f32, &'static str),
}
use Forma::{Circulo, Linha, Poligono};

/// Os conjuntos que a janela oferece (os que o `.xlsx` clássico grava), com o nome que aparece.
pub const CONJUNTOS: [(&str, &str); 14] = [
    ("3Arrows", "Setas (3)"), ("4Arrows", "Setas (4)"), ("5Arrows", "Setas (5)"), ("3ArrowsGray", "Setas cinza (3)"),
    ("3TrafficLights1", "Semáforo (3)"), ("4TrafficLights", "Semáforo (4)"), ("4RedToBlack", "Vermelho a preto (4)"),
    ("3Signs", "Sinais (3)"), ("3Symbols", "Símbolos com círculo (3)"), ("3Symbols2", "Símbolos (3)"),
    ("3Flags", "Bandeiras (3)"), ("4Rating", "Avaliação (4)"), ("5Rating", "Avaliação (5)"), ("5Quarters", "Quartos (5)"),
];

/// Seta para cima girada `graus` (0 = cima, 90 = direita, 180 = baixo).
fn seta(graus: f32, cor: &'static str) -> Vec<Forma> {
    let (s, c) = graus.to_radians().sin_cos();
    let girar = |(x, y): (f32, f32)| { let (dx, dy) = (x - 8.0, y - 8.0); (8.0 + dx * c - dy * s, 8.0 + dx * s + dy * c) };
    let pontos = [(8.0, 1.5), (14.0, 8.0), (10.5, 8.0), (10.5, 14.5), (5.5, 14.5), (5.5, 8.0), (2.0, 8.0)];
    vec![Poligono(pontos.into_iter().map(girar).collect(), cor)]
}

fn visto(cor: &'static str) -> Forma { Linha(vec![(4.0, 8.5), (7.0, 11.5), (12.5, 4.5)], 2.4, cor) }
fn xis(cor: &'static str) -> Vec<Forma> {
    vec![Linha(vec![(4.5, 4.5), (11.5, 11.5)], 2.4, cor), Linha(vec![(11.5, 4.5), (4.5, 11.5)], 2.4, cor)]
}
fn exclamacao(cor: &'static str) -> Vec<Forma> {
    vec![Linha(vec![(8.0, 3.5), (8.0, 9.5)], 2.4, cor), Circulo(8.0, 12.8, 1.4, cor)]
}

/// `cheias` de `total` barras crescentes (avaliação).
fn barras(cheias: usize, total: usize) -> Vec<Forma> {
    (0..total).map(|i| {
        let largura = 14.0 / total as f32;
        let x0 = 1.0 + i as f32 * largura;
        let topo = 14.5 - 12.5 * (i + 1) as f32 / total as f32;
        Poligono(vec![(x0, 14.5), (x0 + largura - 1.0, 14.5), (x0 + largura - 1.0, topo), (x0, topo)],
            if i < cheias { AZUL } else { CINZA_CLARO })
    }).collect()
}

/// Círculo com `quartos` de 4 cheios, como o Excel ("5 quartos").
fn quartos(quartos: usize) -> Vec<Forma> {
    let mut v = vec![Circulo(8.0, 8.0, 6.5, PRETO), Circulo(8.0, 8.0, 5.3, BRANCO)];
    if quartos > 0 {
        let fim = std::f32::consts::FRAC_PI_2 * quartos as f32;
        let mut p = vec![(8.0, 8.0)];
        for k in 0..=16 {
            let a = fim * k as f32 / 16.0 - std::f32::consts::FRAC_PI_2;
            p.push((8.0 + 5.3 * a.cos(), 8.0 + 5.3 * a.sin()));
        }
        v.push(Poligono(p, PRETO));
    }
    v
}

fn estrela(cor: &'static str) -> Vec<Forma> {
    let p = (0..10).map(|k| {
        let a = std::f32::consts::PI * k as f32 / 5.0 - std::f32::consts::FRAC_PI_2;
        let r = if k % 2 == 0 { 7.0 } else { 3.0 };
        (8.0 + r * a.cos(), 8.4 + r * a.sin())
    }).collect();
    vec![Poligono(p, cor)]
}

fn caixas(cheias: usize) -> Vec<Forma> {
    [(1.5, 1.5), (8.5, 1.5), (1.5, 8.5), (8.5, 8.5)].into_iter().enumerate().map(|(i, (x, y))| {
        Poligono(vec![(x, y), (x + 6.0, y), (x + 6.0, y + 6.0), (x, y + 6.0)], if i < cheias { AZUL } else { CINZA_CLARO })
    }).collect()
}

fn formas(set: &str, i: usize) -> Vec<Forma> {
    let n = icones_do_conjunto(set);
    let i = i.min(n - 1);
    let circulo = |cor| vec![Circulo(8.0, 8.0, 6.5, cor)];
    let escolher = |cores: &[&'static str]| cores[i.min(cores.len() - 1)];
    match set {
        "3Arrows" | "3ArrowsGray" | "4Arrows" | "4ArrowsGray" | "5Arrows" | "5ArrowsGray" => {
            let graus: &[f32] = match n { 3 => &[180.0, 90.0, 0.0], 4 => &[180.0, 135.0, 45.0, 0.0], _ => &[180.0, 135.0, 90.0, 45.0, 0.0] };
            let cor = if set.ends_with("Gray") { CINZA } else if i == 0 { VERMELHO } else if i == n - 1 { VERDE } else { AMARELO };
            seta(graus[i], cor)
        }
        "4TrafficLights" => circulo(escolher(&[PRETO, VERMELHO, AMARELO, VERDE])),
        "4RedToBlack" => circulo(escolher(&[PRETO, CINZA, ROSA, VERMELHO])),
        "3Signs" => match i {
            0 => vec![Poligono(vec![(8.0, 1.5), (14.5, 8.0), (8.0, 14.5), (1.5, 8.0)], VERMELHO)],
            1 => vec![Poligono(vec![(8.0, 2.0), (14.5, 14.0), (1.5, 14.0)], AMARELO)],
            _ => circulo(VERDE),
        },
        "3Symbols" => {
            let cor = escolher(&[VERMELHO, AMARELO, VERDE]);
            let mut v = circulo(cor);
            v.extend(match i { 0 => xis(BRANCO), 1 => exclamacao(BRANCO), _ => vec![visto(BRANCO)] });
            v
        }
        "3Symbols2" => match i { 0 => xis(VERMELHO), 1 => exclamacao(AMARELO), _ => vec![visto(VERDE)] },
        "3Flags" => vec![
            Linha(vec![(3.5, 2.0), (3.5, 15.0)], 1.5, PRETO),
            Poligono(vec![(4.0, 2.5), (14.0, 5.8), (4.0, 9.0)], escolher(&[VERMELHO, AMARELO, VERDE])),
        ],
        "4Rating" => barras(i + 1, 4),
        "5Rating" => barras(i, 4),
        "5Quarters" => quartos(i),
        "3Stars" => estrela(escolher(&[CINZA_CLARO, "#f8d98a", OURO])),
        "3Triangles" => match i {
            0 => vec![Poligono(vec![(2.0, 4.0), (14.0, 4.0), (8.0, 13.0)], VERMELHO)],
            1 => vec![Linha(vec![(3.0, 8.0), (13.0, 8.0)], 3.0, AMARELO)],
            _ => vec![Poligono(vec![(8.0, 3.0), (14.0, 12.0), (2.0, 12.0)], VERDE)],
        },
        "5Boxes" => caixas(i),
        // Semáforo e qualquer conjunto desconhecido: círculos do vermelho ao verde.
        _ => circulo(if i == 0 { VERMELHO } else if i == n - 1 { VERDE } else { AMARELO }),
    }
}

fn cor(hex: &str) -> Color {
    let n = u32::from_str_radix(hex.trim_start_matches('#'), 16).unwrap_or(0);
    Color::rgb8((n >> 16) as u8, (n >> 8) as u8, n as u8)
}

/// Desenha o ícone com o canto em (`x`, `y`) e lado `lado`.
pub fn desenhar(f: &mut Frame, set: &str, i: usize, x: f32, y: f32, lado: f32) {
    let s = lado / 16.0;
    let p = |(a, b): (f32, f32)| Point::new(x + a * s, y + b * s);
    for forma in formas(set, i) {
        match forma {
            Poligono(pts, c) => {
                let caminho = canvas::Path::new(|b| {
                    b.move_to(p(pts[0]));
                    for &q in &pts[1..] { b.line_to(p(q)); }
                    b.close();
                });
                f.fill(&caminho, cor(c));
            }
            Circulo(cx, cy, r, c) => f.fill(&canvas::Path::circle(p((cx, cy)), r * s), cor(c)),
            Linha(pts, largura, c) => {
                let caminho = canvas::Path::new(|b| {
                    b.move_to(p(pts[0]));
                    for &q in &pts[1..] { b.line_to(p(q)); }
                });
                f.stroke(&caminho, canvas::Stroke::default().with_color(cor(c)).with_width(largura * s)
                    .with_line_cap(canvas::LineCap::Round).with_line_join(canvas::LineJoin::Round));
            }
        }
    }
}

/// O mesmo ícone em SVG (16×16), para a janela de regras.
pub fn svg(set: &str, i: usize) -> String {
    let mut corpo = String::new();
    let pontos = |pts: &[(f32, f32)]| pts.iter().map(|(a, b)| format!("{a:.2},{b:.2}")).collect::<Vec<_>>().join(" ");
    for forma in formas(set, i) {
        corpo.push_str(&match forma {
            Poligono(pts, c) => format!(r#"<polygon points="{}" fill="{c}"/>"#, pontos(&pts)),
            Circulo(cx, cy, r, c) => format!(r#"<circle cx="{cx}" cy="{cy}" r="{r}" fill="{c}"/>"#),
            Linha(pts, w, c) => format!(r#"<polyline points="{}" fill="none" stroke="{c}" stroke-width="{w}" stroke-linecap="round" stroke-linejoin="round"/>"#, pontos(&pts)),
        });
    }
    format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" width="16" height="16">{corpo}</svg>"#)
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn todo_conjunto_tem_um_desenho_por_icone_e_o_svg_le() {
        for (set, _) in CONJUNTOS.iter().chain(&[("3Stars", ""), ("3Triangles", ""), ("5Boxes", ""), ("NoIcons", "")]) {
            for i in 0..icones_do_conjunto(set) {
                assert!(!formas(set, i).is_empty(), "{set} {i}");
                assert!(pelicano::Svg::from_bytes(svg(set, i).as_bytes()).is_some(), "{set} {i}: {}", svg(set, i));
            }
        }
    }
}
