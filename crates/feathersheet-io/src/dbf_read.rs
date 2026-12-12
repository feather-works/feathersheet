//! Leitor de `.dbf` (dBase III/IV, FoxPro, Clipper; arquivos do DATASUS), só leitura e sem C (#70).
//!
//! Cabeçalho de 32 bytes, um descritor de 32 bytes por campo até o `0x0D`, e os registros de tamanho fixo
//! (o primeiro byte `*` marca registro apagado). Tipos: C texto, N/F número, D data, L lógico, I inteiro,
//! Y moeda, B/O double (FoxPro), T data e hora (FoxPro). O `_NullFlags` do FoxPro fica de fora.
use feathersheet_core::celulas::values::Value;
use std::path::Path;

/// A tabela lida: nomes das colunas, a letra do tipo de cada uma (`D` data, `T` data e hora…) e as linhas.
#[derive(Debug, Clone, PartialEq)]
pub struct TabelaDbf {
    pub colunas: Vec<String>,
    pub tipos: Vec<char>,
    pub linhas: Vec<Vec<Value>>,
}

struct Campo { nome: String, tipo: u8, inicio: usize, tamanho: usize }

fn erro() -> String { feathersheet_core::tr!("O arquivo DBF está corrompido ou num formato que o FeatherSheet não lê.") }

/// Lê o arquivo; `limite` corta as linhas (prévia do Navegador).
// shortcut: lê o arquivo inteiro na memória e deixa vazia a coluna memo (M, no .dbt/.fpt); ler aos pedaços e o memo quando aparecer pedido.
pub fn ler(caminho: &Path, limite: Option<usize>) -> Result<TabelaDbf, String> {
    if caminho.extension().is_some_and(|e| e.eq_ignore_ascii_case("dbc")) {
        return Err(feathersheet_core::tr!("O .dbc do DATASUS é um DBF comprimido: descompacte para .dbf antes."));
    }
    let bytes = std::fs::read(caminho).map_err(|e| feathersheet_core::trf!("Falha de leitura: {e}"))?;
    de_bytes(&bytes, limite)
}

pub fn de_bytes(b: &[u8], limite: Option<usize>) -> Result<TabelaDbf, String> {
    if b.len() < 33 { return Err(erro()); }
    let u16le = |i: usize| u16::from_le_bytes([b[i], b[i + 1]]) as usize;
    let registros = u32::from_le_bytes([b[4], b[5], b[6], b[7]]) as usize;
    let (cabecalho, tamanho) = (u16le(8), u16le(10));
    if cabecalho < 33 || cabecalho > b.len() || tamanho == 0 { return Err(erro()); }
    let tabela_de = pagina_de_codigo(b[29]);
    let mut campos = Vec::new();
    let mut inicio = 1; // o byte 0 do registro é a marca de apagado
    let mut p = 32;
    while p + 32 <= cabecalho && b[p] != 0x0D {
        let d = &b[p..p + 32];
        let nome: String = d[..11].iter().take_while(|&&c| c != 0).map(|&c| c as char).collect();
        let tamanho_campo = d[16] as usize;
        campos.push(Campo { nome: nome.trim().to_owned(), tipo: d[11].to_ascii_uppercase(), inicio, tamanho: tamanho_campo });
        inicio += tamanho_campo;
        p += 32;
    }
    if campos.is_empty() || inicio > tamanho { return Err(erro()); }
    let visiveis: Vec<&Campo> = campos.iter().filter(|c| c.nome != "_NullFlags").collect();
    let mut linhas = Vec::new();
    for r in 0..registros {
        if limite.is_some_and(|l| linhas.len() >= l) { break; }
        let ini = cabecalho + r * tamanho;
        let Some(reg) = b.get(ini..ini + tamanho) else { break }; // arquivo truncado: fica o que veio
        if reg[0] == b'*' { continue; }
        if reg[0] == 0x1A { break; }
        linhas.push(visiveis.iter().map(|c| valor(c, &reg[c.inicio..c.inicio + c.tamanho], tabela_de)).collect());
    }
    Ok(TabelaDbf {
        colunas: visiveis.iter().map(|c| c.nome.clone()).collect(),
        tipos: visiveis.iter().map(|c| c.tipo as char).collect(),
        linhas,
    })
}

fn valor(c: &Campo, v: &[u8], tabela: Option<&'static str>) -> Value {
    let texto = || decodificar(v, tabela).trim_end().to_owned();
    let ascii = || std::str::from_utf8(v).unwrap_or("").trim().to_owned();
    match c.tipo {
        b'N' | b'F' => {
            let t = ascii();
            if t.is_empty() || t.bytes().all(|x| x == b'*') { Value::Empty }
            else { t.parse::<f64>().map(Value::Number).unwrap_or_else(|_| Value::Text(t)) }
        }
        b'D' => {
            let t = ascii();
            let n = |a: usize, z: usize| t.get(a..z).and_then(|s| s.parse::<i32>().ok());
            match (t.len(), n(0, 4), n(4, 6), n(6, 8)) {
                (8, Some(a), Some(m), Some(d)) if a > 0 && (1..=12).contains(&m) && (1..=31).contains(&d) =>
                    Value::Number(feathersheet_core::funcoes::fn_date::ymd_to_serial(a, m, d)),
                _ => Value::Empty,
            }
        }
        b'L' => match v.first() { Some(b'T' | b't' | b'Y' | b'y') => Value::Bool(true), Some(b'F' | b'f' | b'N' | b'n') => Value::Bool(false), _ => Value::Empty },
        b'I' if v.len() == 4 => Value::Number(i32::from_le_bytes([v[0], v[1], v[2], v[3]]) as f64),
        b'Y' if v.len() == 8 => Value::Number(i64::from_le_bytes(v.try_into().unwrap_or([0; 8])) as f64 / 10_000.0),
        b'B' | b'O' if v.len() == 8 => Value::Number(f64::from_le_bytes(v.try_into().unwrap_or([0; 8]))),
        b'T' if v.len() == 8 => {
            let dia = i32::from_le_bytes([v[0], v[1], v[2], v[3]]);
            let ms = i32::from_le_bytes([v[4], v[5], v[6], v[7]]);
            // Dia juliano; 2415019 é 30/12/1899, o serial 0.
            if dia == 0 { Value::Empty } else { Value::Number((dia - 2_415_019) as f64 + ms as f64 / 86_400_000.0) }
        }
        b'M' | b'G' | b'P' => Value::Empty,
        _ => { let t = texto(); if t.is_empty() { Value::Empty } else { Value::Text(t) } }
    }
}

/// A metade alta (0x80–0xFF) da página de código do byte 29; `None` = UTF-8 se válido, senão Windows-1252.
fn pagina_de_codigo(id: u8) -> Option<&'static str> {
    match id {
        // shortcut: 437 (0x01) lido como 850; as letras acentuadas do português caem nas mesmas posições.
        0x01 | 0x02 | 0x64 => Some(CP850),
        0x03 | 0x57 | 0x58 | 0x59 => Some(CP1252),
        _ => None,
    }
}

static CP850: &str = "ÇüéâäàåçêëèïîìÄÅÉæÆôöòûùÿÖÜø£Ø×ƒáíóúñÑªº¿®¬½¼¡«»░▒▓│┤ÁÂÀ©╣║╗╝¢¥┐└┴┬├─┼ãÃ╚╔╩╦╠═╬¤ðÐÊËÈıÍÎÏ┘┌█▄¦Ì▀ÓßÔÒõÕµþÞÚÛÙýÝ¯´\u{AD}±‗¾¶§÷¸°¨·¹³²■\u{A0}";
static CP1252: &str = "€\u{81}‚ƒ„…†‡ˆ‰Š‹Œ\u{8D}Ž\u{8F}\u{90}‘’“”•–—˜™š›œ\u{9D}žŸ\u{A0}¡¢£¤¥¦§¨©ª«¬\u{AD}®¯°±²³´µ¶·¸¹º»¼½¾¿ÀÁÂÃÄÅÆÇÈÉÊËÌÍÎÏÐÑÒÓÔÕÖ×ØÙÚÛÜÝÞßàáâãäåæçèéêëìíîïðñòóôõö÷øùúûüýþÿ";

fn decodificar(v: &[u8], tabela: Option<&'static str>) -> String {
    let v = &v[..v.iter().position(|&c| c == 0).unwrap_or(v.len())];
    let tabela = match tabela {
        Some(t) => t,
        None => match std::str::from_utf8(v) { Ok(s) => return s.to_owned(), Err(_) => CP1252 },
    };
    static CARACTERES: std::sync::OnceLock<[Vec<char>; 2]> = std::sync::OnceLock::new();
    let [cp850, cp1252] = CARACTERES.get_or_init(|| [CP850.chars().collect(), CP1252.chars().collect()]);
    let alta = if std::ptr::eq(tabela, CP850) { cp850 } else { cp1252 };
    v.iter().map(|&c| if c < 0x80 { c as char } else { alta[(c - 0x80) as usize] }).collect()
}

#[cfg(test)]
mod testes {
    use super::*;

    /// Um DBF à mão: (nome, tipo, tamanho) e os registros já no tamanho certo.
    fn dbf(id_pagina: u8, campos: &[(&str, u8, u8)], registros: &[(&[u8], bool)]) -> Vec<u8> {
        let tamanho: usize = 1 + campos.iter().map(|c| c.2 as usize).sum::<usize>();
        let cabecalho = 32 + 32 * campos.len() + 1;
        let mut b = vec![0u8; 32];
        b[0] = 0x03;
        b[4..8].copy_from_slice(&(registros.len() as u32).to_le_bytes());
        b[8..10].copy_from_slice(&(cabecalho as u16).to_le_bytes());
        b[10..12].copy_from_slice(&(tamanho as u16).to_le_bytes());
        b[29] = id_pagina;
        for (nome, tipo, t) in campos {
            let mut d = [0u8; 32];
            d[..nome.len()].copy_from_slice(nome.as_bytes());
            d[11] = *tipo;
            d[16] = *t;
            b.extend_from_slice(&d);
        }
        b.push(0x0D);
        for (r, apagado) in registros {
            b.push(if *apagado { b'*' } else { b' ' });
            b.extend_from_slice(r);
        }
        b.push(0x1A);
        b
    }

    #[test]
    fn le_texto_numero_data_logico_e_pula_apagado() {
        let campos = [("NOME", b'C', 6), ("VALOR", b'N', 6), ("DT", b'D', 8), ("OK", b'L', 1)];
        // "João" em cp850: o 'ã' é 0xC6.
        let r1: &[u8] = b"Jo\xC6o    12.520261211T";
        let r2: &[u8] = b"Apag       120260101F";
        let r3: &[u8] = b"Ana         19991231?";
        let r4: &[u8] = b"Bia        7        T";
        let b = dbf(0x02, &campos, &[(r1, false), (r2, true), (r3, false), (r4, false)]);
        let t = de_bytes(&b, None).unwrap();
        assert_eq!(t.colunas, ["NOME", "VALOR", "DT", "OK"]);
        assert_eq!(t.tipos, ['C', 'N', 'D', 'L']);
        assert_eq!(t.linhas.len(), 3, "o apagado fica de fora");
        let serial = feathersheet_core::funcoes::fn_date::ymd_to_serial(2026, 12, 11);
        assert_eq!(t.linhas[0], vec![Value::texto("João"), Value::Number(12.5), Value::Number(serial), Value::Bool(true)]);
        assert_eq!(t.linhas[1][1], Value::Empty);
        assert_eq!(t.linhas[1][3], Value::Empty, "? é lógico sem valor");
        assert_eq!(t.linhas[2][2], Value::Empty, "data em branco");
        assert_eq!(de_bytes(&b, Some(1)).unwrap().linhas.len(), 1);
    }

    #[test]
    fn pagina_1252_utf8_e_lixo() {
        let b = dbf(0x03, &[("C", b'C', 4)], &[(b"S\xE3o ", false)]);
        assert_eq!(de_bytes(&b, None).unwrap().linhas[0][0], Value::texto("São"));
        let b = dbf(0x00, &[("C", b'C', 5)], &[("São ".as_bytes(), false)]);
        assert_eq!(de_bytes(&b, None).unwrap().linhas[0][0], Value::texto("São"));
        assert!(de_bytes(b"nada", None).is_err());
        let mut truncado = dbf(0x00, &[("C", b'C', 2)], &[(b"ab", false), (b"cd", false)]);
        truncado.truncate(truncado.len() - 4);
        assert_eq!(de_bytes(&truncado, None).unwrap().linhas.len(), 1, "o que veio inteiro fica");
        assert_eq!(CP850.chars().count(), 128);
        assert_eq!(CP1252.chars().count(), 128);
    }
}
