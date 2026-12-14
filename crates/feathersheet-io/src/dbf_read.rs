//! Leitor de `.dbf` (dBase III/IV, FoxPro, Clipper; arquivos do DATASUS), só leitura e sem C (#70).
//!
//! Cabeçalho de 32 bytes, um descritor de 32 bytes por campo até o `0x0D`, e os registros de tamanho fixo
//! (o primeiro byte `*` marca registro apagado). Tipos: C texto, N/F número, D data, L lógico, I inteiro,
//! Y moeda, B/O double (FoxPro), T data e hora (FoxPro), M memo (texto no `.dbt`/`.fpt` ao lado). O `_NullFlags`
//! do FoxPro e os memos binários (G/P) ficam de fora.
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
// shortcut: lê o arquivo (e o memo) inteiro na memória; ler aos pedaços se aparecer DBF maior que a memória.
pub fn ler(caminho: &Path, limite: Option<usize>) -> Result<TabelaDbf, String> {
    if caminho.extension().is_some_and(|e| e.eq_ignore_ascii_case("dbc")) {
        return Err(feathersheet_core::tr!("O .dbc do DATASUS é um DBF comprimido: descompacte para .dbf antes."));
    }
    let bytes = std::fs::read(caminho).map_err(|e| feathersheet_core::trf!("Falha de leitura: {e}"))?;
    let memo = arquivo_de_memo(caminho).and_then(|m| std::fs::read(m).ok());
    com_memo(&bytes, memo.as_deref(), limite)
}

/// O `.dbt`/`.fpt` de mesmo nome na mesma pasta, em qualquer caixa (os do DOS vêm em maiúsculas).
fn arquivo_de_memo(caminho: &Path) -> Option<std::path::PathBuf> {
    let base = caminho.file_stem()?.to_str()?.to_lowercase();
    std::fs::read_dir(caminho.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."))).ok()?
        .flatten().map(|e| e.path())
        .find(|p| p.file_stem().and_then(|s| s.to_str()).is_some_and(|s| s.to_lowercase() == base)
            && p.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("dbt") || e.eq_ignore_ascii_case("fpt")))
}

pub fn de_bytes(b: &[u8], limite: Option<usize>) -> Result<TabelaDbf, String> { com_memo(b, None, limite) }

/// Como `de_bytes`, com o conteúdo do `.dbt`/`.fpt` para as colunas memo (sem ele, ficam vazias).
pub fn com_memo(b: &[u8], memo: Option<&[u8]>, limite: Option<usize>) -> Result<TabelaDbf, String> {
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
        linhas.push(visiveis.iter().map(|c| {
            let v = &reg[c.inicio..c.inicio + c.tamanho];
            if c.tipo == b'M' { memo.map_or(Value::Empty, |m| texto_do_memo(m, v, tabela_de)) } else { valor(c, v, tabela_de) }
        }).collect());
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
        b'M' | b'G' | b'P' => Value::Empty, // o M com o .dbt/.fpt é lido em `texto_do_memo`
        _ => { let t = texto(); if t.is_empty() { Value::Empty } else { Value::Text(t) } }
    }
}

/// O texto do memo apontado pelo campo: número do bloco em ASCII (dBase, FoxPro 2) ou 4 bytes (Visual FoxPro).
/// `.fpt`: tamanho do bloco no cabeçalho (big-endian), bloco com tipo e tamanho. `.dbt` do dBase IV: bloco com
/// `FF FF 08 00` e tamanho; do dBase III: blocos de 512 até o `0x1A`.
fn texto_do_memo(m: &[u8], campo: &[u8], tabela: Option<&'static str>) -> Value {
    let bloco = if campo.len() == 4 { u32::from_le_bytes([campo[0], campo[1], campo[2], campo[3]]) as usize }
        else { std::str::from_utf8(campo).ok().and_then(|t| t.trim().parse().ok()).unwrap_or(0) };
    if bloco == 0 || m.len() < 22 { return Value::Empty; }
    let be = |i: usize| m.get(i..i + 4).map(|x| u32::from_be_bytes([x[0], x[1], x[2], x[3]]) as usize);
    let le = |i: usize| m.get(i..i + 4).map(|x| u32::from_le_bytes([x[0], x[1], x[2], x[3]]) as usize);
    // O .fpt tem o tamanho do bloco nos bytes 6-7; no .dbt esses bytes são zero.
    let fox = u16::from_be_bytes([m[6], m[7]]) as usize;
    let dados = if fox > 0 {
        let ini = bloco.saturating_mul(fox);
        match (be(ini), be(ini + 4)) {
            (Some(1), Some(n)) => m.get(ini + 8..(ini + 8).saturating_add(n)),
            _ => None, // tipo 0 é figura: binário
        }
    } else {
        let tam = match u16::from_le_bytes([m[20], m[21]]) as usize { 0 => 512, t => t };
        let ini = bloco.saturating_mul(tam);
        if m.get(ini..ini + 4) == Some(&[0xFF, 0xFF, 0x08, 0x00]) {
            le(ini + 4).and_then(|n| m.get(ini + 8..ini + n.max(8)))
        } else {
            let ini = bloco.saturating_mul(512);
            m.get(ini..).map(|r| &r[..r.iter().position(|&c| c == 0x1A).unwrap_or(r.len())])
        }
    };
    let t = dados.map(|d| decodificar(d, tabela)).unwrap_or_default();
    let t = t.trim_end().replace("\r\n", "\n");
    if t.is_empty() { Value::Empty } else { Value::Text(t) }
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

    #[test]
    fn memo_do_dbase_iii_iv_e_foxpro() {
        let campos = [("ID", b'N', 2), ("OBS", b'M', 10)];
        let b = dbf(0x03, &campos, &[(b" 1         1", false), (b" 2          ", false), (b" 3         2", false)]);
        // dBase III: blocos de 512, texto até o 0x1A.
        let mut iii = vec![0u8; 512 * 3];
        iii[512..512 + 10].copy_from_slice(b"S\xE3o Paulo\x1A");
        iii[1024..1024 + 9].copy_from_slice(b"a\r\nb\x1A\x1A   ");
        let t = com_memo(&b, Some(&iii), None).unwrap();
        assert_eq!(t.linhas[0][1], Value::texto("São Paulo"));
        assert_eq!(t.linhas[1][1], Value::Empty, "sem bloco");
        assert_eq!(t.linhas[2][1], Value::texto("a\nb"));
        assert_eq!(de_bytes(&b, None).unwrap().linhas[0][1], Value::Empty, "sem o .dbt fica vazio");
        // dBase IV: bloco de 64 no cabeçalho, FF FF 08 00 e o tamanho contando os 8 bytes.
        let mut iv = vec![0u8; 64 * 3];
        iv[20] = 64;
        iv[64..72].copy_from_slice(&[0xFF, 0xFF, 0x08, 0x00, 11, 0, 0, 0]);
        iv[72..75].copy_from_slice(b"abc");
        assert_eq!(com_memo(&b, Some(&iv), None).unwrap().linhas[0][1], Value::texto("abc"));
        // FoxPro: tamanho do bloco nos bytes 6-7 (big-endian), bloco com tipo 1 e tamanho; Visual FoxPro guarda o bloco em 4 bytes.
        let mut fpt = vec![0u8; 64 * 3];
        fpt[7] = 64;
        fpt[64..72].copy_from_slice(&[0, 0, 0, 1, 0, 0, 0, 2]);
        fpt[72..74].copy_from_slice(b"ok");
        fpt[128..136].copy_from_slice(&[0, 0, 0, 0, 0, 0, 0, 2]); // figura: fica de fora
        let vfp = dbf(0x03, &[("OBS", b'M', 4)], &[(&1u32.to_le_bytes(), false), (&2u32.to_le_bytes(), false), (&99u32.to_le_bytes(), false)]);
        let t = com_memo(&vfp, Some(&fpt), None).unwrap();
        assert_eq!(t.linhas.iter().map(|l| l[0].clone()).collect::<Vec<_>>(), [Value::texto("ok"), Value::Empty, Value::Empty]);
    }

    #[test]
    fn acha_o_memo_ao_lado_em_qualquer_caixa() {
        let pasta = std::env::temp_dir().join(format!("fs_dbf_memo_{}", std::process::id()));
        std::fs::create_dir_all(&pasta).unwrap();
        std::fs::write(pasta.join("CLIENTES.DBF"), dbf(0x03, &[("OBS", b'M', 10)], &[(b"         1", false)])).unwrap();
        let mut iii = vec![0u8; 1024];
        iii[512..516].copy_from_slice(b"oi\x1A\x1A");
        std::fs::write(pasta.join("CLIENTES.DBT"), iii).unwrap();
        let t = ler(&pasta.join("CLIENTES.DBF"), None);
        std::fs::remove_dir_all(&pasta).ok();
        assert_eq!(t.unwrap().linhas[0][0], Value::texto("oi"));
    }
}
