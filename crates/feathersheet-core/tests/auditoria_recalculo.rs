//! Auditoria dos commits a389a13/8d107b0/ebdf3d0 (#142): agregado de coluna
//! inteira no cálculo paralelo e PROCV/PROCH/CORRESP lendo pelo `LeitorFaixa`.
//! Cada teste compara com o que o Excel dá.
use feathersheet_core::celulas::values::{ErrorCode, Value};
use feathersheet_core::planilha::workbook::Workbook;

fn num(v: Value) -> f64 {
    match v {
        Value::Number(n) => n,
        outro => panic!("esperava número, veio {outro:?}"),
    }
}

/// Escreve a fórmula em `linhas` linhas da coluna `col` (para virar coluna
/// empacotada e entrar no paralelo).
fn coluna(w: &mut Workbook, aba: usize, col: u32, linhas: u32, f: &str) {
    for r in 0..linhas {
        w.escrever_celula(aba, r, col, f.to_string());
    }
}

/// Como [`coluna`], com `{l}` trocado pelo número da linha: fórmulas diferentes em cada linha (iguais, o
/// paralelo calcula uma só, e a faixa não chega às buscas que montam o índice exato).
fn coluna_por_linha(w: &mut Workbook, aba: usize, col: u32, linhas: u32, f: &str) {
    for r in 0..linhas {
        w.escrever_celula(aba, r, col, f.replace("{l}", &(r + 1).to_string()));
    }
}

/// Cada fórmula `casos[c]` na coluna 400+c (200 linhas) dá o esperado em todas as linhas, no preguiçoso e no
/// paralelo. Todas: o índice exato só é montado depois de algumas buscas na mesma faixa.
fn todas_as_linhas(montar: impl Fn() -> Workbook, casos: &[(&str, Value)]) {
    let preguicoso = montar();
    let mut paralelo = montar();
    paralelo.sujar_tudo();
    paralelo.calcular_agora();
    let feitas = paralelo.calcular_em_paralelo();
    assert!(feitas >= casos.len() * 200, "o paralelo calculou só {feitas}");
    for (c, (f, esperado)) in casos.iter().enumerate() {
        for r in 0..200 {
            let col = 400 + c as u32;
            assert_eq!((preguicoso.valor(0, r, col), paralelo.valor(0, r, col)), (esperado.clone(), esperado.clone()), "{f}, linha {}", r + 1);
        }
    }
}

/// O mesmo resultado no preguiçoso e no paralelo.
fn os_dois(montar: impl Fn() -> Workbook, aba: usize, r: u32, c: u32) -> (Value, Value) {
    let preguicoso = montar();
    let mut paralelo = montar();
    paralelo.calcular_em_paralelo();
    (preguicoso.valor(aba, r, c), paralelo.valor(aba, r, c))
}

// ---------------------------------------------------------------- agregado

/// SOMASE com faixa de critério e de soma começando em linhas diferentes e
/// critério "": as linhas da soma depois do fim da faixa de critério casam
/// com a vazia. Excel: soma D2997:D3000.
#[test]
fn somase_vazio_com_faixas_deslocadas() {
    let montar = || {
        let mut w = Workbook::new();
        w.definir_calculo_manual(true);
        for r in 0..3_000u32 {
            w.escrever_celula(0, r, 0, "x".into());
            w.escrever_celula(0, r, 3, (r + 1).to_string());
        }
        coluna(&mut w, 0, 5, 50, "=SOMASE($A$5:$A$3004;\"\";$D$1:$D$3000)");
        w.definir_calculo_manual(false);
        w
    };
    let esperado = (2997..=3000).sum::<u32>() as f64;
    let (p, q) = os_dois(montar, 0, 0, 5);
    assert_eq!(num(q), esperado, "paralelo");
    assert_eq!(num(p), esperado, "preguiçoso");
}

/// CONT.SE(A:A;"") e "<>" e "<>x" na coluna inteira: paralelo = preguiçoso, e
/// vazias + preenchidas = total de linhas da coluna.
#[test]
fn contse_vazio_e_diferente_paralelo_igual_preguicoso() {
    let montar = || {
        let mut w = Workbook::new();
        w.definir_calculo_manual(true);
        for r in 0..3_000u32 {
            if r % 5 != 0 {
                w.escrever_celula(0, r, 0, (r % 3).to_string());
            }
        }
        coluna(&mut w, 0, 2, 40, "=CONT.SE($A:$A;\"\")");
        coluna(&mut w, 0, 3, 40, "=CONT.SE($A:$A;\"<>\")");
        coluna(&mut w, 0, 4, 40, "=CONT.SE($A:$A;\"<>1\")");
        coluna(&mut w, 0, 5, 40, "=CONT.SES($A:$A;\"\";$B:$B;\"\")");
        w.definir_calculo_manual(false);
        w
    };
    let preguicoso = montar();
    let mut paralelo = montar();
    assert!(paralelo.calcular_em_paralelo() > 0);
    for c in 2..=5 {
        assert_eq!(paralelo.valor(0, 0, c), preguicoso.valor(0, 0, c), "coluna {c}");
    }
    let vazias = num(preguicoso.valor(0, 0, 2));
    let cheias = num(preguicoso.valor(0, 0, 3));
    assert_eq!(cheias, 2_400.0);
    assert_eq!(num(preguicoso.valor(0, 0, 5)), vazias);
    // "<>1": vazias também contam (Excel).
    assert_eq!(num(preguicoso.valor(0, 0, 4)), vazias + 2_400.0 - 800.0);
}

/// SOMASE(A:A;x;D:D) com D tendo dados abaixo da última linha de A, e
/// critério "" (as linhas de D abaixo de A casam).
#[test]
fn somase_coluna_inteira_soma_abaixo_do_criterio() {
    let montar = || {
        let mut w = Workbook::new();
        w.definir_calculo_manual(true);
        for r in 0..2_100u32 {
            w.escrever_celula(0, r, 0, "a".into());
        }
        for r in 0..3_000u32 {
            w.escrever_celula(0, r, 3, "1".into());
        }
        coluna(&mut w, 0, 5, 40, "=SOMASE($A:$A;\"\";$D:$D)");
        coluna(&mut w, 0, 6, 40, "=SOMASE($A:$A;\"a\";$D:$D)");
        w.definir_calculo_manual(false);
        w
    };
    let (p, q) = os_dois(montar, 0, 0, 5);
    assert_eq!(num(p), 900.0);
    assert_eq!(num(q), 900.0);
    let (p, q) = os_dois(montar, 0, 0, 6);
    assert_eq!(num(p), 2_100.0);
    assert_eq!(num(q), 2_100.0);
}

/// Coluna inteira de outra aba no paralelo.
#[test]
fn contse_coluna_inteira_outra_aba() {
    let montar = || {
        let mut w = Workbook::new();
        let dados = w.criar_aba("Dados");
        w.definir_calculo_manual(true);
        for r in 0..3_000u32 {
            w.escrever_celula(dados, r, 0, (r % 4).to_string());
            w.escrever_celula(dados, r, 1, "2".into());
        }
        w.escrever_celula(dados, 9_999, 1, "100".into());
        coluna(&mut w, 0, 0, 40, "=CONT.SE(Dados!$A:$A;3)+SOMASE(Dados!$A:$A;\"\";Dados!$B:$B)");
        w.definir_calculo_manual(false);
        w
    };
    let (p, q) = os_dois(montar, 0, 0, 0);
    assert_eq!(num(p), 750.0 + 100.0);
    assert_eq!(num(q), 750.0 + 100.0);
}

/// Inserir e excluir linhas antes de recalcular: o "usado" da vista
/// acompanha (dado empurrado para baixo da última linha antiga ainda conta).
#[test]
fn inserir_e_excluir_linhas_antes_do_paralelo() {
    let montar = || {
        let mut w = Workbook::new();
        for r in 0..3_000u32 {
            w.escrever_celula(0, r, 0, if r >= 2_990 { "fim".into() } else { "x".into() });
        }
        coluna(&mut w, 0, 2, 40, "=CONT.SE($A:$A;\"fim\")+CONT.SE($A:$A;\"\")*0");
        w.valor(0, 0, 2);
        w.inserir_linhas(0, 0, 500);
        // Suja a coluna de fórmulas depois da inserção.
        w.escrever_celula(0, 9_000, 1, "1".into());
        w
    };
    let (p, q) = os_dois(montar, 0, 510, 2);
    assert_eq!(num(p), 10.0);
    assert_eq!(num(q), 10.0);
    let montar2 = || {
        let mut w = montar();
        w.excluir_linhas(0, 0, 400);
        w.escrever_celula(0, 9_001, 1, "1".into());
        w
    };
    let (p, q) = os_dois(montar2, 0, 110, 2);
    assert_eq!(num(p), 10.0);
    assert_eq!(num(q), 10.0);
}

// ---------------------------------------------------------------- busca

/// Tabela em A10:B309 (não começa na linha 1), coluna A = 1..300 com
/// alguns vazios, B = A*10. ≥128 linhas para passar pela faixa lida.
fn tabela() -> Workbook {
    let mut w = Workbook::new();
    w.definir_calculo_manual(true);
    for i in 0..300u32 {
        let r = 9 + i;
        let v = i + 1;
        if v == 150 || v == 151 {
            continue; // vazios no meio
        }
        w.escrever_celula(0, r, 0, v.to_string());
        w.escrever_celula(0, r, 1, (v * 10).to_string());
    }
    w
}

fn calc(w: &mut Workbook, f: &str) -> Value {
    w.escrever_celula(0, 0, 5, f.to_string());
    w.definir_calculo_manual(false);
    w.valor(0, 0, 5)
}

#[test]
fn procv_aproximado_com_vazios_no_meio() {
    let mut w = tabela();
    assert_eq!(num(calc(&mut w, "=PROCV(150,5;A10:B309;2)")), 1_490.0);
    let mut w = tabela();
    assert_eq!(num(calc(&mut w, "=PROCV(152;A10:B309;2;VERDADEIRO)")), 1_520.0);
    let mut w = tabela();
    assert_eq!(calc(&mut w, "=PROCV(0,5;A10:B309;2)"), Value::erro(ErrorCode::Na));
    let mut w = tabela();
    assert_eq!(num(calc(&mut w, "=PROCV(9999;A10:B309;2)")), 3_000.0);
    let mut w = tabela();
    assert_eq!(calc(&mut w, "=PROCV(1;A10:B309;3;0)"), Value::erro(ErrorCode::Ref));
    let mut w = tabela();
    assert_eq!(num(calc(&mut w, "=CORRESP(152;A10:A309;0)")), 152.0);
    let mut w = tabela();
    assert_eq!(num(calc(&mut w, "=CORRESP(150,5;A10:A309;1)")), 149.0);
}

/// Duplicatas em tabela ordenada, aproximado: o Excel (busca binária) devolve
/// a ÚLTIMA das iguais. CORRESP(2;{1;2;2;2;3};1) = 4 no Excel.
#[test]
fn aproximado_com_duplicatas_devolve_a_ultima() {
    let mut w = Workbook::new();
    w.definir_calculo_manual(true);
    // 1, 2, 2, 2, 3, 4, 5... em A1:A200; B = linha.
    let valores: Vec<u32> = [1, 2, 2, 2].into_iter().chain(3..199).collect();
    for (i, v) in valores.iter().enumerate() {
        w.escrever_celula(0, i as u32, 0, v.to_string());
        w.escrever_celula(0, i as u32, 1, (i + 1).to_string());
    }
    assert_eq!(num(calc(&mut w, "=CORRESP(2;A1:A200;1)")), 4.0, "CORRESP tipo 1");
    let mut w2 = Workbook::new();
    for (i, v) in valores.iter().enumerate() {
        w2.escrever_celula(0, i as u32, 0, v.to_string());
        w2.escrever_celula(0, i as u32, 1, (i + 1).to_string());
    }
    assert_eq!(num(calc(&mut w2, "=PROCV(2;A1:B200;2)")), 4.0, "PROCV aproximado");
}

#[test]
fn corresp_decrescente_tipo_menos_um() {
    let mut w = Workbook::new();
    for i in 0..200u32 {
        w.escrever_celula(0, i, 0, (1_000 - i * 5).to_string());
    }
    // 1000, 995, ..., 5. Menor valor >= 502 é 505, posição 100.
    assert_eq!(num(calc(&mut w, "=CORRESP(502;A1:A200;-1)")), 100.0);
    let mut w = Workbook::new();
    for i in 0..200u32 {
        w.escrever_celula(0, i, 0, (1_000 - i * 5).to_string());
    }
    assert_eq!(calc(&mut w, "=CORRESP(1001;A1:A200;-1)"), Value::erro(ErrorCode::Na));
}

/// Números e textos misturados, erro numa célula, curinga e til.
#[test]
fn exato_com_tipos_misturados_erro_e_curinga() {
    let montar = || {
        let mut w = Workbook::new();
        w.definir_calculo_manual(true);
        for i in 0..200u32 {
            let texto = match i {
                3 => "=1/0".to_string(),
                10 => "abacate".into(),
                11 => "a*c".into(),
                12 => "a?c".into(),
                13 => "10".into(), // número 10
                14 => "=\"10\"".into(), // texto "10"
                15 => "Banana".into(),
                _ => format!("item{i}"),
            };
            w.escrever_celula(0, i, 0, texto);
            w.escrever_celula(0, i, 1, (i + 1).to_string());
        }
        w
    };
    let casos: [(&str, f64); 7] = [
        ("=PROCV(\"aba*\";A1:B200;2;0)", 11.0),
        ("=PROCV(\"a~*c\";A1:B200;2;0)", 12.0),
        ("=PROCV(\"a~?c\";A1:B200;2;0)", 13.0),
        ("=PROCV(10;A1:B200;2;0)", 14.0),
        ("=PROCV(\"10\";A1:B200;2;0)", 15.0),
        ("=PROCV(\"BANANA\";A1:B200;2;FALSO)", 16.0),
        ("=CORRESP(\"item1?\";A1:A200;0)", 17.0), // item16 é a primeira (item10..15 são outros)
    ];
    let erros: Vec<String> = casos.iter().filter_map(|(f, esperado)| {
        let mut w = montar();
        let v = calc(&mut w, f);
        (v != Value::Number(*esperado)).then(|| format!("{f}: esperado {esperado}, veio {v:?}"))
    }).collect();
    assert!(erros.is_empty(), "{erros:#?}");
}

#[test]
fn proch_com_faixa_lida() {
    let mut w = Workbook::new();
    w.definir_calculo_manual(true);
    for c in 0..200u32 {
        w.escrever_celula(0, 4, c, (c * 2).to_string());
        w.escrever_celula(0, 5, c, format!("v{c}"));
    }
    w.escrever_celula(0, 0, 250, "=PROCH(101;A5:GR6;2)".into());
    w.escrever_celula(0, 1, 250, "=PROCH(100;A5:GR6;2;0)".into());
    w.escrever_celula(0, 2, 250, "=PROCH(100;A5:GR6;3;0)".into());
    w.definir_calculo_manual(false);
    assert_eq!(w.valor(0, 0, 250), Value::Text("v50".into()));
    assert_eq!(w.valor(0, 1, 250), Value::Text("v50".into()));
    assert_eq!(w.valor(0, 2, 250), Value::erro(ErrorCode::Ref));
}

/// PROCV numa tabela de outra aba coberta por SEQUÊNCIA (área derramada).
#[test]
fn procv_em_area_derramada_de_outra_aba() {
    let mut w = Workbook::new();
    let dados = w.criar_aba("Dados");
    w.escrever_celula(dados, 0, 0, "=SEQUÊNCIA(300)".into());
    w.escrever_celula(0, 0, 0, "=PROCV(250;Dados!A1:A300;1;0)".into());
    w.escrever_celula(0, 1, 0, "=CORRESP(250;Dados!A1:A300;0)".into());
    w.escrever_celula(0, 2, 0, "=PROCV(250,5;Dados!A1:A300;1)".into());
    assert_eq!(w.valor(0, 0, 0), Value::Number(250.0));
    assert_eq!(w.valor(0, 1, 0), Value::Number(250.0));
    assert_eq!(w.valor(0, 2, 0), Value::Number(250.0));
}

/// Mesma coisa, mas sem ler a aba Dados antes (a primeira leitura vem da busca).
#[test]
fn procv_em_area_derramada_de_outra_aba_fria() {
    let mut w = Workbook::new();
    w.definir_calculo_manual(true);
    let dados = w.criar_aba("Dados");
    w.escrever_celula(dados, 0, 0, "=SEQUÊNCIA(300)".into());
    w.escrever_celula(0, 0, 0, "=CORRESP(250;Dados!A1:A300;0)".into());
    w.definir_calculo_manual(false);
    assert_eq!(w.valor(0, 0, 0), Value::Number(250.0));
}

/// A coluna de busca com fórmulas ainda não calculadas (preguiçoso), e
/// depois a origem muda: a faixa guardada não fica velha.
#[test]
fn procv_coluna_de_busca_com_formulas_sujas_e_origem_mudando() {
    let mut w = Workbook::new();
    let dados = w.criar_aba("Dados");
    w.definir_calculo_manual(true);
    for r in 0..300u32 {
        w.escrever_celula(dados, r, 0, (r + 1).to_string());
        w.escrever_celula(0, r, 0, format!("=Dados!A{}*2", r + 1));
        w.escrever_celula(0, r, 1, format!("b{r}"));
    }
    w.escrever_celula(0, 0, 4, "=PROCV(400;A1:B300;2;0)".into());
    w.escrever_celula(0, 1, 4, "=CORRESP(401;A1:A300;1)".into());
    w.definir_calculo_manual(false);
    assert_eq!(w.valor(0, 0, 4), Value::Text("b199".into()));
    assert_eq!(w.valor(0, 1, 4), Value::Number(200.0));
    // Muda a origem: Dados!A200 = 1000 → A200 vira 2000; procura de 400 some.
    w.escrever_celula(dados, 199, 0, "1000".into());
    assert_eq!(w.valor(0, 0, 4), Value::erro(ErrorCode::Na));
    w.escrever_celula(dados, 9, 0, "200".into());
    assert_eq!(w.valor(0, 0, 4), Value::Text("b9".into()));
}

/// Paralelo: PROCV/CORRESP aproximados e exatos de uma tabela com textos,
/// vazios e erro = preguiçoso.
#[test]
fn buscas_paralelo_igual_preguicoso() {
    let montar = || {
        let mut w = Workbook::new();
        w.definir_calculo_manual(true);
        for r in 0..300u32 {
            let v = match r {
                50 | 51 => continue,
                77 => "=1/0".to_string(),
                _ => (r * 2).to_string(),
            };
            w.escrever_celula(0, r, 7, v);
            w.escrever_celula(0, r, 8, format!("=H{}+0,5", r + 1));
        }
        w.escrever_celula(0, 300, 7, "zzz".into());
        w.escrever_celula(0, 300, 8, "fim".into());
        for r in 0..1_000u32 {
            let l = r + 1;
            w.escrever_celula(0, r, 0, (r % 700).to_string());
            w.escrever_celula(0, r, 1, format!("=SEERRO(PROCV(A{l};$H$1:$I$301;2);-1)"));
            w.escrever_celula(0, r, 2, format!("=SEERRO(CORRESP(A{l};$H$1:$H$301;0);-1)"));
            w.escrever_celula(0, r, 3, format!("=SEERRO(PROCV(A{l}+0,5;$H$1:$I$301;2;VERDADEIRO);-1)"));
        }
        w.definir_calculo_manual(false);
        w
    };
    let preguicoso = montar();
    let mut paralelo = montar();
    assert!(paralelo.calcular_em_paralelo() > 0);
    for r in 0..1_000u32 {
        for c in 1..=3 {
            assert_eq!(paralelo.valor(0, r, c), preguicoso.valor(0, r, c), "linha {r} coluna {c}");
        }
    }
    // Conferência com o Excel: 98 está em H50; 100 e 102 sumiram (H51:H52 vazias).
    assert_eq!(preguicoso.valor(0, 98, 2), Value::Number(50.0));
    assert_eq!(preguicoso.valor(0, 100, 2), Value::Number(-1.0));
    assert_eq!(preguicoso.valor(0, 101, 3), Value::Number(98.5));
}


#[test]
fn data_com_ano_abaixo_de_1900_soma_1900_como_no_excel() {
    let mut w = Workbook::new();
    w.escrever_celula(0, 0, 0, "=DATA(24;1;1)-DATA(1924;1;1)".into());
    w.escrever_celula(0, 1, 0, "=DATA(-1;1;1)".into());
    w.escrever_celula(0, 2, 0, "=DATA(10000;1;1)".into());
    w.escrever_celula(0, 3, 0, "=ANO(DATA(1899;12;31))".into());
    assert_eq!(num(w.valor(0, 0, 0)), 0.0);
    assert!(matches!(w.valor(0, 1, 0), Value::Error(e) if e.code == ErrorCode::Num));
    assert!(matches!(w.valor(0, 2, 0), Value::Error(e) if e.code == ErrorCode::Num));
    assert_eq!(num(w.valor(0, 3, 0)), 3799.0);
}

/// PROCV, PROCH e CORRESP exatos pelo índice da faixa lida (#142, 15/12/2026): os 15 dígitos (`0,1+0,2` acha
/// `0,3`), maiúsculas, o primeiro repetido e o que não há dão o mesmo no paralelo (índice) e no preguiçoso (varredura).
#[test]
fn exato_pelo_indice_igual_a_varredura() {
    let formulas = [
        "=PROCV(0,3+$Z{l};$A$1:$B$300;2;0)",
        "=CORRESP(\"ITEM7\"&$Z{l};$A$1:$A$300;0)",
        "=PROCV(42+$Z{l};$A$1:$B$300;2;FALSO)",
        "=CORRESP(-1+$Z{l};$A$1:$A$300;0)",
        "=PROCH(0,3+$Z{l};$A$302:$KN$303;2;0)",
    ];
    let montar = || {
        let mut w = Workbook::new();
        w.definir_calculo_manual(true);
        for i in 0..300u32 {
            let a = match i {
                50 => "=0,1+0,2".to_string(),
                60 | 61 => "42".into(),
                _ => format!("item{i}"),
            };
            w.escrever_celula(0, i, 0, a.clone());
            w.escrever_celula(0, i, 1, (i + 1).to_string());
            w.escrever_celula(0, 301, i, a);
            w.escrever_celula(0, 302, i, (i + 1).to_string());
        }
        for (c, f) in formulas.iter().enumerate() {
            coluna_por_linha(&mut w, 0, 400 + c as u32, 200, f);
        }
        w.definir_calculo_manual(false);
        w
    };
    let esperado = [Value::Number(51.0), Value::Number(8.0), Value::Number(61.0), Value::erro(ErrorCode::Na), Value::Number(51.0)];
    todas_as_linhas(montar, &formulas.iter().zip(esperado).map(|(f, e)| (*f, e)).collect::<Vec<_>>());
}

/// PROCX e CORRESPX aproximados pela busca binária da faixa lida (#142, 16/12/2026) e o PROCX exato do fim pelo
/// índice: próximo menor/maior, do fim, binária ±2, repetido (50 em A26 e A27), texto no meio da coluna e coluna decrescente. Os valores são os
/// do Excel; o paralelo e o preguiçoso dão o mesmo.
#[test]
fn procx_e_correspx_aproximados_pela_busca_binaria() {
    let casos: [(&str, Value); 14] = [
        ("=PROCX(51;$A$1:$A$300;$B$1:$B$300;;-1)", Value::Number(26.0)),
        ("=PROCX(51;$A$1:$A$300;$B$1:$B$300;;1)", Value::Number(28.0)),
        ("=PROCX(51;$A$1:$A$300;$B$1:$B$300;;-1;-1)", Value::Number(27.0)),
        ("=PROCX(50;$A$1:$A$300;$B$1:$B$300;;1;-1)", Value::Number(27.0)),
        ("=PROCX(51;$A$1:$A$300;$B$1:$B$300;;-1;2)", Value::Number(26.0)),
        ("=PROCX(-1;$A$1:$A$300;$B$1:$B$300;\"nada\";-1)", Value::Text("nada".into())),
        ("=PROCX(999;$A$1:$A$300;$B$1:$B$300;;1)", Value::erro(ErrorCode::Na)),
        ("=CORRESPX(51;$A$1:$A$300;-1)", Value::Number(26.0)),
        ("=CORRESPX(53;$A$1:$A$300;1;2)", Value::Number(28.0)),
        ("=CORRESPX(51;$C$1:$C$300;-1;-2)", Value::Number(276.0)),
        ("=CORRESPX(51;$C$1:$C$300;1)", Value::Number(275.0)),
        ("=PROCX(51;$C$1:$C$300;$B$1:$B$300;;1;-2)", Value::Number(275.0)),
        // Exato pelo índice: o primeiro e, do fim, o último dos dois 50.
        ("=PROCX(50+$Z{l};$A$1:$A$300;$B$1:$B$300;;0;1)", Value::Number(26.0)),
        ("=PROCX(50+$Z{l};$A$1:$A$300;$B$1:$B$300;;0;-1)", Value::Number(27.0)),
    ];
    let montar = || {
        let mut w = Workbook::new();
        w.definir_calculo_manual(true);
        for i in 0..300u32 {
            let a = match i {
                26 => "50".to_string(),
                150 => "x".into(),
                _ => (2 * i).to_string(),
            };
            w.escrever_celula(0, i, 0, a);
            w.escrever_celula(0, i, 1, (i + 1).to_string());
            w.escrever_celula(0, i, 2, (600 - 2 * i).to_string());
        }
        for (c, (f, _)) in casos.iter().enumerate() {
            coluna_por_linha(&mut w, 0, 400 + c as u32, 200, f);
        }
        w.definir_calculo_manual(false);
        w
    };
    todas_as_linhas(montar, &casos);
}
