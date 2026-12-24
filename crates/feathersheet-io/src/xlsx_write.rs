//! Exportar a pasta para `.xlsx` e uma aba para CSV/TSV, lendo direto da
//! `Workbook` do Rust.
//!
//! Tradução do `exportXlsx` do `io/xlsx.ts` (e do laço de CSV do
//! `App.exportar`). Lá a pasta do Rust era lida pelo `toJSON`: cada célula
//! atravessava a ponte como objeto, com o texto e o estilo, só para ser
//! escrita em XML e voltar ao disco — o contrário da regra 13 do `CLAUDE.md`.
//!
//! **Portar é traduzir, não melhorar.** O arquivo sai igual ao do
//! TypeScript, com os mesmos limites de lá:
//!
//! - só o estilo **direto** da célula vai (o de coluna, linha e aba não);
//! - o link sai do estilo e vai para `<hyperlinks>`, nas relações da aba;
//! - só a primeira tabela da aba vira `<autoFilter>` (com cor, 10 primeiros,
//!   período de data, lista e a ordenação: ver `xlsx_write_autofiltro`);
//! - todo nome definido aponta para a **primeira** aba (o nome guarda só o
//!   retângulo, não a aba);
//! - gráficos e painel congelado não vão (a
//!   validação de dados vai: ver [`validacoes_xml`]).
//!   A formatação condicional vai: ver `xlsx_write_condicional`.
//! - a tabela dinâmica vai como definição de verdade (cache + tabela, o
//!   Excel atualiza ao abrir), além do resultado nas células: ver
//!   `xlsx_write_dinamica`.
//!
//! Duas diferenças, as duas para não perder o arquivo inteiro por uma
//! célula: fórmula que o tokenizador recusa vai como está (no TypeScript o
//! `tokenize` lançava e a exportação toda falhava), e dois estilos iguais com
//! campos em ordem diferente viram um `xf` só (lá a chave era o
//! `JSON.stringify`, que depende da ordem).
//!
//! O trabalho é dividido em dois: [`montar_partes`] lê a pasta e escreve os
//! XML (precisa dela, e portanto da ponte); [`crate::zip_write::zipar`]
//! comprime, e pode rodar depois de soltá-la.

use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;

use feathersheet_core::celulas::estilo_parcial::{Campo, EstiloParcial};
use feathersheet_core::formula::formula_pattern::{expand_pattern, pattern_of, pedacos, Pedaco};
use feathersheet_core::formula::formula_text::quote_sheet;
use feathersheet_core::funcoes::functions::canonical;
use feathersheet_core::celulas::input::parse_literal;
use feathersheet_core::celulas::number::to_js_string;
use feathersheet_core::celulas::refs::{cell_name, col_name, key, key_col, key_row, CellKey};
use feathersheet_core::planilha::data_table::Cru;
use feathersheet_core::planilha::sheet::edicao::{formato_do_literal, implied_format};
use feathersheet_core::planilha::sheet::Sheet;
use feathersheet_core::celulas::style::{format_number, NumberFormat};
use feathersheet_core::formula::tokenizer::{tokenize, TokenType};
use feathersheet_core::celulas::values::{to_text, Value};
use feathersheet_core::planilha::workbook::Workbook;

use crate::zip_write::zipar;

// ============================================================== XML

/// `escapeXml` do `io/xlsx.ts`, com o mesmo descarte de caractere de
/// controle (inválido em XML 1.0).
pub fn escape_xml(texto: &str) -> String {
    let mut out = String::with_capacity(texto.len());
    escrever_escapado(&mut out, texto);
    out
}

fn escrever_escapado(out: &mut String, texto: &str) {
    for ch in texto.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            c if c < ' ' && c != '\t' && c != '\n' && c != '\r' => {}
            '\u{FFFE}' | '\u{FFFF}' => {}
            c => out.push(c),
        }
    }
}

/// Texto de célula como o Excel grava: caractere de controle vira `_xHHHH_` (o XML 1.0 não o aceita) e um
/// `_xHHHH_` literal ganha `_x005F` na frente, senão a leitura o decodifica (o inverso do `xlsx_read/sheet.rs`).
fn escrever_texto_celula(out: &mut String, texto: &str) {
    let parece_escape = |s: &[u8]| s.len() >= 7 && s.starts_with(b"_x") && s[2..6].iter().all(u8::is_ascii_hexdigit) && s[6] == b'_';
    for (i, ch) in texto.char_indices() {
        match ch {
            '_' if parece_escape(&texto.as_bytes()[i..]) => out.push_str("_x005F_"),
            c if (c < ' ' && c != '\t' && c != '\n') || c == '\u{FFFE}' || c == '\u{FFFF}' => { let _ = write!(out, "_x{:04X}_", c as u32); }
            _ => escrever_escapado(out, &texto[i..i + ch.len_utf8()]),
        }
    }
}

/// A referência A1 escrita direto em `out`, sem montar `String` — é o
/// mesmo que o [`cell_name`], uma vez por célula de milhões.
fn escrever_ref(out: &mut String, row: u32, col: u32) {
    escrever_coluna(out, col);
    let _ = write!(out, "{}", row + 1);
}

/// A letra da coluna (`col_name`) escrita direto em `out`.
fn escrever_coluna(out: &mut String, col: u32) {
    let mut letras = [0u8; 8];
    let mut i = letras.len();
    let mut c = col + 1;
    while c > 0 {
        c -= 1;
        i -= 1;
        letras[i] = b'A' + (c % 26) as u8;
        c /= 26;
    }
    out.push_str(std::str::from_utf8(&letras[i..]).expect("só letras ASCII"));
}

// ============================================================== fórmulas

/// `Tabela1[@Preço]` / `[@[Preço unit]]` (como se digita) → `Tabela1[[#This Row],[Preço]]`, a forma que o Excel
/// grava no arquivo (o `@` é só da tela). Sem o nome da tabela fica sem: a gramática da ISO 29500 permite.
fn esta_linha_para_excel(texto: &str) -> std::borrow::Cow<'_, str> {
    let Some(arroba) = texto.find("[@") else { return texto.into() };
    let Some(coluna) = texto[arroba + 2..].strip_suffix(']') else { return texto.into() };
    let coluna = coluna.strip_prefix('[').and_then(|c| c.strip_suffix(']')).unwrap_or(coluna);
    format!("{}[[#This Row],[{coluna}]]", &texto[..arroba]).into()
}

/// `formulaToExcel`: `=SOMA(A1:A3;2,5)` -> `SUM(A1:A3,2.5)`, sem o `=`.
///
/// Dentro de `{}` a pontuação já é a mesma dos dois lados (`;` muda de
/// linha), e a mesma linha é `\` aqui e `,` lá.
pub fn formula_to_excel(raw: &str) -> String {
    let src = raw.strip_prefix('=').unwrap_or(raw);
    let Ok(tokens) = tokenize(src) else {
        // Ver a nota de topo: o TypeScript derrubava a exportação inteira.
        return src.to_string();
    };
    // A posição do token é em caracteres, não em bytes.
    let chars: Vec<char> = src.chars().collect();
    let mut out = String::with_capacity(src.len() + 8);
    let mut chaves = 0i32;

    let mut params = crate::xlsx_write_futuras::Parametros::default();
    let mut ultimo_ident: Option<String> = None;
    // `@x` só existe na tela: o arquivo guarda `_xlfn.SINGLE(x)`. Os índices dos tokens onde fecha cada um.
    let mut fechar_single: Vec<usize> = Vec::new();
    for (ti, t) in tokens.iter().enumerate() {
        if t.kind == TokenType::Op && t.text == "@" {
            if let Some(fim) = fim_do_operando(&tokens, ti + 1) {
                out.push_str("_xlfn.SINGLE(");
                fechar_single.push(fim);
                continue;
            }
        }
        // O `#` de `A1#` já saiu dentro do `ANCHORARRAY(…)` da referência.
        if t.kind == TokenType::Op && t.text == "#" && ti > 0 && tokens[ti - 1].kind == TokenType::Ref {
            while fechar_single.last() == Some(&ti) { fechar_single.pop(); out.push(')'); }
            continue;
        }
        let seguinte = tokens.get(ti + 1).map(|x| x.kind);
        let anterior_ident = ultimo_ident.take();
        // O tokenizador engole o espaço em branco; sem devolvê-lo,
        // `=SOMA(A1; B1)` voltaria do Excel grudado.
        let pos = t.pos.min(chars.len());
        let mut folga = 0;
        while folga < pos && chars[pos - 1 - folga].is_whitespace() {
            folga += 1;
        }
        out.extend(&chars[pos - folga..pos]);

        match t.kind {
            TokenType::Num => {
                let n = t.value.or_else(|| t.text.replacen(',', ".", 1).parse::<f64>().ok());
                out.push_str(&n.map(to_js_string).unwrap_or_else(|| "NaN".to_string()));
            }
            TokenType::Str => {
                out.push('"');
                out.push_str(&t.text.replace('"', "\"\""));
                out.push('"');
            }
            // Literal de erro digitado na língua (`#N/D`, `#VALOR!`): o arquivo só aceita o código em inglês.
            TokenType::Ident if t.text.starts_with('#') && feathersheet_core::ErrorCode::from_code(&t.text).is_some() => {
                out.push_str(feathersheet_core::ErrorCode::from_code(&t.text).map(|e| e.as_str()).unwrap_or_default());
            }
            // `'São Paulo'!A:A` e `'São Paulo'!Nome`: o tokenizador entrega como nome e já sem as aspas da aba.
            // Com colchete no alvo é tabela (`Vendas[Oba!]`), onde o `!` faz parte do nome da coluna.
            TokenType::Ident if seguinte != Some(TokenType::LParen)
                && t.text.rsplit_once('!').is_some_and(|(aba, alvo)| !aba.is_empty() && !aba.starts_with('\'') && !alvo.is_empty() && !alvo.contains(['[', ']'])) => {
                out.push_str(&ref_to_excel(&t.text));
            }
            TokenType::Ident => {
                let nome = canonical(&t.text).or_else(|| fora_do_motor(&t.text)).unwrap_or(&t.text);
                if seguinte == Some(TokenType::LParen) {
                    FUNCOES_USADAS.with(|f| if let Some(lista) = f.borrow_mut().as_mut() {
                        lista.insert(nome.to_uppercase());
                    });
                    if let Some(p) = crate::xlsx_write_futuras::prefixo(nome) {
                        out.push_str(p);
                    }
                    ultimo_ident = Some(nome.to_string());
                    out.push_str(nome);
                } else {
                    if params.declara(&t.text, seguinte == Some(TokenType::Comma)) || params.conhecido(&t.text) {
                        out.push_str("_xlpm.");
                    }
                    // Sem parêntese é nome definido ou parâmetro: só VERDADEIRO/FALSO se traduzem.
                    // Antes um nome "Taxa" saía como RATE (a função TAXA) e a fórmula virava #NOME?.
                    let constante = matches!(nome, "TRUE" | "FALSE");
                    if constante { out.push_str(nome) } else { out.push_str(&esta_linha_para_excel(&t.text)) }
                }
            }
            TokenType::LParen => {
                params.abre(anterior_ident.as_deref());
                out.push_str(&t.text);
            }
            TokenType::RParen => {
                params.fecha();
                out.push_str(&t.text);
            }
            // `A1#` só existe na tela: o arquivo guarda `_xlfn.ANCHORARRAY(A1)`.
            TokenType::Ref if tokens.get(ti + 1).is_some_and(|x| x.kind == TokenType::Op && x.text == "#") => {
                out.push_str("_xlfn.ANCHORARRAY(");
                out.push_str(&ref_to_excel(&t.text));
                out.push(')');
            }
            TokenType::Ref => out.push_str(&ref_to_excel(&t.text)),
            TokenType::Comma => {
                params.virgula();
                out.push(if chaves == 0 { ',' } else if t.text == ";" { ';' } else { ',' });
            }
            TokenType::LBrace => {
                chaves += 1;
                out.push('{');
            }
            TokenType::RBrace => {
                chaves -= 1;
                out.push('}');
            }
            TokenType::Eof => {}
            _ => out.push_str(&t.text),
        }
        while fechar_single.last() == Some(&ti) {
            fechar_single.pop();
            out.push(')');
        }
    }
    out
}

/// O último token do operando que começa em `i` (o que o `@` pega): referência ou intervalo (com o `#`), nome, ou
/// chamada com os parênteses. `None` se não é nenhum desses.
fn fim_do_operando(tokens: &[feathersheet_core::formula::tokenizer::Token], i: usize) -> Option<usize> {
    let t = tokens.get(i)?;
    let mut fim = match t.kind {
        TokenType::Ref => {
            let mut f = i;
            while tokens.get(f + 1).is_some_and(|x| x.kind == TokenType::Colon)
                && tokens.get(f + 2).is_some_and(|x| x.kind == TokenType::Ref) { f += 2; }
            f
        }
        TokenType::Ident if tokens.get(i + 1).is_some_and(|x| x.kind == TokenType::LParen) => {
            let mut nivel = 0i32;
            (i + 1..tokens.len()).find(|&k| {
                match tokens[k].kind { TokenType::LParen => nivel += 1, TokenType::RParen => nivel -= 1, _ => {} }
                nivel == 0
            })?
        }
        TokenType::Ident => i,
        _ => return None,
    };
    if tokens.get(fim + 1).is_some_and(|x| x.kind == TokenType::Op && x.text == "#") { fim += 1; }
    Some(fim)
}

/// Funções que o motor não tem, mas que aparecem em fórmula guardada fora da
/// célula: o `INDIRETO` da lista dependente (`Regra::Formula`) é resolvido à
/// parte pelo `planilha::lista_validacao` e não está no `canonical`.
fn fora_do_motor(nome: &str) -> Option<&'static str> {
    match nome.to_uppercase().as_str() {
        "INDIRETO" => Some("INDIRECT"),
        _ => None,
    }
}

/// O tokenizador tira as aspas do nome da aba; aqui elas voltam se precisam.
fn ref_to_excel(texto: &str) -> String {
    match texto.rfind('!') {
        Some(i) => {
            let aba = &texto[..i];
            // Outro arquivo: o Excel quer `[N]Aba`, com N o livro em `externalReferences`.
            let externa = feathersheet_core::planilha::vinculo::separar(aba)
                .and_then(|(arquivo, nome)| crate::xlsx_write_vinculos::numero(&arquivo).map(|n| format!("[{n}]{nome}")));
            format!("{}!{}", quote_sheet(externa.as_deref().unwrap_or(aba)), &texto[i + 1..])
        }
        None => texto.to_string(),
    }
}

// ============================================================== estilo

/// O campo de estilo como o JavaScript o veria num `if (s.campo)`.
fn verdadeiro(c: Option<&Campo>) -> bool {
    match c {
        Some(Campo::Logico(b)) => *b,
        Some(Campo::Numero(n)) => *n != 0.0 && !n.is_nan(),
        Some(Campo::Texto(t)) => !t.is_empty(),
        Some(Campo::Objeto(_)) => true,
        Some(Campo::Nulo) | None => false,
    }
}

fn texto(e: &BTreeMap<String, Campo>, k: &str) -> Option<String> {
    match e.get(k) {
        Some(Campo::Texto(t)) => Some(t.clone()),
        _ => None,
    }
}

fn numero(e: &BTreeMap<String, Campo>, k: &str) -> Option<f64> {
    match e.get(k) {
        Some(Campo::Numero(n)) => Some(*n),
        _ => None,
    }
}

/// `Math.round(n * 100) / 100`, com o arredondamento do JavaScript (metade
/// para cima, rumo a +∞).
fn arredondar(n: f64) -> f64 {
    (n * 100.0 + 0.5).floor() / 100.0
}

fn codigo_do_formato(f: &str) -> Option<&'static str> {
    Some(match f {
        "number" => "#,##0.00",
        "integer" => "#,##0",
        "currency" => "\"R$\" #,##0.00",
        "scientific" => "0.00E+00",
        "accounting" => "_(\"R$\"* #,##0.00_);_(\"R$\"* \\(#,##0.00\\);_(\"R$\"* \"-\"??_)",
        "duration" => "[h]:mm:ss",
        "percent" => "0.00%",
        "date" => "dd/mm/yyyy",
        "datetime" => "dd/mm/yyyy hh:mm:ss",
        "time" => "hh:mm:ss",
        "text" => "@",
        _ => return None,
    })
}

fn zeros(casas: f64) -> String {
    "0".repeat(casas.max(0.0) as usize)
}

/// `formatCodeFor`: o código do Excel com as casas decimais que a célula pede.
fn codigo_para(estilo: &EstiloParcial, implicito: Option<&str>) -> Option<String> {
    // Formato personalizado: volta ao arquivo como veio, só com os nomes de
    // cor em inglês (`[Vermelho]` → `[Red]`), que é o que o Excel lê.
    if let Some(Campo::Texto(codigo)) = estilo.get("numFmt") {
        if !codigo.is_empty() {
            return Some(feathersheet_core::celulas::formato_personalizado::para_xlsx(codigo));
        }
    }
    let formato = match estilo.get("format") {
        Some(Campo::Texto(f)) => Some(f.as_str()),
        _ => implicito,
    };
    let casas = numero(estilo, "decimals");
    let Some(formato) = formato.filter(|f| *f != "auto") else {
        return casas.map(|d| if d <= 0.0 { "#,##0".to_string() } else { format!("#,##0.{}", zeros(d)) });
    };
    let base = codigo_do_formato(formato);
    let Some(d) = casas else { return base.map(str::to_string) };
    Some(match formato {
        "number" => if d == 0.0 { "#,##0".to_string() } else { format!("#,##0.{}", zeros(d)) },
        "percent" => if d == 0.0 { "0%".to_string() } else { format!("0.{}%", zeros(d)) },
        "currency" => if d == 0.0 { "\"R$\" #,##0".to_string() } else { format!("\"R$\" #,##0.{}", zeros(d)) },
        _ => return base.map(str::to_string),
    })
}

/// `'#ff8800'` -> `'FFFF8800'`.
fn para_argb(css: Option<String>) -> Option<String> {
    let css = css?;
    let hex = css.trim().replacen('#', "", 1);
    let so_hex = !hex.is_empty() && hex.chars().all(|c| c.is_ascii_hexdigit());
    if !so_hex {
        return None;
    }
    match hex.len() {
        6 => Some(format!("FF{}", hex.to_uppercase())),
        3 => Some(format!("FF{}", hex.chars().flat_map(|c| [c, c]).collect::<String>().to_uppercase())),
        8 => Some(hex.to_uppercase()),
        _ => None,
    }
}

/// `'#ff8800'` -> `'FFFF8800'`, para os outros módulos de gravação.
pub(crate) fn para_argb_pub(css: &str) -> Option<String> {
    para_argb(Some(css.to_string()))
}

struct Slot {
    estilo: EstiloParcial,
    num_fmt: Option<String>,
}

/// Junta os estilos iguais numa tabela só. O 0 é sempre o estilo vazio.
struct TabelaDeEstilos {
    indice: HashMap<String, usize>,
    slots: Vec<Slot>,
    /// `<dxf>` da formatação condicional, sem repetir.
    dxfs: Vec<String>,
}

impl TabelaDeEstilos {
    fn nova() -> Self {
        let mut t = TabelaDeEstilos { indice: HashMap::new(), slots: Vec::new(), dxfs: Vec::new() };
        t.indice.insert(format!("{:?}|", EstiloParcial::new()), 0);
        t.slots.push(Slot { estilo: EstiloParcial::new(), num_fmt: None });
        t
    }

    /// O `dxfId` do estilo de uma regra condicional (`None` se não pinta nada).
    fn dxf(&mut self, estilo: &feathersheet_core::operacoes::rules::CondStyle) -> Option<usize> {
        let xml = crate::xlsx_write_condicional::dxf_xml(estilo)?;
        if let Some(i) = self.dxfs.iter().position(|d| *d == xml) {
            return Some(i);
        }
        self.dxfs.push(xml);
        Some(self.dxfs.len() - 1)
    }

    fn add(&mut self, estilo: EstiloParcial, implicito: Option<&str>) -> usize {
        let num_fmt = codigo_para(&estilo, implicito);
        let chave = format!("{:?}|{}", estilo, num_fmt.as_deref().unwrap_or(""));
        if let Some(&i) = self.indice.get(&chave) {
            return i;
        }
        self.slots.push(Slot { estilo, num_fmt });
        let i = self.slots.len() - 1;
        self.indice.insert(chave, i);
        i
    }
}

fn internar(lista: &mut Vec<String>, visto: &mut HashMap<String, usize>, xml: String) -> usize {
    if let Some(&i) = visto.get(&xml) {
        return i;
    }
    lista.push(xml.clone());
    visto.insert(xml, lista.len() - 1);
    lista.len() - 1
}

/// O tamanho da letra em pt a partir dos px inteiros do motor. 10 pt vira 13 px na leitura e voltaria
/// 9,75 pt (a letra encolhia a cada ida e volta): o tamanho padrão do Office a até 0,375 pt (meio px)
/// é o que estava no arquivo. Sem o 11: a leitura toma `sz=11` por "sem tamanho" e 15 px (11,25 pt) voltaria 13 px.
fn pt_da_fonte(px: f64) -> f64 {
    const PADRAO: [f64; 17] = [8.0, 9.0, 10.0, 10.5, 12.0, 14.0, 16.0, 18.0, 20.0, 22.0, 24.0, 26.0, 28.0, 36.0, 48.0, 60.0, 72.0];
    let pt = px * 0.75;
    PADRAO.iter().copied().find(|p| (p - pt).abs() <= 0.375 + 1e-9).unwrap_or_else(|| arredondar(pt))
}

/// O traço de cada lado (`leftStyle`…, lido de um `.xlsx` com lados diferentes) ainda vale: cada lado ligado
/// tem o seu, nenhum desligado tem, e o mais forte é o `borderLineStyle` atual. Mudar o estilo ou os lados
/// (Formatar células, Desenhar borda) desfaz a conta, e a célula volta a um traço só.
// shortcut: redesenhar os mesmos lados com o mesmo traço mais forte mantém os traços lidos; trocar ao editar se incomodar.
fn tracos_por_lado(b: &BTreeMap<String, Campo>, estilo_linha: Option<&str>) -> bool {
    let peso = |t: Option<&str>| match t { Some("Grossa") => 3, Some("Média") => 2, Some("Tracejada") => 1, _ => 0 };
    let mut mais_forte = None;
    for lado in ["left", "right", "top", "bottom"] {
        let traco = texto(b, &format!("{lado}Style"));
        if verdadeiro(b.get(lado)) != traco.is_some() { return false; }
        if peso(traco.as_deref()) > peso(mais_forte.as_deref()) { mais_forte = traco; }
    }
    mais_forte.is_some() && peso(mais_forte.as_deref()) == peso(estilo_linha)
}

fn borda_xml(b: &BTreeMap<String, Campo>, estilo_linha: Option<&str>) -> String {
    let cor = para_argb(texto(b, "color"));
    // `borderLineStyle` do estilo (Formatar células, Desenhar borda).
    let traco = match estilo_linha {
        Some("Média") => "medium",
        Some("Grossa") => "thick",
        Some("Tracejada") => "dashed",
        _ => "thin",
    };
    let por_lado = tracos_por_lado(b, estilo_linha);
    let lado = |nome: &str| {
        if verdadeiro(b.get(nome)) {
            let traco = por_lado.then(|| texto(b, &format!("{nome}Style"))).flatten()
                .map_or(traco, |t| match t.as_str() { "Média" => "medium", "Grossa" => "thick", "Tracejada" => "dashed", _ => "thin" });
            match &cor {
                Some(c) => format!("<{nome} style=\"{traco}\"><color rgb=\"{c}\"/></{nome}>"),
                None => format!("<{nome} style=\"{traco}\"></{nome}>"),
            }
        } else {
            format!("<{nome}/>")
        }
    };
    format!("<border>{}{}{}{}<diagonal/></border>", lado("left"), lado("right"), lado("top"), lado("bottom"))
}

/// `stylesXml`: o `xl/styles.xml` a partir da tabela de estilos.
fn estilos_xml(tabela: &TabelaDeEstilos) -> String {
    let mut num_fmts: Vec<String> = Vec::new();
    let mut num_fmt_id: HashMap<String, usize> = HashMap::new();
    let (mut fontes, mut fonte_id) = (Vec::new(), HashMap::new());
    let mut fills = vec![
        "<fill><patternFill patternType=\"none\"/></fill>".to_string(),
        "<fill><patternFill patternType=\"gray125\"/></fill>".to_string(),
    ];
    let mut fill_id = HashMap::new();
    let mut bordas = vec!["<border><left/><right/><top/><bottom/><diagonal/></border>".to_string()];
    let mut borda_id = HashMap::new();
    let mut xfs: Vec<String> = Vec::new();

    for slot in &tabela.slots {
        let s = &slot.estilo;

        let mut partes = String::new();
        for (campo, tag) in [("bold", "<b/>"), ("italic", "<i/>"), ("underline", "<u/>"), ("strike", "<strike/>")] {
            if verdadeiro(s.get(campo)) {
                // Sublinhado duplo: `<u val="double"/>`, como o Excel grava.
                let duplo = campo == "underline" && verdadeiro(s.get("doubleUnderline"));
                partes.push_str(if duplo { "<u val=\"double\"/>" } else { tag });
            }
        }
        if verdadeiro(s.get("superscript")) { partes.push_str("<vertAlign val=\"superscript\"/>"); }
        else if verdadeiro(s.get("subscript")) { partes.push_str("<vertAlign val=\"subscript\"/>"); }
        let tamanho = match numero(s, "fontSize") {
            Some(n) if n != 0.0 && !n.is_nan() => to_js_string(pt_da_fonte(n)),
            _ => "11".to_string(),
        };
        partes.push_str(&format!("<sz val=\"{tamanho}\"/>"));
        if let Some(c) = para_argb(texto(s, "color")) {
            partes.push_str(&format!("<color rgb=\"{c}\"/>"));
        }
        let familia = texto(s, "fontFamily").unwrap_or_else(|| "Calibri".to_string());
        partes.push_str(&format!("<name val=\"{}\"/>", escape_xml(&familia)));
        let fonte = internar(&mut fontes, &mut fonte_id, format!("<font>{partes}</font>"));

        // Preenchimento: 0 e 1 são reservados pelo formato.
        let fill = match para_argb(texto(s, "bg")) {
            Some(bg) => {
                let xml = format!(
                    "<fill><patternFill patternType=\"solid\"><fgColor rgb=\"{bg}\"/><bgColor indexed=\"64\"/></patternFill></fill>"
                );
                match fill_id.get(&xml) {
                    Some(&i) => i,
                    None => {
                        fills.push(xml.clone());
                        fill_id.insert(xml, fills.len() - 1);
                        fills.len() - 1
                    }
                }
            }
            None => 0,
        };

        let borda = match s.get("borders") {
            Some(Campo::Objeto(b)) => {
                let xml = borda_xml(b, texto(s, "borderLineStyle").as_deref());
                match borda_id.get(&xml) {
                    Some(&i) => i,
                    None => {
                        bordas.push(xml.clone());
                        borda_id.insert(xml, bordas.len() - 1);
                        bordas.len() - 1
                    }
                }
            }
            _ => 0,
        };

        let mut fmt_id = 0;
        if let Some(codigo) = &slot.num_fmt {
            fmt_id = match num_fmt_id.get(codigo) {
                Some(&i) => i,
                None => {
                    let id = 164 + num_fmts.len();
                    num_fmts.push(format!("<numFmt numFmtId=\"{id}\" formatCode=\"{}\"/>", escape_xml(codigo)));
                    num_fmt_id.insert(codigo.clone(), id);
                    id
                }
            };
        }

        let mut alinhar: Vec<String> = Vec::new();
        let recuo = numero(s, "indent").filter(|n| *n >= 1.0 && !n.is_nan()).map(|n| n.round().min(15.0) as u32);
        if verdadeiro(s.get("align")) {
            let a = texto(s, "align").unwrap_or_default();
            // O alinhamento do Excel guardado na leitura volta, se o da tela ainda é o que ele virou
            // (trocado no app para outro, vale o novo).
            let excel = texto(s, "alignExcel").filter(|e| match e.as_str() {
                "centerContinuous" | "distributed" => a == "center",
                "fill" | "justify" => a == "left",
                _ => false,
            });
            alinhar.push(format!("horizontal=\"{}\"", excel.unwrap_or(a)));
        } else if recuo.is_some() {
            // O Excel só aplica recuo a alinhamento à esquerda/direita/distribuído.
            alinhar.push("horizontal=\"left\"".to_string());
        }
        if verdadeiro(s.get("vAlign")) {
            let v = texto(s, "vAlign").unwrap_or_default();
            alinhar.push(format!("vertical=\"{}\"", if v == "middle" { "center" } else { &v }));
        }
        if verdadeiro(s.get("wrap")) {
            alinhar.push("wrapText=\"1\"".to_string());
        }
        if verdadeiro(s.get("shrinkToFit")) {
            alinhar.push("shrinkToFit=\"1\"".to_string());
        }
        if let Some(n) = recuo { alinhar.push(format!("indent=\"{n}\"")); }
        if verdadeiro(s.get("textVertical")) {
            alinhar.push("textRotation=\"255\"".to_string());
        } else if let Some(r) = numero(s, "rotation").filter(|r| *r != 0.0 && !r.is_nan()) {
            alinhar.push(format!("textRotation=\"{}\"", to_js_string(if r < 0.0 { 90.0 - r } else { r })));
        }

        // Proteção da célula (vale com a aba protegida): só o que foge do padrão.
        let mut proteger: Vec<&str> = Vec::new();
        if matches!(s.get("locked"), Some(Campo::Logico(false))) { proteger.push("locked=\"0\""); }
        if matches!(s.get("hidden"), Some(Campo::Logico(true))) { proteger.push("hidden=\"1\""); }

        let bandeiras: Vec<&str> = [
            (fmt_id != 0, "applyNumberFormat=\"1\""),
            (fonte != 0, "applyFont=\"1\""),
            (fill != 0, "applyFill=\"1\""),
            (borda != 0, "applyBorder=\"1\""),
            (!alinhar.is_empty(), "applyAlignment=\"1\""),
            (!proteger.is_empty(), "applyProtection=\"1\""),
        ]
        .into_iter()
        .filter_map(|(sim, b)| sim.then_some(b))
        .collect();
        let bandeiras = if bandeiras.is_empty() { String::new() } else { format!(" {}", bandeiras.join(" ")) };
        let mut filhos = String::new();
        if !alinhar.is_empty() { filhos.push_str(&format!("<alignment {}/>", alinhar.join(" "))); }
        if !proteger.is_empty() { filhos.push_str(&format!("<protection {}/>", proteger.join(" "))); }
        let corpo = if filhos.is_empty() { "/>".to_string() } else { format!(">{filhos}</xf>") };
        xfs.push(format!(
            "<xf numFmtId=\"{fmt_id}\" fontId=\"{fonte}\" fillId=\"{fill}\" borderId=\"{borda}\" xfId=\"0\"{bandeiras}{corpo}"
        ));
    }

    let num_fmts = if num_fmts.is_empty() {
        String::new()
    } else {
        format!("<numFmts count=\"{}\">{}</numFmts>", num_fmts.len(), num_fmts.concat())
    };
    let dxfs = if tabela.dxfs.is_empty() {
        String::new()
    } else {
        format!("<dxfs count=\"{}\">{}</dxfs>", tabela.dxfs.len(), tabela.dxfs.concat())
    };
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<styleSheet xmlns=\"{NS}\">{num_fmts}<fonts count=\"{}\">{}</fonts><fills count=\"{}\">{}</fills><borders count=\"{}\">{}</borders><cellStyleXfs count=\"1\"><xf numFmtId=\"0\" fontId=\"0\" fillId=\"0\" borderId=\"0\"/></cellStyleXfs><cellXfs count=\"{}\">{}</cellXfs><cellStyles count=\"1\"><cellStyle name=\"Normal\" xfId=\"0\" builtinId=\"0\"/></cellStyles>{dxfs}</styleSheet>",
        fontes.len(),
        fontes.concat(),
        fills.len(),
        fills.concat(),
        bordas.len(),
        bordas.concat(),
        xfs.len(),
        xfs.concat(),
    )
}

// ============================================================== textos

/// O maior número que uma célula do Excel guarda.
const NUMERO_MAXIMO_EXCEL: f64 = 9.99999999999999e307;

/// O Excel recusa o arquivo com mais de 32.767 caracteres (UTF-16) numa célula: corta ali.
fn no_limite_do_excel(t: &str) -> &str {
    const LIMITE: usize = 32_767;
    if t.len() <= LIMITE { return t; }
    let mut unidades = 0;
    for (i, c) in t.char_indices() {
        unidades += c.len_utf16();
        if unidades > LIMITE {
            TEXTOS_CORTADOS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            return &t[..i];
        }
    }
    t
}

/// Quantos textos a última geração do Excel cortou no limite (a pessoa precisa saber).
/// shortcut: contador global, certo enquanto o app gera um Excel por vez (`salvando` trava); se gerar em paralelo, devolver no resultado.
static TEXTOS_CORTADOS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
/// Fórmulas acima de 8.192 caracteres gravadas só com o valor na última gravação.
static FORMULAS_LONGAS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// Textos cortados em 32.767 caracteres pela última [`gerar_excel_com_funcoes`].
pub fn textos_cortados() -> usize {
    TEXTOS_CORTADOS.load(std::sync::atomic::Ordering::Relaxed)
}

/// Cada texto uma vez só; é o que faz o arquivo não inchar.
#[derive(Default)]
struct TextosCompartilhados {
    indice: HashMap<String, usize>,
    lista: Vec<String>,
    /// Imagens na célula (`data:image/…`), cada uma uma vez: o `vm` da célula é a posição + 1.
    imagens: Vec<(&'static str, Vec<u8>)>,
    indice_imagens: HashMap<String, usize>,
    /// Alguma célula levou `cm="1"`: aí o `metadata.xml` precisa existir (fórmula de matriz antiga também leva).
    usou_cm: bool,
}

impl TextosCompartilhados {
    /// O `vm` da imagem na célula, ou `None` se o texto não é uma imagem que o Excel aceita.
    fn imagem(&mut self, url: &str) -> Option<usize> {
        if let Some(&i) = self.indice_imagens.get(url) {
            return Some(i + 1);
        }
        let imagem = crate::xlsx_write_imagens_celula::decodificar(url)?;
        self.imagens.push(imagem);
        self.indice_imagens.insert(url.to_string(), self.imagens.len() - 1);
        Some(self.imagens.len())
    }

    fn add(&mut self, t: &str) -> usize {
        if let Some(&i) = self.indice.get(t) {
            return i;
        }
        self.lista.push(t.to_string());
        self.indice.insert(t.to_string(), self.lista.len() - 1);
        self.lista.len() - 1
    }

    fn xml(&self) -> String {
        let mut itens = String::new();
        for s in &self.lista {
            itens.push_str("<si><t xml:space=\"preserve\">");
            escrever_texto_celula(&mut itens, no_limite_do_excel(s));
            itens.push_str("</t></si>");
        }
        let n = self.lista.len();
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<sst xmlns=\"{NS}\" count=\"{n}\" uniqueCount=\"{n}\">{itens}</sst>"
        )
    }
}

// ============================================================== exportar

const NS: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
/// Última coluna (XFD) e última linha do Excel, contadas a partir de 1.
const MAX_COLS_XLSX: u32 = 16_384;
const MAX_ROWS_XLSX: u32 = 1_048_576;
const NS_REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const NS_PKG_REL: &str = "http://schemas.openxmlformats.org/package/2006/relationships";
pub(crate) const XML_DECL: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n";

/// O Excel mede em ponto e em "caracteres"; aqui é pixel (96 dpi), e a
/// largura de coluna gravada no arquivo é `pixels / 7` (MDW 7 da Calibri 11, já
/// com o recuo de 5 px dentro): a coluna padrão do Excel, 64 px, é
/// `defaultColWidth="9.140625"`. O `(px - 5) / 7` é a largura *exibida* na
/// interface do Excel, não a gravada. O leitor (`widths_to_px`) faz o inverso.
const PX_PARA_PT: f64 = 0.75;

fn px_para_largura(px: u32) -> f64 {
    (px as f64 / 7.0).max(0.0)
}

/// Todas as células da aba, nas quatro moradas, em ordem de linha e coluna
/// (a chave é `linha * MAX_COLS + coluna`). Só a chave: o texto e o estilo
/// são lidos um de cada vez na hora de escrever, em vez de uma cópia da aba
/// inteira na memória.
fn chaves_ocupadas(sheet: &Sheet) -> Vec<CellKey> {
    let mut chaves: Vec<CellKey> = Vec::with_capacity(sheet.cells.len() + sheet.styles.len());
    chaves.extend(sheet.cells.keys().copied());
    chaves.extend(sheet.styles.keys());
    sheet.data.for_each(&sheet.pool, &mut |row, col, _| chaves.push(key(row, col)));
    sheet.formulas.for_each_in_range(0, u32::MAX, 0, u32::MAX, |row, col| chaves.push(key(row, col)));
    chaves.sort_unstable();
    chaves.dedup();
    chaves
}

/// Um retângulo `{r0, c0, r1, c1}` do JSON opaco das tabelas e mescladas.
fn retangulo(v: &serde_json::Value) -> Option<(u32, u32, u32, u32)> {
    let n = |k: &str| v.get(k).and_then(serde_json::Value::as_f64).map(|x| x.max(0.0) as u32);
    Some((n("r0")?, n("c0")?, n("r1")?, n("c1")?))
}

fn lista_json(opaco: &Option<String>) -> Vec<serde_json::Value> {
    opaco
        .as_deref()
        .and_then(|t| serde_json::from_str::<serde_json::Value>(t).ok())
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default()
}

/// Um pedaço do padrão em inglês, pronto para o XML: o texto já escapado,
/// e a referência com o prefixo da aba já citado e escapado.
enum PedacoXml {
    Texto(String),
    Ref { prefixo: String, col_lock: bool, row_lock: bool, col: i32, row: i32 },
}

/// A tradução de um padrão de fórmula, feita uma vez para a coluna inteira.
struct Padrao {
    /// O padrão já em inglês e em pedaços; `None` quando a conferência
    /// falhou, e aí cada célula é traduzida sozinha.
    ingles: Option<Vec<PedacoXml>>,
    /// Quantas células já conferiram o atalho contra a tradução célula a
    /// célula. Duas bastam: uma referência que o `map_references` do texto
    /// em inglês não reconhecesse já apareceria na primeira.
    conferidas: u8,
    /// O `xf` sem estilo direto: só o formato implícito, que é o mesmo para o
    /// padrão inteiro (vem do nome da função).
    xf: usize,
    /// Esse formato implícito, para a célula que tem estilo direto montar o `xf` dela.
    implicito: Option<&'static str>,
    /// A primeira célula do padrão tinha referência fora da planilha (`#REF!`): o atalho sai
    /// da próxima célula válida. Montado do `#REF!` ele errava nas outras colunas do mesmo
    /// padrão e a coluna inteira era traduzida célula a célula.
    esperando_celula_valida: bool,
    /// Conta com intervalo dentro de função ([`precisa_marca_de_matriz`](feathersheet_core::funcoes::fn_info::precisa_marca_de_matriz)):
    /// cada célula vai pelo caminho de sempre, que põe a marca de matriz.
    matriz: bool,
}

/// A fórmula de um `<c>`: nenhuma, um texto a escapar, ou um padrão em
/// pedaços expandido na célula.
enum Formula<'a> {
    Nenhuma,
    Texto(&'a str),
    Padrao(&'a [PedacoXml], u32, u32),
}

impl Formula<'_> {
    fn existe(&self) -> bool {
        !matches!(self, Formula::Nenhuma)
    }

    /// Escreve a fórmula já escapada. O `Padrao` dá o mesmo que
    /// `escape_xml(expand_pattern(...))`: o `format_ref` do padrão, com a
    /// aba citada pelo mesmo `quote_sheet`.
    fn escrever(&self, out: &mut String) {
        match self {
            Formula::Nenhuma => {}
            Formula::Texto(t) => escrever_escapado(out, t),
            Formula::Padrao(pedacos, row, col) => {
                for p in pedacos.iter() {
                    match p {
                        PedacoXml::Texto(t) => out.push_str(t),
                        PedacoXml::Ref { prefixo, col_lock, row_lock, col: c, row: r } => {
                            let c = if *col_lock { *c } else { *col as i32 + c };
                            let r = if *row_lock { *r } else { *row as i32 + r };
                            if c < 0 || r < 0 {
                                out.push_str("#REF!");
                                continue;
                            }
                            out.push_str(prefixo);
                            if *col_lock {
                                out.push('$');
                            }
                            escrever_coluna(out, c as u32);
                            if *row_lock {
                                out.push('$');
                            }
                            let _ = write!(out, "{}", r + 1);
                        }
                    }
                }
            }
        }
    }
}

/// Escreve as células de uma aba. Guarda o que se repete de célula para
/// célula — a tradução de cada padrão de fórmula e o `xf` de cada estilo —
/// para não refazer por célula: na planilha de 2 milhões de linhas eram
/// 6 milhões de fórmulas tokenizadas uma a uma.
/// (estilo direto, formato implícito): o que decide o `xf` de uma célula.
type ChaveXf = (Option<usize>, Option<&'static str>);

/// O que um texto do pool vira no `.xlsx` quando mora numa célula colunar
/// sem estilo direto e sem texto digitado guardado: aí o `<c>` depende só do
/// texto, e é calculado uma vez por texto distinto em vez de uma vez por
/// célula (no `spotify_full`, 97 milhões de células).
#[derive(Clone, Copy)]
enum MemoTexto {
    /// O texto vai para a tabela compartilhada.
    Compartilhado { indice: u32, xf: u32 },
    /// O lógico, que o pool guarda como `VERDADEIRO`/`FALSO`.
    Logico { b: bool, xf: u32 },
    /// Caso raro (vazio, começa com `=`): vai pelo caminho de sempre.
    Geral,
}

struct Escritor<'a> {
    pasta: &'a Workbook,
    indice: usize,
    sheet: &'a Sheet,
    estilos: &'a mut TabelaDeEstilos,
    textos: &'a mut TextosCompartilhados,
    /// Pelo id do padrão (posição na lista de padrões da aba): um mapa com hash custava 13% do tempo.
    padroes: Vec<Option<Padrao>>,
    /// (estilo direto, formato implícito) -> (`xf`, link).
    xfs: HashMap<ChaveXf, (usize, Option<String>)>,
    /// Por id do pool da aba; ver [`MemoTexto`].
    memo_textos: Vec<Option<MemoTexto>>,
    /// A aba tem matriz derramada (SEQUÊNCIA, FILTRO...)?
    ha_derrame: bool,
    /// A aba tem estilo de coluna, linha ou da aba inteira: cada célula leva o estilo combinado
    /// (no Excel o `s` da célula substitui o da coluna), sem os atalhos do estilo direto.
    externo: bool,
}

/// O padrão da fórmula em inglês, em pedaços, se ele reconstrói a tradução
/// da célula (`ingles`, sem o `=`).
fn padrao_em_ingles(ingles: &str, row: u32, col: u32) -> Option<Vec<PedacoXml>> {
    let com_igual = format!("={ingles}");
    let padrao = pattern_of(&com_igual, row as i32, col as i32);
    if expand_pattern(&padrao, row as i32, col as i32) != com_igual {
        return None;
    }
    let mut saida = Vec::new();
    for (i, p) in pedacos(&padrao).into_iter().enumerate() {
        saida.push(match p {
            Pedaco::Texto(t) => {
                let t = if i == 0 { t.strip_prefix('=').unwrap_or(&t).to_string() } else { t };
                PedacoXml::Texto(escape_xml(&t))
            }
            // O `=` é sempre o primeiro caractere, e referência não começa
            // antes dele.
            Pedaco::Ref(_) if i == 0 => return None,
            Pedaco::Ref(r) => PedacoXml::Ref {
                prefixo: r.sheet.as_deref().map(|s| escape_xml(&format!("{}!", quote_sheet(s)))).unwrap_or_default(),
                col_lock: r.col_lock,
                row_lock: r.row_lock,
                col: r.col,
                row: r.row,
            },
        });
    }
    Some(saida)
}

impl Escritor<'_> {
    /// Escreve o `<c>` de uma célula em `out`; `None` quando ela não tem
    /// nada a dizer ao Excel. Quando tem, devolve o link dela (referência e
    /// endereço).
    fn celula(&mut self, row: u32, col: u32, out: &mut String) -> Option<Option<(String, String)>> {
        let k = key(row, col);
        let sheet = self.sheet;
        // Matriz dinâmica: a âncora leva `<f t="array" ref>` e `cm="1"`; as
        // células derramadas vão só com o valor, como o Excel 365 grava.
        let mut matriz: Option<feathersheet_core::celulas::refs::Rect> = None;
        if self.ha_derrame {
            if let Some(a) = sheet.area_derramada_em(row, col).filter(|a| a.r0 != a.r1 || a.c0 != a.c1) {
                if (a.r0, a.c0) == (row, col) {
                    matriz = Some(a);
                } else {
                    let valor = self.pasta.valor(self.indice, row, col);
                    if matches!(valor, Value::Empty) {
                        return None;
                    }
                    // Com o estilo de verdade: o `xf` guarda por índice, e `None` aqui apagava o estilo das outras células.
                    let idx = sheet.get_style_idx(row, col);
                    let (xf, _) = if self.externo { self.xf_combinado(row, col, None) }
                        else { self.xf(idx, None, idx.and_then(|i| sheet.style_parts.get(i))) };
                    escrever_c(out, row, col, xf, &Formula::Nenhuma, &valor, self.textos);
                    return Some(None);
                }
            }
        }
        // A mesma ordem do `snapshot`: `Map`, literal colunar, fórmula
        // empacotada. O literal sem estilo e a fórmula empacotada vão por
        // atalho; o resto, pelo `snapshot`.
        if matriz.is_none() && !sheet.cells.contains_key(&k) && !self.externo {
            match sheet.data.cru_em(row, col) {
                Some(cru) if !sheet.styles.contains_key(&k) && !sheet.textos.contains_key(&k) => {
                    if self.literal_sem_estilo(row, col, cru, out) {
                        return Some(None);
                    }
                }
                Some(_) => {}
                // A fórmula empacotada com estilo direto também vai pelo atalho, com o `xf`
                // montado do estilo dela (a coluna de fórmula com formato de moeda era
                // traduzida célula a célula: 7 mi de células, 13 de 18 s, 08/11/2026).
                None if !sheet.data.has_cell(row, col) => {
                    if let Some((id, padrao)) = sheet.formulas.padrao_em(row, col) {
                        let estilo = sheet.styles.contains_key(&k).then(|| sheet.get_style_idx(row, col));
                        if self.formula_empacotada(row, col, id, padrao, estilo, out) {
                            return Some(None);
                        }
                    }
                }
                None => {}
            }
        }

        let snap = sheet.snapshot(row, col)?;
        let raw = snap.raw.as_str();
        let formula = raw.starts_with('=');
        // O `snapshot` marca o texto que o analisador leria como outra coisa ("= Hello", "00123"); a marca não vai ao arquivo.
        let valor = match raw.strip_prefix(feathersheet_core::planilha::data_table::MARCA_TEXTO) {
            Some(t) => Value::Text(t.into()),
            None if formula => self.pasta.valor(self.indice, row, col),
            None => parse_literal(raw).value,
        };
        let implicito = implied_format(raw);
        let (xf, link) = if self.externo { self.xf_combinado(row, col, implicito) }
            else { self.xf(sheet.get_style_idx(row, col), implicito, snap.style.as_ref()) };

        if matches!(valor, Value::Empty) && !formula && xf == 0 {
            return None;
        }
        // Matriz bloqueada (#DESPEJO!) também é dinâmica: sem o `cm`, ao reabrir ela seria lida como fórmula
        // antiga e embrulhada em SINGLE, mudando o resultado. Vai como o Excel 365 grava: matriz de uma célula.
        // Conta com intervalo dentro de função (a fórmula de matriz antiga, Ctrl+Shift+Enter) também: sem a marca,
        // o Excel antigo e o LibreOffice fazem a interseção implícita e dão #VALOR!.
        if matriz.is_none() && formula && (matches!(&valor, Value::Error(e) if e.code == feathersheet_core::celulas::values::ErrorCode::Spill)
            || feathersheet_core::funcoes::fn_info::precisa_marca_de_matriz(&raw[1..])) {
            matriz = Some(feathersheet_core::celulas::refs::Rect::cell(row, col));
        }
        let ingles = formula.then(|| formula_to_excel(raw));
        let f = ingles.as_deref().map_or(Formula::Nenhuma, Formula::Texto);
        let inicio = out.len();
        escrever_c(out, row, col, xf, &f, &valor, self.textos);
        if let Some(a) = matriz {
            // `<c r="A1" ...>` -> com `cm="1"`; `<f>` -> `<f t="array" ref="A1:A5">`.
            let fim_ref = out[inicio..].find("\"").and_then(|i| out[inicio + i + 1..].find('"').map(|j| inicio + i + 1 + j + 1));
            let area = if (a.r0, a.c0) == (a.r1, a.c1) { cell_name(a.r0, a.c0) } else { format!("{}:{}", cell_name(a.r0, a.c0), cell_name(a.r1, a.c1)) };
            let trecho = out[inicio..].replacen("<f>", &format!("<f t=\"array\" ref=\"{area}\">"), 1);
            out.truncate(inicio);
            out.push_str(&trecho);
            if let Some(f) = fim_ref {
                out.insert_str(f, " cm=\"1\"");
                self.textos.usou_cm = true;
            }
        }
        Some(link.map(|l| (cell_name(row, col), l)))
    }

    /// O `xf` (e o link) de um estilo direto com um formato implícito.
    fn xf(
        &mut self,
        idx: Option<usize>,
        implicito: Option<&'static str>,
        estilo: Option<&EstiloParcial>,
    ) -> (usize, Option<String>) {
        if let Some(achado) = self.xfs.get(&(idx, implicito)) {
            return achado.clone();
        }
        // O link não é formatação no Excel: vai para `<hyperlinks>`, e fora
        // do estilo para não criar um `xf` por endereço.
        let mut estilo = estilo.cloned().unwrap_or_default();
        let link = match estilo.remove("link") {
            Some(Campo::Texto(t)) if !t.is_empty() => Some(t),
            _ => None,
        };
        let par = (self.estilos.add(estilo, implicito), link);
        self.xfs.insert((idx, implicito), par.clone());
        par
    }

    /// O `xf` do estilo combinado da célula (direto + linha + coluna + aba). Sem cache por índice:
    /// a mesma célula sem estilo direto muda de estilo conforme a coluna; a tabela já junta os iguais.
    fn xf_combinado(&mut self, row: u32, col: u32, implicito: Option<&'static str>) -> (usize, Option<String>) {
        let mut estilo = self.sheet.estilo_mesclado(row, col).unwrap_or_default();
        let link = match estilo.remove("link") {
            Some(Campo::Texto(t)) if !t.is_empty() => Some(t),
            _ => None,
        };
        (self.estilos.add(estilo, implicito), link)
    }

    /// O atalho do literal colunar sem estilo direto e sem texto digitado
    /// guardado. Dá o mesmo que o caminho do `snapshot` — lá o texto digitado
    /// seria o valor escrito (`display_raw` sem estilo), reanalisado pelo
    /// `parse_literal` —, sem montar o texto nem clonar estilo. `false`
    /// quando a célula precisa do caminho de sempre.
    fn literal_sem_estilo(&mut self, row: u32, col: u32, cru: Cru, out: &mut String) -> bool {
        match cru {
            Cru::Numero(n) => {
                let raw = to_js_string(n);
                let lit = parse_literal(&raw);
                let (xf, _) = self.xf(None, formato_do_literal(lit.format), None);
                match lit.value {
                    // O de quase sempre: o texto volta ao mesmo número, e o
                    // `<v>` é ele — sem escrever o número uma segunda vez.
                    Value::Number(m) if m.to_bits() == n.to_bits() => {
                        out.push_str("<c r=\"");
                        escrever_ref(out, row, col);
                        out.push('"');
                        if xf != 0 {
                            let _ = write!(out, " s=\"{xf}\"");
                        }
                        let _ = write!(out, "><v>{raw}</v></c>");
                    }
                    valor => escrever_c(out, row, col, xf, &Formula::Nenhuma, &valor, self.textos),
                }
                true
            }
            Cru::Texto(id) => {
                let i = id as usize;
                if self.memo_textos.len() <= i {
                    self.memo_textos.resize(i + 1, None);
                }
                let memo = match self.memo_textos[i] {
                    Some(m) => m,
                    None => {
                        let m = self.memo_do_texto(self.sheet.pool.get(id));
                        self.memo_textos[i] = Some(m);
                        m
                    }
                };
                let simples = |out: &mut String, xf: u32, atributo: &str| {
                    out.push_str("<c r=\"");
                    escrever_ref(out, row, col);
                    out.push('"');
                    if xf != 0 {
                        let _ = write!(out, " s=\"{xf}\"");
                    }
                    out.push_str(atributo);
                };
                match memo {
                    MemoTexto::Compartilhado { indice, xf } => {
                        simples(out, xf, " t=\"s\"><v>");
                        let _ = write!(out, "{indice}</v></c>");
                    }
                    MemoTexto::Logico { b, xf } => {
                        simples(out, xf, if b { " t=\"b\"><v>1</v></c>" } else { " t=\"b\"><v>0</v></c>" });
                    }
                    MemoTexto::Geral => return false,
                }
                true
            }
        }
    }

    /// O [`MemoTexto`] de um texto do pool. O pool guarda o *valor*: texto, ou `VERDADEIRO`/`FALSO`
    /// para o lógico (o texto "VERDADEIRO" vem com a marca, #66). Não passa pelo analisador: o texto
    /// "12:00" ou "00123" vindo do `.xlsx` voltava como hora ou número.
    fn memo_do_texto(&mut self, raw: &str) -> MemoTexto {
        // A imagem na célula vai pelo caminho de sempre (`escrever_c`), que a grava como imagem.
        if raw.is_empty() || raw.starts_with('=') || raw.starts_with("data:image/") {
            return MemoTexto::Geral;
        }
        let (xf, _) = self.xf(None, formato_do_literal(None), None);
        let xf = xf as u32;
        match raw {
            "VERDADEIRO" => MemoTexto::Logico { b: true, xf },
            "FALSO" => MemoTexto::Logico { b: false, xf },
            t => MemoTexto::Compartilhado { indice: self.textos.add(feathersheet_core::planilha::data_table::sem_marca(t)) as u32, xf },
        }
    }

    /// `estilo`: o índice do estilo direto da célula, quando tem. `false` quando a célula
    /// precisa do caminho de sempre (estilo com link, que vai para `<hyperlinks>`).
    fn formula_empacotada(&mut self, row: u32, col: u32, id: usize, padrao: &str, estilo: Option<Option<usize>>, out: &mut String) -> bool {
        let valor = self.pasta.valor(self.indice, row, col);
        let celula_a_celula = || formula_to_excel(&expand_pattern(padrao, row as i32, col as i32));
        let mut texto: Option<String> = None;
        if self.padroes.len() <= id { self.padroes.resize_with(id + 1, || None); }
        if self.padroes[id].as_ref().is_some_and(|p| p.matriz) {
            return false;
        }
        match self.padroes[id].as_mut() {
            None => {
                let raw = expand_pattern(padrao, row as i32, col as i32);
                if feathersheet_core::funcoes::fn_info::precisa_marca_de_matriz(raw.trim_start_matches('=')) {
                    self.padroes[id] = Some(Padrao { ingles: None, conferidas: 0, xf: 0, implicito: None, esperando_celula_valida: false, matriz: true });
                    return false;
                }
                let ingles = formula_to_excel(&raw);
                let implicito = implied_format(&raw);
                let xf = self.estilos.add(EstiloParcial::new(), implicito);
                let esperando = raw.contains("#REF!");
                let atalho = if esperando { None } else { padrao_em_ingles(&ingles, row, col) };
                self.padroes[id] = Some(Padrao { ingles: atalho, conferidas: 1, xf, implicito, esperando_celula_valida: esperando, matriz: false });
                texto = Some(ingles);
            }
            Some(p) if p.esperando_celula_valida => {
                let raw = expand_pattern(padrao, row as i32, col as i32);
                let ingles = formula_to_excel(&raw);
                if !raw.contains("#REF!") {
                    p.ingles = padrao_em_ingles(&ingles, row, col);
                    p.esperando_celula_valida = false;
                    p.conferidas = 1;
                }
                texto = Some(ingles);
            }
            Some(p) => {
                if p.conferidas < 2 {
                    p.conferidas += 1;
                    let certo = celula_a_celula();
                    if let Some(pedacos) = &p.ingles {
                        let mut atalho = String::new();
                        Formula::Padrao(pedacos, row, col).escrever(&mut atalho);
                        if atalho != escape_xml(&certo) {
                            p.ingles = None;
                        }
                    }
                    texto = Some(certo);
                } else if p.ingles.is_none() {
                    texto = Some(celula_a_celula());
                }
            }
        }
        let (xf_padrao, implicito) = self.padroes[id].as_ref().map(|p| (p.xf, p.implicito)).expect("padrão anotado acima");
        let xf = match estilo {
            None => xf_padrao,
            Some(idx) => {
                let parcial = idx.and_then(|i| self.sheet.style_parts.get(i));
                match self.xf(idx, implicito, parcial) {
                    (_, Some(_)) => return false,
                    (xf, None) => xf,
                }
            }
        };
        let p = self.padroes[id].as_ref().expect("padrão anotado acima");
        let f = match (&texto, &p.ingles) {
            (Some(t), _) => Formula::Texto(t),
            (None, Some(pedacos)) => Formula::Padrao(pedacos, row, col),
            (None, None) => unreachable!("sem atalho, o texto foi traduzido acima"),
        };
        if cfg!(debug_assertions) {
            let mut atalho = String::new();
            f.escrever(&mut atalho);
            debug_assert_eq!(atalho, escape_xml(&celula_a_celula()), "o atalho do padrão {id} divergiu");
            debug_assert_eq!(implicito, implied_format(&expand_pattern(padrao, row as i32, col as i32)), "formato implícito do padrão {id}");
        }
        escrever_c(out, row, col, xf, &f, &valor, self.textos);
        true
    }
}

/// O `<c>` de uma célula; `formula` já em inglês.
fn escrever_c(
    out: &mut String,
    row: u32,
    col: u32,
    xf: usize,
    formula: &Formula,
    valor: &Value,
    textos: &mut TextosCompartilhados,
) {
    // O Excel apaga ("conteúdo ilegível") fórmula com mais de 8.192 caracteres: vai só o valor, como ele deixaria.
    // shortcut: a fórmula empacotada (`Formula::Padrao`) não é medida; a primeira célula do padrão passa por aqui como texto.
    let longa = matches!(formula, Formula::Texto(t) if t.len() > 8192 && t.encode_utf16().count() > 8192);
    if longa && FORMULAS_LONGAS.fetch_add(1, std::sync::atomic::Ordering::Relaxed) == 0 {
        feathersheet_core::diario::anotar(format!("{}: fórmula com mais de 8.192 caracteres foi para o .xlsx só com o valor (limite do Excel).", cell_name(row, col)));
    }
    let formula = if longa { &Formula::Nenhuma } else { formula };
    out.push_str("<c r=\"");
    escrever_ref(out, row, col);
    out.push('"');
    if xf != 0 {
        let _ = write!(out, " s=\"{xf}\"");
    }
    let fx = |out: &mut String| {
        if formula.existe() {
            out.push_str("<f>");
            formula.escrever(out);
            out.push_str("</f>");
        }
    };
    match valor {
        // Códigos que o Excel não conhece: só a fórmula, sem valor guardado (o Excel recalcula).
        // Como erro (`t="e"`) ele acusa o arquivo e pede para consertar.
        Value::Error(e) if matches!(e.code, feathersheet_core::celulas::values::ErrorCode::Error | feathersheet_core::celulas::values::ErrorCode::Circular | feathersheet_core::celulas::values::ErrorCode::Calculating) => {
            out.push('>');
            fx(out);
            out.push_str("</c>");
        }
        Value::Error(e) => {
            out.push_str(" t=\"e\">");
            fx(out);
            out.push_str("<v>");
            escrever_escapado(out, e.code.as_str());
            out.push_str("</v></c>");
        }
        // Fora do que o Excel guarda (±9,99999999999999E+307, infinito): o arquivo não abriria.
        Value::Number(n) if !n.is_finite() || n.abs() > NUMERO_MAXIMO_EXCEL => {
            out.push_str(" t=\"e\">");
            fx(out);
            out.push_str("<v>#NUM!</v></c>");
        }
        Value::Number(n) => {
            out.push('>');
            fx(out);
            out.push_str("<v>");
            out.push_str(&to_js_string(*n));
            out.push_str("</v></c>");
        }
        Value::Bool(b) => {
            out.push_str(" t=\"b\">");
            fx(out);
            out.push_str(if *b { "<v>1</v></c>" } else { "<v>0</v></c>" });
        }
        // Resultado de fórmula vai literal ("str"); texto digitado vai na
        // tabela compartilhada ("s"), que é o que economiza espaço.
        Value::Text(t) if formula.existe() => {
            out.push_str(" t=\"str\">");
            fx(out);
            out.push_str("<v>");
            escrever_texto_celula(out, no_limite_do_excel(t));
            out.push_str("</v></c>");
        }
        Value::Text(t) => match t.starts_with("data:image/").then(|| textos.imagem(t)).flatten() {
            Some(vm) => { let _ = write!(out, " t=\"e\" vm=\"{vm}\"><v>#VALUE!</v></c>"); }
            None => { let _ = write!(out, " t=\"s\"><v>{}</v></c>", textos.add(t)); }
        },
        Value::Empty if formula.existe() => {
            out.push('>');
            fx(out);
            out.push_str("</c>");
        }
        Value::Empty => out.push_str("/>"),
    }
}

/// Largura de uma coluna só agrupada, sem largura própria: a padrão da grade.
const LARGURA_PADRAO_PX: u32 = 122;

/// ` outlineLevel="n" collapsed="1"` do índice, quando ele tem tópico.
fn atributos_topico(eixo: &feathersheet_core::planilha::sheet::topicos::EixoTopicos, indice: u32) -> String {
    let mut s = String::new();
    let nivel = eixo.nivel(indice);
    if nivel > 0 { let _ = write!(s, " outlineLevel=\"{nivel}\""); }
    if eixo.recolhidas.contains(&indice) { s.push_str(" collapsed=\"1\""); }
    s
}

// ============================================================== validação

/// `DD/MM/AAAA` (ou `AAAA-MM-DD`, do formulário antigo) → número de série do
/// Excel. O inverso do `dias_para_data` do leitor.
fn serie_da_data(texto: &str) -> Option<i64> {
    let t = texto.trim();
    let (y, m, d) = if let Some((d, resto)) = t.split_once('/') {
        let (m, y) = resto.split_once('/')?;
        (y.parse::<i64>().ok()?, m.parse::<i64>().ok()?, d.parse::<i64>().ok()?)
    } else {
        let (y, resto) = t.split_once('-')?;
        let (m, d) = resto.split_once('-')?;
        (y.parse::<i64>().ok()?, m.parse::<i64>().ok()?, d.parse::<i64>().ok()?)
    };
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    // Algoritmo de Howard Hinnant (days_from_civil), domínio público.
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = if m > 2 { m - 3 } else { m + 9 };
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let dias_desde_1970 = era * 146_097 + doe - 719_468;
    Some(dias_desde_1970 + 25_569)
}

/// Última linha e coluna do Excel (1.048.576 × XFD): `A:A` do motor vai até 100 milhões e o
/// Excel recusa o arquivo com linha além do limite dele.
pub(crate) fn ate_o_excel_linha(r: u32) -> u32 { r.min(1_048_575) }
pub(crate) fn ate_o_excel_coluna(c: u32) -> u32 { c.min(16_383) }

/// `A1:B9 D2` do atributo `sqref`.
fn sqref(ranges: &[feathersheet_core::celulas::refs::Rect]) -> String {
    let mut s = String::new();
    for r in ranges {
        if !s.is_empty() {
            s.push(' ');
        }
        s.push_str(&cell_name(r.r0, r.c0));
        let (r1, c1) = (ate_o_excel_linha(r.r1), ate_o_excel_coluna(r.c1));
        if (r.r0, r.c0) != (r1, c1) {
            s.push(':');
            s.push_str(&cell_name(r1, c1));
        }
    }
    s
}

/// Texto entre aspas numa fórmula do Excel (`"` dobra).
fn literal_excel(texto: &str) -> String {
    format!("\"{}\"", texto.replace('"', "\"\""))
}

/// A lista escrita da validação como o Excel aceita: até 255 caracteres e item sem vírgula (a vírgula separa).
/// Fora disso o Excel "repara" o arquivo e apaga a regra; aqui ela fica de fora e vai para o diário.
// shortcut: lista longa sai do .xlsx; gravar os itens numa área oculta e apontar para ela se alguém sentir falta.
fn lista_excel(itens: &[&str], aba: &str) -> Option<String> {
    let junta = itens.join(",");
    if junta.chars().count() <= 255 && !itens.iter().any(|i| i.contains(',')) { return Some(literal_excel(&junta)); }
    feathersheet_core::diario::anotar(format!("Aba '{aba}': lista de validação com mais de 255 caracteres ou item com vírgula não foi para o .xlsx."));
    None
}

/// `<dataValidations>` da aba, a partir do `Sheet.va` (JSON de
/// `Vec<Validacao>`). Vazio quando a aba não tem regra que o Excel entenda.
///
/// Tudo vai no bloco **clássico**, inclusive a lista que lê outra aba
/// (`'Dados'!$A$2:$A$9`) e o `INDIRECT`: o Excel 2010+ aceita referência a
/// outra aba direto no `<dataValidation>`, e o clássico é o que o
/// LibreOffice, o Google Planilhas e as bibliotecas (openpyxl etc.) leem.
/// O `x14:dataValidation` do `<extLst>` só existe para o Excel 2007 não se
/// perder, e exigiria declarar os namespaces `x14`/`xm` e o `mc:Ignorable`.
///
/// Mensagem de entrada → `showInputMessage`/`promptTitle`/`prompt`; alerta →
/// `errorStyle` (stop/warning/information), `errorTitle` e `error`.
/// `showDropDown` fica de fora: no OOXML `showDropDown="1"` **esconde** a
/// seta, e a falta dele a mostra. Não têm equivalente no Excel e ficam de
/// de tipo próprio: caixa de seleção, e-mail, URL, "contém" e "começa com"
/// vão como `custom` com fórmula equivalente (`xlsx_validacao_custom`).
fn validacoes_xml(sheet: &Sheet) -> String {
    use feathersheet_core::operacoes::validation::{DataOp, NumeroOp, QuandoValidacao, Regra, Validacao};

    let Some(json) = sheet.va.as_deref() else { return String::new() };
    let Ok(lista) = serde_json::from_str::<Vec<Validacao>>(json) else { return String::new() };
    let mut itens = String::new();
    let mut n = 0usize;
    for v in &lista {
        if v.ranges.is_empty() {
            continue;
        }
        // (type, operator, formula1, formula2), fórmulas já em inglês e sem `=`.
        let (tipo, operador, f1, f2): (&str, Option<&str>, String, Option<String>) = match &v.regra {
            Regra::Lista { valores } => {
                let Some(f) = lista_excel(&valores.iter().map(String::as_str).collect::<Vec<_>>(), &sheet.name) else { continue };
                ("list", None, f, None)
            }
            Regra::Intervalo { origem } => {
                let area = format!(
                    "${}${}:${}${}",
                    col_name(origem.c0),
                    origem.r0 + 1,
                    col_name(origem.c1),
                    origem.r1 + 1
                );
                let area = match &origem.sheet {
                    Some(aba) => format!("{}!{area}", quote_sheet(aba)),
                    None => area,
                };
                ("list", None, area, None)
            }
            Regra::Formula { formula } => ("list", None, formula_to_excel(formula), None),
            Regra::Personalizada { formula } => ("custom", None, formula_to_excel(formula), None),
            // Várias listas (#176) não existem no Excel: vira uma lista só. Com itens escritos, todos juntos;
            // com fonte em fórmula, a do primeiro grupo (as outras se perdem no .xlsx).
            Regra::Listas { grupos } => {
                let grupos: Vec<_> = grupos.iter().filter(|g| !g.separador).collect();
                match grupos.iter().map(|g| g.itens_literais()).collect::<Option<Vec<_>>>() {
                    Some(itens) => {
                        let itens = itens.concat();
                        let Some(f) = lista_excel(&itens.iter().map(String::as_str).collect::<Vec<_>>(), &sheet.name) else { continue };
                        ("list", None, f, None)
                    }
                    None => match grupos.iter().find(|g| g.itens_literais().is_none()) {
                        Some(g) => ("list", None, formula_to_excel(&g.fonte), None),
                        None => continue,
                    },
                }
            }
            Regra::Numero { op, a, b, .. } | Regra::Comprimento { op, a, b } => {
                let inteiro = matches!(&v.regra, Regra::Numero { inteiro: true, .. });
                let operador = match op {
                    NumeroOp::Entre => "between",
                    NumeroOp::Fora => "notBetween",
                    NumeroOp::Igual => "equal",
                    NumeroOp::Diferente => "notEqual",
                    NumeroOp::Maior => "greaterThan",
                    NumeroOp::Menor => "lessThan",
                    NumeroOp::MaiorIgual => "greaterThanOrEqual",
                    NumeroOp::MenorIgual => "lessThanOrEqual",
                };
                let dois = matches!(op, NumeroOp::Entre | NumeroOp::Fora);
                let f2 = if dois { Some(to_js_string(b.unwrap_or(*a))) } else { None };
                let tipo = if matches!(&v.regra, Regra::Comprimento { .. }) { "textLength" } else if inteiro { "whole" } else { "decimal" };
                (tipo, Some(operador), to_js_string(*a), f2)
            }
            Regra::Data { op, a, b } => {
                let Some(sa) = serie_da_data(a) else { continue };
                match op {
                    DataOp::Entre => {
                        let sb = b.as_deref().and_then(serie_da_data).unwrap_or(sa);
                        ("date", Some("between"), sa.to_string(), Some(sb.to_string()))
                    }
                    DataOp::Antes => ("date", Some("lessThan"), sa.to_string(), None),
                    DataOp::Depois => ("date", Some("greaterThan"), sa.to_string(), None),
                }
            }
            // Hora: o Excel guarda a fração do dia.
            Regra::Hora { op, a, b } => {
                use feathersheet_core::operacoes::validation::parse_hora_segundos;
                let dia = |t: &str| parse_hora_segundos(&Value::Text(t.to_string())).map(|s| (s as f64 / 86_400.0).to_string());
                let Some(fa) = dia(a) else { continue };
                let operador = match op {
                    NumeroOp::Entre => "between",
                    NumeroOp::Fora => "notBetween",
                    NumeroOp::Igual => "equal",
                    NumeroOp::Diferente => "notEqual",
                    NumeroOp::Maior => "greaterThan",
                    NumeroOp::Menor => "lessThan",
                    NumeroOp::MaiorIgual => "greaterThanOrEqual",
                    NumeroOp::MenorIgual => "lessThanOrEqual",
                };
                let f2 = if matches!(op, NumeroOp::Entre | NumeroOp::Fora) {
                    Some(b.as_deref().and_then(dia).unwrap_or_else(|| fa.clone()))
                } else {
                    None
                };
                ("time", Some(operador), fa, f2)
            }
            // Sem tipo próprio no Excel: personalizada, relativa à primeira
            // célula da regra (caixa, e-mail, URL, contém, começa com).
            outra => {
                let alvo = cell_name(v.ranges[0].r0, v.ranges[0].c0);
                let Some(f) = crate::xlsx_validacao_custom::formula_custom(outra, &alvo) else { continue };
                ("custom", None, f, None)
            }
        };
        n += 1;
        let _ = write!(itens, "<dataValidation type=\"{tipo}\"");
        if let Some(op) = operador {
            let _ = write!(itens, " operator=\"{op}\"");
        }
        // Recusar = "Parar"; Avisar = "Aviso" (deixa passar depois de perguntar).
        let estilo = match v.quando {
            QuandoValidacao::Recusar => "stop",
            QuandoValidacao::Avisar => "warning",
            QuandoValidacao::Informar => "information",
        };
        let _ = write!(itens, " errorStyle=\"{estilo}\" allowBlank=\"1\" showErrorMessage=\"1\"");
        // Limites do Excel: títulos 32 caracteres, textos 255.
        let corta = |t: &Option<String>, max: usize| {
            t.as_deref().map(str::trim).filter(|t| !t.is_empty()).map(|t| t.chars().take(max).collect::<String>())
        };
        if let Some(t) = corta(&v.mensagens.erro_titulo, 32) {
            let _ = write!(itens, " errorTitle=\"{}\"", escape_xml(&t));
        }
        if let Some(msg) = corta(&v.mensagem, 255) {
            let _ = write!(itens, " error=\"{}\"", escape_xml(&msg));
        }
        let (pt, px) = (corta(&v.mensagens.entrada_titulo, 32), corta(&v.mensagens.entrada_texto, 255));
        if pt.is_some() || px.is_some() {
            itens.push_str(" showInputMessage=\"1\"");
            if let Some(t) = pt {
                let _ = write!(itens, " promptTitle=\"{}\"", escape_xml(&t));
            }
            if let Some(t) = px {
                let _ = write!(itens, " prompt=\"{}\"", escape_xml(&t));
            }
        }
        let _ = write!(itens, " sqref=\"{}\"><formula1>{}</formula1>", sqref(&v.ranges), escape_xml(&f1));
        if let Some(f2) = f2 {
            let _ = write!(itens, "<formula2>{}</formula2>", escape_xml(&f2));
        }
        itens.push_str("</dataValidation>");
    }
    if n == 0 {
        return String::new();
    }
    format!("<dataValidations count=\"{n}\">{itens}</dataValidations>")
}

/// `<sheetProtection>`: cada permissão escrita por extenso ("1" = proibido,
/// como no Excel) e a senha no hash SHA-512 do próprio Excel.
fn protecao_xml(p: &feathersheet_core::planilha::sheet::protecao::ProtecaoPlanilha) -> String {
    use feathersheet_core::planilha::sheet::protecao::Permissao;
    let mut s = String::from("<sheetProtection");
    if let Some(senha) = &p.senha {
        let _ = write!(s, " algorithmName=\"{}\" hashValue=\"{}\" saltValue=\"{}\" spinCount=\"{}\"",
            escape_xml(&senha.algoritmo), escape_xml(&senha.hash), escape_xml(&senha.sal), senha.giros);
    }
    s.push_str(" sheet=\"1\"");
    for (permissao, _, atributo) in Permissao::TODAS {
        let _ = write!(s, " {atributo}=\"{}\"", if p.permite(permissao) { 0 } else { 1 });
    }
    s.push_str("/>");
    s
}

/// `<protectedRanges>` (Permitir edição de intervalos) a partir do `pr` da aba. Intervalo com
/// senha de outro formato (o PBKDF2 do app antigo) não tem como ir para o Excel e fica de fora.
fn intervalos_xml(pr: Option<&str>) -> String {
    let lista: Vec<serde_json::Value> = pr.and_then(|t| serde_json::from_str(t).ok()).unwrap_or_default();
    let itens: String = lista.iter().filter_map(|i| {
        let a = &i["area"];
        let n = |k: &str| a[k].as_u64().map(|v| v as u32);
        let (r0, c0, r1, c1) = (n("r0")?, n("c0")?, n("r1")?, n("c1")?);
        let nome = i["descricao"].as_str().filter(|d| !d.is_empty()).unwrap_or("Intervalo");
        let s = &i["senha"];
        let senha = match (s["alg"].as_str(), s["hash"].as_str(), s["sal"].as_str(), s["giros"].as_u64()) {
            _ if s.is_null() => String::new(),
            (Some(alg), Some(hash), Some(sal), Some(giros)) => format!(" algorithmName=\"{}\" hashValue=\"{}\" saltValue=\"{}\" spinCount=\"{giros}\"",
                escape_xml(alg), escape_xml(hash), escape_xml(sal)),
            _ => return None,
        };
        Some(format!("<protectedRange name=\"{}\" sqref=\"{}:{}\"{senha}/>", escape_xml(nome), cell_name(r0.min(1_048_575), c0.min(16_383)), cell_name(r1.min(1_048_575), c1.min(16_383))))
    }).collect();
    if itens.is_empty() { String::new() } else { format!("<protectedRanges>{itens}</protectedRanges>") }
}

/// O `sheetN.xml` de uma aba e as relações dela (só quando há link).
fn aba_xml(
    pasta: &Workbook,
    indice: usize,
    estilos: &mut TabelaDeEstilos,
    textos: &mut TextosCompartilhados,
) -> (String, Option<String>) {
    let sheet = &pasta.aba(indice).expect("índice dentro da pasta").sheet;
    let mut chaves = chaves_ocupadas(sheet);
    // Avalia as fórmulas soltas (as de matriz nunca vão empacotadas) para o
    // derramamento existir, e põe as células derramadas na lista.
    for (&k, c) in &sheet.cells {
        if c.raw.starts_with('=') {
            let _ = pasta.valor(indice, key_row(k), key_col(k));
        }
    }
    let areas = sheet.areas_derramadas();
    let ha_derrame = areas.iter().any(|a| a.r0 != a.r1 || a.c0 != a.c1);
    if ha_derrame {
        for a in &areas {
            for r in a.r0..=a.r1 {
                for c in a.c0..=a.c1 {
                    chaves.push(key(r, c));
                }
            }
        }
        chaves.sort_unstable();
        chaves.dedup();
    }
    // Altura (`None` = padrão) e tópico de cada linha que tem algo além das células.
    let topicos = &sheet.topicos;
    let mut alturas: BTreeMap<u32, Option<u32>> = sheet.row_heights.iter().map(|(&r, &h)| (r, Some(h))).collect();
    for &r in topicos.linhas.niveis.keys().chain(topicos.linhas.recolhidas.iter()).chain(sheet.row_styles.keys()) {
        alturas.entry(r).or_insert(None);
    }
    let mut links: Vec<(String, String)> = Vec::new();
    let mut escritor =
        Escritor { pasta, indice, sheet, estilos, textos, padroes: Vec::new(), xfs: HashMap::new(), memo_textos: Vec::new(), ha_derrame,
            externo: !(sheet.col_styles.is_empty() && sheet.row_styles.is_empty() && sheet.sheet_style.is_none()) };

    // Em ordem: o formato pede, e o Excel "repara" o arquivo que vem fora dela.
    let mut larguras: BTreeMap<u32, Option<u32>> = sheet.col_widths.iter().map(|(&c, &w)| (c, Some(w))).collect();
    for &c in topicos.colunas.niveis.keys().chain(topicos.colunas.recolhidas.iter()).chain(sheet.col_styles.keys()) {
        larguras.entry(c).or_insert(None);
    }
    // Formato da coluna inteira (`<col style>`): vale nas células vazias dela, como no Excel.
    let estilo_coluna: HashMap<u32, usize> = sheet.col_styles.iter().map(|(&c, e)| {
        let mut e = e.clone();
        e.remove("link");
        (c, escritor.estilos.add(e, None))
    }).collect();
    // Formato da linha inteira (`<row s customFormat>`) e da aba inteira. A aba vai como
    // `<col style>` em todas as colunas, mas só sem formato de coluna: o leitor reconhece
    // "todas iguais até XFD" como estilo da aba (com colunas próprias no meio, viraria
    // uma cópia por coluna).
    let sem_link = |e: &EstiloParcial| { let mut e = e.clone(); e.remove("link"); e };
    let estilo_linha: HashMap<u32, usize> = sheet.row_styles.iter()
        .map(|(&r, e)| (r, escritor.estilos.add(sem_link(e), None))).collect();
    let estilo_aba = sheet.sheet_style.as_ref().filter(|_| sheet.col_styles.is_empty())
        .map(|e| escritor.estilos.add(sem_link(e), None)).filter(|&x| x != 0);
    // Colunas ocultas até o fim: um `<col>` só, de N até XFD, no fim da lista.
    let colunas_desde = sheet.colunas_ocultas_desde.filter(|&n| n < MAX_COLS_XLSX);
    if let Some(n) = colunas_desde { larguras.retain(|&c, _| c < n); }
    let largura_padrao = to_js_string(arredondar(px_para_largura(sheet.largura_padrao.unwrap_or(LARGURA_PADRAO_PX))));
    // As faixas sem `<col>` própria, com o estilo da aba (do fim da anterior até a próxima).
    let faixa_da_aba = |de: u32, ate: u32| -> String {
        match estilo_aba {
            Some(xf) if de <= ate => format!("<col min=\"{}\" max=\"{}\" width=\"{largura_padrao}\" style=\"{xf}\"/>", de + 1, ate + 1),
            _ => String::new(),
        }
    };
    let cols = if larguras.is_empty() && colunas_desde.is_none() && estilo_aba.is_none() {
        String::new()
    } else {
        let mut proxima = 0u32;
        let mut itens: String = larguras
            .iter()
            .map(|(&c, w)| {
                // Coluna A com largura: sem buraco antes (com `c - 1` saturado dava a faixa A:A repetida).
                let mut col = if c > proxima { faixa_da_aba(proxima, c - 1) } else { String::new() };
                proxima = c + 1;
                let _ = write!(col, "<col min=\"{0}\" max=\"{0}\"", c + 1);
                match w {
                    // Oculta: `hidden` com a largura de antes de ocultar (o Excel devolve ela ao reexibir).
                    Some(0) => match sheet.dimensoes_ocultadas.get(&(true, c)) {
                        Some(&px) => { let _ = write!(col, " width=\"{}\" hidden=\"1\" customWidth=\"1\"", to_js_string(arredondar(px_para_largura(px)))); }
                        None => { let _ = write!(col, " width=\"{}\" hidden=\"1\"", to_js_string(arredondar(px_para_largura(sheet.largura_padrao.unwrap_or(LARGURA_PADRAO_PX))))); }
                    },
                    Some(w) => { let _ = write!(col, " width=\"{}\" customWidth=\"1\"", to_js_string(arredondar(px_para_largura(*w)))); }
                    None => { let _ = write!(col, " width=\"{}\"", to_js_string(arredondar(px_para_largura(sheet.largura_padrao.unwrap_or(LARGURA_PADRAO_PX))))); }
                }
                if let Some(xf) = estilo_coluna.get(&c).copied().or(estilo_aba).filter(|&x| x != 0) { let _ = write!(col, " style=\"{xf}\""); }
                col.push_str(&atributos_topico(&topicos.colunas, c));
                col.push_str("/>");
                col
            })
            .collect();
        itens.push_str(&faixa_da_aba(proxima, colunas_desde.unwrap_or(MAX_COLS_XLSX).saturating_sub(1)));
        let resto = colunas_desde.map_or(String::new(), |n| format!(
            "<col min=\"{}\" max=\"{MAX_COLS_XLSX}\" width=\"{largura_padrao}\" hidden=\"1\"{}/>", n + 1,
            estilo_aba.map_or(String::new(), |xf| format!(" style=\"{xf}\""))));
        format!("<cols>{itens}{resto}</cols>")
    };
    // Linhas ocultas até o fim: `zeroHeight` oculta toda linha não listada,
    // então as visíveis (0..N) vão todas, mesmo vazias; as de N em diante
    // que tiverem células saem com `hidden`.
    let linhas_desde = sheet.linhas_ocultas_desde.filter(|&n| n < MAX_ROWS_XLSX);

    // O XML sai num `String` só, sem montar o corpo à parte e copiá-lo no
    // fim: no `spotify_full` o corpo tem 2,7 GB.
    // Largura padrão das colunas (Formatar ▾ → Largura padrão): vem antes do <cols>.
    // Sempre declarada: sem ela o Excel assume 64 px por coluna e 20 px por linha
    // (esta é igual: 15 pt), e gráficos/layout saem mais estreitos que no app.
    let formato = format!(
        "<sheetFormatPr baseColWidth=\"8\" defaultColWidth=\"{}\" defaultRowHeight=\"{}\"{}{}/>",
        to_js_string(arredondar(px_para_largura(sheet.largura_padrao.unwrap_or(LARGURA_PADRAO_PX)))),
        // Altura padrão que veio do .xlsx (`Sheet::altura_padrao`); `customHeight` faz o Excel usá-la.
        sheet.altura_padrao.map_or("15".into(), |px| to_js_string(arredondar(f64::from(px) * 0.75))),
        if sheet.altura_padrao.is_some() { " customHeight=\"1\"" } else { "" },
        if linhas_desde.is_some() { " zeroHeight=\"1\"" } else { "" });
    let vista = vista_xml(indice);
    let mut xml = format!("{XML_DECL}<worksheet xmlns=\"{NS}\" xmlns:r=\"{NS_REL}\">{vista}{formato}{cols}<sheetData>");
    let corpo = &mut xml;
    let mut celulas = String::new();
    let mut i = 0;
    let mut alt = alturas.iter().peekable();
    // Próxima linha visível ainda não escrita (só com `zeroHeight`).
    let mut vazia = 0_u32;
    let escrever_vazias = |corpo: &mut String, vazia: &mut u32, ate: u32| {
        if let Some(n) = linhas_desde {
            while *vazia < ate.min(n) {
                let _ = write!(corpo, "<row r=\"{}\"/>", *vazia + 1);
                *vazia += 1;
            }
        }
    };
    loop {
        // A próxima linha é a menor entre a das células e a das alturas.
        let linha_celula = chaves.get(i).map(|&k| key_row(k));
        let linha_altura = alt.peek().map(|(&r, _)| r);
        let linha = match (linha_celula, linha_altura) {
            (None, None) => {
                escrever_vazias(corpo, &mut vazia, u32::MAX);
                break;
            }
            (Some(a), Some(b)) => a.min(b),
            (Some(a), None) => a,
            (None, Some(b)) => b,
        };
        escrever_vazias(corpo, &mut vazia, linha);
        vazia = vazia.max(linha + 1);
        celulas.clear();
        while let Some(&k) = chaves.get(i) {
            if key_row(k) != linha {
                break;
            }
            if let Some(Some(link)) = escritor.celula(linha, key_col(k), &mut celulas) {
                links.push(link);
            }
            i += 1;
        }
        let extra = if linha_altura == Some(linha) { alt.next().map(|(_, &h)| h) } else { None };
        let visivel_obrigatoria = linhas_desde.is_some_and(|n| linha < n);
        let alem_do_fim = linhas_desde.is_some_and(|n| linha >= n);
        // Linha cujas células não disseram nada e sem altura própria nem tópico não vai.
        if celulas.is_empty() && extra.is_none() && !visivel_obrigatoria {
            continue;
        }
        let _ = write!(corpo, "<row r=\"{}\"", linha + 1);
        match extra.flatten() {
            _ if alem_do_fim => corpo.push_str(" hidden=\"1\""),
            Some(0) => corpo.push_str(" hidden=\"1\""),
            Some(h) => {
                let _ = write!(corpo, " ht=\"{}\" customHeight=\"1\"", to_js_string(arredondar(h as f64 * PX_PARA_PT)));
            }
            None => {}
        }
        if let Some(xf) = estilo_linha.get(&linha).filter(|&&x| x != 0) {
            let _ = write!(corpo, " s=\"{xf}\" customFormat=\"1\"");
        }
        corpo.push_str(&atributos_topico(&topicos.linhas, linha));
        corpo.push('>');
        corpo.push_str(&celulas);
        corpo.push_str("</row>");
    }

    drop(chaves);

    let tabelas = lista_json(&sheet.tb);
    let auto_filtro = tabelas
        .iter()
        .find(|t| t["soFiltro"] == true)
        .and_then(|t| Some((t, retangulo(t.get("area")?)?)))
        .map(|(t, area)| crate::xlsx_write_autofiltro::autofiltro_xml(area, t, &mut |e| estilos.dxf(e)))
        .unwrap_or_default();

    // Células mescladas: no esquema vêm depois do `autoFilter`.
    let mesclas: Vec<_> = lista_json(&sheet.mc).iter().filter_map(retangulo).collect();
    let mescladas = if mesclas.is_empty() {
        String::new()
    } else {
        let itens: String = mesclas
            .iter()
            .map(|&(r0, c0, r1, c1)| format!("<mergeCell ref=\"{}:{}\"/>", cell_name(r0, c0), cell_name(r1, c1)))
            .collect();
        format!("<mergeCells count=\"{}\">{itens}</mergeCells>", mesclas.len())
    };

    // Hiperlinks: depois das mescladas, e o endereço mora nas relações da aba.
    let (hiperlinks, relacoes) = if links.is_empty() {
        (String::new(), None)
    } else {
        // `#Aba!A1` é um lugar desta pasta: vai no `location`, sem relação (A10, 13/11).
        let externos: Vec<_> = links.iter().filter(|(_, alvo)| !alvo.starts_with('#')).collect();
        let mut n = 0;
        let refs: String = links
            .iter()
            .map(|(r, alvo)| match alvo.strip_prefix('#') {
                Some(lugar) => format!("<hyperlink ref=\"{r}\" location=\"{}\"/>", escape_xml(lugar)),
                None => { n += 1; format!("<hyperlink ref=\"{r}\" r:id=\"rIdLink{n}\"/>") }
            })
            .collect();
        let rels: String = externos
            .iter()
            .enumerate()
            .map(|(i, (_, alvo))| {
                format!(
                    "<Relationship Id=\"rIdLink{}\" Type=\"{NS_REL}/hyperlink\" Target=\"{}\" TargetMode=\"External\"/>",
                    i + 1,
                    escape_xml(alvo)
                )
            })
            .collect();
        (
            format!("<hyperlinks>{refs}</hyperlinks>"),
            (!externos.is_empty()).then(|| format!("{XML_DECL}<Relationships xmlns=\"{NS_PKG_REL}\">{rels}</Relationships>")),
        )
    };

    // `protectedRanges` vem logo depois de `sheetProtection` no CT_Worksheet.
    let protecao = sheet.protecao.as_ref().map(protecao_xml).unwrap_or_default() + &intervalos_xml(sheet.pr.as_deref());
    // Ordem do CT_Worksheet: ... mergeCells, conditionalFormatting,
    // dataValidations, hyperlinks, printOptions, pageMargins ...
    let condicional = crate::xlsx_write_condicional::condicional_xml(sheet, &mut |e| estilos.dxf(e));
    let validacoes = validacoes_xml(sheet);
    // Sem `pg`, a página padrão do app (grade e títulos ligados), como ela imprime.
    let pagina = crate::pagina_aba::xml_da_aba(&crate::pagina_aba::ler(sheet.pg.as_deref()), escape_xml);
    let _ = write!(xml, "</sheetData>{protecao}{auto_filtro}{mescladas}{condicional}{validacoes}{hiperlinks}{pagina}</worksheet>");
    xml.shrink_to_fit();
    (xml, relacoes)
}

/// Os arquivos de dentro do `.xlsx`, já escritos, na ordem do TypeScript.
/// É a parte que precisa da pasta; comprimir fica com o [`zipar`].
fn n_abas(pasta: &Workbook) -> usize { pasta.len() }

/// Agora em W3CDTF UTC (`2026-11-08T19:30:00Z`), o formato das datas do `docProps/core.xml`.
pub fn data_w3c_agora() -> String {
    let s = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
    let (a, m, d) = crate::xlsx_read::dias_para_data(s.div_euclid(86_400));
    let r = s.rem_euclid(86_400);
    format!("{a:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z", r / 3600, r / 60 % 60, r % 60)
}


pub fn montar_partes(pasta: &Workbook) -> Vec<(String, Vec<u8>)> {
    montar_partes_formato(pasta, false)
}

/// As partes do pacote; `macros` = `.xlsm`: o livro "com macros" e, se a pasta veio de um
/// `.xlsm`, o `vbaProject.bin` como veio e os `codeName` da pasta e das abas.
pub fn montar_partes_formato(pasta: &Workbook, macros: bool) -> Vec<(String, Vec<u8>)> {
    let mut partes = montar_partes_xlsx(pasta, macros);
    com_tema(pasta, &mut partes);
    if macros {
        com_macros(pasta, &mut partes);
    }
    partes
}

/// O tema da pasta (#80) como `xl/theme/theme1.xml`; sem tema, nada (o Excel usa o Office padrão). "Padrão" (a
/// letra da interface) vira Calibri, que é o que o Excel mostra no lugar.
fn com_tema(pasta: &Workbook, partes: &mut Vec<(String, Vec<u8>)>) {
    let Some(tema) = pasta.tema.as_deref().and_then(|t| serde_json::from_str::<serde_json::Value>(t).ok()) else { return };
    let Some(cores) = tema["cores"].as_array().filter(|c| c.len() == 12) else { return };
    let cor = |i: usize| format!("{:06X}", cores[i].as_u64().unwrap_or(0) & 0xFF_FFFF);
    let fonte = |k: &str| match tema[k].as_str() { None | Some("Padrão") | Some("") => "Calibri".to_string(), Some(f) => escape_xml(f) };
    let nome = escape_xml(tema["nome"].as_str().unwrap_or("FeatherSheet"));
    let nomes = ["dk1", "lt1", "dk2", "lt2", "accent1", "accent2", "accent3", "accent4", "accent5", "accent6", "hlink", "folHlink"];
    // A ordem do arquivo é dk1, lt1, dk2, lt2; a do índice (e a guardada) é lt1, dk1, lt2, dk2.
    let indice = [1, 0, 3, 2, 4, 5, 6, 7, 8, 9, 10, 11];
    let esquema: String = nomes.iter().zip(indice).map(|(n, i)| format!("<a:{n}><a:srgbClr val=\"{}\"/></a:{n}>", cor(i))).collect();
    let solido = "<a:solidFill><a:schemeClr val=\"phClr\"/></a:solidFill>";
    let linha = |w: u32| format!("<a:ln w=\"{w}\"><a:solidFill><a:schemeClr val=\"phClr\"/></a:solidFill></a:ln>");
    let xml = format!(
        "{XML_DECL}<a:theme xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" name=\"{nome}\"><a:themeElements>\
         <a:clrScheme name=\"{nome}\">{esquema}</a:clrScheme>\
         <a:fontScheme name=\"{nome}\"><a:majorFont><a:latin typeface=\"{}\"/><a:ea typeface=\"\"/><a:cs typeface=\"\"/></a:majorFont>\
         <a:minorFont><a:latin typeface=\"{}\"/><a:ea typeface=\"\"/><a:cs typeface=\"\"/></a:minorFont></a:fontScheme>\
         <a:fmtScheme name=\"{nome}\"><a:fillStyleLst>{solido}{solido}{solido}</a:fillStyleLst><a:lnStyleLst>{}{}{}</a:lnStyleLst>\
         <a:effectStyleLst><a:effectStyle><a:effectLst/></a:effectStyle><a:effectStyle><a:effectLst/></a:effectStyle><a:effectStyle><a:effectLst/></a:effectStyle></a:effectStyleLst>\
         <a:bgFillStyleLst>{solido}{solido}{solido}</a:bgFillStyleLst></a:fmtScheme></a:themeElements></a:theme>",
        fonte("titulo"), fonte("corpo"), linha(6350), linha(12700), linha(19050));
    trocar_na_parte(partes, "[Content_Types].xml", "</Types>",
        "<Override PartName=\"/xl/theme/theme1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.theme+xml\"/></Types>");
    trocar_na_parte(partes, "xl/_rels/workbook.xml.rels", "</Relationships>",
        &format!("<Relationship Id=\"rIdTema\" Type=\"{NS_REL}/theme\" Target=\"theme/theme1.xml\"/></Relationships>"));
    partes.push(("xl/theme/theme1.xml".into(), xml.into_bytes()));
}

const CT_LIVRO: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml";
const CT_LIVRO_MACROS: &str = "application/vnd.ms-excel.sheet.macroEnabled.main+xml";

/// Acrescenta numa parte de texto `extra` logo depois da marca de abertura `<tag …>`.
fn inserir_depois_da_abertura(partes: &mut [(String, Vec<u8>)], nome: &str, tag: &str, extra: &str) {
    let Some((_, bytes)) = partes.iter_mut().find(|(n, _)| n == nome) else { return };
    let texto = String::from_utf8_lossy(bytes).into_owned();
    let Some(fim) = texto.find(tag).and_then(|i| texto[i..].find('>').map(|j| i + j + 1)) else { return };
    *bytes = format!("{}{extra}{}", &texto[..fim], &texto[fim..]).into_bytes();
}

fn trocar_na_parte(partes: &mut [(String, Vec<u8>)], nome: &str, de: &str, para: &str) {
    if let Some((_, bytes)) = partes.iter_mut().find(|(n, _)| n == nome) {
        *bytes = String::from_utf8_lossy(bytes).replacen(de, para, 1).into_bytes();
    }
}

fn com_macros(pasta: &Workbook, partes: &mut Vec<(String, Vec<u8>)>) {
    trocar_na_parte(partes, "[Content_Types].xml", CT_LIVRO, CT_LIVRO_MACROS);
    let Some(vba) = pasta.vba.as_ref() else { return };
    trocar_na_parte(partes, "[Content_Types].xml", "<Default Extension=\"xml\"",
        "<Default Extension=\"bin\" ContentType=\"application/vnd.ms-office.vbaProject\"/><Default Extension=\"xml\"");
    // `workbookPr` vem antes de `workbookProtection` e de `bookViews` no CT_Workbook.
    let codigo = format!("codeName=\"{}\"", escape_xml(&vba.nome_pasta));
    if pasta.propriedades.sem_dados_pessoais {
        // Já há um `workbookPr` (removePersonalInformation): o atributo entra nele, não num segundo.
        trocar_na_parte(partes, "xl/workbook.xml", "<workbookPr ", &format!("<workbookPr {codigo} "));
    } else {
        inserir_depois_da_abertura(partes, "xl/workbook.xml", "<workbook ", &format!("<workbookPr {codigo}/>"));
    }
    trocar_na_parte(partes, "xl/_rels/workbook.xml.rels", "</Relationships>",
        "<Relationship Id=\"rIdVba\" Type=\"http://schemas.microsoft.com/office/2006/relationships/vbaProject\" Target=\"vbaProject.bin\"/></Relationships>");
    partes.push(("xl/vbaProject.bin".into(), vba.binario.clone()));
}

fn montar_partes_xlsx(pasta: &Workbook, macros: bool) -> Vec<(String, Vec<u8>)> {
    let mut estilos = TabelaDeEstilos::nova();
    let mut textos = TextosCompartilhados::default();
    let mut abas = Vec::with_capacity(pasta.len());
    // `xl/tables/tableN.xml`: o número é único na pasta inteira, como o `id` da tabela.
    let mut tabelas_partes: Vec<(String, Vec<u8>)> = Vec::new();
    let mut tabelas_partes_id = 0usize;
    // Tinta da aba Desenhar: formas livres num `xl/drawings/drawingN.xml`.
    let mut desenhos: Vec<(usize, String, Option<String>)> = Vec::new();
    // Gráficos (`xl/charts/…`), no mesmo desenho da aba: `xlsx_write_graficos`.
    let mut partes_graficos: Vec<crate::xlsx_write_graficos::ParteGrafico> = Vec::new();
    let dinamicas_por_id = crate::xlsx_write_dinamica::nomes_por_id(pasta);
    let mut contador_graficos = 0usize;
    let mut nomes_graficos = Vec::new();
    let mut midias: Vec<(String, Vec<u8>)> = Vec::new();
    // Comentários: `xl/commentsN.xml` + `xl/drawings/vmlDrawingN.vml`.
    // (aba, (notas, VML)): as notas e os controles de formulário dividem o mesmo VML.
    let mut comentarios: Vec<(usize, (Option<String>, String))> = Vec::new();
    // Tabelas dinâmicas (`xl/pivotCache/…`, `xl/pivotTables/…`): `xlsx_write_dinamica`.
    let mut dinamicas: Vec<crate::xlsx_write_dinamica::ParteDinamica> = Vec::new();
    let mut contador_dinamicas = 0usize;
    // Segmentações de dados das dinâmicas (#145): `xlsx_write_segmentacao`.
    // Os nomes da pasta entram como usados: o `Slicer_…`/`NativeTimeline_…` não pode repetir um deles.
    let mut segmentacoes = crate::xlsx_write_segmentacao::Livro::com_nomes(
        pasta.nomeados().into_iter().map(|n| n.nome).chain(pasta.nomes_formula().into_iter().map(|n| n.nome)));
    let mut arquivos_segmentacoes: Vec<(String, Vec<u8>)> = Vec::new();
    let livros_externos = crate::xlsx_write_vinculos::livros(pasta);
    crate::xlsx_write_vinculos::usar_ordem(&livros_externos);
    for i in 0..pasta.len() {
        let (mut xml, mut rels) = aba_xml(pasta, i, &mut estilos, &mut textos);
        // `.xlsm`: o `codeName` liga o módulo de documento do VBA a esta aba; `sheetPr` é o primeiro
        // filho. Dimensionar para Ajustar mora nele também (`pageSetUpPr fitToPage`).
        let codinome = pasta.codinome_da_aba(i).filter(|_| macros && pasta.vba.is_some())
            .map(|nome| format!(" codeName=\"{}\"", escape_xml(nome))).unwrap_or_default();
        let ajustar = pasta.aba(i).is_some_and(|a| crate::pagina_aba::ler(a.sheet.pg.as_deref()).ajustar.is_some());
        // Cor da guia: `tabColor` vem antes de `pageSetUpPr` no CT_SheetPr.
        let cor = pasta.aba(i).and_then(|a| para_argb(a.sheet.tab_color.clone()))
            .map(|c| format!("<tabColor rgb=\"{c}\"/>")).unwrap_or_default();
        if !codinome.is_empty() || ajustar || !cor.is_empty() {
            if let Some(fim) = xml.find("<worksheet ").and_then(|p| xml[p..].find('>').map(|j| p + j + 1)) {
                let filho = if ajustar { "<pageSetUpPr fitToPage=\"1\"/>" } else { "" };
                xml.insert_str(fim, &format!("<sheetPr{codinome}>{cor}{filho}</sheetPr>"));
            }
        }
        let tn = pasta.aba(i).and_then(|a| a.sheet.tn.as_deref());
        let tinta = crate::tinta_aba::desenho_xlsx(tn);
        let mut novas = crate::xlsx_write_dinamica::da_aba(pasta, i, &mut contador_dinamicas);
        let das_tabelas: Vec<(serde_json::Value, (u32, u32, u32, u32))> = pasta.aba(i).map(|a| lista_json(&a.sheet.tb)).unwrap_or_default()
            .into_iter().filter(|t| t["soFiltro"] != true).filter_map(|t| { let a = retangulo(t.get("area")?)?; Some((t, a)) }).collect();
        // Segmentações de tabela comum: a tabela `k` desta aba vai ter o id `tabelas_partes_id + k + 1` (laço das tabelas).
        let segs_tabela: Vec<crate::xlsx_write_segmentacao::SegmentacaoTabela> = das_tabelas.iter().enumerate().flat_map(|(k, (t, area))| {
            let nomes = crate::xlsx_write_tabelas::nomes_das_colunas(t, *area,
                |c| feathersheet_core::celulas::values::to_text(&pasta.valor(i, area.0, c)));
            t["segmentacoes"].as_array().into_iter().flatten().filter_map(|s| {
                let rel = s["col"].as_u64()? as usize;
                Some(crate::xlsx_write_segmentacao::SegmentacaoTabela {
                    tabela: tabelas_partes_id + k + 1, coluna: rel + 1, campo: nomes.get(rel)?.clone(), area: *area })
            }).collect::<Vec<_>>()
        }).collect();
        let segmentacoes_da_aba = segmentacoes.da_aba(&mut novas, &segs_tabela, i + 1);
        let desenho = crate::xlsx_write_graficos::desenho_da_aba(pasta, i, tinta, &mut contador_graficos, &mut nomes_graficos, &dinamicas_por_id);
        // O cartão da segmentação é uma âncora do desenho da aba; sem desenho, um só com ela.
        let desenho = match (desenho, &segmentacoes_da_aba) {
            (Some(mut d), Some(sg)) => {
                if let Some(fim) = d.xml.rfind("</xdr:wsDr>") { d.xml.insert_str(fim, &sg.ancoras); }
                Some(d)
            }
            (None, Some(sg)) => Some(crate::xlsx_write_graficos::DesenhoAba {
                xml: format!("{XML_DECL}<xdr:wsDr xmlns:xdr=\"http://schemas.openxmlformats.org/drawingml/2006/spreadsheetDrawing\" xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\">{}</xdr:wsDr>", sg.ancoras),
                rels: None, partes: Vec::new(), midias: Vec::new(),
            }),
            (d, None) => d,
        };
        if let Some(desenho) = desenho {
            // `drawing` vem depois de `hyperlinks` no CT_Worksheet.
            if let Some(fim) = xml.rfind("</worksheet>") {
                xml.insert_str(fim, "<drawing r:id=\"rIdTinta\"/>");
            }
            let relacao = format!(
                "<Relationship Id=\"rIdTinta\" Type=\"{NS_REL}/drawing\" Target=\"../drawings/drawing{}.xml\"/>",
                i + 1
            );
            rels = Some(match rels {
                Some(mut r) => {
                    if let Some(fim) = r.rfind("</Relationships>") {
                        r.insert_str(fim, &relacao);
                    }
                    r
                }
                None => format!("{XML_DECL}<Relationships xmlns=\"{NS_PKG_REL}\">{relacao}</Relationships>"),
            });
            partes_graficos.extend(desenho.partes);
            midias.extend(desenho.midias);
            desenhos.push((i + 1, desenho.xml, desenho.rels));
        }
        // Comentários: `legacyDrawing` vem depois de `drawing` no CT_Worksheet.
        let notas = pasta.aba(i).and_then(|a| crate::xlsx_write_comentarios::partes(&a.sheet, i + 1));
        let controles = pasta.aba(i).and_then(|a| crate::xlsx_write_controles::formas_vml(&a.sheet, i + 1));
        let vml = match (&notas, controles) {
            (Some((_, v)), Some(c)) => Some(v.replacen("</xml>", &format!("{c}</xml>"), 1)),
            (Some((_, v)), None) => Some(v.clone()),
            (None, Some(c)) => Some(crate::xlsx_write_controles::vml_sozinho(&c, i + 1)),
            (None, None) => None,
        };
        if let Some(vml) = vml {
            let lista = notas.map(|(l, _)| l);
            if let Some(fim) = xml.rfind("</worksheet>") {
                xml.insert_str(fim, "<legacyDrawing r:id=\"rIdVmlNotas\"/>");
            }
            let relacao = format!(
                "{}<Relationship Id=\"rIdVmlNotas\" Type=\"{NS_REL}/vmlDrawing\" Target=\"../drawings/vmlDrawing{n}.vml\"/>",
                if lista.is_some() { format!("<Relationship Id=\"rIdNotas\" Type=\"{NS_REL}/comments\" Target=\"../comments{}.xml\"/>", i + 1) } else { String::new() },
                n = i + 1
            );
            let c = (lista, vml);
            rels = Some(match rels {
                Some(mut r) => {
                    if let Some(fim) = r.rfind("</Relationships>") {
                        r.insert_str(fim, &relacao);
                    }
                    r
                }
                None => format!("{XML_DECL}<Relationships xmlns=\"{NS_PKG_REL}\">{relacao}</Relationships>"),
            });
            comentarios.push((i + 1, c));
        }
        // Dinâmicas com destino nesta aba: só nas relações (o XML da aba não as cita).
        if !novas.is_empty() {
            let relacao: String = novas.iter().map(crate::xlsx_write_dinamica::relacao_da_aba).collect();
            rels = Some(match rels {
                Some(mut r) => {
                    if let Some(fim) = r.rfind("</Relationships>") {
                        r.insert_str(fim, &relacao);
                    }
                    r
                }
                None => format!("{XML_DECL}<Relationships xmlns=\"{NS_PKG_REL}\">{relacao}</Relationships>"),
            });
            dinamicas.extend(novas);
        }
        // As segmentações e linhas do tempo da aba (de dinâmica ou de tabela): o `slicerN.xml` e companhia.
        if let Some(sg) = &segmentacoes_da_aba {
            let relacao = crate::xlsx_write_segmentacao::Livro::relacao_da_aba(sg, i + 1);
            arquivos_segmentacoes.extend(crate::xlsx_write_segmentacao::Livro::arquivos_da_aba(sg, i + 1));
            rels = Some(match rels {
                Some(mut r) => { if let Some(fim) = r.rfind("</Relationships>") { r.insert_str(fim, &relacao); } r }
                None => format!("{XML_DECL}<Relationships xmlns=\"{NS_PKG_REL}\">{relacao}</Relationships>"),
            });
        }
        // Tabelas: `tableParts` vem depois de `drawing`/`legacyDrawing` e antes do `extLst`.
        if !das_tabelas.is_empty() {
            let mut lista = String::new();
            let mut relacao = String::new();
            for (t, area) in &das_tabelas {
                tabelas_partes_id += 1;
                let id = tabelas_partes_id;
                let titulo = |c: u32| feathersheet_core::celulas::values::to_text(&pasta.valor(i, area.0, c));
                let tabela = crate::xlsx_write_tabelas::tabela_xml(t, *area, id, titulo, &mut |e| estilos.dxf(e));
                tabelas_partes.push((format!("xl/tables/table{id}.xml"), tabela.into_bytes()));
                let _ = write!(lista, "<tablePart r:id=\"rIdTabela{id}\"/>");
                let _ = write!(relacao, "<Relationship Id=\"rIdTabela{id}\" Type=\"{NS_REL}/table\" Target=\"../tables/table{id}.xml\"/>");
            }
            if let Some(fim) = xml.rfind("</worksheet>") {
                xml.insert_str(fim, &format!("<tableParts count=\"{}\">{lista}</tableParts>", das_tabelas.len()));
            }
            rels = Some(match rels {
                Some(mut r) => { if let Some(fim) = r.rfind("</Relationships>") { r.insert_str(fim, &relacao); } r }
                None => format!("{XML_DECL}<Relationships xmlns=\"{NS_PKG_REL}\">{relacao}</Relationships>"),
            });
        }
        // Minigráficos e segmentações: o `extLst` é o último filho do CT_Worksheet, um só para os dois.
        let mut ext = pasta.aba(i).and_then(|a| crate::xlsx_write_minigraficos::ext_da_aba(&a.sheet)).unwrap_or_default();
        // Barras de dados com cor negativa: o bloco x14 vem primeiro, como o Excel grava.
        if let Some(cf) = pasta.aba(i).and_then(|a| crate::xlsx_write_condicional::ext_da_aba(&a.sheet)) {
            ext = match ext.strip_prefix("<extLst>") {
                Some(resto) => format!("<extLst>{cf}{resto}"),
                None => format!("<extLst>{cf}</extLst>"),
            };
        }
        if let Some(sg) = &segmentacoes_da_aba {
            let da_segmentacao = crate::xlsx_write_segmentacao::Livro::ext_da_aba(sg);
            match ext.rfind("</extLst>") {
                Some(fim) => ext.insert_str(fim, &da_segmentacao),
                None => ext = format!("<extLst>{da_segmentacao}</extLst>"),
            }
        }
        if !ext.is_empty() {
            if let Some(fim) = xml.rfind("</worksheet>") {
                xml.insert_str(fim, &ext);
            }
        }
        abas.push((xml, rels));
    }

    let nomes_das_abas = pasta.nomes();
    let n = nomes_das_abas.len();
    let ha_metadata = textos.usou_cm;
    // Aba oculta vira `state="hidden"` (o modelo só tem bool: `veryHidden`
    // lido volta como `hidden`). O Excel exige ao menos uma aba visível e a
    // aba ativa nunca pode ser oculta: se todas estiverem ocultas, a primeira
    // fica visível; `activeTab` é sempre a primeira visível.
    let mut ocultas: Vec<bool> = (0..n_abas(pasta)).map(|i| pasta.aba(i).is_some_and(|a| a.sheet.oculta)).collect();
    if !ocultas.is_empty() && ocultas.iter().all(|&o| o) { ocultas[0] = false; }
    let aba_ativa = ocultas.iter().position(|&o| !o).unwrap_or(0);
    let entradas_abas: String = nomes_das_abas
        .iter()
        .enumerate()
        .map(|(i, nome)| {
            let estado = if ocultas.get(i).copied().unwrap_or(false) { " state=\"hidden\"" } else { "" };
            format!("<sheet name=\"{}\" sheetId=\"{}\"{estado} r:id=\"rId{}\"/>", escape_xml(nome), i + 1, i + 1)
        })
        .collect();
    let nomeados = pasta.nomeados();
    // Área de impressão e títulos de cada aba (`pg`); um nome antigo igual na mesma aba sai.
    let mut de_pagina: Vec<(usize, &str, String)> = Vec::new();
    for (i, nome) in nomes_das_abas.iter().enumerate() {
        let p = crate::pagina_aba::ler(pasta.aba(i).and_then(|a| a.sheet.pg.as_deref()));
        if let Some(t) = crate::pagina_aba::texto_area(&p, nome) { de_pagina.push((i, "_xlnm.Print_Area", t)); }
        if let Some(t) = crate::pagina_aba::texto_titulos(&p, nome) { de_pagina.push((i, "_xlnm.Print_Titles", t)); }
    }
    let aba_do_nome = |nm: &feathersheet_core::planilha::workbook::Nomeado| nm.area.sheet.as_deref()
        .and_then(|s| nomes_das_abas.iter().position(|n| n.eq_ignore_ascii_case(s))).unwrap_or(0);
    let nomeados: Vec<_> = nomeados.into_iter().filter(|nm| !de_pagina.iter()
        .any(|(i, nome, _)| nm.nome.eq_ignore_ascii_case(nome) && aba_do_nome(nm) == *i)).collect();
    // Valor/fórmula e nome de uma aba só; o de uma aba que não existe mais não vai.
    let nomes_formula: Vec<(String, String)> = pasta.nomes_formula().into_iter().filter_map(|n| {
        let local = match n.aba.as_deref() {
            Some(a) => format!(" localSheetId=\"{}\"", nomes_das_abas.iter().position(|x| x.eq_ignore_ascii_case(a))?),
            None => String::new(),
        };
        let texto = formula_to_excel(&n.formula);
        Some((format!("<definedName name=\"{}\"{local}>", escape_xml(&n.nome)), escape_xml(texto.strip_prefix('=').unwrap_or(&texto))))
    }).collect();
    let nomes_segmentacoes = segmentacoes.nomes_definidos();
    let nomes_definidos = if nomeados.is_empty() && de_pagina.is_empty() && nomes_graficos.is_empty() && nomes_formula.is_empty() && nomes_segmentacoes.is_empty() {
        String::new()
    } else {
        let primeira = nomes_das_abas.first().cloned().unwrap_or_else(|| "Planilha1".to_string());
        let itens: String = nomeados
            .iter()
            .map(|nm| {
                let a = &nm.area;
                // A aba do nome; sem ela (ou com uma que não existe mais), a primeira.
                let aba = a.sheet.as_deref().filter(|s| nomes_das_abas.iter().any(|n| n.eq_ignore_ascii_case(s))).unwrap_or(&primeira);
                let aba = nomes_das_abas.iter().find(|n| n.eq_ignore_ascii_case(aba)).unwrap_or(&primeira);
                let area = format!(
                    "{}!${}${}:${}${}",
                    quote_sheet(aba),
                    col_name(a.c0),
                    a.r0 + 1,
                    col_name(ate_o_excel_coluna(a.c1)),
                    ate_o_excel_linha(a.r1) + 1
                );
                // Os nomes internos do Excel (`_xlnm._FilterDatabase`, `_xlnm.Print_Area`) são da aba:
                // sem o `localSheetId`, o Excel acusa o arquivo.
                let local = if nm.nome.to_lowercase().starts_with("_xlnm.") {
                    let i = nomes_das_abas.iter().position(|n| n == aba).unwrap_or(0);
                    let oculto = if nm.nome.eq_ignore_ascii_case("_xlnm._FilterDatabase") { " hidden=\"1\"" } else { "" };
                    format!(" localSheetId=\"{i}\"{oculto}")
                } else { String::new() };
                format!("<definedName name=\"{}\"{local}>{}</definedName>", escape_xml(&nm.nome), escape_xml(&area))
            })
            .chain(de_pagina.iter().map(|(i, nome, texto)| {
                format!("<definedName name=\"{nome}\" localSheetId=\"{i}\">{}</definedName>", escape_xml(texto))
            }))
            .chain(nomes_formula.iter().map(|(abre, texto)| format!("{abre}{texto}</definedName>")))
            .chain(nomes_graficos.iter().enumerate().map(|(i, f)| {
                format!("<definedName name=\"_xlchart.v1.{i}\" hidden=\"1\">{}</definedName>", escape_xml(f))
            }))
            .collect();
        format!("<definedNames>{itens}{nomes_segmentacoes}</definedNames>")
    };

    let tipos_abas: String = (1..=n)
        .map(|i| {
            format!(
                "<Override PartName=\"/xl/worksheets/sheet{i}.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml\"/>"
            )
        })
        .chain(std::iter::once(crate::xlsx_write_graficos::tipos_de_conteudo(&partes_graficos)))
        .chain(desenhos.iter().map(|(i, _, _)| {
            format!("<Override PartName=\"/xl/drawings/drawing{i}.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.drawing+xml\"/>")
        }))
        .chain(comentarios.iter().filter(|(_, (lista, _))| lista.is_some()).map(|(i, _)| {
            format!("<Override PartName=\"/xl/comments{i}.xml\" ContentType=\"{}\"/>", crate::xlsx_write_comentarios::TIPO_COMENTARIOS)
        }))
        .chain(std::iter::once(crate::xlsx_write_dinamica::tipos_de_conteudo(&dinamicas)))
        .chain(std::iter::once(crate::xlsx_write_vinculos::tipos_de_conteudo(&livros_externos)))
        .chain(std::iter::once(segmentacoes.tipos_de_conteudo()))
        .chain(tabelas_partes.iter().map(|(caminho, _)| format!(
            "<Override PartName=\"/{caminho}\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.table+xml\"/>")))
        .collect();
    let tipo_vml = if comentarios.is_empty() {
        String::new()
    } else {
        format!("<Default Extension=\"vml\" ContentType=\"{}\"/>", crate::xlsx_write_comentarios::TIPO_VML)
    };
    let (partes_imagens, tipos_imagens, rels_imagens) = if textos.imagens.is_empty() { Default::default() }
        else { crate::xlsx_write_imagens_celula::partes(&textos.imagens) };
    let metadata = (ha_metadata || !textos.imagens.is_empty())
        .then(|| crate::xlsx_write_imagens_celula::metadata_xml(ha_metadata, textos.imagens.len()));
    let tipo_metadata = if metadata.is_some() {
        format!("<Override PartName=\"/xl/metadata.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.sheetMetadata+xml\"/>{tipos_imagens}")
    } else {
        String::new()
    };
    let rel_metadata = if metadata.is_some() {
        format!("<Relationship Id=\"rIdMetadata\" Type=\"{NS_REL}/sheetMetadata\" Target=\"metadata.xml\"/>{rels_imagens}")
    } else {
        String::new()
    };
    // Revisão › Proteger Pasta de Trabalho: só a estrutura (abas), como o Excel grava.
    let protecao_pasta = pasta.propriedades.protecao_estrutura.as_ref().map(|p| match &p.senha {
        Some(s) => format!("<workbookProtection workbookAlgorithmName=\"{}\" workbookHashValue=\"{}\" workbookSaltValue=\"{}\" workbookSpinCount=\"{}\" lockStructure=\"1\"/>",
            escape_xml(&s.algoritmo), escape_xml(&s.hash), escape_xml(&s.sal), s.giros),
        None => "<workbookProtection lockStructure=\"1\"/>".to_string(),
    }).unwrap_or_default();
    let protecao_pasta = if pasta.propriedades.sem_dados_pessoais {
        format!("<workbookPr removePersonalInformation=\"1\"/>{protecao_pasta}")
    } else { protecao_pasta };
    // Propriedades do arquivo (Arquivo → Informações no Excel): só quando há autor.
    let props = &pasta.propriedades;
    let (tipo_props, rel_props) = if props.vazia() {
        (String::new(), String::new())
    } else {
        (
            "<Override PartName=\"/docProps/core.xml\" ContentType=\"application/vnd.openxmlformats-package.core-properties+xml\"/><Override PartName=\"/docProps/app.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.extended-properties+xml\"/>".to_string(),
            format!("<Relationship Id=\"rId2\" Type=\"http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties\" Target=\"docProps/core.xml\"/><Relationship Id=\"rId3\" Type=\"{NS_REL}/extended-properties\" Target=\"docProps/app.xml\"/>"),
        )
    };
    let rels_abas: String = (1..=n)
        .map(|i| format!("<Relationship Id=\"rId{i}\" Type=\"{NS_REL}/worksheet\" Target=\"worksheets/sheet{i}.xml\"/>"))
        .collect();
    // `pivotCaches` vem depois de `definedNames` no CT_Workbook.
    let caches_dinamicas = crate::xlsx_write_dinamica::caches_do_livro(&dinamicas);
    let rels_dinamicas = crate::xlsx_write_dinamica::relacoes_do_livro(&dinamicas);
    crate::xlsx_write_vinculos::usar_ordem(&[]);
    let externas = crate::xlsx_write_vinculos::referencias_do_livro(&livros_externos);
    let rels_externas = crate::xlsx_write_vinculos::relacoes_do_livro(&livros_externos);
    let ext_livro = segmentacoes.ext_do_livro();
    let rels_segmentacoes = segmentacoes.relacoes_do_livro();

    let mut partes: Vec<(String, Vec<u8>)> = vec![
        (
            "[Content_Types].xml".into(),
            format!(
                "{XML_DECL}<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/><Default Extension=\"png\" ContentType=\"image/png\"/><Default Extension=\"jpeg\" ContentType=\"image/jpeg\"/><Default Extension=\"gif\" ContentType=\"image/gif\"/>{tipo_vml}{tipo_metadata}{tipo_props}<Override PartName=\"/xl/workbook.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml\"/>{tipos_abas}<Override PartName=\"/xl/styles.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml\"/><Override PartName=\"/xl/sharedStrings.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.sharedStrings+xml\"/></Types>"
            )
            .into_bytes(),
        ),
        (
            "_rels/.rels".into(),
            format!(
                "{XML_DECL}<Relationships xmlns=\"{NS_PKG_REL}\"><Relationship Id=\"rId1\" Type=\"{NS_REL}/officeDocument\" Target=\"xl/workbook.xml\"/>{rel_props}</Relationships>"
            )
            .into_bytes(),
        ),
        (
            "xl/workbook.xml".into(),
            format!(
                "{XML_DECL}<workbook xmlns=\"{NS}\" xmlns:r=\"{NS_REL}\">{protecao_pasta}<bookViews><workbookView activeTab=\"{aba_ativa}\" firstSheet=\"{aba_ativa}\"/></bookViews><sheets>{entradas_abas}</sheets>{externas}{nomes_definidos}{caches_dinamicas}{ext_livro}</workbook>"
            )
            .into_bytes(),
        ),
        (
            "xl/_rels/workbook.xml.rels".into(),
            format!(
                "{XML_DECL}<Relationships xmlns=\"{NS_PKG_REL}\">{rels_abas}<Relationship Id=\"rIdStyles\" Type=\"{NS_REL}/styles\" Target=\"styles.xml\"/><Relationship Id=\"rIdStrings\" Type=\"{NS_REL}/sharedStrings\" Target=\"sharedStrings.xml\"/>{rel_metadata}{rels_dinamicas}{rels_externas}{rels_segmentacoes}</Relationships>"
            )
            .into_bytes(),
        ),
        ("xl/styles.xml".into(), estilos_xml(&estilos).into_bytes()),
        ("xl/sharedStrings.xml".into(), textos.xml().into_bytes()),
    ];
    if let Some(m) = metadata {
        partes.push(("xl/metadata.xml".into(), m.into_bytes()));
    }
    partes.extend(partes_imagens);
    if !props.vazia() {
        // Ordem livre no core.xml; vazio não vai (o Excel mostra o campo em branco igual).
        let mut core = String::new();
        for (tag, valor) in [("dc:title", &props.titulo), ("dc:subject", &props.assunto), ("dc:creator", &props.autor),
            ("cp:keywords", &props.palavras_chave), ("dc:description", &props.comentarios),
            ("cp:lastModifiedBy", &props.modificado_por), ("cp:category", &props.categoria)] {
            if !valor.is_empty() { let _ = write!(core, "<{tag}>{}</{tag}>", escape_xml(valor)); }
        }
        for (tag, valor) in [("dcterms:created", &props.criado), ("dcterms:modified", &props.modificado)] {
            if !valor.is_empty() { let _ = write!(core, "<{tag} xsi:type=\"dcterms:W3CDTF\">{}</{tag}>", escape_xml(valor)); }
        }
        partes.push(("docProps/core.xml".into(), format!(
            "{XML_DECL}<cp:coreProperties xmlns:cp=\"http://schemas.openxmlformats.org/package/2006/metadata/core-properties\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\" xmlns:dcterms=\"http://purl.org/dc/terms/\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\">{core}</cp:coreProperties>",
        ).into_bytes()));
        let gerente = if props.gerente.is_empty() { String::new() } else { format!("<Manager>{}</Manager>", escape_xml(&props.gerente)) };
        partes.push(("docProps/app.xml".into(), format!(
            "{XML_DECL}<Properties xmlns=\"http://schemas.openxmlformats.org/officeDocument/2006/extended-properties\"><Application>FeatherSheet</Application>{gerente}<Company>{}</Company></Properties>",
            escape_xml(&props.organizacao),
        ).into_bytes()));
    }
    let mut relacoes = Vec::new();
    for (i, (xml, rels)) in abas.into_iter().enumerate() {
        partes.push((format!("xl/worksheets/sheet{}.xml", i + 1), xml.into_bytes()));
        if let Some(r) = rels {
            relacoes.push((format!("xl/worksheets/_rels/sheet{}.xml.rels", i + 1), r.into_bytes()));
        }
    }
    partes.extend(relacoes);
    for (i, desenho, rels_desenho) in desenhos {
        partes.push((format!("xl/drawings/drawing{i}.xml"), desenho.into_bytes()));
        if let Some(r) = rels_desenho {
            partes.push((format!("xl/drawings/_rels/drawing{i}.xml.rels"), r.into_bytes()));
        }
    }
    partes.extend(partes_graficos.into_iter().map(|p| (p.caminho, p.xml.into_bytes())));
    partes.extend(midias);
    for (i, (lista, vml)) in comentarios {
        if let Some(lista) = lista {
            partes.push((format!("xl/comments{i}.xml"), lista.into_bytes()));
        }
        partes.push((format!("xl/drawings/vmlDrawing{i}.vml"), vml.into_bytes()));
    }
    partes.extend(crate::xlsx_write_dinamica::arquivos(dinamicas));
    partes.extend(tabelas_partes);
    partes.extend(segmentacoes.arquivos());
    partes.extend(arquivos_segmentacoes);
    partes.extend(crate::xlsx_write_vinculos::arquivos(pasta, &livros_externos));
    partes
}

/// A pasta inteira num `.xlsx`.
pub fn gerar_xlsx(pasta: &Workbook) -> Result<Vec<u8>, String> {
    cabe_no_excel(pasta)?;
    zipar(montar_partes(pasta))
}

/// O `.xlsx` guarda até 1.048.576 linhas: além disso o Excel recusa o arquivo e a
/// releitura perderia o resto. Erro antes de gravar, para o usuário salvar em `.fshz`.
fn cabe_no_excel(pasta: &Workbook) -> Result<(), String> {
    let nomes = pasta.nomes();
    // As regras do `renomear_aba`: um `.fshz` antigo (ou o .xlsb) pode trazer nome que o Excel recusa ao abrir.
    for (i, nome) in nomes.iter().enumerate() {
        let ruim = nome.is_empty() || nome.contains(['[', ']', '*', '?', '/', '\\', ':']) || nome.starts_with('\'')
            || nome.ends_with('\'') || nome.encode_utf16().count() > 31
            || nomes[..i].iter().any(|outro| outro.to_lowercase() == nome.to_lowercase());
        if ruim {
            return Err(feathersheet_core::trf!("O Excel não aceita o nome da aba \"{nome}\" (até 31 caracteres, sem [ ] * ? / \\ : e sem repetir). Renomeie a aba antes de salvar em .xlsx."));
        }
    }
    for i in 0..pasta.len() {
        let Some(aba) = pasta.aba(i) else { continue };
        if !aba.sheet.is_empty() && aba.sheet.used_rect().r1 >= MAX_ROWS_XLSX {
            return Err(feathersheet_core::trf!("A aba \"{}\" tem {} linhas e o Excel aceita até {MAX_ROWS_XLSX}. Salve em .fshz para não perder linhas.",
                nomes.get(i).map_or("", String::as_str), aba.sheet.used_rect().r1 + 1,
            ));
        }
    }
    Ok(())
}

thread_local! {
    /// Painéis congelados e linhas de grade de cada aba, só enquanto [`com_vistas`] roda: moram na
    /// tela do app, não na pasta.
    static VISTAS: std::cell::RefCell<Vec<crate::xlsx_read::VistaAba>> = const { std::cell::RefCell::new(Vec::new()) };
    /// Funções chamadas nas fórmulas exportadas (nome internacional), só
    /// enquanto [`gerar_xlsx_com_funcoes`] está montando o arquivo.
    static FUNCOES_USADAS: std::cell::RefCell<Option<std::collections::BTreeSet<String>>> =
        const { std::cell::RefCell::new(None) };
}

/// Roda `gerar` com a vista de cada aba (pela ordem das abas): o `.xlsx` sai com os painéis
/// congelados e as linhas de grade como estão na tela. Sem isto o Ctrl+S de um `.xlsx` os perdia.
pub fn com_vistas<R>(vistas: Vec<crate::xlsx_read::VistaAba>, gerar: impl FnOnce() -> R) -> R {
    VISTAS.with(|v| *v.borrow_mut() = vistas);
    let r = gerar();
    VISTAS.with(|v| v.borrow_mut().clear());
    r
}

/// `<sheetViews>` da aba `indice` (vazio quando é o padrão: grade ligada, nada congelado).
fn vista_xml(indice: usize) -> String {
    let Some(v) = VISTAS.with(|v| v.borrow().get(indice).copied()) else { return String::new() };
    let (linhas, colunas) = v.congelar;
    if v == crate::xlsx_read::VistaAba::default() { return String::new(); }
    let mut grade = String::new();
    if !v.linhas_grade { grade.push_str(" showGridLines=\"0\""); }
    if !v.cabecalhos { grade.push_str(" showRowColHeaders=\"0\""); }
    if !v.zeros { grade.push_str(" showZeros=\"0\""); }
    if v.zoom != 100 { let _ = write!(grade, " zoomScale=\"{}\"", v.zoom.clamp(10, 400)); }
    let painel = if linhas == 0 && colunas == 0 { String::new() } else {
        let ativo = match (linhas > 0, colunas > 0) { (true, true) => "bottomRight", (true, false) => "bottomLeft", _ => "topRight" };
        let x = if colunas > 0 { format!(" xSplit=\"{colunas}\"") } else { String::new() };
        let y = if linhas > 0 { format!(" ySplit=\"{linhas}\"") } else { String::new() };
        format!("<pane{x}{y} topLeftCell=\"{}\" activePane=\"{ativo}\" state=\"frozen\"/>", cell_name(linhas, colunas))
    };
    format!("<sheetViews><sheetView workbookViewId=\"0\"{grade}>{painel}</sheetView></sheetViews>")
}

/// Como [`gerar_xlsx`], devolvendo também as funções usadas nas fórmulas
/// (nome internacional, em maiúscula), para avisar das que o Excel não tem.
pub fn gerar_xlsx_com_funcoes(pasta: &Workbook) -> Result<(Vec<u8>, std::collections::BTreeSet<String>), String> {
    gerar_excel_com_funcoes(pasta, false)
}

/// Como [`gerar_xlsx_com_funcoes`]; `macros` = `.xlsm` (ver [`montar_partes_formato`]).
pub fn gerar_excel_com_funcoes(pasta: &Workbook, macros: bool) -> Result<(Vec<u8>, std::collections::BTreeSet<String>), String> {
    cabe_no_excel(pasta)?;
    TEXTOS_CORTADOS.store(0, std::sync::atomic::Ordering::Relaxed);
    FORMULAS_LONGAS.store(0, std::sync::atomic::Ordering::Relaxed);
    FUNCOES_USADAS.with(|f| *f.borrow_mut() = Some(Default::default()));
    let partes = montar_partes_formato(pasta, macros);
    let usadas = FUNCOES_USADAS.with(|f| f.borrow_mut().take()).unwrap_or_default();
    Ok((zipar(partes)?, usadas))
}

// ============================================================== CSV

/// O texto de um valor como a célula o mostra — o `formatValue` do
/// `style.ts`: só número é formatado.
fn texto_formatado(valor: &Value, estilo: Option<&feathersheet_core::celulas::style::Style>) -> String {
    match valor {
        // O formato personalizado (`0000`, `"Total: "0`) vale como na grade.
        Value::Number(_) if estilo.map(|s| s.format) != Some(NumberFormat::Text) => feathersheet_core::celulas::style::format_value(valor, estilo),
        v => to_text(v),
    }
}

/// Uma aba em CSV/TSV, do jeito que a grade a mostra (o valor formatado, não
/// o texto digitado). O retângulo vai de A1 até a última célula usada, como
/// no TypeScript; o campo leva aspas quando contém aspas, quebra de linha ou
/// o separador.
pub fn gerar_delimitado(pasta: &mut Workbook, indice: usize, separador: char) -> Result<Vec<u8>, String> {
    let viva = pasta.aba_mut(indice).ok_or_else(|| feathersheet_core::trf!("não existe a aba {indice}"))?;
    let (max_r, max_c) = (viva.sheet.max_row_ts(), viva.sheet.max_col_ts());
    let pasta = &*pasta;
    let sheet = &pasta.aba(indice).expect("acabou de ser achada").sheet;
    let precisa_aspas = |c: char| c == '"' || c == '\n' || c == '\r' || c == separador;
    let escrever_campo = |out: &mut String, campo: &str| {
        if campo.chars().any(precisa_aspas) {
            out.push('"');
            out.push_str(&campo.replace('"', "\"\""));
            out.push('"');
        } else {
            out.push_str(campo);
        }
    };
    let sem_estilo_de_fora = sheet.col_styles.is_empty() && sheet.row_styles.is_empty() && sheet.sheet_style.is_none();
    let mut out = String::new();
    for r in 0..=max_r {
        if r > 0 {
            out.push('\n');
        }
        for c in 0..=max_c {
            if c > 0 {
                out.push(separador);
            }
            // Atalho do literal colunar sem estilo nenhum (nem de coluna,
            // linha ou aba): o texto sai direto do pool, e o número do
            // `format_number` sem estilo — o mesmo que o caminho de baixo.
            let k = key(r, c);
            if sem_estilo_de_fora && !sheet.cells.contains_key(&k) && !sheet.styles.contains_key(&k) {
                match sheet.data.cru_em(r, c) {
                    Some(Cru::Texto(id)) => {
                        escrever_campo(&mut out, feathersheet_core::planilha::data_table::sem_marca(sheet.pool.get(id)));
                        continue;
                    }
                    Some(Cru::Numero(n)) => {
                        escrever_campo(&mut out, &format_number(n, None));
                        continue;
                    }
                    None => {}
                }
            }
            let estilo = sheet.estilo_resolvido(r, c);
            escrever_campo(&mut out, &texto_formatado(&pasta.valor(indice, r, c), estilo.as_ref()));
        }
    }
    Ok(out.into_bytes())
}

#[cfg(test)]
mod testes {
    /// LAMBDA com nome vai como o Excel grava (`_xlfn.LAMBDA(_xlpm.x,…)`) e a célula que a chama volta calculando.
    #[test]
    fn lambda_com_nome_vai_e_volta_no_xlsx() {
        let mut pasta = Workbook::new();
        pasta.escrever_celula(0, 0, 0, "200".into());
        pasta.definir_nome_formula("IMPOSTO", "=LAMBDA(x;x*15%)", None);
        pasta.escrever_celula(0, 0, 1, "=IMPOSTO(A1)".into());
        let bytes = gerar_xlsx(&pasta).unwrap();
        let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes.clone())).unwrap();
        let mut wb = String::new();
        std::io::Read::read_to_string(&mut z.by_name("xl/workbook.xml").unwrap(), &mut wb).unwrap();
        assert!(wb.contains("<definedName name=\"IMPOSTO\">_xlfn.LAMBDA(_xlpm.x,_xlpm.x*15%)</definedName>"), "{wb}");
        let (volta, _) = crate::xlsx_read::ler_xlsx_workbook(bytes).unwrap();
        assert_eq!(volta.aba(0).unwrap().sheet.get_raw(0, 1), "=IMPOSTO(A1)");
        assert_eq!(volta.valor(0, 0, 1), Value::Number(30.0));
    }

    /// Bateria com os arquivos do Excel (30/11/2026): controle e `_xHHHH_` literal voltam iguais.
    #[test]
    fn texto_de_celula_com_controle_e_escape_literal() {
        let mut out = String::new();
        super::escrever_texto_celula(&mut out, "a\u{1b}[32m\0 _x0041_ _x00 <b>\r\n");
        assert_eq!(out, "a_x001B_[32m_x0000_ _x005F_x0041_ _x00 &lt;b&gt;_x000D_\n");
    }

    /// #80: o tema da pasta vai como `theme1.xml` (cores na ordem do arquivo, fontes, "Padrão" vira Calibri) e
    /// volta como o mesmo tema; sem tema, nenhum `theme1.xml` (o Excel usa o padrão).
    #[test]
    fn tema_da_pasta_vai_e_volta_no_xlsx() {
        let mut pasta = Workbook::new();
        pasta.escrever_celula(0, 0, 0, "x".into());
        let sem = gerar_xlsx(&pasta).unwrap();
        assert!(zip::ZipArchive::new(std::io::Cursor::new(sem)).unwrap().by_name("xl/theme/theme1.xml").is_err());
        let cores: Vec<u32> = vec![0xFFFFFF, 0x000000, 0xEEF3E8, 0x2F3E2C, 0x2E7D32, 0x8BC34A, 0xA1887F, 0xFFB300, 0x558B2F, 0x6D4C41, 0x1B5E20, 0x795548];
        pasta.tema = Some(serde_json::json!({"nome": "Floresta & Cia", "cores": cores, "titulo": "Georgia", "corpo": "Padrão"}).to_string());
        let bytes = gerar_xlsx(&pasta).unwrap();
        let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes.clone())).unwrap();
        let mut ler = |n: &str| { let mut t = String::new(); std::io::Read::read_to_string(&mut z.by_name(n).unwrap(), &mut t).unwrap(); t };
        let tema = ler("xl/theme/theme1.xml");
        assert!(tema.find("<a:dk1><a:srgbClr val=\"000000\"").unwrap() < tema.find("<a:lt1><a:srgbClr val=\"FFFFFF\"").unwrap());
        assert!(tema.contains("<a:accent1><a:srgbClr val=\"2E7D32\"/>") && tema.contains("typeface=\"Calibri\"") && tema.contains("Floresta &amp; Cia"));
        assert!(ler("[Content_Types].xml").contains("/xl/theme/theme1.xml"));
        assert!(ler("xl/_rels/workbook.xml.rels").contains("theme/theme1.xml"));
        let (lida, _) = crate::xlsx_read::ler_xlsx_workbook(bytes).unwrap();
        let v: serde_json::Value = serde_json::from_str(lida.tema.as_deref().unwrap()).unwrap();
        assert_eq!(v["cores"], serde_json::json!(cores));
        assert_eq!((v["titulo"].as_str(), v["corpo"].as_str(), v["nome"].as_str()), (Some("Georgia"), Some("Calibri"), Some("Floresta & Cia")));
    }

    #[test]
    fn paineis_congelados_e_grade_vao_e_voltam_no_xlsx() {
        use crate::xlsx_read::VistaAba;
        let mut pasta = Workbook::new();
        pasta.escrever_celula(0, 0, 0, "Título".into());
        pasta.criar_aba("Outra");
        let vistas = vec![VistaAba { linhas_grade: false, congelar: (1, 2), ..VistaAba::default() }, VistaAba::default()];
        let bytes = super::com_vistas(vistas.clone(), || gerar_xlsx(&pasta)).unwrap();
        assert_eq!(crate::xlsx_read::ler_vistas_bytes(bytes), vistas);
    }

    #[test]
    fn link_para_dentro_da_pasta_vai_no_location_e_volta() {
        use feathersheet_core::celulas::estilo_parcial::{Campo, EstiloParcial};
        use feathersheet_core::celulas::refs::Rect;
        let mut pasta = Workbook::new();
        pasta.criar_aba("Dados");
        for (r, alvo) in [(0, "#Dados!B2"), (1, "https://exemplo.org")] {
            pasta.escrever_celula(0, r, 0, "ir".into());
            let mut e = EstiloParcial::new();
            e.insert("link".into(), Campo::Texto(alvo.into()));
            pasta.editar(0, |s| s.set_style(&Rect::cell(r, 0), &e));
        }
        let bytes = gerar_xlsx(&pasta).unwrap();
        let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes.clone())).unwrap();
        let mut aba = String::new();
        std::io::Read::read_to_string(&mut z.by_name("xl/worksheets/sheet1.xml").unwrap(), &mut aba).unwrap();
        assert!(aba.contains("location=\"Dados!B2\""), "{aba}");
        let (lida, _) = crate::xlsx_read::ler_xlsx_workbook(bytes).unwrap();
        let link = |r| lida.aba(0).unwrap().sheet.estilo_resolvido(r, 0).and_then(|e| e.link);
        assert_eq!(link(0).as_deref(), Some("#Dados!B2"));
        assert_eq!(link(1).as_deref(), Some("https://exemplo.org"));
    }

    #[test]
    fn texto_longo_e_numero_enorme_nao_estragam_o_arquivo_para_o_excel() {
        assert_eq!(super::no_limite_do_excel(&"a".repeat(40_000)).len(), 32_767);
        assert_eq!(super::no_limite_do_excel("curto"), "curto");
        // Emoji conta 2 unidades UTF-16: não pode cortar no meio.
        let e = "😀".repeat(20_000);
        assert_eq!(super::no_limite_do_excel(&e).chars().count(), 16_383);
        let mut wb = feathersheet_core::planilha::workbook::Workbook::new();
        wb.escrever_celula(0, 0, 0, "a".repeat(40_000));
        wb.escrever_celula(0, 1, 0, "=10^308".into());
        let bytes = super::gerar_xlsx(&wb).unwrap();
        let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
        let mut aba = String::new();
        std::io::Read::read_to_string(&mut z.by_name("xl/worksheets/sheet1.xml").unwrap(), &mut aba).unwrap();
        assert!(aba.contains("<v>#NUM!</v>"), "{aba}");
        let mut sst = String::new();
        std::io::Read::read_to_string(&mut z.by_name("xl/sharedStrings.xml").unwrap(), &mut sst).unwrap();
        assert!(!sst.contains(&"a".repeat(32_768)));
        // Linha além de 1.048.576: erro em vez de arquivo que o Excel recusa.
        wb.escrever_celula(0, super::MAX_ROWS_XLSX, 0, "fora".into());
        assert!(super::gerar_xlsx(&wb).unwrap_err().contains("1048576"));
    }

    use super::*;

    #[test]
    fn exportar_lista_as_funcoes_usadas_para_avisar_das_fora_do_excel() {
        let mut pasta = Workbook::new();
        pasta.escrever_celula(0, 0, 0, "=SOMA(1;2)".into());
        pasta.escrever_celula(0, 1, 0, "=COUNTUNIQUE(A1:A1)".into());
        let (bytes, usadas) = gerar_xlsx_com_funcoes(&pasta).unwrap();
        assert!(!bytes.is_empty());
        assert!(usadas.contains("SUM") && usadas.contains("COUNTUNIQUE"), "{usadas:?}");
        // Fora da exportação nada é coletado.
        let _ = gerar_xlsx(&pasta).unwrap();
        assert!(FUNCOES_USADAS.with(|f| f.borrow().is_none()));
    }

    #[test]
    fn formato_personalizado_vai_e_volta_do_xlsx() {
        use feathersheet_core::celulas::{refs::Rect, style::format_value};
        let mut pasta = Workbook::new();
        pasta.escrever_celula(0, 0, 0, "12".into());
        pasta.escrever_celula(0, 1, 0, "7,25".into());
        for (linha, codigo) in [(0, ";;;"), (1, "0.00\" kWp\"")] {
            let mut e = EstiloParcial::new();
            e.insert("numFmt".into(), Campo::Texto(codigo.into()));
            pasta.editar(0, |s| s.set_style(&Rect::cell(linha, 0), &e));
        }
        let bytes = gerar_xlsx(&pasta).unwrap();
        let (lida, _) = crate::xlsx_read::ler_xlsx_workbook(bytes).unwrap();
        let texto = |r| format_value(&lida.valor(0, r, 0),
            lida.aba(0).unwrap().sheet.estilo_resolvido(r, 0).as_ref());
        assert_eq!(texto(0), "");
        assert_eq!(texto(1), "7,25 kWp");
    }

    #[test]
    fn estilo_da_coluna_inteira_vai_para_o_xlsx() {
        // Negrito na coluna B (o que o app faz ao formatar a coluna inteira): a célula com valor e a
        // vazia voltam em negrito. Antes o .xlsx saía sem nada.
        let mut pasta = Workbook::new();
        pasta.escrever_celula(0, 0, 1, "1234,5".into());
        pasta.escrever_celula(0, 0, 0, "x".into());
        let mut e = EstiloParcial::new();
        e.insert("bold".into(), Campo::Logico(true));
        pasta.editar(0, |s| { s.col_styles.insert(1, e.clone()); });
        let (lida, _) = crate::xlsx_read::ler_xlsx_workbook(gerar_xlsx(&pasta).unwrap()).unwrap();
        let s = &lida.aba(0).unwrap().sheet;
        assert!(s.estilo_resolvido(0, 1).is_some_and(|e| e.bold), "célula da coluna");
        assert!(s.estilo_resolvido(5, 1).is_some_and(|e| e.bold), "vazia da coluna (pelo <col style>)");
        assert!(s.estilo_resolvido(0, 0).is_none_or(|e| !e.bold), "outra coluna sem negrito");
    }

    #[test]
    fn intervalos_liberados_vao_e_voltam_no_xlsx() {
        let pr = serde_json::json!([
            {"id": "a", "descricao": "Metas", "area": {"r0": 1, "c0": 1, "r1": 3, "c1": 2}, "senha": null},
            {"id": "b", "descricao": "Custos", "area": {"r0": 5, "c0": 0, "r1": 5, "c1": 0},
             "senha": {"alg": "SHA-512", "hash": "aGFzaA==", "sal": "c2Fs", "giros": 100000}},
            {"id": "c", "descricao": "Antigo", "area": {"r0": 0, "c0": 0, "r1": 0, "c1": 0},
             "senha": {"alg": "PBKDF2-SHA256", "iteracoes": 600000, "sal": "c2Fs", "hash": "aGFzaA=="}},
        ]);
        let mut pasta = Workbook::new();
        pasta.escrever_celula(0, 0, 0, "x".into());
        pasta.editar(0, |s| s.pr = Some(pr.to_string()));
        let (lida, _) = crate::xlsx_read::ler_xlsx_workbook(gerar_xlsx(&pasta).unwrap()).unwrap();
        let volta: serde_json::Value = serde_json::from_str(lida.aba(0).unwrap().sheet.pr.as_deref().unwrap()).unwrap();
        assert_eq!(volta.as_array().unwrap().len(), 2, "o de senha antiga não vai para o Excel");
        assert_eq!(volta[0]["descricao"], "Metas");
        assert_eq!(volta[0]["area"], pr[0]["area"]);
        assert!(volta[0]["senha"].is_null());
        assert_eq!(volta[1]["senha"], pr[1]["senha"]);
    }

    #[test]
    fn imagens_da_aba_vao_para_o_desenho_e_voltam() {
        use crate::objetos_aba::{Ancora, ImagemObjeto, ObjetoSolto, ObjetosAba, TipoObjeto};
        // PNG 1×1 válido.
        let png = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR4nGNgYGD4DwABBAEAwS2OUAAAAABJRU5ErkJggg==";
        let mut pasta = Workbook::new();
        pasta.escrever_celula(0, 0, 0, "x".into());
        let mut figura = ObjetoSolto::novo_controle(crate::objetos_aba::ControleFormulario::novo(crate::objetos_aba::TipoControleForm::Botao),
            Ancora { linha: 2, coluna: 1, dx: 0.0, dy: 0.0 }, Ancora { linha: 6, coluna: 3, dx: 0.0, dy: 0.0 });
        (figura.id, figura.tipo, figura.controle) = (1, TipoObjeto::Imagem, None);
        figura.imagem = Some(ImagemObjeto { src: png.into(), duotom: None, recorte: None, texto_alt: Some("Logo <da> firma".into()) });
        let lista = ObjetosAba { objetos: vec![figura], ..Default::default() };
        let colada = serde_json::json!([{"id": "a", "src": png, "position": {"x": 10, "y": 10, "width": 40, "height": 40},
            "de": {"linha": 10, "coluna": 0}, "ate": {"linha": 12, "coluna": 1}, "alt": "Foto da obra"}]);
        pasta.editar(0, |s| { s.ob = lista.gravar(); s.im = Some(colada.to_string()); });
        let bytes = gerar_xlsx(&pasta).unwrap();
        let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes.clone())).unwrap();
        assert!(z.by_name("xl/media/image1.png").is_ok() && z.by_name("xl/media/image2.png").is_ok());
        let (lida, _) = crate::xlsx_read::ler_xlsx_workbook(bytes.clone()).unwrap();
        let ob = ObjetosAba::ler(lida.aba(0).unwrap().sheet.ob.as_deref()).unwrap();
        let figuras: Vec<_> = ob.objetos.iter().filter(|o| o.tipo == TipoObjeto::Imagem).collect();
        assert_eq!(figuras.len(), 2);
        assert_eq!((figuras[0].de.linha, figuras[0].de.coluna, figuras[0].ate.linha), (2, 1, 6));
        assert_eq!(figuras[0].imagem.as_ref().unwrap().texto_alt.as_deref(), Some("Logo <da> firma"));
        assert_eq!(figuras[1].imagem.as_ref().unwrap().texto_alt.as_deref(), Some("Foto da obra"), "a colada no app também leva");
        assert!(crate::xlsx_read::nao_convertidos::nao_convertidos(bytes).unwrap().is_empty(), "imagem não pede mais Salvar como");
    }

    #[test]
    fn estilo_da_linha_e_da_aba_inteira_vao_para_o_xlsx() {
        let negrito = || { let mut e = EstiloParcial::new(); e.insert("bold".into(), Campo::Logico(true)); e };
        let italico = || { let mut e = EstiloParcial::new(); e.insert("italic".into(), Campo::Logico(true)); e };
        // Linha 3 em negrito, sem nenhuma célula nela.
        let mut pasta = Workbook::new();
        pasta.escrever_celula(0, 0, 0, "x".into());
        pasta.editar(0, |s| { s.row_styles.insert(2, negrito()); });
        let (lida, _) = crate::xlsx_read::ler_xlsx_workbook(gerar_xlsx(&pasta).unwrap()).unwrap();
        let s = &lida.aba(0).unwrap().sheet;
        assert!(s.row_styles.get(&2).is_some_and(|e| e.contains_key("bold")), "linha 3 volta formatada");
        assert!(s.estilo_resolvido(0, 0).is_none_or(|e| !e.bold));
        // Aba inteira em itálico, com uma largura própria no meio: volta como estilo da aba.
        let mut pasta = Workbook::new();
        pasta.escrever_celula(0, 0, 0, "x".into());
        pasta.editar(0, |s| { s.sheet_style = Some(italico()); s.col_widths.insert(3, 150); });
        let (lida, _) = crate::xlsx_read::ler_xlsx_workbook(gerar_xlsx(&pasta).unwrap()).unwrap();
        let s = &lida.aba(0).unwrap().sheet;
        assert!(s.sheet_style.as_ref().is_some_and(|e| e.contains_key("italic")), "estilo da aba volta");
        assert!(s.col_styles.is_empty(), "sem uma cópia por coluna");
        assert!(s.estilo_resolvido(500, 9000).is_some_and(|e| e.italic));
    }

    #[test]
    fn mascara_de_quatro_secoes_vai_e_volta_do_xlsx() {
        use feathersheet_core::celulas::{formato_personalizado::formatar_completo, refs::Rect};
        let mut pasta = Workbook::new();
        pasta.escrever_celula(0, 0, 0, "-1234".into());
        let codigo = "#,##0.00_);[Vermelho](#,##0.00);\"-\";[Cor10]@";
        let mut e = EstiloParcial::new();
        e.insert("numFmt".into(), Campo::Texto(codigo.into()));
        pasta.editar(0, |s| s.set_style(&Rect::cell(0, 0), &e));
        let bytes = gerar_xlsx(&pasta).unwrap();
        let (lida, _) = crate::xlsx_read::ler_xlsx_workbook(bytes).unwrap();
        let lido = lida.aba(0).unwrap().sheet.estilo_resolvido(0, 0).and_then(|s| s.code).unwrap();
        assert_eq!(lido, "#,##0.00_);[Red](#,##0.00);\"-\";[Color10]@");
        let f = formatar_completo(&lida.valor(0, 0, 0), &lido).unwrap();
        assert_eq!((f.texto.as_str(), f.cor), ("(1.234,00)", Some([255, 0, 0])));
    }

    #[test]
    fn a_referencia_escrita_direto_e_a_do_cell_name() {
        for (r, c) in [(0, 0), (9, 25), (99, 26), (0, 51), (1_048_575, 701), (5, 702), (2_000_000, 16_383)] {
            let mut out = String::new();
            escrever_ref(&mut out, r, c);
            assert_eq!(out, cell_name(r, c));
        }
    }

    #[test]
    fn formula_vai_para_o_ingles_com_a_pontuacao_do_excel() {
        assert_eq!(formula_to_excel("=SOMA(A1:A3;2,5)"), "SUM(A1:A3,2.5)");
        assert_eq!(formula_to_excel("=SOMA(A1; B1)"), "SUM(A1, B1)");
        assert_eq!(formula_to_excel("=SOMA(A1#)*Dados!B2#"), "SUM(_xlfn.ANCHORARRAY(A1))*_xlfn.ANCHORARRAY(Dados!B2)");
        assert_eq!(formula_to_excel("=@A1:A3*2+@SOMA(B1:B2;1)"), "_xlfn.SINGLE(A1:A3)*2+_xlfn.SINGLE(SUM(B1:B2,1))");
        assert_eq!(formula_to_excel("=@C1#"), "_xlfn.SINGLE(_xlfn.ANCHORARRAY(C1))");
        assert_eq!(formula_to_excel("=SE(É.ERRO(A1);#N/D;1)"), "IF(ISERROR(A1),#N/A,1)");
        assert_eq!(formula_to_excel("=SE(A1>1;\"a\"\"b\";FALSO)"), "IF(A1>1,\"a\"\"b\",FALSE)");
        assert_eq!(formula_to_excel("='Meu Plano'!A1+Dados!B2"), "'Meu Plano'!A1+Dados!B2");
        // Coluna ou linha inteira e nome de outra aba também levam as aspas (perdiam, e o arquivo reabria com #NAME?).
        for f in ["'São Paulo'!A:A", "'2024'!$A:$B", "'Jan 2024'!1:1", "'D''Ávila (1)'!C:C", "'São Paulo'!Tot", "Dados!A:A"] {
            assert_eq!(formula_to_excel(&format!("=SOMA({f})")), format!("SUM({f})"));
        }
        for f in ["Vendas[Oba!]", "Vendas[a!b]", "Vendas[[#Tudo],[a!b]]"] {
            assert_eq!(formula_to_excel(&format!("=SOMA({f})")), format!("SUM({f})"));
        }
        assert_eq!(formula_to_excel("={1\\2;3\\4}"), "{1,2;3,4}");
        // Nome definido com nome de função em português (Taxa = TAXA/RATE) não se traduz.
        assert_eq!(formula_to_excel("=A1*(1+Taxa)+SOMA(Media)"), "A1*(1+Taxa)+SUM(Media)");
        assert_eq!(formula_to_excel("=TAXA(10;-100;1000)"), "RATE(10,-100,1000)");
        assert_eq!(formula_to_excel("=MÉDIA(A1:A2)"), "AVERAGE(A1:A2)");
        // Nome que não é apelido fica como foi escrito.
        assert_eq!(formula_to_excel("=sum(A1)"), "sum(A1)");
    }

    #[test]
    fn configuracao_de_pagina_vai_e_volta_pelo_xlsx() {
        use crate::pagina_aba::{gravar, ler, PaginaAba};
        let mut pasta = Workbook::new();
        let b = pasta.criar_aba("Meu Plano");
        pasta.escrever_celula(b, 0, 0, "5".into());
        let p = PaginaAba { papel: 8, paisagem: true, ajustar: Some([1, 0]), grade: Some(false), cabecalhos: Some(true),
            margens: Some([6.35, 6.35, 19.05, 19.05, 7.62, 7.62]), cabecalho: "Vendas & cia".into(),
            areas: vec![[0, 0, 9, 2], [20, 0, 30, 1]], titulos_linhas: Some([0, 0]), ..PaginaAba::default() };
        pasta.editar(b, |s| s.pg = gravar(&p));
        // Nome antigo da mesma área (de antes do `pg`) não duplica.
        let mut velha = feathersheet_core::celulas::refs::Rect::new(0, 0, 1, 1);
        velha.sheet = Some("Meu Plano".into());
        pasta.definir_nome("_xlnm.Print_Area", velha);
        let (lida, _) = crate::xlsx_read::ler_xlsx_workbook(gerar_xlsx(&pasta).unwrap()).unwrap();
        let mut volta = ler(lida.aba(1).unwrap().sheet.pg.as_deref());
        assert_eq!(volta.xlsx_cabecalho.take().as_deref(), Some("&LVendas && cia"));
        assert_eq!(volta, p);
        assert!(lida.nomeados().iter().all(|n| !n.nome.starts_with("_xlnm.Print")), "não vira nome da pasta");
        let primeira = ler(lida.aba(0).unwrap().sheet.pg.as_deref());
        assert_eq!((primeira.grade, primeira.cabecalhos, primeira.areas.len()), (Some(true), Some(true), 0), "padrão do app");
    }

    #[test]
    fn nomes_definidos_e_futuras_e_derrame_vao_e_voltam() {
        use feathersheet_core::celulas::refs::Rect;
        let mut pasta = Workbook::new();
        let b = pasta.criar_aba("Meu Plano");
        pasta.escrever_celula(b, 0, 0, "5".into());
        pasta.escrever_celula(b, 1, 0, "7".into());
        let mut area = Rect::new(0, 0, 1, 0);
        area.sheet = Some("Meu Plano".into());
        pasta.definir_nome("Vendas", area.clone());
        pasta.definir_nome("_xlnm._FilterDatabase", area);
        pasta.escrever_celula(0, 0, 0, "=SEQUÊNCIA(3)".into());
        pasta.escrever_celula(0, 0, 2, "=PROCX(1;A1:A3;A1:A3)".into());
        let partes = montar_partes(&pasta);
        let texto = |n: &str| String::from_utf8(partes.iter().find(|(k, _)| k == n).unwrap().1.clone()).unwrap();
        assert!(texto("xl/workbook.xml").contains("<definedName name=\"Vendas\">&apos;Meu Plano&apos;!$A$1:$A$2</definedName>")
            || texto("xl/workbook.xml").contains("<definedName name=\"Vendas\">'Meu Plano'!$A$1:$A$2</definedName>"));
        assert!(texto("xl/workbook.xml").contains("<definedName name=\"_xlnm._FilterDatabase\" localSheetId=\"1\" hidden=\"1\">"), "nome interno é da aba");
        let aba = texto("xl/worksheets/sheet1.xml");
        assert!(aba.contains("cm=\"1\"><f t=\"array\" ref=\"A1:A3\">_xlfn.SEQUENCE(3)</f><v>1</v>"), "{aba}");
        assert!(aba.contains("<c r=\"A2\"><v>2</v></c>") && aba.contains("<v>3</v>"), "{aba}");
        assert!(aba.contains("_xlfn.XLOOKUP("), "{aba}");
        assert!(partes.iter().any(|(k, _)| k == "xl/metadata.xml"));
        let bytes = gerar_xlsx(&pasta).unwrap();
        let (lida, _) = crate::xlsx_read::ler_xlsx_workbook(bytes).unwrap();
        let nome = lida.nomeados().into_iter().find(|n| n.nome == "Vendas").unwrap();
        assert_eq!(nome.area.sheet.as_deref(), Some("Meu Plano"));
        let f = lida.aba(0).unwrap().sheet.snapshot(0, 0).unwrap().raw;
        assert!(f.starts_with("=SEQU") && !f.contains("_xlfn"), "{f}");
        let g = lida.aba(0).unwrap().sheet.snapshot(0, 2).unwrap().raw;
        assert!(g.starts_with("=PROCX(") && !g.contains("_xlfn"), "{g}");
    }

    #[test]
    fn funcoes_futuras_levam_prefixo() {
        assert_eq!(formula_to_excel("=PROCX(A1;B:B;C:C)"), "_xlfn.XLOOKUP(A1,B:B,C:C)");
        assert_eq!(formula_to_excel("=FILTRO(A1:A3;B1:B3>1)"), "_xlfn._xlws.FILTER(A1:A3,B1:B3>1)");
        assert_eq!(formula_to_excel("=SOMA(SEQUÊNCIA(3))"), "SUM(_xlfn.SEQUENCE(3))");
        assert_eq!(formula_to_excel("=DEIXAR(x;5;x+1)"), "_xlfn.LET(_xlpm.x,5,_xlpm.x+1)");
    }

    /// O atalho da tradução por padrão tem de dar o mesmo texto da tradução
    /// célula a célula — o `debug_assert` do `formula_empacotada` confere
    /// cada célula; aqui também se confere que o atalho foi mesmo usado.
    #[test]
    fn formula_empacotada_traduz_por_padrao_igual_a_celula_a_celula() {
        let mut pasta = Workbook::new();
        pasta.criar_aba("Meu Plano");
        let formulas = [
            "=A{r}*2,5+B{r}",
            "=SOMA($A$1:A{r}; 1,5)",
            "='Meu Plano'!A{r}+Dados!$B{r}",
            "=SE(A{r}>1;\"A1;x\";FALSO)",
            "=MÉDIA(A{r}:B{r})  &  \"t\"",
            "=A{r}%",
        ];
        {
            let s = &mut pasta.aba_mut(0).unwrap().sheet;
            for r in 0..400u32 {
                s.set_cell(r, 0, &(r * 3).to_string());
                s.set_cell(r, 1, "2");
                for (i, f) in formulas.iter().enumerate() {
                    s.set_cell(r, 2 + i as u32, &f.replace("{r}", &(r + 1).to_string()));
                }
            }
            assert!(s.formulas.padrao_em(200, 2).is_some(), "a fórmula devia estar empacotada");
        }
        let partes = montar_partes(&pasta);
        let aba = String::from_utf8(partes.iter().find(|(n, _)| n == "xl/worksheets/sheet1.xml").unwrap().1.clone()).unwrap();
        assert!(aba.contains("<c r=\"C300\"><f>A300*2.5+B300</f>"), "{}", &aba[..400]);
        assert!(aba.contains("<f>SUM($A$1:A300, 1.5)</f>"));
        assert!(aba.contains("<f>&apos;Meu Plano&apos;!A300+Dados!$B300</f>"));
        assert!(aba.contains("<f>IF(A300&gt;1,&quot;A1;x&quot;,FALSE)</f>"));
        assert!(aba.contains("<f>AVERAGE(A300:B300)  &amp;  &quot;t&quot;</f>"));
    }

    /// Fórmula empacotada com estilo direto (moeda, negrito) vai pelo atalho e leva o
    /// estilo dela; com um `HOJE()` o formato implícito de data também fica.
    #[test]
    fn formula_empacotada_com_estilo_direto_leva_o_estilo_pelo_atalho() {
        use feathersheet_core::celulas::refs::Rect;
        let mut pasta = Workbook::new();
        {
            let s = &mut pasta.aba_mut(0).unwrap().sheet;
            for r in 0..300u32 {
                s.set_cell(r, 0, &(r + 1).to_string());
                s.set_cell(r, 1, &format!("=A{}*2", r + 1));
                s.set_cell(r, 2, &format!("=HOJE()+A{}", r + 1));
            }
            assert!(s.formulas.padrao_em(150, 1).is_some());
        }
        let mut negrito = EstiloParcial::new();
        negrito.insert("bold".into(), Campo::Logico(true));
        pasta.editar(0, |s| { s.set_style(&Rect::new(100, 1, 199, 1), &negrito); s.set_style(&Rect::new(100, 2, 100, 2), &negrito); });
        assert!(pasta.aba(0).unwrap().sheet.formulas.padrao_em(150, 1).is_some(), "estilo não desempacota");
        let (lida, _) = crate::xlsx_read::ler_xlsx_workbook(gerar_xlsx(&pasta).unwrap()).unwrap();
        let s = &lida.aba(0).unwrap().sheet;
        assert_eq!(s.get_raw(150, 1), "=A151*2");
        assert!(s.estilo_resolvido(150, 1).is_some_and(|e| e.bold), "negrito ficou");
        assert!(s.estilo_resolvido(50, 1).is_none_or(|e| !e.bold), "fora da faixa sem negrito");
        assert!(s.estilo_resolvido(100, 2).is_some_and(|e| e.bold && e.code.is_some()), "negrito e data");
    }

    #[test]
    fn formula_que_nao_tokeniza_vai_como_esta() {
        assert_eq!(formula_to_excel("=\"sem fim"), "\"sem fim");
    }

    #[test]
    fn codigo_de_formato_segue_as_casas() {
        let mut e = EstiloParcial::new();
        assert_eq!(codigo_para(&e, None), None);
        assert_eq!(codigo_para(&e, Some("date")).as_deref(), Some("dd/mm/yyyy"));
        e.insert("decimals".into(), Campo::Numero(2.0));
        assert_eq!(codigo_para(&e, None).as_deref(), Some("#,##0.00"));
        e.insert("format".into(), Campo::Texto("percent".into()));
        assert_eq!(codigo_para(&e, Some("date")).as_deref(), Some("0.00%"));
        e.insert("decimals".into(), Campo::Numero(0.0));
        assert_eq!(codigo_para(&e, None).as_deref(), Some("0%"));
    }

    #[test]
    fn cor_css_vira_argb() {
        assert_eq!(para_argb(Some("#ff8800".into())).as_deref(), Some("FFFF8800"));
        assert_eq!(para_argb(Some("#abc".into())).as_deref(), Some("FFAABBCC"));
        assert_eq!(para_argb(Some("red".into())), None);
    }

    #[test]
    fn escape_tira_caractere_de_controle() {
        assert_eq!(escape_xml("a&b<'\"\u{1}\t"), "a&amp;b&lt;&apos;&quot;\t");
    }

    #[test]
    fn csv_leva_aspas_so_quando_precisa() {
        let mut pasta = Workbook::new();
        let s = &mut pasta.aba_mut(0).unwrap().sheet;
        s.set_cell(0, 0, "a,b");
        s.set_cell(0, 1, "12");
        s.set_cell(1, 0, "diz \"oi\"");
        s.set_cell(1, 1, "=B1*2");
        let csv = String::from_utf8(gerar_delimitado(&mut pasta, 0, ',').unwrap()).unwrap();
        assert_eq!(csv, "\"a,b\",12\n\"diz \"\"oi\"\"\",24");
        let tsv = String::from_utf8(gerar_delimitado(&mut pasta, 0, '\t').unwrap()).unwrap();
        assert_eq!(tsv, "a,b\t12\n\"diz \"\"oi\"\"\"\t24");
    }
}

#[cfg(test)]
mod testes_sem_dados_pessoais {
    #[test]
    fn tamanho_da_letra_volta_o_do_arquivo() {
        // px como o leitor guarda: (pt / 0,75).round()
        for pt in [8.0, 9.0, 10.0, 10.5, 12.0, 14.0, 18.0, 24.0, 72.0] {
            assert_eq!(super::pt_da_fonte((pt / 0.75_f64).round()), pt, "{pt} pt");
        }
        assert_eq!(super::pt_da_fonte(17.0), 12.75, "fora da lista fica como está");
        assert_eq!(super::pt_da_fonte(15.0), 11.25, "11 pt a leitura toma por padrão: 15 px voltaria 13");
    }

    use super::*;

    #[test]
    fn sem_dados_pessoais_com_macros_fica_um_so_workbook_pr() {
        let mut pasta = Workbook::new();
        pasta.propriedades.sem_dados_pessoais = true;
        pasta.vba = Some(feathersheet_core::planilha::workbook::ProjetoVba { binario: vec![1, 2], nome_pasta: "EstaPasta".into(), nomes_abas: vec![] });
        let partes = montar_partes_formato(&pasta, true);
        let livro = partes.iter().find(|(n, _)| n == "xl/workbook.xml").map(|(_, b)| String::from_utf8_lossy(b).into_owned()).unwrap();
        assert_eq!(livro.matches("<workbookPr").count(), 1, "{livro}");
        assert!(livro.contains("<workbookPr codeName=\"EstaPasta\" removePersonalInformation=\"1\"/>"), "{livro}");
    }

    /// Achados da auditoria de 08/12/2026: célula derramada com estilo, `cm` sem `metadata.xml`,
    /// `<col>` repetida na coluna A e U+FFFE no texto.
    #[test]
    fn auditoria_do_gravador_de_08_12() {
        let mut negrito = EstiloParcial::new();
        negrito.insert("bold".into(), Campo::Logico(true));
        // 1. Derramada com negrito não apaga o negrito das outras células com o mesmo estilo.
        let mut pasta = Workbook::new();
        pasta.escrever_celula(0, 0, 0, "=SEQUÊNCIA(3)".into());
        pasta.escrever_celula(0, 2, 2, "x".into());
        pasta.editar(0, |s| { use feathersheet_core::celulas::refs::Rect; s.set_style(&Rect::new(1, 0, 2, 0), &negrito); s.set_style(&Rect::cell(2, 2), &negrito); });
        let (lida, _) = crate::xlsx_read::ler_xlsx_workbook(gerar_xlsx(&pasta).unwrap()).unwrap();
        let s = &lida.aba(0).unwrap().sheet;
        assert!(s.estilo_resolvido(2, 2).is_some_and(|e| e.bold), "C3 continua em negrito");
        let xml = String::from_utf8(montar_partes(&pasta).into_iter().find(|(k, _)| k == "xl/worksheets/sheet1.xml").unwrap().1).unwrap();
        assert!(s.estilo_resolvido(1, 0).is_some_and(|e| e.bold), "A2 derramada continua em negrito: {xml}");
        // 2. Fórmula de matriz antiga sozinha leva `cm`: o `metadata.xml` precisa ir junto.
        let mut pasta = Workbook::new();
        for (r, v) in ["1", "2"].iter().enumerate() { pasta.escrever_celula(0, r as u32, 0, (*v).into()); pasta.escrever_celula(0, r as u32, 1, (*v).into()); }
        pasta.escrever_celula(0, 2, 2, "=SOMA(A1:A2*B1:B2)".into());
        let partes = montar_partes(&pasta);
        let aba = String::from_utf8(partes.iter().find(|(k, _)| k == "xl/worksheets/sheet1.xml").unwrap().1.clone()).unwrap();
        assert!(aba.contains("cm=\"1\""), "{aba}");
        assert!(partes.iter().any(|(k, _)| k == "xl/metadata.xml"));
        // 3. Estilo da aba e largura na coluna A: uma `<col>` só para A.
        let mut pasta = Workbook::new();
        pasta.escrever_celula(0, 0, 0, "x".into());
        pasta.editar(0, |s| { s.sheet_style = Some(negrito.clone()); s.col_widths.insert(0, 200); });
        let partes = montar_partes(&pasta);
        let aba = String::from_utf8(partes.iter().find(|(k, _)| k == "xl/worksheets/sheet1.xml").unwrap().1.clone()).unwrap();
        assert_eq!(aba.matches("<col min=\"1\" ").count(), 1, "{aba}");
        // 6. U+FFFE não é XML válido: vai como `_xFFFE_`.
        let mut pasta = Workbook::new();
        pasta.escrever_celula(0, 0, 0, "a\u{FFFE}b".into());
        let partes = montar_partes(&pasta);
        let textos = String::from_utf8(partes.iter().find(|(k, _)| k == "xl/sharedStrings.xml").unwrap().1.clone()).unwrap();
        assert!(textos.contains("a_xFFFE_b") && !textos.contains('\u{FFFE}'), "{textos}");
        // 4. Lista de validação: até 255 caracteres e sem vírgula no item, senão o Excel apaga a regra.
        assert_eq!(lista_excel(&["Sim", "Não"], "A").as_deref(), Some("\"Sim,Não\""));
        assert_eq!(lista_excel(&["1,5", "2"], "A"), None);
        let longa: Vec<String> = (0..60).map(|i| format!("item{i}")).collect();
        assert_eq!(lista_excel(&longa.iter().map(String::as_str).collect::<Vec<_>>(), "A"), None);
        // 7. Fórmula acima de 8.192 caracteres: só o valor.
        let mut pasta = Workbook::new();
        let soma = format!("={}", vec!["1"; 5000].join("+"));
        pasta.escrever_celula(0, 0, 0, soma.into());
        let partes = montar_partes(&pasta);
        let aba = String::from_utf8(partes.iter().find(|(k, _)| k == "xl/worksheets/sheet1.xml").unwrap().1.clone()).unwrap();
        assert!(aba.contains("<c r=\"A1\"") && !aba.contains("<f>"), "{aba}");
        // 8. Nome de aba que o Excel recusa (de .fshz antigo): erro pedindo para renomear, em vez de arquivo "consertado".
        let mut pasta = Workbook::new();
        pasta.criar_aba("Vendas [2026]");
        assert!(gerar_xlsx(&pasta).is_err());
    }
}
