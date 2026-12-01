//! Os cenários (Dados → Teste de hipóteses → Gerenciador de cenários) guardados na aba: o JSON de
//! `Sheet::ce` e as células variáveis escritas como no Excel ("B3;B4", "B3:B5"). O motor aplica e
//! resume (`feathersheet_core::operacoes::cenarios`); aqui fica o formato, que a tela e o MCP usam.
use feathersheet_core::celulas::refs::{parse_cell_ref, parse_range_ref};
use feathersheet_core::operacoes::cenarios::{Cenario, MAX_CELULAS};
use feathersheet_core::planilha::sheet::Sheet;
use feathersheet_core::trf;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CenarioSalvo {
    pub nome: String,
    pub celulas: Vec<String>,
    pub valores: Vec<String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub comentario: String,
}

/// "B3;B4", "B3:B5" ou "B3, C3" viram a lista de endereços (até 32, como o Excel).
pub fn ler_celulas(texto: &str) -> Result<Vec<(u32, u32)>, String> {
    let mut saida = Vec::new();
    for parte in texto.split([';', ',', ' ']).map(str::trim).filter(|p| !p.is_empty()) {
        let parte = parte.replace('$', "").to_uppercase();
        if let Some(p) = parse_cell_ref(&parte) {
            if !saida.contains(&p) { saida.push(p); }
        } else if let Some(r) = parse_range_ref(&parte) {
            let r = r.normalized();
            for l in r.r0..=r.r1 {
                for c in r.c0..=r.c1 {
                    if saida.len() > MAX_CELULAS { break; }
                    if !saida.contains(&(l, c)) { saida.push((l, c)); }
                }
            }
        } else {
            return Err(trf!("\"{parte}\" não é uma célula nem um intervalo."));
        }
    }
    if saida.len() > MAX_CELULAS {
        return Err(trf!("Um cenário aceita até {MAX_CELULAS} células variáveis."));
    }
    Ok(saida)
}

/// Os cenários da aba (JSON estragado = nenhum).
pub fn ler(sheet: &Sheet) -> Vec<CenarioSalvo> {
    sheet.ce.as_deref().and_then(|j| serde_json::from_str(j).ok()).unwrap_or_default()
}

/// Guarda a lista na aba (vazia apaga).
pub fn gravar(sheet: &mut Sheet, lista: &[CenarioSalvo]) {
    sheet.ce = (!lista.is_empty()).then(|| serde_json::to_string(lista).unwrap_or_default());
}

/// Cenário salvo → o que o motor entende (endereços já conferidos).
pub fn converter(c: &CenarioSalvo) -> Result<Cenario, String> {
    let celulas = ler_celulas(&c.celulas.join(";")).map_err(|m| trf!("Cenário \"{}\": {m}", c.nome))?;
    Ok(Cenario { nome: c.nome.clone(), valores: celulas.into_iter().zip(c.valores.iter().cloned()).collect() })
}
