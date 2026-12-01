//! A linha de tendência (`<c:trendline>`) e as barras de erro (`<c:errBars>`) de uma série entre o `.xlsx` e o modelo do painel
//! (`feather_charts::analitico::Tendencia`). Antes ela existia só no app e sumia ao salvar.
// shortcut: o nome (`c:name`), a cor/espessura próprias e a barra de erro em X da dispersão não vão nem voltam; gravar se pedirem.

use crate::xlsx_read::xml::XmlNode;
use feather_charts::analitico::{BarrasErro, DirecaoErro, QuantiaErro, Tendencia, TipoTendencia};

/// O XML da tendência, na ordem do esquema (tipo, ordem/período, avançar, recuar, R², equação).
pub fn xml(t: &Tendencia) -> String {
    let tipo = match t.tipo {
        TipoTendencia::Linear => "linear",
        TipoTendencia::Exponencial => "exp",
        TipoTendencia::Logaritmica => "log",
        TipoTendencia::Polinomial => "poly",
        TipoTendencia::Potencia => "power",
        TipoTendencia::MediaMovel => "movingAvg",
    };
    let mut o = format!("<c:trendline><c:trendlineType val=\"{tipo}\"/>");
    match t.tipo {
        TipoTendencia::Polinomial => o.push_str(&format!("<c:order val=\"{}\"/>", t.grau.clamp(2, 6))),
        TipoTendencia::MediaMovel => o.push_str(&format!("<c:period val=\"{}\"/>", t.periodo.max(2))),
        _ => {}
    }
    if t.avancar > 0.0 { o.push_str(&format!("<c:forward val=\"{}\"/>", t.avancar)); }
    if t.recuar > 0.0 { o.push_str(&format!("<c:backward val=\"{}\"/>", t.recuar)); }
    // Média móvel não tem equação nem R² no Excel.
    if t.tipo != TipoTendencia::MediaMovel {
        o.push_str(&format!("<c:dispRSqr val=\"{}\"/><c:dispEq val=\"{}\"/>", u8::from(t.mostrar_r2), u8::from(t.mostrar_equacao)));
    }
    o.push_str("</c:trendline>");
    o
}

/// A tendência de um `<c:trendline>`; tipo desconhecido não entra.
pub fn ler(no: &XmlNode) -> Option<Tendencia> {
    let val = |nome: &str| no.child(nome).and_then(|c| c.attr("val"));
    let num = |nome: &str| val(nome).and_then(|v| v.parse::<f64>().ok());
    let sim = |nome: &str| matches!(val(nome), Some("1") | Some("true"));
    let tipo = match val("trendlineType")? {
        "linear" => TipoTendencia::Linear,
        "exp" => TipoTendencia::Exponencial,
        "log" => TipoTendencia::Logaritmica,
        "poly" => TipoTendencia::Polinomial,
        "power" => TipoTendencia::Potencia,
        "movingAvg" => TipoTendencia::MediaMovel,
        _ => return None,
    };
    Some(Tendencia {
        tipo,
        grau: num("order").map_or(2, |g| g.clamp(2.0, 6.0) as u8),
        periodo: num("period").map_or(2, |p| p.clamp(2.0, 255.0) as u8),
        avancar: num("forward").unwrap_or(0.0).max(0.0),
        recuar: num("backward").unwrap_or(0.0).max(0.0),
        mostrar_equacao: sim("dispEq"),
        mostrar_r2: sim("dispRSqr"),
        ..Tendencia::default()
    })
}

/// As barras de erro (`<c:errBars>`); `dispersao` põe o `errDir` em Y, como o Excel.
pub fn barras_xml(b: &BarrasErro, dispersao: bool) -> String {
    let dir = match b.direcao { DirecaoErro::Ambas => "both", DirecaoErro::Mais => "plus", DirecaoErro::Menos => "minus" };
    let (tipo, val) = match b.quantia {
        QuantiaErro::Fixo(v) => ("fixedVal", Some(v)),
        QuantiaErro::Percentual(v) => ("percentage", Some(v)),
        QuantiaErro::DesvioPadrao(v) => ("stdDev", Some(v)),
        QuantiaErro::ErroPadrao => ("stdErr", None),
    };
    let mut o = String::from("<c:errBars>");
    if dispersao { o.push_str("<c:errDir val=\"y\"/>"); }
    o.push_str(&format!("<c:errBarType val=\"{dir}\"/><c:errValType val=\"{tipo}\"/><c:noEndCap val=\"{}\"/>", u8::from(b.sem_ponta)));
    if let Some(v) = val { o.push_str(&format!("<c:val val=\"{v}\"/>")); }
    o.push_str("</c:errBars>");
    o
}

/// As barras de um `<c:errBars>`; a de X da dispersão e o tipo "personalizado" (`cust`) ficam de fora.
pub fn ler_barras(no: &XmlNode) -> Option<BarrasErro> {
    let val = |nome: &str| no.child(nome).and_then(|c| c.attr("val"));
    if val("errDir") == Some("x") { return None; }
    let v = val("val").and_then(|v| v.parse::<f64>().ok());
    let quantia = match val("errValType").unwrap_or("fixedVal") {
        "fixedVal" => QuantiaErro::Fixo(v.unwrap_or(0.1)),
        "percentage" => QuantiaErro::Percentual(v.unwrap_or(5.0)),
        "stdDev" => QuantiaErro::DesvioPadrao(v.unwrap_or(1.0)),
        "stdErr" => QuantiaErro::ErroPadrao,
        _ => return None,
    };
    let direcao = match val("errBarType").unwrap_or("both") { "plus" => DirecaoErro::Mais, "minus" => DirecaoErro::Menos, _ => DirecaoErro::Ambas };
    Some(BarrasErro { quantia, direcao, sem_ponta: matches!(val("noEndCap"), Some("1") | Some("true")), ..BarrasErro::default() })
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn tendencia_vai_e_volta() {
        for t in [
            Tendencia { tipo: TipoTendencia::Polinomial, grau: 3, avancar: 2.0, mostrar_equacao: true, mostrar_r2: true, ..Tendencia::default() },
            Tendencia { tipo: TipoTendencia::MediaMovel, periodo: 4, ..Tendencia::default() },
            Tendencia::default(),
        ] {
            let x = xml(&t);
            let no = crate::xlsx_read::xml::parse_xml(&x).unwrap();
            assert_eq!(ler(&no).as_ref(), Some(&t), "{x}");
        }
        for b in [
            BarrasErro { quantia: QuantiaErro::Percentual(10.0), direcao: DirecaoErro::Mais, sem_ponta: true, ..BarrasErro::default() },
            BarrasErro { quantia: QuantiaErro::ErroPadrao, ..BarrasErro::default() },
        ] {
            let x = barras_xml(&b, true);
            let no = crate::xlsx_read::xml::parse_xml(&x).unwrap();
            assert_eq!(ler_barras(&no).as_ref(), Some(&b), "{x}");
        }
    }
}
