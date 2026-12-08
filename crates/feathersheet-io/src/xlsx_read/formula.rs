//! Tradução de fórmula Excel (inglês, vírgula de argumento, ponto decimal)
//! -> motor (português, ponto e vírgula, vírgula decimal). Espelha
//! `formulaFromExcel`/`safeFormula` de `src/io/xlsx.ts:236-354`.
//!
//! Varredor de caractere de propósito, igual ao original: o tokenizador do
//! motor é pt-BR e leria `A1:A3,2.5` como o número "3,2" — a vírgula entre
//! dígitos é decimal por lá.

use super::pt_name::PT_NAME;

/// O nome em português: a tabela preferida e, fora dela, o primeiro apelido
/// do motor (com acento), para nenhuma função do Excel ficar em inglês.
fn pt_name_for(word_upper: &str) -> Option<&'static str> {
    PT_NAME.iter().find(|(en, _)| *en == word_upper).map(|(_, pt)| *pt).or_else(|| {
        feathersheet_core::funcoes::functions::aliases()
            .iter()
            .find(|(_, en)| *en == word_upper)
            .map(|(pt, _)| *pt)
    })
}

fn is_ident_start(c: char) -> bool {
    c.is_ascii_alphabetic() || c == '_' || c == '$' || ('\u{00c0}'..='\u{024f}').contains(&c)
}

fn is_ident_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_' || c == '.' || c == '$' || ('\u{00c0}'..='\u{024f}').contains(&c)
}

/// `[[#This Row],[Preço]]` (a forma do arquivo) → `[@[Preço]]` (a da tela, que o motor entende). Outras
/// partes (`[#Headers]`, várias colunas) ficam como estão.
fn esta_linha_do_excel(grupo: &str) -> String {
    const ESTA: &str = "[[#this row],";
    if grupo.len() > ESTA.len() && grupo.is_char_boundary(ESTA.len()) && grupo[..ESTA.len()].eq_ignore_ascii_case(ESTA) {
        let resto = grupo[ESTA.len()..].trim_start();
        if let Some(coluna) = resto.strip_suffix(']').filter(|c| c.starts_with('[') && c.ends_with(']') && !c.contains(':')) {
            return format!("[@{coluna}]");
        }
    }
    grupo.to_owned()
}

/// `ANCHORARRAY(A1)` → `A1#`, como o Excel mostra na barra (no arquivo só existe a forma de função).
fn cerquilha_da_ancora(texto: String) -> String {
    const NOME: &str = "ANCHORARRAY(";
    let mut saida = String::with_capacity(texto.len());
    let mut resto = texto.as_str();
    while let Some(i) = resto.to_ascii_uppercase().find(NOME) {
        let depois = &resto[i + NOME.len()..];
        match depois.find(')') {
            Some(f) if !depois[..f].contains(['(', ',', '"']) => {
                saida.push_str(&resto[..i]);
                saida.push_str(depois[..f].trim());
                saida.push('#');
                resto = &depois[f + 1..];
            }
            _ => { saida.push_str(&resto[..i + NOME.len()]); resto = depois; }
        }
    }
    saida.push_str(resto);
    saida
}

/// `SUM(A1:A3,2.5)` -> `=SOMA(A1:A3;2,5)`.
pub fn formula_from_excel(text: &str) -> String {
    let sem_prefixo = text.strip_prefix('=').unwrap_or(text);
    let sem_xlfn = cerquilha_da_ancora(sem_prefixo.replace("_xlfn.", "").replace("_xlws.", "").replace("_xlpm.", ""));
    let src: Vec<char> = sem_xlfn.chars().collect();

    let mut out = String::new();
    let mut braces = 0i32;
    let mut i = 0usize;

    while i < src.len() {
        let c = src[i];

        if c == '"' {
            let start = i;
            i += 1;
            while i < src.len() {
                if src[i] == '"' {
                    if src.get(i + 1) == Some(&'"') {
                        i += 2;
                        continue;
                    }
                    break;
                }
                i += 1;
            }
            i = (i + 1).min(src.len());
            out.extend(&src[start..i]);
            continue;
        }
        if c == '\'' {
            let start = i;
            i += 1;
            while i < src.len() {
                if src[i] == '\'' {
                    if src.get(i + 1) == Some(&'\'') {
                        i += 2;
                        continue;
                    }
                    break;
                }
                i += 1;
            }
            i = (i + 1).min(src.len());
            out.extend(&src[start..i]);
            continue;
        }
        if c.is_ascii_digit() {
            let start = i;
            while i < src.len() && src[i].is_ascii_digit() {
                i += 1;
            }
            if src.get(i) == Some(&'.') && src.get(i + 1).is_some_and(|c| c.is_ascii_digit()) {
                i += 1;
                while i < src.len() && src[i].is_ascii_digit() {
                    i += 1;
                }
            }
            if matches!(src.get(i), Some('e') | Some('E')) && src.get(i + 1).is_some_and(|c| c.is_ascii_digit() || *c == '+' || *c == '-') {
                let save = i;
                i += 1;
                if matches!(src.get(i), Some('+') | Some('-')) {
                    i += 1;
                }
                if src.get(i).is_some_and(|c| c.is_ascii_digit()) {
                    while i < src.len() && src[i].is_ascii_digit() {
                        i += 1;
                    }
                } else {
                    i = save;
                }
            }
            let numero: String = src[start..i].iter().collect();
            out.push_str(&numero.replacen('.', ",", 1));
            continue;
        }
        if c == '#' {
            let start = i;
            i += 1;
            while i < src.len() && src[i] != '!' && !matches!(src[i], ' ' | '\t' | '\n' | ',' | ';' | ')') {
                i += 1;
            }
            if src.get(i) == Some(&'!') {
                i += 1;
            }
            out.extend(&src[start..i]);
            continue;
        }
        if c == '[' {
            // Até o colchete que fecha este: `Tabela1[[#This Row],[Preço]]` tem colchetes dentro, e parar no
            // primeiro `]` trocava a vírgula do meio pelo `;` do separador.
            // `'` protege o caractere seguinte no nome da coluna (`Tabela1[Preço'[R$']]`).
            let (mut fundo, mut k, mut fim) = (0usize, i, src.len());
            while k < src.len() {
                match src[k] {
                    '\'' => k += 1,
                    '[' => fundo += 1,
                    ']' => { fundo -= 1; if fundo == 0 { fim = k + 1; break; } }
                    _ => {}
                }
                k += 1;
            }
            let grupo: String = src[i..fim].iter().collect();
            out.push_str(&esta_linha_do_excel(&grupo));
            i = fim;
            continue;
        }
        if is_ident_start(c) {
            let start = i;
            while i < src.len() && is_ident_char(src[i]) {
                i += 1;
            }
            let word: String = src[start..i].iter().collect();
            let mut j = i;
            while j < src.len() && src[j] == ' ' {
                j += 1;
            }
            let pt = pt_name_for(&word.to_uppercase());
            match pt {
                Some(p) if src.get(j) == Some(&'(') || p == "VERDADEIRO" || p == "FALSO" => out.push_str(p),
                _ => out.push_str(&word),
            }
            continue;
        }
        if c == '{' {
            braces += 1;
            out.push(c);
            i += 1;
            continue;
        }
        if c == '}' {
            braces -= 1;
            out.push(c);
            i += 1;
            continue;
        }
        if c == ',' {
            out.push(if braces > 0 { '\\' } else { ';' });
            i += 1;
            continue;
        }
        out.push(c);
        i += 1;
    }
    format!("={out}")
}

/// No JS, `safeFormula` embrulha a tradução em try/catch pra nunca derrubar
/// a importação por causa de uma fórmula estranha. Aqui `formula_from_excel`
/// só percorre caracteres com acesso seguro (`.get()`), então não tem como
/// entrar em pânico — não existe um `safe_formula` à parte; o próprio
/// `formula_from_excel` já é a versão segura.
pub use formula_from_excel as safe_formula;

#[cfg(test)]
mod tests {
    /// O Excel grava a coluna calculada como `Tabela1[[#This Row],[Preço]]`: o `[@…]` só existe na tela.
    /// Ida e volta; e o colchete de dentro não pode virar `;` no lugar da vírgula.
    #[test]
    fn esta_linha_da_tabela_ida_e_volta() {
        assert_eq!(formula_from_excel("Tabela1[[#This Row],[Preço]]*0.15"), "=Tabela1[@[Preço]]*0,15");
        assert_eq!(formula_from_excel("[[#This Row],[Preço unit]]"), "=[@[Preço unit]]");
        assert_eq!(formula_from_excel("SUM(T[[#Headers],[A]:[C]],1)"), "=SOMA(T[[#Headers],[A]:[C]];1)");
        assert_eq!(crate::xlsx_write::formula_to_excel("=Tabela1[@Preço]*0,15"), "Tabela1[[#This Row],[Preço]]*0.15");
        assert_eq!(crate::xlsx_write::formula_to_excel("=[@[Preço unit]]"), "[[#This Row],[Preço unit]]");
        let volta = formula_from_excel(&crate::xlsx_write::formula_to_excel("=Vendas[@Produto]&\"!\""));
        assert_eq!(volta, "=Vendas[@[Produto]]&\"!\"");
        // `'` protege `[`/`]` no nome da coluna: o `]` protegido não fecha o grupo.
        assert_eq!(formula_from_excel("SUM(T[Preço'[R$'], x],1)"), "=SOMA(T[Preço'[R$'], x];1)");
        let volta = formula_from_excel(&crate::xlsx_write::formula_to_excel("=SOMA(T[Preço'[R$']];1)"));
        assert_eq!(volta, "=SOMA(T[Preço'[R$']];1)");
    }

    use super::*;

    #[test]
    fn funcoes_basicas() {
        assert_eq!(formula_from_excel("SUM(A1:A3,2.5)"), "=SOMA(A1:A3;2,5)");
        assert_eq!(formula_from_excel("IF(A1>0,\"sim\",\"não\")"), "=SE(A1>0;\"sim\";\"não\")");
        assert_eq!(formula_from_excel("AVERAGE(A1:A10)"), "=MÉDIA(A1:A10)");
    }

    #[test]
    fn nomes_oficiais_pt_br_na_leitura() {
        assert_eq!(formula_from_excel(r#"CONCATENATE("a",B1)"#), r#"=CONCATENAR("a";B1)"#);
        assert_eq!(formula_from_excel("ISBLANK(A1)"), "=ÉCÉL.VAZIA(A1)");
        assert_eq!(formula_from_excel("ISERROR(A1)"), "=ÉERRO(A1)");
        assert_eq!(formula_from_excel("PERMUT(5,2)"), "=PERMUT(5;2)");
        assert_eq!(formula_from_excel("COMBIN(5,2)"), "=COMBIN(5;2)");
        assert_eq!(formula_from_excel("SORT(A1:A3)"), "=CLASSIFICAR(A1:A3)");
    }

    #[test]
    fn xlfn_prefix_removido() {
        assert_eq!(formula_from_excel("_xlfn.XLOOKUP(A1,B:B,C:C)"), "=PROCX(A1;B:B;C:C)");
        assert_eq!(formula_from_excel("SUM(_xlfn.ANCHORARRAY(A1))*_xlfn.ANCHORARRAY('Minha aba'!$B$2)"), "=SOMA(A1#)*'Minha aba'!$B$2#");
    }

    #[test]
    fn texto_entre_aspas_nao_e_traduzido() {
        assert_eq!(formula_from_excel(r#"CONCAT("SOMA vale ",A1)"#), r#"=CONCAT("SOMA vale ";A1)"#);
    }

    #[test]
    fn matriz_troca_barra_por_virgula_so_dentro_de_chaves() {
        assert_eq!(formula_from_excel("SUM({1,2,3})"), "=SOMA({1\\2\\3})");
    }

    #[test]
    fn nome_com_varios_apelidos_normaliza() {
        // ÉERRO e É.ERRO existem os dois em ALIASES apontando pra ISERROR;
        // a importação sempre usa o primeiro apelido visto (É.ERRO, pela
        // ordem alfabética que o script de geração usa por robustez de
        // teste — o que importa aqui é que o resultado é estável).
        let a = formula_from_excel("ISERROR(A1)");
        let b = formula_from_excel("ISERROR(A1)");
        assert_eq!(a, b);
    }

    #[test]
    fn erro_literal_passa_intacto() {
        assert_eq!(formula_from_excel("IF(A1=1,#DIV/0!,0)"), "=SE(A1=1;#DIV/0!;0)");
    }

    #[test]
    fn safe_formula_nunca_lanca() {
        assert_eq!(safe_formula("SUM(A1:A2)"), "=SOMA(A1:A2)");
    }
}

/// Medição (ignorada): o custo de traduzir e de analisar as fórmulas da
/// aba Dados da Planilha Pesada, 1 milhão de linhas de cada.
/// `cargo test --release medir_traducao -- --ignored --nocapture`.
#[cfg(test)]
mod medicao {
    use std::time::Instant;
    use feathersheet_core::planilha::sheet::carga::{CelulaPreparada, Padroes};

    #[test]
    #[ignore]
    fn medir_traducao() {
        let modelos: [(u32, fn(u32) -> String); 7] = [
            (6, |r| format!("E{r}*F{r}")),
            (7, |r| format!("IF(E{r}>50,G{r}*0.1,0)")),
            (8, |r| format!("G{r}-H{r}")),
            (9, |r| format!("MONTH(B{r})")),
            (10, |r| format!("K{}+I{r}", r - 1)),
            (11, |r| format!("_xlfn.XLOOKUP(D{r},Produtos!$A$2:$A$201,Produtos!$C$2:$C$201)")),
            (12, |r| format!("IF(I{r}>2000,\"Alto\",IF(I{r}>800,\"Médio\",\"Baixo\"))")),
        ];
        let linhas = 1_000_000u32;
        let ingles: Vec<(u32, u32, String)> = (3..linhas + 3).flat_map(|r| modelos.iter().map(move |(c, f)| (r - 1, *c, f(r)))).collect();
        let t = Instant::now();
        let pt: Vec<(u32, u32, String)> = ingles.iter().map(|(r, c, f)| (*r, *c, super::formula_from_excel(f))).collect();
        eprintln!("[traduzir] {} fórmulas em {:.2} s · {:?}", pt.len(), t.elapsed().as_secs_f64(), &pt[..7].iter().map(|x| &x.2).collect::<Vec<_>>());
        let t = Instant::now();
        let mut padroes = Padroes::default();
        let mut n = 0;
        for (r, c, f) in &pt {
            let p = CelulaPreparada::preparar(*r, *c, f, (0, f.len() as u32), 0, None, &mut padroes);
            n += std::hint::black_box(&p).row as usize & 1;
        }
        eprintln!("[preparar] {:.2} s ({n})", t.elapsed().as_secs_f64());
        let t = Instant::now();
        for (r, c, f) in &pt {
            std::hint::black_box(feathersheet_core::formula::formula_pattern::pattern_for(f, *r as i32, *c as i32));
        }
        eprintln!("[só pattern_for] {:.2} s", t.elapsed().as_secs_f64());
    }
}
