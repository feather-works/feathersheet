//! Funções de busca e lógica em Rust: SE, SES, SEERRO, E, OU, NÃO, PROCV, ÍNDICE, CORRESP.

use crate::funcoes::fn_helpers::{erro_de_faixa, node_rect};
use crate::formula::ast::Node;
use crate::formula::evaluator::{broadcast_all, Evaluator};
use crate::celulas::refs::Rect;
use crate::funcoes::fn_extra::posicao_xmatch;
use crate::funcoes::fn_helpers::{arity, err_na, err_value, has, linhas_com_conteudo, LeitorFaixa, Res};
use crate::celulas::values::{compare, to_boolean, CellError, Computed, ErrorCode, Matrix, Value};


/// `=SE(teste; valor_se_verdadeiro; [valor_se_falso])` / `=IF(...)`
pub fn fn_if(args: &[Node], ev: &Evaluator<'_>) -> Computed {
    if let Some(err) = arity(args, 2, 3) {
        return Computed::Scalar(Value::Error(err));
    }
    se_pelo_teste(ev.eval_array(&args[0]), args, ev)
}

/// O `SE` com o teste já calculado.
pub(crate) fn se_pelo_teste(teste: Computed, args: &[Node], ev: &Evaluator<'_>) -> Computed {
    let cond_val = match teste {
        Computed::Scalar(v) => v,
        // Teste em matriz (`SE(A1:A3>1;…)`): escolhe posição a posição. Só
        // aqui os dois ramos são avaliados; com teste escalar fica preguiçoso.
        matriz => {
            let senao = if has(args, 2) { ev.eval_array(&args[2]) } else { Computed::Scalar(Value::Bool(false)) };
            return broadcast_all(&[matriz, ev.eval_array(&args[1]), senao], |vs| match to_boolean(&vs[0]) {
                Ok(true) => vs[1].clone(),
                Ok(false) => vs[2].clone(),
                Err(e) => Value::Error(e),
            });
        }
    };
    let b = match to_boolean(&cond_val) {
        Ok(val) => val,
        Err(e) => return Computed::Scalar(Value::Error(e)),
    };

    if b {
        ev.eval_array(&args[1])
    } else if has(args, 2) {
        ev.eval_array(&args[2])
    } else {
        Computed::Scalar(Value::Bool(false))
    }
}

/// `=SEERRO(valor; valor_se_erro)` / `=IFERROR(...)`
pub fn fn_iferror(args: &[Node], ev: &Evaluator<'_>) -> Computed {
    if let Some(err) = arity(args, 2, 2) {
        return Computed::Scalar(Value::Error(err));
    }
    let val = ev.eval_array(&args[0]);
    match &val {
        Computed::Scalar(Value::Error(_)) => ev.eval_array(&args[1]),
        // Matriz: troca cada erro pelo valor de reserva (o da mesma posição, se for matriz).
        Computed::Matrix(m) if m.values().any(Value::is_error) => {
            let reserva = ev.eval_array(&args[1]);
            let troca = |r: usize, c: usize| match &reserva {
                Computed::Matrix(f) => f.at(r.min(f.height().saturating_sub(1)), c.min(f.width().saturating_sub(1))).clone(),
                outro => outro.clone().scalar(),
            };
            Computed::Matrix(Matrix::new(m.rows().iter().enumerate().map(|(r, linha)|
                linha.iter().enumerate().map(|(c, v)| if v.is_error() { troca(r, c) } else { v.clone() }).collect()).collect()))
        }
        _ => val,
    }
}

/// `=E(args...)` / `=AND(args...)`
pub fn fn_and(args: &[Node], ev: &Evaluator<'_>) -> Computed {
    if args.is_empty() {
        return err_value();
    }
    for a in args {
        let val = ev.eval(a);
        let b = match to_boolean(&val) {
            Ok(v) => v,
            Err(e) => return Computed::Scalar(Value::Error(e)),
        };
        if !b {
            return Computed::Scalar(Value::Bool(false));
        }
    }
    Computed::Scalar(Value::Bool(true))
}

/// `=OU(args...)` / `=OR(args...)`
pub fn fn_or(args: &[Node], ev: &Evaluator<'_>) -> Computed {
    if args.is_empty() {
        return err_value();
    }
    for a in args {
        let val = ev.eval(a);
        let b = match to_boolean(&val) {
            Ok(v) => v,
            Err(e) => return Computed::Scalar(Value::Error(e)),
        };
        if b {
            return Computed::Scalar(Value::Bool(true));
        }
    }
    Computed::Scalar(Value::Bool(false))
}

/// `=NÃO(logico)` / `=NOT(logico)`
pub fn fn_not(args: &[Node], ev: &Evaluator<'_>) -> Computed {
    if let Some(err) = arity(args, 1, 1) {
        return Computed::Scalar(Value::Error(err));
    }
    let val = ev.eval(&args[0]);
    match to_boolean(&val) {
        Ok(b) => Computed::Scalar(Value::Bool(!b)),
        Err(e) => Computed::Scalar(Value::Error(e)),
    }
}

/// `=PROCV(valor_procurado; matriz_tabela; num_indice_coluna; [procurar_intervalo])` / `=VLOOKUP(...)`
pub fn fn_vlookup(args: &[Node], ev: &Evaluator<'_>) -> Computed {
    if let Some(err) = arity(args, 3, 4) {
        return Computed::Scalar(Value::Error(err));
    }
    let lookup_val = ev.eval(&args[0]);
    if let Value::Error(e) = lookup_val {
        return Computed::Scalar(Value::Error(e));
    }

    let rect = match node_rect(&args[1], ev) {
        Some(r) => r,
        None => return Computed::Scalar(Value::Error(erro_de_faixa(&args[1], ev))),
    };

    let col_idx = match ev.number(&args[2]) {
        Ok(n) => n.trunc() as u32,
        Err(e) => return Computed::Scalar(Value::Error(e)),
    };

    if col_idx < 1 || (rect.c0 + col_idx - 1) > rect.c1 {
        return Computed::Scalar(Value::erro(ErrorCode::Ref));
    }

    let modo = match modo_procurar(args, 3, ev, &lookup_val) {
        Ok(m) => m,
        Err(e) => return Computed::Scalar(Value::Error(e)),
    };
    let target_col = rect.c0 + col_idx - 1;
    let n = linhas_para_procurar(ev, &rect, &lookup_val, rect.r1 - rect.r0 + 1);
    let aba = rect.sheet.as_deref();
    // A coluna de busca lida de uma vez (como no PROCX): sem isto cada uma de 1 milhão de linhas
    // perguntava célula a célula à tabela de produtos (#142).
    let busca = LeitorFaixa::novo(ev, &Rect { c1: rect.c0, ..rect.clone() });
    let item = |i: usize| busca.valor(ev, rect.r0 + i as u32, rect.c0);
    match buscar(&busca, n, item, &lookup_val, modo) {
        Ok(i) => Computed::Scalar(ev.ctx.get_value(rect.r0 + i as u32, target_col, aba)),
        Err(e) => Computed::Scalar(Value::Error(e)),
    }
}

/// Busca aproximada (CORRESP 1/-1, PROCV/PROCH aproximados): a binária do Excel para no
/// último de uma sequência de iguais, a varredura daqui acha o primeiro. Anda até o último.
/// A posição de `alvo` nos `n` primeiros itens da faixa `busca`. Com a faixa lida de uma vez, a exata vai ao
/// índice da faixa e a aproximada em ordem à busca binária (10 mil `PROCV` numa tabela de mil produtos eram
/// 5 milhões de comparações, o grosso do recálculo; #142). O resto, ou quando a faixa não serve, varre.
fn buscar<'a>(busca: &'a LeitorFaixa, n: usize, item: impl Fn(usize) -> std::borrow::Cow<'a, Value> + Copy, alvo: &Value, modo: i64) -> Res<usize> {
    let rapido = busca.lida().and_then(|f| match modo {
        0 => f.posicao_exata(alvo, false),
        -1 | 1 => f.posicao_ordenada(alvo, n, modo, false),
        _ => None,
    });
    let achado = match rapido {
        Some(achado) => achado.map(|i| i as usize).filter(|&i| i < n).ok_or_else(crate::funcoes::fn_helpers::e_nd),
        None => posicao_xmatch(n, item, alvo, modo, 1),
    };
    ultimo_igual(achado, n, item, alvo, modo)
}

fn ultimo_igual<'a>(achado: Res<usize>, n: usize, item: impl Fn(usize) -> std::borrow::Cow<'a, Value>, alvo: &Value, modo: i64) -> Res<usize> {
    let mut i = achado?;
    if modo == 1 || modo == -1 {
        let igual = |v: &Value| crate::funcoes::fn_extra::mesmo_tipo(v, alvo) && compare(v, alvo).is_ok_and(|c| c.is_eq());
        if igual(&item(i)) {
            while i + 1 < n && igual(&item(i + 1)) { i += 1; }
        }
    }
    Ok(i)
}

/// O `procurar_intervalo` de PROCV/PROCH (omitido = VERDADEIRO, aproximado,
/// como no Excel) no `modo` do CORRESPX.
fn modo_procurar(args: &[Node], i: usize, ev: &Evaluator<'_>, alvo: &Value) -> Result<i64, CellError> {
    let aproximado = if has(args, i) { to_boolean(&ev.eval(&args[i]))? } else { true };
    Ok(modo_corresp(if aproximado { 1 } else { 0 }, alvo))
}

/// Tipo de correspondência do CORRESP (1, 0, -1) no `modo` do CORRESPX: 1 é
/// "igual ou o maior menor", -1 "igual ou o menor maior", e 0 exato, com
/// curinga quando o texto tem `*` ou `?`. shortcut: varre tudo em vez da busca
/// binária do Excel; com dados ordenados o resultado é o mesmo (iguais repetidos: `ultimo_igual`).
fn modo_corresp(tipo: i64, alvo: &Value) -> i64 {
    match tipo {
        t if t > 0 => -1,
        t if t < 0 => 1,
        _ if matches!(alvo, Value::Text(t) if t.contains('*') || t.contains('?')) => 2,
        _ => 0,
    }
}

/// `=PROCH(valor_procurado; matriz_tabela; num_indice_linha; [procurar_intervalo])` / `=HLOOKUP(...)`
pub fn fn_hlookup(args: &[Node], ev: &Evaluator<'_>) -> Computed {
    if let Some(err) = arity(args, 3, 4) {
        return Computed::Scalar(Value::Error(err));
    }
    let lookup_val = ev.eval(&args[0]);
    if let Value::Error(e) = lookup_val {
        return Computed::Scalar(Value::Error(e));
    }

    let rect = match node_rect(&args[1], ev) {
        Some(r) => r,
        None => return Computed::Scalar(Value::Error(erro_de_faixa(&args[1], ev))),
    };

    let row_idx = match ev.number(&args[2]) {
        Ok(n) => n.trunc() as u32,
        Err(e) => return Computed::Scalar(Value::Error(e)),
    };

    if row_idx < 1 || (rect.r0 + row_idx - 1) > rect.r1 {
        return Computed::Scalar(Value::erro(ErrorCode::Ref));
    }

    let modo = match modo_procurar(args, 3, ev, &lookup_val) {
        Ok(m) => m,
        Err(e) => return Computed::Scalar(Value::Error(e)),
    };
    let target_row = rect.r0 + row_idx - 1;
    let n = (rect.c1 - rect.c0 + 1) as usize;
    let aba = rect.sheet.as_deref();
    let busca = LeitorFaixa::novo(ev, &Rect { r1: rect.r0, ..rect.clone() });
    let item = |i: usize| busca.valor(ev, rect.r0, rect.c0 + i as u32);
    match buscar(&busca, n, item, &lookup_val, modo) {
        Ok(i) => Computed::Scalar(ev.ctx.get_value(target_row, rect.c0 + i as u32, aba)),
        Err(e) => Computed::Scalar(Value::Error(e)),
    }
}

/// `=CORRESP(valor_procurado; matriz_procurada; [tipo_corresp])` / `=MATCH(...)`
pub fn fn_match(args: &[Node], ev: &Evaluator<'_>) -> Computed {
    if let Some(err) = arity(args, 2, 3) {
        return Computed::Scalar(Value::Error(err));
    }
    let lookup_val = ev.eval(&args[0]);
    if let Value::Error(e) = lookup_val {
        return Computed::Scalar(Value::Error(e));
    }

    let match_type = if has(args, 2) {
        match ev.number(&args[2]) {
            Ok(n) => n.trunc() as i64,
            Err(e) => return Computed::Scalar(Value::Error(e)),
        }
    } else {
        1
    };
    let modo = modo_corresp(match_type, &lookup_val);

    // Intervalo: lê célula a célula, sem copiar; matriz (`{1;2;3}`) vem inteira.
    let achado = if let Some(rect) = node_rect(&args[1], ev) {
        let linha = rect.r0 == rect.r1;
        if !linha && rect.c0 != rect.c1 {
            return err_na();
        }
        let n = if linha { (rect.c1 - rect.c0 + 1) as usize } else { linhas_para_procurar(ev, &rect, &lookup_val, rect.r1 - rect.r0 + 1) };
        let busca = LeitorFaixa::novo(ev, &rect);
        let item = |i: usize| {
            let i = i as u32;
            if linha { busca.valor(ev, rect.r0, rect.c0 + i) } else { busca.valor(ev, rect.r0 + i, rect.c0) }
        };
        buscar(&busca, n, item, &lookup_val, modo)
    } else {
        match ev.matrix_arg(&args[1]) {
            Ok(m) if m.rows().len() > 1 && m.rows().first().map_or(0, Vec::len) > 1 => return err_na(),
            Ok(m) => {
                let itens: Vec<Value> = m.rows().iter().flatten().cloned().collect();
                let item = |i: usize| std::borrow::Cow::Borrowed(&itens[i]);
                ultimo_igual(posicao_xmatch(itens.len(), item, &lookup_val, modo, 1), itens.len(), item, &lookup_val, modo)
            }
            Err(e) => Err(e),
        }
    };
    match achado {
        Ok(i) => Computed::Scalar(Value::Number((i + 1) as f64)),
        Err(e) => Computed::Scalar(Value::Error(e)),
    }
}

/// A linha e a coluna do ÍNDICE dentro da fonte, a partir de 1 (0 = todas); `None` fora dela.
pub(crate) fn posicao_do_indice(argumentos: usize, r: i64, c: i64, altura: i64, largura: i64) -> Option<(i64, i64)> {
    // Uma linha só e dois argumentos: o número é a coluna (`ÍNDICE(A1:E1; 3)`).
    let (r, c) = if argumentos == 2 && altura == 1 { (1, r) } else { (r, c) };
    ((0..=altura).contains(&r) && (0..=largura).contains(&c)).then_some((r, c))
}

/// `=ÍNDICE(matriz; num_linha; [num_coluna])` / `=INDEX(...)`
pub fn fn_index(args: &[Node], ev: &Evaluator<'_>) -> Computed {
    // Tradução do `INDEX` do `fn-lookup.ts`, na mesma ordem: linha e coluna
    // primeiro, depois a fonte. A versão anterior só aceitava intervalo
    // (`ÍNDICE(MATRIZ.MULT(...); 2; 2)` dava `#VALUE!`), levava linha 0 para a
    // primeira linha em vez de `#REF!`, e não tinha a regra da linha única.
    if let Some(err) = arity(args, 2, 3) {
        return Computed::Scalar(Value::Error(err));
    }
    let row_arg = match ev.number(&args[1]) {
        Ok(n) => n,
        Err(e) => return Computed::Scalar(Value::Error(e)),
    };
    let col_arg = if has(args, 2) {
        match ev.number(&args[2]) {
            Ok(n) => n,
            Err(e) => return Computed::Scalar(Value::Error(e)),
        }
    } else {
        1.0
    };

    let rect = node_rect(&args[0], ev);
    let matriz = if rect.is_some() {
        None
    } else {
        match ev.eval_array(&args[0]) {
            Computed::Matrix(m) => Some(m.rows().to_vec()),
            Computed::Scalar(Value::Error(e)) => return Computed::Scalar(Value::Error(e)),
            Computed::Scalar(v) => Some(vec![vec![v]]),
            lambda @ Computed::Lambda(_) => return Computed::Scalar(lambda.scalar()),
        }
    };
    let (altura, largura) = match (&rect, &matriz) {
        (Some(r), _) => ((r.r1 - r.r0 + 1) as i64, (r.c1 - r.c0 + 1) as i64),
        (None, Some(m)) => (m.len() as i64, m.first().map_or(0, |l| l.len()) as i64),
        (None, None) => unreachable!(),
    };

    let Some((r, c)) = posicao_do_indice(args.len(), row_arg.trunc() as i64, col_arg.trunc() as i64, altura, largura) else {
        return Computed::Scalar(Value::erro(ErrorCode::Ref));
    };
    // Linha 0 ou coluna 0: a coluna (ou linha) inteira, como no Excel (`SOMA(ÍNDICE(B2:D10;0;2))`).
    if r == 0 || c == 0 {
        let linhas: Vec<i64> = if r == 0 {
            let usadas = match &rect { Some(rc) => linhas_com_conteudo(ev, altura as u32, [rc]) as i64, None => altura };
            (1..=usadas.max(1).min(altura)).collect()
        } else { vec![r] };
        let colunas: Vec<i64> = if c == 0 { (1..=largura).collect() } else { vec![c] };
        let ler = |r: i64, c: i64| match (&rect, &matriz) {
            (Some(rect), _) => ev.ctx.get_value(rect.r0 + (r - 1) as u32, rect.c0 + (c - 1) as u32, rect.sheet.as_deref()),
            (None, Some(m)) => m[(r - 1) as usize][(c - 1) as usize].clone(),
            (None, None) => unreachable!(),
        };
        return Computed::Matrix(Matrix::new(linhas.iter().map(|&r| colunas.iter().map(|&c| ler(r, c)).collect()).collect()));
    }
    let valor = match (&rect, &matriz) {
        (Some(rect), _) => ev.ctx.get_value(rect.r0 + (r - 1) as u32, rect.c0 + (c - 1) as u32, rect.sheet.as_deref()),
        (None, Some(m)) => m[(r - 1) as usize][(c - 1) as usize].clone(),
        (None, None) => unreachable!(),
    };
    Computed::Scalar(valor)
}

/// `=PROCX(pesquisa_valor; pesquisa_matriz; matriz_retorno; [se_não_encontrado]; [modo_correspondência]; [modo_pesquisa])` / `=XLOOKUP(...)`
pub fn fn_xlookup(args: &[Node], ev: &Evaluator<'_>) -> Computed {
    if let Some(err) = arity(args, 3, 6) {
        return Computed::Scalar(Value::Error(err));
    }
    let lookup_val = ev.eval(&args[0]);
    if let Value::Error(e) = lookup_val {
        return Computed::Scalar(Value::Error(e));
    }

    let from_rect = match node_rect(&args[1], ev) {
        Some(r) => r,
        None => return Computed::Scalar(Value::Error(erro_de_faixa(&args[1], ev))),
    };
    let to_rect = match node_rect(&args[2], ev) {
        Some(r) => r,
        None => return Computed::Scalar(Value::Error(erro_de_faixa(&args[2], ev))),
    };

    let inteiro = |i: usize, padrao: i64| -> Result<i64, CellError> {
        if has(args, i) { ev.number(&args[i]).map(|n| n.trunc() as i64) } else { Ok(padrao) }
    };
    let (mode, pesquisa) = match (inteiro(4, 0), inteiro(5, 1)) {
        (Ok(m), Ok(p)) => (m, p),
        (Err(e), _) | (_, Err(e)) => return Computed::Scalar(Value::Error(e)),
    };
    if !(-1..=2).contains(&mode) || !matches!(pesquisa, -2 | -1 | 1 | 2) {
        return err_value();
    }

    let is_row_vector = from_rect.r0 == from_rect.r1;
    let count = if is_row_vector {
        from_rect.c1 - from_rect.c0 + 1
    } else {
        from_rect.r1 - from_rect.r0 + 1
    };

    // Lidas de uma vez: a mesma lista de produtos é consultada por cada uma
    // das milhões de linhas que a procuram.
    let de = LeitorFaixa::novo(ev, &from_rect);
    let para = LeitorFaixa::novo(ev, &to_rect);
    let from_cell = |idx: u32| {
        if is_row_vector {
            de.valor(ev, from_rect.r0, from_rect.c0 + idx)
        } else {
            de.valor(ev, from_rect.r0 + idx, from_rect.c0)
        }
    };

    // O achado: a célula, ou a linha (coluna) inteira do retorno quando ele tem
    // várias colunas (linhas), como no Excel (`=PROCX(A2;Base!A:A;Base!B:D)`).
    let to_cell = |idx: u32| -> Computed {
        let ler = |r: u32, c: u32| para.valor(ev, r, c).into_owned();
        if is_row_vector {
            let c = to_rect.c0 + idx;
            if to_rect.r0 == to_rect.r1 { return Computed::Scalar(ler(to_rect.r0, c)); }
            Computed::Matrix(Matrix::new((to_rect.r0..=to_rect.r1).map(|r| vec![ler(r, c)]).collect()))
        } else {
            let r = to_rect.r0 + idx;
            if to_rect.c0 == to_rect.c1 { return Computed::Scalar(ler(r, to_rect.c0)); }
            Computed::Matrix(Matrix::new(vec![(to_rect.c0..=to_rect.c1).map(|c| ler(r, c)).collect()]))
        }
    };

    // Com a lista lida de uma vez: a exata pelo índice da lista (1 milhão de `PROCX` × 200 produtos eram 200
    // milhões de comparações) e a aproximada, com a lista em ordem, por busca binária (do fim, a varredura
    // lia a coluna inteira). Onde não se aplica, varre como sempre. Só com vetor: numa área de 2D cortada
    // na borda usada as posições viriam pela outra direção. Do fim, o índice dá o último igual.
    if from_rect.r0 == from_rect.r1 || from_rect.c0 == from_rect.c1 {
        let rapido = de.lida().and_then(|f| match mode {
            0 => f.posicao_exata(&lookup_val, pesquisa < 0),
            -1 | 1 => f.posicao_ordenada(&lookup_val, count as usize, mode, pesquisa < 0),
            _ => None,
        });
        if let Some(achado) = rapido {
            return match achado {
                Some(idx) if idx < count => to_cell(idx),
                _ if has(args, 3) => ev.eval_array(&args[3]),
                _ => err_na(),
            };
        }
    }

    // O mesmo miolo do CORRESPX: curinga (modo 2), aproximado (-1/1) e do fim (-1/-2). Na coluna, até a última
    // linha usada, como o PROCV: do fim, `A:A` lia um milhão de vazias antes de chegar aos dados.
    let n = if is_row_vector { count as usize } else { linhas_para_procurar(ev, &from_rect, &lookup_val, count) };
    match posicao_xmatch(n, |i| from_cell(i as u32), &lookup_val, mode, pesquisa) {
        Ok(idx) => to_cell(idx as u32),
        Err(_) if has(args, 3) => ev.eval_array(&args[3]),
        Err(e) => Computed::Scalar(Value::Error(e)),
    }
}

/// Linhas da coluna que valem a busca: depois da última usada tudo é vazio e não casa com
/// um valor preenchido (`PROCV(A2;Base!A:C;2;0)` não varre 1.048.576 linhas por fórmula).
/// Procurando vazio, varre tudo como antes.
fn linhas_para_procurar(ev: &Evaluator<'_>, rect: &crate::celulas::refs::Rect, procurado: &Value, linhas: u32) -> usize {
    let vazio = matches!(procurado, Value::Empty) || matches!(procurado, Value::Text(t) if t.is_empty());
    (if vazio { linhas } else { linhas_com_conteudo(ev, linhas, [rect]) }) as usize
}

#[cfg(test)]
mod testes {
    use crate::celulas::values::{ErrorCode, Value};
    use crate::funcoes::fn_helpers::apoio_teste::*;

    fn n(x: f64) -> Value {
        Value::Number(x)
    }
    fn t(s: &str) -> Value {
        Value::Text(s.into())
    }

    #[test]
    fn procv_e_corresp_aproximados_curinga_e_maiuscula() {
        let cel = [("A1", n(0.0)), ("A2", n(100.0)), ("A3", n(500.0)),
            ("B1", t("x")), ("B2", t("y")), ("B3", t("z")), ("D1", t("ABC")), ("D2", t("ABD"))];
        is_text(calc_cel(&cel, "PROCV(250;A1:B3;2;VERDADEIRO)"), "y");
        is_text(calc_cel(&cel, "PROCV(250;A1:B3;2)"), "y");
        is_err(calc_cel(&cel, "PROCV(250;A1:B3;2;FALSO)"), ErrorCode::Na);
        let lin = [("A1", n(0.0)), ("B1", n(100.0)), ("C1", n(500.0)), ("B2", t("y"))];
        is_text(calc_cel(&lin, "PROCH(250;A1:C2;2)"), "y");
        close(calc_cel(&cel, "CORRESP(250;A1:A3)"), 2.0);
        close(calc_cel(&cel, "CORRESP(\"abc\";D1:D2;0)"), 1.0);
        close(calc_cel(&cel, "CORRESP(\"AB?\";D1:D2;0)"), 1.0);
        close(calc_cel(&cel, "CORRESP(250;{0;100;500})"), 2.0);
        close(calc_cel(&[("A1", t("ABC")), ("B1", n(7.0))], "PROCV(\"ab*\";A1:B1;2;0)"), 7.0);
    }

    #[test]
    fn se_com_teste_em_matriz_escolhe_por_posicao() {
        close(calc_cel(&[("A3", n(1.0)), ("A4", n(2.0))], "SOMA(SE(A3:A4>1;1;0))"), 1.0);
        assert_eq!(calc_matriz("SE({1;2;3}>1;1;0)"), vec![vec![n(0.0)], vec![n(1.0)], vec![n(1.0)]]);
    }
}
