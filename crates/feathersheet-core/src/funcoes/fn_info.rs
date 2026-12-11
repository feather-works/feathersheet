//! Funções de lógica e informação em Rust: VERDADEIRO, FALSO, XOR, SEERRO, SENÃODISP, SES, PARÂMETRO, ESCOLHER, NÃODISP, ÉCÉL, ÉERRO, ÉERR, É.NÃO.DISP, ÉLÓGICO, É.NÃO.TEXTO, TIPO.ERRO, TIPO, N, ÉNÚM, ÉTEXTO, ÉPAR, ÉÍMPAR, LINS, COLS.

use crate::funcoes::fn_helpers::node_rect;
use crate::formula::ast::Node;
use crate::formula::evaluator::Evaluator;
use crate::funcoes::fn_helpers::{arity, err_na, err_value, has};
use crate::celulas::values::{to_text, CellError, Computed, ErrorCode, Value};


/// `=VERDADEIRO()` / `=TRUE()`
pub fn fn_true(_args: &[Node], _ev: &Evaluator<'_>) -> Computed {
    Computed::Scalar(Value::Bool(true))
}

/// `=FALSO()` / `=FALSE()`
pub fn fn_false(_args: &[Node], _ev: &Evaluator<'_>) -> Computed {
    Computed::Scalar(Value::Bool(false))
}

/// `=XOR(args...)`
pub fn fn_xor(args: &[Node], ev: &Evaluator<'_>) -> Computed {
    if args.is_empty() {
        return err_value();
    }
    let mut true_count = 0;
    for a in args {
        let mut err: Option<CellError> = None;
        let res = ev.for_each_value(a, &mut |v, _| {
            match v {
                Value::Error(e) => {
                    if err.is_none() {
                        err = Some(e.clone());
                    }
                }
                Value::Bool(b) => {
                    if *b {
                        true_count += 1;
                    }
                }
                Value::Number(n) => {
                    if *n != 0.0 {
                        true_count += 1;
                    }
                }
                _ => {}
            }
        });
        if let Some(e) = res {
            return Computed::Scalar(Value::Error(e));
        }
        if let Some(e) = err {
            return Computed::Scalar(Value::Error(e));
        }
    }
    Computed::Scalar(Value::Bool(true_count % 2 == 1))
}

/// `=SENÃODISP(val; alt)` / `=IFNA(...)`
pub fn fn_ifna(args: &[Node], ev: &Evaluator<'_>) -> Computed {
    if let Some(err) = arity(args, 2, 2) {
        return Computed::Scalar(Value::Error(err));
    }
    let v = ev.value(&args[0]);
    if let Value::Error(ref e) = v {
        if e.code == ErrorCode::Na {
            return Computed::Scalar(ev.eval(&args[1]));
        }
    }
    Computed::Scalar(v)
}

/// `=SES(cond1; val1; [cond2; val2; ...])` / `=IFS(...)`
pub fn fn_ifs(args: &[Node], ev: &Evaluator<'_>) -> Computed {
    if args.len() < 2 || args.len() % 2 != 0 {
        return err_value();
    }
    for i in (0..args.len()).step_by(2) {
        let cond = ev.boolean(&args[i]);
        match cond {
            Ok(b) => {
                if b {
                    return Computed::Scalar(ev.eval(&args[i + 1]));
                }
            }
            Err(e) => return Computed::Scalar(Value::Error(e)),
        }
    }
    err_na()
}

/// `=PARÂMETRO(expressao; caso1; valor1; ...; [padrao])` / `=SWITCH(...)`
pub fn fn_switch(args: &[Node], ev: &Evaluator<'_>) -> Computed {
    if args.len() < 3 {
        return err_value();
    }
    let target = ev.value(&args[0]);
    if let Value::Error(e) = target {
        return Computed::Scalar(Value::Error(e));
    }
    // Como no Excel: texto sem ligar para maiúscula, e número só casa com
    // número (`PARÂMETRO(1; "1"; …)` não casa). Antes comparava o texto dos
    // dois lados, e era o contrário nos dois casos (17/10/2026).
    let mut i = 1;
    while i < args.len() - 1 {
        let case_val = ev.value(&args[i]);
        if crate::funcoes::fn_helpers::valores_iguais(&target, &case_val) {
            return Computed::Scalar(ev.eval(&args[i + 1]));
        }
        i += 2;
    }
    if i < args.len() {
        return Computed::Scalar(ev.eval(&args[i]));
    }
    err_na()
}

/// `=ESCOLHER(posicao; valor1; valor2; ...)` / `=CHOOSE(...)`
pub fn fn_choose(args: &[Node], ev: &Evaluator<'_>) -> Computed {
    if args.len() < 2 {
        return err_value();
    }
    let idx = match ev.number(&args[0]) {
        Ok(n) => n.trunc() as usize,
        Err(e) => return Computed::Scalar(Value::Error(e)),
    };
    if idx < 1 || idx >= args.len() {
        return err_value();
    }
    Computed::Scalar(ev.eval(&args[idx]))
}

/// `=NÃODISP()` / `=NA()`
pub fn fn_na(_args: &[Node], _ev: &Evaluator<'_>) -> Computed {
    err_na()
}

/// `=ÉCÉL(valor)` / `=ISBLANK(...)`
pub fn fn_isblank(args: &[Node], ev: &Evaluator<'_>) -> Computed {
    if let Some(err) = arity(args, 1, 1) {
        return Computed::Scalar(Value::Error(err));
    }
    let v = ev.value(&args[0]);
    Computed::Scalar(Value::Bool(matches!(v, Value::Empty)))
}

/// `=ÉERRO(valor)` / `=ISERROR(...)`
pub fn fn_iserror(args: &[Node], ev: &Evaluator<'_>) -> Computed {
    if let Some(err) = arity(args, 1, 1) {
        return Computed::Scalar(Value::Error(err));
    }
    let v = ev.value(&args[0]);
    Computed::Scalar(Value::Bool(matches!(v, Value::Error(_))))
}

/// `=ÉNÚM(valor)` / `=ISNUMBER(...)`
pub fn fn_isnumber(args: &[Node], ev: &Evaluator<'_>) -> Computed {
    if let Some(err) = arity(args, 1, 1) {
        return Computed::Scalar(Value::Error(err));
    }
    let v = ev.value(&args[0]);
    Computed::Scalar(Value::Bool(matches!(v, Value::Number(_))))
}

/// `=ÉTEXTO(valor)` / `=ISTEXT(...)`
pub fn fn_istext(args: &[Node], ev: &Evaluator<'_>) -> Computed {
    if let Some(err) = arity(args, 1, 1) {
        return Computed::Scalar(Value::Error(err));
    }
    let v = ev.value(&args[0]);
    Computed::Scalar(Value::Bool(matches!(v, Value::Text(_))))
}

/// `=ÉPAR(numero)` / `=ISEVEN(...)`
pub fn fn_iseven(args: &[Node], ev: &Evaluator<'_>) -> Computed {
    if let Some(err) = arity(args, 1, 1) {
        return Computed::Scalar(Value::Error(err));
    }
    let n = match ev.number(&args[0]) {
        Ok(v) => v.trunc() as i64,
        Err(e) => return Computed::Scalar(Value::Error(e)),
    };
    Computed::Scalar(Value::Bool(n % 2 == 0))
}

/// `=ÉÍMPAR(numero)` / `=ISODD(...)`
pub fn fn_isodd(args: &[Node], ev: &Evaluator<'_>) -> Computed {
    if let Some(err) = arity(args, 1, 1) {
        return Computed::Scalar(Value::Error(err));
    }
    let n = match ev.number(&args[0]) {
        Ok(v) => v.trunc() as i64,
        Err(e) => return Computed::Scalar(Value::Error(e)),
    };
    // Sem `abs`: o de i64::MIN (o `-1E308` saturado) estoura.
    Computed::Scalar(Value::Bool(n % 2 != 0))
}

/// `=LINS(matriz)` / `=ROWS(...)`
pub fn fn_rows(args: &[Node], ev: &Evaluator<'_>) -> Computed {
    if !has(args, 0) {
        return err_value();
    }
    if let Some(rect) = node_rect(&args[0], ev) {
        Computed::Scalar(Value::Number((rect.r1 - rect.r0 + 1) as f64))
    } else {
        // Matriz calculada (`FILTRO(…)`): o tamanho dela; erro passa adiante.
        match ev.eval_array(&args[0]) {
            Computed::Matrix(m) => Computed::Scalar(Value::Number(m.height() as f64)),
            Computed::Scalar(Value::Error(e)) => Computed::Scalar(Value::Error(e)),
            _ => Computed::Scalar(Value::Number(1.0)),
        }
    }
}

/// `=COLS(matriz)` / `=COLUMNS(...)`
pub fn fn_columns(args: &[Node], ev: &Evaluator<'_>) -> Computed {
    if !has(args, 0) {
        return err_value();
    }
    if let Some(rect) = node_rect(&args[0], ev) {
        Computed::Scalar(Value::Number((rect.c1 - rect.c0 + 1) as f64))
    } else {
        // Matriz calculada (`FILTRO(…)`): o tamanho dela; erro passa adiante.
        match ev.eval_array(&args[0]) {
            Computed::Matrix(m) => Computed::Scalar(Value::Number(m.width() as f64)),
            Computed::Scalar(Value::Error(e)) => Computed::Scalar(Value::Error(e)),
            _ => Computed::Scalar(Value::Number(1.0)),
        }
    }
}

/// `=LIN([referência])` / `=ROW([reference])`
pub fn fn_row(args: &[Node], ev: &Evaluator<'_>) -> Computed {
    if !has(args, 0) {
        if let Some((r, _)) = ev.here {
            Computed::Scalar(Value::Number((r + 1) as f64))
        } else {
            err_value()
        }
    } else if let Some(rect) = node_rect(&args[0], ev) {
        if rect.r0 == rect.r1 {
            return Computed::Scalar(Value::Number((rect.r0 + 1) as f64));
        }
        // `(A:A=0)*LIN(A:A)`: o mesmo corte que a matriz de `A:A` recebe, senão os tamanhos não batem.
        let rect = ev.cortar_na_area_usada(&rect);
        if rect.r0 == rect.r1 {
            Computed::Scalar(Value::Number((rect.r0 + 1) as f64))
        } else if u64::from(rect.r1 - rect.r0) >= crate::formula::evaluator::MATRIX_LIMIT {
            // O teto das matrizes (`#NÚM!` com o motivo): `=LIN(A:A)` montava 100 milhões de linhas (2,4 GB).
            ev.matrix_of(&rect)
        } else {
            let rows: Vec<Vec<Value>> = (rect.r0..=rect.r1)
                .map(|r| vec![Value::Number((r + 1) as f64)])
                .collect();
            Computed::Matrix(crate::celulas::values::Matrix::new(rows))
        }
    } else {
        let val = ev.eval(&args[0]);
        match val {
            Value::Error(e) => Computed::Scalar(Value::Error(e)),
            _ => {
                if let Some((r, _)) = ev.here {
                    Computed::Scalar(Value::Number((r + 1) as f64))
                } else {
                    Computed::Scalar(Value::Number(1.0))
                }
            }
        }
    }
}

/// `=COL([referência])` / `=COLUMN([reference])`
pub fn fn_column(args: &[Node], ev: &Evaluator<'_>) -> Computed {
    if !has(args, 0) {
        if let Some((_, c)) = ev.here {
            Computed::Scalar(Value::Number((c + 1) as f64))
        } else {
            err_value()
        }
    } else if let Some(rect) = node_rect(&args[0], ev) {
        if rect.c0 == rect.c1 {
            Computed::Scalar(Value::Number((rect.c0 + 1) as f64))
        } else {
            let cols: Vec<Value> = (rect.c0..=rect.c1)
                .map(|c| Value::Number((c + 1) as f64))
                .collect();
            Computed::Matrix(crate::celulas::values::Matrix::new(vec![cols]))
        }
    } else {
        let val = ev.eval(&args[0]);
        match val {
            Value::Error(e) => Computed::Scalar(Value::Error(e)),
            _ => {
                if let Some((_, c)) = ev.here {
                    Computed::Scalar(Value::Number((c + 1) as f64))
                } else {
                    Computed::Scalar(Value::Number(1.0))
                }
            }
        }
    }
}

// ------------------------------------------------------------------- web
//
// Tradução do `fn-web.ts`. O motor confere os argumentos e faz a pergunta
// (`Evaluator::async_value`); quem busca na rede é a interface, que devolve
// o texto cru, e o `sheet-io/web.rs` o interpreta pela chave. As chaves são
// as do TypeScript: `web:texto:URL`, `web:dados:URL` + NUL + separador,
// `web:json:URL` + NUL + caminho.

fn url_valida(bruto: &str) -> Result<String, CellError> {
    let texto = bruto.trim();
    let minusculo = texto.to_lowercase();
    if !(minusculo.starts_with("http://") || minusculo.starts_with("https://")) {
        return Err(CellError::com_motivo(ErrorCode::Value, crate::tr!("O endereço precisa começar com http:// ou https://")));
    }
    Ok(texto.to_string())
}

fn url_do_argumento(args: &[Node], ev: &Evaluator<'_>) -> Result<String, CellError> {
    match ev.eval(&args[0]) {
        Value::Error(e) => Err(e),
        v => url_valida(&to_text(&v)),
    }
}

fn perguntar(ev: &Evaluator<'_>, chave: String) -> Computed {
    ev.async_value(&chave, Box::new(|| Computed::Scalar(Value::Empty)))
}

/// `=BUSCARTEXTO(url)` / `=FETCHTEXT(url)`
pub fn fn_fetchtext(args: &[Node], ev: &Evaluator<'_>) -> Computed {
    if let Some(e) = arity(args, 1, 1) {
        return Computed::Scalar(Value::Error(e));
    }
    match url_do_argumento(args, ev) {
        Ok(url) => perguntar(ev, format!("web:texto:{url}")),
        Err(e) => Computed::Scalar(Value::Error(e)),
    }
}

/// `=CONSULTA("nome")` / `=FEATHERQUERY("nome")`: o resultado de uma consulta salva do FeatherQuery,
/// derramado com o cabeçalho. Quem roda a consulta é a interface (chave `consulta:NOME`); como no
/// Excel, a resposta só muda ao salvar a consulta ou em Dados ▸ Atualizar tudo.
pub fn fn_featherquery(args: &[Node], ev: &Evaluator<'_>) -> Computed {
    if let Some(e) = arity(args, 1, 1) {
        return Computed::Scalar(Value::Error(e));
    }
    match ev.eval(&args[0]) {
        Value::Error(e) => Computed::Scalar(Value::Error(e)),
        v => match to_text(&v).trim() {
            "" => Computed::Scalar(Value::Error(CellError::new(ErrorCode::Value))),
            nome => perguntar(ev, format!("consulta:{nome}")),
        },
    }
}

/// `=IMPORTARDADOS(url; [separador])` / `=IMPORTDATA(...)`
pub fn fn_importdata(args: &[Node], ev: &Evaluator<'_>) -> Computed {
    if let Some(e) = arity(args, 1, 2) {
        return Computed::Scalar(Value::Error(e));
    }
    let url = match url_do_argumento(args, ev) {
        Ok(u) => u,
        Err(e) => return Computed::Scalar(Value::Error(e)),
    };
    let mut separador = String::new();
    if has(args, 1) {
        match ev.eval(&args[1]) {
            Value::Error(e) => return Computed::Scalar(Value::Error(e)),
            v => separador = to_text(&v),
        }
        if separador.chars().count() != 1 {
            return Computed::Scalar(Value::Error(CellError::com_motivo(
                ErrorCode::Value,
                &crate::tr!("O separador é um caractere só (\";\" ou \",\")"),
            )));
        }
    }
    perguntar(ev, format!("web:dados:{url}\u{0}{separador}"))
}

/// `=IMPORTARJSON(url; [caminho])` / `=IMPORTJSON(...)`
pub fn fn_importjson(args: &[Node], ev: &Evaluator<'_>) -> Computed {
    if let Some(e) = arity(args, 1, 2) {
        return Computed::Scalar(Value::Error(e));
    }
    let url = match url_do_argumento(args, ev) {
        Ok(u) => u,
        Err(e) => return Computed::Scalar(Value::Error(e)),
    };
    let mut caminho = String::new();
    if has(args, 1) {
        match ev.eval(&args[1]) {
            Value::Error(e) => return Computed::Scalar(Value::Error(e)),
            v => caminho = to_text(&v),
        }
    }
    perguntar(ev, format!("web:json:{url}\u{0}{caminho}"))
}

/// `=ÉERR(valor)` / `=ISERR(...)` — erro que não seja `#N/D`.
pub fn fn_iserr(args: &[Node], ev: &Evaluator<'_>) -> Computed {
    if let Some(err) = arity(args, 1, 1) {
        return Computed::Scalar(Value::Error(err));
    }
    let v = ev.value(&args[0]);
    Computed::Scalar(Value::Bool(matches!(&v, Value::Error(e) if e.code != ErrorCode::Na)))
}

/// `=É.NÃO.DISP(valor)` / `=ISNA(...)`
pub fn fn_isna(args: &[Node], ev: &Evaluator<'_>) -> Computed {
    if let Some(err) = arity(args, 1, 1) {
        return Computed::Scalar(Value::Error(err));
    }
    let v = ev.value(&args[0]);
    Computed::Scalar(Value::Bool(matches!(&v, Value::Error(e) if e.code == ErrorCode::Na)))
}

/// `=ÉLÓGICO(valor)` / `=ISLOGICAL(...)`
pub fn fn_islogical(args: &[Node], ev: &Evaluator<'_>) -> Computed {
    if let Some(err) = arity(args, 1, 1) {
        return Computed::Scalar(Value::Error(err));
    }
    let v = ev.value(&args[0]);
    Computed::Scalar(Value::Bool(matches!(v, Value::Bool(_))))
}

/// `=É.NÃO.TEXTO(valor)` / `=ISNONTEXT(...)` — célula vazia também conta.
pub fn fn_isnontext(args: &[Node], ev: &Evaluator<'_>) -> Computed {
    if let Some(err) = arity(args, 1, 1) {
        return Computed::Scalar(Value::Error(err));
    }
    let v = ev.value(&args[0]);
    Computed::Scalar(Value::Bool(!matches!(v, Value::Text(_))))
}

/// Número do Excel para cada erro (`TIPO.ERRO`). Os que o Excel não tem
/// (`#ERRO!`, referência circular) ficam sem número.
fn numero_do_erro(code: ErrorCode) -> Option<f64> {
    Some(match code {
        ErrorCode::Null => 1.0,
        ErrorCode::Div0 => 2.0,
        ErrorCode::Value => 3.0,
        ErrorCode::Ref => 4.0,
        ErrorCode::Name => 5.0,
        ErrorCode::Num => 6.0,
        ErrorCode::Na => 7.0,
        ErrorCode::Calculating => 8.0,
        ErrorCode::Spill => 9.0,
        ErrorCode::Error | ErrorCode::Circular => return None,
    })
}

/// `=TIPO.ERRO(erro)` / `=ERROR.TYPE(...)` — 1 a 9 conforme o erro; valor
/// que não é erro dá `#N/D`.
pub fn fn_error_type(args: &[Node], ev: &Evaluator<'_>) -> Computed {
    if let Some(err) = arity(args, 1, 1) {
        return Computed::Scalar(Value::Error(err));
    }
    match ev.value(&args[0]) {
        Value::Error(e) => match numero_do_erro(e.code) {
            Some(n) => Computed::Scalar(Value::Number(n)),
            None => err_na(),
        },
        _ => err_na(),
    }
}

/// `=TIPO(valor)` / `=TYPE(...)` — 1 número (e vazio), 2 texto, 4 lógico,
/// 16 erro, 64 matriz ou intervalo de várias células, 128 função.
pub fn fn_type(args: &[Node], ev: &Evaluator<'_>) -> Computed {
    if let Some(err) = arity(args, 1, 1) {
        return Computed::Scalar(Value::Error(err));
    }
    let tipo = match ev.eval_array(&args[0]) {
        Computed::Lambda(_) => 128.0,
        // Matriz escrita ou calculada é sempre 64; intervalo de uma célula só
        // vale pelo que tem dentro.
        Computed::Matrix(m)
            if m.size() > 1 || !matches!(&args[0], Node::Ref { .. } | Node::Range { .. } | Node::Name(_)) =>
        {
            64.0
        }
        outro => match outro.scalar() {
            Value::Empty | Value::Number(_) => 1.0,
            Value::Text(_) => 2.0,
            Value::Bool(_) => 4.0,
            Value::Error(_) => 16.0,
        },
    };
    Computed::Scalar(Value::Number(tipo))
}

/// `=N(valor)` — número fica, VERDADEIRO vale 1, texto e vazio valem 0, erro
/// passa adiante.
pub fn fn_n(args: &[Node], ev: &Evaluator<'_>) -> Computed {
    if let Some(err) = arity(args, 1, 1) {
        return Computed::Scalar(Value::Error(err));
    }
    let v = match ev.value(&args[0]) {
        Value::Number(n) => Value::Number(n),
        Value::Bool(b) => Value::Number(if b { 1.0 } else { 0.0 }),
        Value::Error(e) => Value::Error(e),
        Value::Text(_) | Value::Empty => Value::Number(0.0),
    };
    Computed::Scalar(v)
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::planilha::sheet::Sheet;

    #[test]
    fn endereco_web_tambem_e_validado_no_motor_rust() {
        assert_eq!(
            url_valida("  HTTPS://exemplo.test/dados.csv  "),
            Ok("HTTPS://exemplo.test/dados.csv".into())
        );
        for invalida in ["file:///etc/passwd", "data:text/plain,abc", "ftp://exemplo.test", "caminho/local.csv"] {
            let erro = url_valida(invalida).expect_err("apenas http(s) e permitido");
            assert_eq!(erro.code, ErrorCode::Value);
        }
    }

    #[test]
    fn test_funcoes_logica_e_info() {
        let mut sheet = Sheet::new("Plan1");

        // VERDADEIRO e FALSO
        sheet.set_cell_raw(0, 0, "=VERDADEIRO()".into(), None);
        assert_eq!(sheet.get_value(0, 0), Value::Bool(true));

        sheet.set_cell_raw(1, 0, "=FALSO()".into(), None);
        assert_eq!(sheet.get_value(1, 0), Value::Bool(false));

        // SES(1>2; "A"; 3>2; "B") = "B"
        sheet.set_cell_raw(2, 0, "=SES(1>2; \"A\"; 3>2; \"B\")".into(), None);
        assert_eq!(sheet.get_value(2, 0), Value::Text("B".into()));

        // PARÂMETRO / SWITCH: caso, padrão, sem padrão, maiúsculas, tipo.
        for (formula, esperado) in [
            ("=PARÂMETRO(2; 1; \"um\"; 2; \"dois\"; \"outro\")", Value::Text("dois".into())),
            ("=PARÂMETRO(9; 1; \"um\"; 2; \"dois\"; \"outro\")", Value::Text("outro".into())),
            ("=SWITCH(\"b\"; \"A\"; 1; \"B\"; 2)", Value::Number(2.0)),
            ("=PARÂMETRO(1; \"1\"; \"texto\"; \"número\")", Value::Text("número".into())),
        ] {
            sheet.set_cell_raw(10, 5, formula.into(), None);
            assert_eq!(sheet.get_value(10, 5), esperado, "{formula}");
        }
        sheet.set_cell_raw(10, 5, "=PARÂMETRO(9; 1; \"um\")".into(), None);
        assert!(matches!(sheet.get_value(10, 5), Value::Error(e) if e.code == ErrorCode::Na));
        sheet.set_cell_raw(10, 5, String::new(), None);

        // ESCOLHER(2; "X"; "Y"; "Z") = "Y"
        sheet.set_cell_raw(3, 0, "=ESCOLHER(2; \"X\"; \"Y\"; \"Z\")".into(), None);
        assert_eq!(sheet.get_value(3, 0), Value::Text("Y".into()));

        // ÉPAR(4) = true, ÉÍMPAR(4) = false
        sheet.set_cell_raw(4, 0, "=ÉPAR(4)".into(), None);
        assert_eq!(sheet.get_value(4, 0), Value::Bool(true));

        sheet.set_cell_raw(5, 0, "=ÉÍMPAR(4)".into(), None);
        assert_eq!(sheet.get_value(5, 0), Value::Bool(false));

        // LINS(A1:A5) = 5
        sheet.set_cell_raw(6, 0, "=LINS(A1:A5)".into(), None);
        assert_eq!(sheet.get_value(6, 0), Value::Number(5.0));

        // COLS(A1:C5) = 3
        sheet.set_cell_raw(7, 0, "=COLS(A1:C5)".into(), None);
        assert_eq!(sheet.get_value(7, 0), Value::Number(3.0));
    }
}

/// Interseção implícita do Excel antigo: o intervalo vira a célula da mesma linha (coluna) da fórmula.
/// `None` quando a fórmula está fora dele (o Excel dá #VALOR!).
fn intersecao(r0: u32, c0: u32, r1: u32, c1: u32, aqui: (u32, u32)) -> Option<(u32, u32)> {
    let linha = if r0 == r1 { r0 } else if (r0..=r1).contains(&aqui.0) { aqui.0 } else { return None };
    let coluna = if c0 == c1 { c0 } else if (c0..=c1).contains(&aqui.1) { aqui.1 } else { return None };
    Some((linha, coluna))
}

/// Troca cada intervalo fora de chamada de função pela interseção implícita (dentro de SOMA(A:A) o
/// intervalo continua inteiro, como no Excel antigo).
fn intersectar(no: &mut Node, aqui: (u32, u32)) {
    match no {
        Node::Range { r0, c0, r1, c1, sheet } => {
            *no = match intersecao(*r0, *c0, *r1, *c1, aqui) {
                Some((row, col)) => Node::Ref { row, col, sheet: sheet.take() },
                None => Node::Error("#VALUE!".into()),
            };
        }
        Node::Binary { left, right, .. } => { intersectar(left, aqui); intersectar(right, aqui); }
        Node::Unary { operand, .. } => intersectar(operand, aqui),
        Node::Call { name, args } if crate::funcoes::functions::intersecao_nos_argumentos(name) => {
            for a in args { intersectar(a, aqui); }
        }
        _ => {}
    }
}

/// `@` / `SINGLE`: o Excel 365 grava assim (`_xlfn.SINGLE`) a interseção implícita das fórmulas antigas.
pub fn fn_single(args: &[Node], ev: &Evaluator<'_>) -> Computed {
    if let Some(e) = arity(args, 1, 1) { return Computed::Scalar(Value::Error(e)); }
    let Some((r, c)) = ev.here else { return Computed::Scalar(ev.eval(&args[0])) };
    let mut no = args[0].clone();
    intersectar(&mut no, (r, c));
    Computed::Scalar(ev.eval(&no))
}

/// Fórmula antiga do `.xlsx` (sem a marca `cm` de matriz dinâmica) que no Excel de antes do 365 fazia
/// interseção implícita: um intervalo solto ou numa conta (`=A:A*2`), fora de função. Essas o leitor
/// embrulha em SINGLE para não derramarem. `corpo` é a fórmula sem o "=".
pub fn precisa_intersecao_legada(corpo: &str) -> bool {
    fn tem_intervalo(no: &Node) -> bool {
        match no {
            Node::Range { .. } => true,
            Node::Binary { left, right, .. } => tem_intervalo(left) || tem_intervalo(right),
            Node::Unary { operand, .. } => tem_intervalo(operand),
            Node::Call { name, args } if crate::funcoes::functions::intersecao_nos_argumentos(name) => args.iter().any(tem_intervalo),
            _ => false,
        }
    }
    crate::formula::parser::parse_formula(corpo).is_ok_and(|no| tem_intervalo(&no))
}

/// A fórmula faz conta com um intervalo em qualquer ponto (`SOMA(B1:C1*B2:C2)`, `SE(A1:A3>0;…)` dentro de
/// função). O motor calcula como matriz; sem a marca `cm` o Excel antigo e o LibreOffice fazem a interseção
/// implícita e dão #VALOR!, então o gravador do `.xlsx` a manda como matriz de uma célula, como o Excel 365.
/// `SINGLE` (o `@`) já diz a interseção: o que está dentro dele não conta. `corpo` é a fórmula sem o "=".
pub fn precisa_marca_de_matriz(corpo: &str) -> bool {
    fn conta_com_intervalo(no: &Node) -> bool {
        match no {
            Node::Binary { left, right, .. } => {
                matches!(**left, Node::Range { .. }) || matches!(**right, Node::Range { .. })
                    || conta_com_intervalo(left) || conta_com_intervalo(right)
            }
            Node::Unary { operand, .. } => matches!(**operand, Node::Range { .. }) || conta_com_intervalo(operand),
            Node::Call { name, .. } if name.eq_ignore_ascii_case("SINGLE") => false,
            Node::Call { args, .. } => args.iter().any(conta_com_intervalo),
            _ => false,
        }
    }
    precisa_intersecao_legada(corpo) || crate::formula::parser::parse_formula(corpo).is_ok_and(|no| conta_com_intervalo(&no))
}

#[cfg(test)]
mod testes_marca_de_matriz {
    #[test]
    fn conta_com_intervalo_em_qualquer_ponto() {
        let m = super::precisa_marca_de_matriz;
        assert!(m("SOMA(B1:C1*B2:C2)"));
        assert!(m("SOMA(SE(A1:A3>0;1;0))"));
        assert!(m("A1:A3*2"));
        assert!(!m("SOMA(A1:A3)"));
        assert!(!m("A1*2+SOMA(B1:B9)"));
        assert!(!m("SINGLE(A1:A3*10)"));
    }
}

#[cfg(test)]
mod testes_single {
    use crate::planilha::workbook::Workbook;
    use crate::celulas::values::Value;

    #[test]
    fn single_faz_a_intersecao_do_excel_antigo() {
        let mut w = Workbook::new();
        for r in 0..3 { w.escrever_celula(0, r, 0, format!("{}", r + 1)); }
        w.escrever_celula(0, 1, 1, "=SINGLE(A1:A3*10)".into());
        w.escrever_celula(0, 1, 2, "=SINGLE(A:A)".into());
        w.escrever_celula(0, 5, 1, "=SINGLE(A1:A3)".into());
        w.escrever_celula(0, 2, 3, "=SINGLE(SOMA(A1:A3))".into());
        assert_eq!(w.valor(0, 1, 1), Value::Number(20.0), "linha 2: A2*10, sem derramar");
        assert_eq!(w.valor(0, 2, 1), Value::Empty);
        assert_eq!(w.valor(0, 1, 2), Value::Number(2.0));
        assert!(matches!(w.valor(0, 5, 1), Value::Error(_)), "fora do intervalo: #VALOR!");
        assert_eq!(w.valor(0, 2, 3), Value::Number(6.0), "dentro de função o intervalo fica inteiro");
        assert!(super::precisa_intersecao_legada("A:A*2") && super::precisa_intersecao_legada("B1:B9"));
        // Dentro de SE/ANO o Excel antigo também fazia a interseção; em MAIOR, não.
        w.escrever_celula(0, 1, 4, "=SINGLE(SE(A1:A3>1;\"x\";\"y\"))".into());
        assert_eq!(w.valor(0, 1, 4), Value::Text("x".into()), "linha 2: A2=2 > 1");
        assert!(super::precisa_intersecao_legada("SE(A1:A10>5;1;0)") && super::precisa_intersecao_legada("ANO(A:A)"));
        assert!(!super::precisa_intersecao_legada("MAIOR(A1:A10;2)"));
        assert!(!super::precisa_intersecao_legada("SOMA(A:A)") && !super::precisa_intersecao_legada("A1*2"));
    }
}
