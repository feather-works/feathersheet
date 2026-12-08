use super::*;

/// Uma pasta com duas abas para os testes do mover.
fn pasta_para_mover() -> Workbook {
    let mut w = Workbook::new();
    w.inserir_aba("Outra", 1);
    let e = |w: &mut Workbook, i: usize, r: u32, c: u32, t: &str| {
        w.escrever_celula(i, r, c, t.to_string());
    };
    e(&mut w, 0, 0, 0, "10"); // A1
    e(&mut w, 0, 1, 0, "=A1*2"); // A2
    e(&mut w, 0, 0, 2, "=A1+A2"); // C1, fora do bloco
    e(&mut w, 0, 5, 3, "velho"); // D6, será sobrescrito
    e(&mut w, 0, 6, 3, "=D6"); // D7, lê o sobrescrito
    e(&mut w, 1, 0, 0, "=Planilha1!A1+Planilha1!A2"); // Outra!A1
    w
}

#[test]
fn mover_leva_conteudo_e_as_referencias_acompanham() {
    let mut w = pasta_para_mover();
    // A1:A2 para D5:D6.
    w.mover_intervalo(0, Rect::new(0, 0, 1, 0), 4, 3).unwrap();
    let s = &w.aba(0).unwrap().sheet;
    assert_eq!(s.get_raw(0, 0), "");
    assert_eq!(s.get_raw(1, 0), "");
    assert_eq!(s.get_raw(4, 3), "10");
    // A fórmula movida lia a vizinha que foi junto: acompanha.
    assert_eq!(s.get_raw(5, 3), "=D5*2");
    assert_eq!(s.get_raw(0, 2), "=D5+D6");
    // D7 lia D6, que foi sobrescrito.
    assert_eq!(s.get_raw(6, 3), "=#REF!");
    assert_eq!(w.aba(1).unwrap().sheet.get_raw(0, 0), "=Planilha1!D5+Planilha1!D6");
    assert_eq!(w.valor(0, 0, 2), Value::Number(30.0));
    assert_eq!(w.valor(1, 0, 0), Value::Number(30.0));
}

#[test]
fn mover_se_desfaz_num_ctrl_z() {
    let mut w = pasta_para_mover();
    w.mover_intervalo(0, Rect::new(0, 0, 1, 0), 4, 3).unwrap();
    let s = &mut w.aba_mut(0).unwrap().sheet;
    assert!(s.undo());
    assert_eq!(s.get_raw(0, 0), "10");
    assert_eq!(s.get_raw(1, 0), "=A1*2");
    assert_eq!(s.get_raw(0, 2), "=A1+A2");
    assert_eq!(s.get_raw(5, 3), "velho");
    assert_eq!(s.get_raw(6, 3), "=D6");
    assert_eq!(s.get_raw(4, 3), "");
}

#[test]
fn mover_leva_o_estilo_e_a_formula_de_fora_continua_lendo_o_mesmo() {
    let mut w = Workbook::new();
    w.escrever_celula(0, 0, 1, "5".into()); // B1
    w.escrever_celula(0, 0, 0, "=B1+1".into()); // A1 lê B1, que fica
    let mut negrito = crate::celulas::estilo_parcial::EstiloParcial::new();
    negrito.insert("bold".into(), crate::celulas::estilo_parcial::Campo::Logico(true));
    w.aba_mut(0).unwrap().sheet.set_style(&Rect::new(0, 0, 0, 0), &negrito);
    w.mover_intervalo(0, Rect::new(0, 0, 0, 0), 2, 0).unwrap(); // A1 -> A3
    let s = &w.aba(0).unwrap().sheet;
    assert_eq!(s.get_raw(2, 0), "=B1+1");
    assert_eq!(w.valor(0, 2, 0), Value::Number(6.0));
    assert!(s.snapshot(2, 0).unwrap().style.is_some_and(|e| e.contains_key("bold")));
    assert!(s.snapshot(0, 0).is_none());
}

#[test]
fn mover_sobreposto_uma_linha_para_baixo() {
    let mut w = Workbook::new();
    for (r, t) in ["1", "2", "3"].iter().enumerate() {
        w.escrever_celula(0, r as u32, 0, t.to_string());
    }
    w.escrever_celula(0, 0, 1, "=SOMA(A1:A3)".into());
    w.mover_intervalo(0, Rect::new(0, 0, 2, 0), 1, 0).unwrap();
    let s = &w.aba(0).unwrap().sheet;
    assert_eq!((s.get_raw(0, 0), s.get_raw(1, 0), s.get_raw(3, 0)), ("".into(), "1".into(), "3".into()));
    assert_eq!(s.get_raw(0, 1), "=SOMA(A2:A4)");
    assert!(w.mover_intervalo(0, Rect::new(0, 0, 0, 0), -1, 0).is_none());
}

#[test]
fn mover_conserta_a_formula_colunar() {
    let mut w = Workbook::new();
    for r in 0..50u32 {
        w.escrever_celula(0, r, 0, format!("{r}"));
        w.escrever_celula(0, r, 1, format!("=A{}*2", r + 1));
    }
    // A10 vai para E10: só a fórmula B10 muda.
    w.mover_intervalo(0, Rect::new(9, 0, 9, 0), 0, 4).unwrap();
    let s = &w.aba(0).unwrap().sheet;
    assert_eq!(s.get_raw(9, 1), "=E10*2");
    assert_eq!(s.get_raw(10, 1), "=A11*2");
    assert_eq!(w.valor(0, 9, 1), Value::Number(18.0));
}

#[test]
fn a_pasta_nasce_com_uma_aba() {
    let w = Workbook::new();
    assert_eq!(w.len(), 1);
    assert_eq!(w.nomes(), vec!["Planilha1"]);
    assert_eq!(w.versao(0), 1);
}

#[test]
fn escrever_sobe_a_versao_da_aba() {
    let mut w = Workbook::new();
    let antes = w.versao(0);
    let m = w.escrever_celula(0, 0, 0, "10".into()).unwrap();
    assert_eq!(m.versao, antes + 1);
    assert_eq!(w.versao(0), m.versao);
}

#[test]
fn mexer_numa_aba_nao_invalida_o_quadro_da_outra() {
    let mut w = Workbook::new();
    w.criar_aba("Dados");
    let versao_da_primeira = w.versao(0);
    w.escrever_celula(1, 0, 0, "x".into());
    assert_eq!(
        w.versao(0),
        versao_da_primeira,
        "editar a Plan2 invalidou o quadro de quem está olhando a Plan1",
    );
}

#[test]
fn a_aba_e_achada_pelo_nome_sem_ligar_para_a_caixa() {
    let mut w = Workbook::new();
    w.criar_aba("Meu Plano");
    assert_eq!(w.indice_por_nome("meu plano"), Some(1));
    assert_eq!(w.indice_por_nome("MEU PLANO"), Some(1));
    assert_eq!(w.indice_por_nome("não existe"), None);
}

#[test]
fn o_valor_digitado_em_pt_br_vira_numero() {
    // O caminho inteiro: intenção do TypeScript -> `input.rs` -> `data`.
    // Era aqui que o motor guardava "199,9" como TEXTO, e a soma da
    // coluna dava zero.
    let mut w = Workbook::new();
    w.escrever_celula(0, 0, 0, "199,9".into());
    w.escrever_celula(0, 1, 0, "1250".into());
    w.escrever_celula(0, 2, 0, "=SOMA(A1:A2)".into());
    let aba = w.aba(0).unwrap();
    assert_eq!(aba.sheet.get_value(2, 0), crate::celulas::values::Value::Number(1449.9));
}

#[test]
fn excluir_coluna_sobe_a_versao_e_move_o_conteudo() {
    let mut w = Workbook::new();
    w.escrever_celula(0, 0, 0, "A".into());
    w.escrever_celula(0, 0, 1, "B".into());
    w.escrever_celula(0, 0, 2, "C".into());
    let antes = w.versao(0);

    let m = w.excluir_colunas(0, 1, 1).unwrap();
    assert!(m.versao > antes, "excluir coluna não subiu a versão da aba");

    let aba = w.aba(0).unwrap();
    assert_eq!(aba.sheet.get_value(0, 0), crate::celulas::values::Value::Text("A".into()));
    assert_eq!(aba.sheet.get_value(0, 1), crate::celulas::values::Value::Text("C".into()));
    assert_eq!(aba.sheet.get_value(0, 2), crate::celulas::values::Value::Empty);
}

#[test]
fn o_comando_devolve_onde_mexeu() {
    let mut w = Workbook::new();
    w.escrever_celula(0, 5, 3, "x".into());
    let m = w.escrever_celula(0, 0, 0, "y".into()).unwrap();
    assert_eq!(m.sujos.len(), 1);
    // Grosseiro de propósito: o retângulo usado inteiro. Ver a nota do topo.
    assert!(m.sujos[0].r1 >= 5);
}

#[test]
fn aba_que_nao_existe_devolve_nada_em_vez_de_quebrar() {
    let mut w = Workbook::new();
    assert!(w.escrever_celula(9, 0, 0, "x".into()).is_none());
    assert!(w.excluir_colunas(9, 0, 1).is_none());
    assert_eq!(w.versao(9), 0);
}

#[test]
fn o_quadro_acompanha_a_versao() {
    use crate::planilha::frame::{build_frame, FRAME_SEM_MUDANCA};
    let mut w = Workbook::new();
    w.escrever_celula(0, 0, 0, "10".into());

    let versao = w.versao(0);
    let sheet = &w.aba(0).unwrap().sheet;
    let cheio = build_frame(sheet, versao, 0, 0, 10, 10, None);
    assert!(cheio.len() > FRAME_SEM_MUDANCA);

    // Pedindo de novo com a versão que já tenho: nada mudou.
    let curto = build_frame(sheet, versao, 0, 0, 10, 10, Some(versao));
    assert_eq!(curto.len(), FRAME_SEM_MUDANCA);

    // Uma edição, e o quadro volta a vir inteiro.
    w.escrever_celula(0, 0, 1, "20".into());
    let nova = w.versao(0);
    let sheet = &w.aba(0).unwrap().sheet;
    assert!(build_frame(sheet, nova, 0, 0, 10, 10, Some(versao)).len() > FRAME_SEM_MUDANCA);
}

#[test]
fn formula_le_outra_aba_e_acompanha_a_mudanca_de_la() {
    let mut w = Workbook::new();
    let dados = w.criar_aba("Meu Plano");
    w.escrever_celula(dados, 0, 0, "10".into());
    w.escrever_celula(0, 0, 0, "='Meu Plano'!A1*2".into());
    assert_eq!(w.valor(0, 0, 0), crate::celulas::values::Value::Number(20.0));

    let antes = w.versao(0);
    w.escrever_celula(dados, 0, 0, "50".into());
    assert_eq!(w.valor(0, 0, 0), crate::celulas::values::Value::Number(100.0));
    assert!(w.versao(0) > antes, "a aba que lê a outra não soube que mudou");
}

#[test]
fn intervalo_nomeado_resolve_na_pasta() {
    let mut w = Workbook::new();
    w.escrever_celula(0, 0, 0, "3".into());
    w.escrever_celula(0, 1, 0, "4".into());
    w.escrever_celula(0, 0, 1, "=SOMA(Precos)".into());
    w.definir_nome("Precos", Rect { r0: 0, c0: 0, r1: 1, c1: 0, sheet: Some("Planilha1".into()) });
    assert_eq!(w.valor(0, 0, 1), crate::celulas::values::Value::Number(7.0));
}

#[test]
fn somarproduto_avalia_expressao_de_matriz() {
    // #6: davam 0 e 1 (só o primeiro elemento).
    use crate::celulas::values::Value;
    let mut w = Workbook::new();
    for (i, (data, qtd, total)) in [("15/01/2026", "3", "10"), ("10/02/2026", "8", "20"), ("20/02/2026", "9", "5")].iter().enumerate() {
        w.escrever_celula(0, i as u32, 0, data.to_string());
        w.escrever_celula(0, i as u32, 1, qtd.to_string());
        w.escrever_celula(0, i as u32, 2, total.to_string());
    }
    w.escrever_celula(0, 0, 4, "=SOMARPRODUTO((B1:B3>5)*1)".into());
    w.escrever_celula(0, 0, 5, "=SOMARPRODUTO(MÊS(A1:A3))".into());
    w.escrever_celula(0, 0, 6, "=SOMARPRODUTO((MÊS(A1:A3)=2)*C1:C3)".into());
    w.escrever_celula(0, 0, 7, "=SOMARPRODUTO(B1:B3;C1:C3)".into());
    w.escrever_celula(0, 0, 8, "=SOMARPRODUTO(B1:B3;{1;2})".into());
    assert_eq!(w.valor(0, 0, 4), Value::Number(2.0));
    assert_eq!(w.valor(0, 0, 5), Value::Number(5.0));
    assert_eq!(w.valor(0, 0, 6), Value::Number(25.0));
    assert_eq!(w.valor(0, 0, 7), Value::Number(3.0 * 10.0 + 8.0 * 20.0 + 9.0 * 5.0));
    assert!(matches!(w.valor(0, 0, 8), Value::Error(_)), "tamanhos diferentes");
}

#[test]
fn nome_de_outra_aba_vale_onde_a_funcao_exige_intervalo() {
    // #5: SOMASES/CORRESP davam #VALUE! com nome; SOMA funcionava.
    use crate::celulas::values::Value;
    let mut w = Workbook::new();
    let vendas = w.criar_aba("Vendas");
    for (i, (regiao, total)) in [("Sul", "10"), ("Norte", "20"), ("Sul", "5")].iter().enumerate() {
        w.escrever_celula(vendas, i as u32, 0, regiao.to_string());
        w.escrever_celula(vendas, i as u32, 1, total.to_string());
    }
    w.definir_nome("Regioes", Rect::na_aba(0, 0, 2, 0, "Vendas"));
    w.definir_nome("TotalVendas", Rect::na_aba(0, 1, 2, 1, "Vendas"));
    w.escrever_celula(0, 0, 0, "=SOMASES(TotalVendas;Regioes;\"Sul\")".into());
    w.escrever_celula(0, 0, 1, "=CORRESP(MÁXIMO(TotalVendas);TotalVendas;0)".into());
    w.escrever_celula(0, 0, 2, "=SOMASE(Regioes;\"Sul\";TotalVendas)".into());
    w.escrever_celula(0, 0, 3, "=CONT.SES(Regioes;\"Sul\")".into());
    w.escrever_celula(0, 0, 4, "=PROCV(\"Norte\";Vendas!A1:B3;2;0)".into());
    assert_eq!(w.valor(0, 0, 0), Value::Number(15.0));
    assert_eq!(w.valor(0, 0, 1), Value::Number(2.0));
    assert_eq!(w.valor(0, 0, 2), Value::Number(15.0));
    assert_eq!(w.valor(0, 0, 3), Value::Number(2.0));
    assert_eq!(w.valor(0, 0, 4), Value::Number(20.0));
}

#[test]
fn renomear_aba_preserva_intervalos_nomeados_e_formula_de_outra_aba() {
    let mut w = Workbook::new();
    let dados = w.criar_aba("Dados");
    w.escrever_celula(dados, 0, 0, "10".into());
    w.escrever_celula(dados, 1, 0, "20".into());
    w.definir_nome("Receitas", Rect::na_aba(0, 0, 1, 0, "Dados"));
    w.escrever_celula(0, 0, 0, "=SOMA(Receitas)".into());
    assert_eq!(w.valor(0, 0, 0), crate::celulas::values::Value::Number(30.0));
    assert!(w.renomear_aba(dados, "Relatório"));
    assert_eq!(w.nomeados()[0].area.sheet.as_deref(), Some("Relatório"));
    assert_eq!(w.valor(0, 0, 0), crate::celulas::values::Value::Number(30.0));
}

#[test]
fn renomear_reescreve_as_formulas_que_citam_a_aba() {
    let mut w = Workbook::new();
    let d = w.criar_aba("Dados");
    w.escrever_celula(d, 0, 0, "5".into());
    w.escrever_celula(0, 0, 0, "=Dados!A1+dados!A1".into());
    assert!(w.renomear_aba(d, "Meu Plano"));
    assert_eq!(w.aba(0).unwrap().sheet.get_raw(0, 0), "='Meu Plano'!A1+'Meu Plano'!A1");
    assert_eq!(w.valor(0, 0, 0), crate::celulas::values::Value::Number(10.0));
    // E de volta, tirando as aspas.
    assert!(w.renomear_aba(d, "Base"));
    assert_eq!(w.aba(0).unwrap().sheet.get_raw(0, 0), "=Base!A1+Base!A1");
}

#[test]
fn renomear_para_nome_que_parece_celula_poe_aspas() {
    let mut w = Workbook::new();
    let d = w.criar_aba("Dados1");
    w.escrever_celula(d, 0, 1, "4".into());
    w.escrever_celula(0, 0, 0, "=Dados1!B1*2".into());
    assert!(w.renomear_aba(d, "AB12"));
    assert_eq!(w.aba(0).unwrap().sheet.get_raw(0, 0), "='AB12'!B1*2");
    assert_eq!(w.valor(0, 0, 0), crate::celulas::values::Value::Number(8.0));
}

#[test]
fn reescrever_nao_pega_pedaco_de_outro_nome() {
    assert_eq!(reescrever_aba("=XDados!A1+Dados!B2", "Dados", "D"), "=XDados!A1+D!B2");
}

#[test]
fn o_id_sobrevive_a_apagar_e_mover() {
    let mut w = Workbook::new();
    w.criar_aba("B");
    w.criar_aba("C");
    let id_c = w.aba(2).unwrap().id;
    assert!(w.remover_aba(0));
    assert_eq!(w.indice_do_id(id_c), Some(1));
    w.mover_aba(1, 0);
    assert_eq!(w.indice_do_id(id_c), Some(0));
    assert!(w.remover_aba(0));
    assert!(!w.remover_aba(0), "apagou a última aba");
}

#[test]
fn excluir_coluna_conserta_o_texto_das_formulas() {
    use crate::celulas::values::Value;
    let mut w = Workbook::new();
    w.criar_aba("Outra");
    for (c, v) in ["1", "2", "3"].iter().enumerate() {
        w.escrever_celula(0, 0, c as u32, v.to_string());
    }
    w.escrever_celula(0, 0, 3, "=C1*10".into()); // colunar
    w.escrever_celula(0, 0, 4, "=SOMA(A1:C1)".into()); // avulsa
    w.escrever_celula(0, 0, 5, "=B1".into()); // aponta para o que sai
    w.escrever_celula(1, 0, 0, "=Planilha1!C1".into()); // de outra aba
    w.excluir_colunas(0, 1, 1);
    let s = &w.aba(0).unwrap().sheet;
    assert_eq!(s.get_raw(0, 2), "=B1*10");
    assert_eq!(w.valor(0, 0, 2), Value::Number(30.0));
    assert_eq!(s.get_raw(0, 3), "=SOMA(A1:B1)");
    assert_eq!(w.valor(0, 0, 3), Value::Number(4.0));
    assert!(matches!(w.valor(0, 0, 4), Value::Error(_)), "a referência excluída não virou erro");
    assert_eq!(w.aba(1).unwrap().sheet.get_raw(0, 0), "=Planilha1!B1");
    assert_eq!(w.valor(1, 0, 0), Value::Number(3.0));
}

#[test]
fn inserir_linha_move_o_texto_digitado_e_o_estilo_de_linha() {
    use crate::celulas::estilo_parcial::{Campo, EstiloParcial};
    let mut w = Workbook::new();
    w.escrever_celula(0, 3, 0, "007".into());
    w.escrever_celula(0, 4, 0, "=A4".into());
    let mut negrito = EstiloParcial::new();
    negrito.insert("bold".into(), Campo::Logico(true));
    w.editar(0, |s| s.set_style(&Rect::new(3, 0, 3, crate::celulas::refs::MAX_COLS - 1), &negrito));
    w.inserir_linhas(0, 1, 2);
    let s = &w.aba(0).unwrap().sheet;
    assert_eq!(s.get_raw(5, 0), "007");
    assert_eq!(s.get_raw(6, 0), "=A6");
    assert!(s.row_styles.contains_key(&5));
}

#[test]
fn referencia_estruturada_com_tabelas_lado_a_lado() {
    let mut w = Workbook::new();
    // Tabela 1 em col B: "Mãos com o Futuro"
    w.escrever_celula(0, 0, 1, "Mãos com o Futuro".into());
    w.escrever_celula(0, 1, 1, "Valor Total (R$)".into());
    w.escrever_celula(0, 2, 1, "1000".into());
    w.escrever_celula(0, 3, 1, "2000".into());

    // Tabela 2 em col E: "Projeto Olubajé"
    w.escrever_celula(0, 0, 4, "Projeto Olubajé".into());
    w.escrever_celula(0, 1, 4, "Valor Total (R$)".into());
    w.escrever_celula(0, 2, 4, "300".into());
    w.escrever_celula(0, 3, 4, "400".into());

    // Fórmula calculando a soma da segunda tabela
    w.escrever_celula(0, 5, 4, "=SOMA(Projeto_Olubajé[Valor Total (R$)])".into());

    assert_eq!(w.valor(0, 5, 4), crate::celulas::values::Value::Number(700.0));
}
#[test]
fn copiar_intervalo_acima_de_cem_mil_preserva_final_e_desfazer() {
    let mut w = Workbook::new();
    w.escrever_celula(0, 0, 0, "inicio".into());
    w.escrever_celula(0, 100_000, 0, "=A1".into());
    assert!(w.copiar_intervalo(0, Rect::new(0, 0, 100_000, 0), 0, 1).is_some());
    assert_eq!(w.aba(0).unwrap().sheet.get_raw(100_000, 1), "=B1");
    assert_eq!(w.aba(0).unwrap().sheet.get_raw(0, 1), "inicio");
    assert!(w.aba_mut(0).unwrap().sheet.undo());
    assert_eq!(w.aba(0).unwrap().sheet.get_raw(100_000, 1), "");
    assert_eq!(w.aba(0).unwrap().sheet.get_raw(100_000, 0), "=A1");
}


// ------------------------------------------------------ duplicar aba

fn pasta_para_duplicar() -> Workbook {
    let mut w = Workbook::new();
    w.inserir_aba("Outra", 1);
    w.escrever_celula(0, 0, 0, "10".into()); // A1
    w.escrever_celula(0, 1, 0, "=A1*2".into()); // A2
    w.escrever_celula(0, 2, 0, "007".into()); // texto cru
    w.escrever_celula(1, 0, 0, "=Planilha1!A2+1".into());
    {
        let s = &mut w.aba_mut(0).unwrap().sheet;
        s.col_widths.insert(0, 150);
        s.row_heights.insert(1, 40);
        s.mc = Some("[[0,0,0,1]]".into());
        s.r = Some("[{\"regra\":1}]".into());
        s.tab_color = Some("#ff0000".into());
        let mut patch = crate::celulas::estilo_parcial::EstiloParcial::new();
        patch.insert("bold".into(), crate::celulas::estilo_parcial::Campo::Logico(true));
        s.set_style(&Rect { r0: 0, c0: 0, r1: 0, c1: 0, sheet: None }, &patch);
    }
    w
}

#[test]
fn duplicar_aba_copia_tudo_e_nomeia_a_copia() {
    let mut w = pasta_para_duplicar();
    let i = w.duplicar_aba(0).unwrap();
    assert_eq!(i, 1);
    assert_eq!(w.nomes(), vec!["Planilha1", "Planilha1 (2)", "Outra"]);
    let c = &w.aba(1).unwrap().sheet;
    assert_eq!(c.get_raw(0, 0), "10");
    assert_eq!(c.get_raw(1, 0), "=A1*2");
    assert_eq!(c.get_raw(2, 0), "007");
    assert_eq!(c.col_widths.get(&0), Some(&150));
    assert_eq!(c.row_heights.get(&1), Some(&40));
    assert_eq!(c.mc.as_deref(), Some("[[0,0,0,1]]"));
    assert!(c.r.is_some());
    assert_eq!(c.tab_color.as_deref(), Some("#ff0000"));
    assert_eq!(c.snapshot(0, 0).unwrap().style,
        w.aba(0).unwrap().sheet.snapshot(0, 0).unwrap().style);
    assert!(c.snapshot(0, 0).unwrap().style.is_some());
    assert_eq!(w.valor(1, 1, 0), Value::Number(20.0));
    // A cópia é independente da original.
    w.escrever_celula(1, 0, 0, "5".into());
    assert_eq!(w.valor(1, 1, 0), Value::Number(10.0));
    assert_eq!(w.valor(0, 1, 0), Value::Number(20.0));
    // Duplicar a cópia dá (3); duplicar de novo a original, também.
    assert_eq!(w.nome_da_copia("Planilha1 (2)"), "Planilha1 (3)");
    assert_eq!(w.nome_da_copia("Planilha1"), "Planilha1 (3)");
}

#[test]
fn ocultar_aba_preserva_dados_referencias_e_ultima_visivel() {
    let mut pasta = Workbook::new();
    pasta.escrever_celula(0, 0, 0, "42".into());
    let segunda = pasta.criar_aba("Resumo");
    pasta.escrever_celula(segunda, 0, 0, "=Planilha1!A1".into());
    assert_eq!(pasta.ocultar_aba(0), Ok(1));
    assert!(pasta.aba(0).unwrap().sheet.oculta);
    assert_eq!(pasta.valor(1, 0, 0), crate::Value::Number(42.0));
    assert_eq!(pasta.abas_visiveis().collect::<Vec<_>>(), vec![1]);
    assert!(pasta.ocultar_aba(1).is_err());
    assert!(!pasta.remover_aba(1), "não pode remover a última visível");
    assert!(pasta.reexibir_aba(0));
    assert_eq!(pasta.abas_visiveis().collect::<Vec<_>>(), vec![0, 1]);
    assert!(!pasta.reexibir_aba(0), "reexibir uma visível é operação nula");
}

#[test]
fn duplicar_aba_da_nome_novo_as_tabelas_da_copia() {
    let mut w = pasta_para_duplicar();
    w.aba_mut(0).unwrap().sheet.tb = Some(
        r#"[{"id":"tab_Tabela1","nome":"Tabela1","area":{"r0":0,"c0":0,"r1":2,"c1":0},"temCabecalho":true}]"#.into());
    w.escrever_celula(0, 3, 0, "=SOMA(Tabela1[x])+\"Tabela1[y]\"+Outra!Tabela1[z]".into());
    w.duplicar_aba(0).unwrap();
    let orig = w.aba(0).unwrap().sheet.tb.clone().unwrap();
    assert!(orig.contains("\"Tabela1\""));
    let v: serde_json::Value = serde_json::from_str(w.aba(1).unwrap().sheet.tb.as_deref().unwrap()).unwrap();
    assert_eq!(v[0]["nome"], "Tabela2");
    assert_eq!(v[0]["id"], "tab_Tabela2");
    assert_eq!(w.aba(0).unwrap().sheet.get_raw(3, 0), "=SOMA(Tabela1[x])+\"Tabela1[y]\"+Outra!Tabela1[z]");
    assert_eq!(w.aba(1).unwrap().sheet.get_raw(3, 0), "=SOMA(Tabela2[x])+\"Tabela1[y]\"+Outra!Tabela1[z]");
    // Duplicar de novo: terceiro nome.
    w.duplicar_aba(0).unwrap();
    let v: serde_json::Value = serde_json::from_str(w.aba(1).unwrap().sheet.tb.as_deref().unwrap()).unwrap();
    assert_eq!(v[0]["nome"], "Tabela3");
}

#[test]
fn duplicar_aba_nao_muda_formulas_de_outras_abas() {
    let mut w = pasta_para_duplicar();
    w.duplicar_aba(0).unwrap();
    // "Outra" agora é a terceira aba e ainda lê a original.
    assert_eq!(w.aba(2).unwrap().sheet.get_raw(0, 0), "=Planilha1!A2+1");
    assert_eq!(w.valor(2, 0, 0), Value::Number(21.0));
    w.escrever_celula(1, 0, 0, "999".into());
    assert_eq!(w.valor(2, 0, 0), Value::Number(21.0));
}

#[test]
fn duplicar_aba_desfaz_e_refaz() {
    let mut w = pasta_para_duplicar();
    w.duplicar_aba(0).unwrap();
    let id = w.aba(1).unwrap().id;
    assert!(w.pode_desfazer_aba());
    assert_eq!(w.desfazer_aba(), Some(0));
    assert_eq!(w.nomes(), vec!["Planilha1", "Outra"]);
    assert_eq!(w.valor(1, 0, 0), Value::Number(21.0));
    assert!(!w.pode_desfazer_aba());
    assert!(w.pode_refazer_aba());
    assert_eq!(w.refazer_aba(), Some(1));
    assert_eq!(w.nomes(), vec!["Planilha1", "Planilha1 (2)", "Outra"]);
    assert_eq!(w.aba(1).unwrap().id, id);
    assert_eq!(w.aba(1).unwrap().sheet.get_raw(1, 0), "=A1*2");
    assert_eq!(w.valor(1, 1, 0), Value::Number(20.0));
    assert!(w.pode_desfazer_aba());
}

#[test]
fn duplicar_aba_nao_desfaz_depois_de_outra_edicao() {
    let mut w = pasta_para_duplicar();
    w.duplicar_aba(0).unwrap();
    w.escrever_celula(0, 5, 5, "x".into());
    assert!(!w.pode_desfazer_aba());
    assert_eq!(w.desfazer_aba(), None);
    assert_eq!(w.len(), 3);
    // Nova duplicação invalida o refazer.
    let mut w = pasta_para_duplicar();
    w.duplicar_aba(0).unwrap();
    w.desfazer_aba();
    w.duplicar_aba(1).unwrap();
    assert!(!w.pode_refazer_aba());
}

#[test]
fn dia_da_semana_segue_o_tipo() {
    // #22: o tipo era ignorado (sempre domingo = 1). 01/03/2026 é domingo.
    use crate::celulas::values::Value;
    let mut w = Workbook::new();
    w.escrever_celula(0, 0, 0, "01/03/2026".into());
    w.escrever_celula(0, 1, 0, "02/03/2026".into());
    let casos = [("A1", 1, 1.0), ("A1", 2, 7.0), ("A1", 3, 6.0), ("A1", 11, 7.0), ("A1", 12, 6.0),
        ("A1", 16, 2.0), ("A1", 17, 1.0), ("A2", 2, 1.0), ("A2", 3, 0.0)];
    for (i, (celula, tipo, _)) in casos.iter().enumerate() {
        w.escrever_celula(0, i as u32, 2, format!("=DIA.DA.SEMANA({celula};{tipo})"));
    }
    for (i, (celula, tipo, esperado)) in casos.iter().enumerate() {
        assert_eq!(w.valor(0, i as u32, 2), Value::Number(*esperado), "{celula} tipo {tipo}");
    }
    w.escrever_celula(0, 0, 3, "=DIA.DA.SEMANA(A1)".into());
    w.escrever_celula(0, 1, 3, "=DIA.DA.SEMANA(A1;4)".into());
    assert_eq!(w.valor(0, 0, 3), Value::Number(1.0));
    assert!(matches!(w.valor(0, 1, 3), Value::Error(_)), "tipo inválido");
}

#[test]
fn outra_aba_le_a_area_derramada_e_acompanha_a_ancora() {
    use crate::celulas::values::Value;
    let mut w = Workbook::new();
    let dados = w.criar_aba("Dados");
    w.escrever_celula(0, 0, 0, "=Dados!A2+1".into());
    w.escrever_celula(dados, 0, 0, "=SEQUÊNCIA(3)".into());
    assert_eq!(w.valor(0, 0, 0), Value::Number(3.0));
    w.escrever_celula(0, 0, 1, "=SOMA(Dados!A1:A3)".into());
    assert_eq!(w.valor(0, 0, 1), Value::Number(6.0));
    w.escrever_celula(dados, 0, 0, "=SEQUÊNCIA(3;1;10)".into());
    assert_eq!(w.valor(0, 0, 0), Value::Number(12.0));
    assert_eq!(w.valor(0, 0, 1), Value::Number(33.0));
}

#[test]
fn excluir_linha_leva_junto_a_formula_que_le_nome() {
    use crate::celulas::values::Value;
    let mut w = Workbook::new();
    w.escrever_celula(0, 0, 0, "1".into());
    w.escrever_celula(0, 1, 0, "2".into());
    w.definir_nome("Nm", Rect::na_aba(0, 0, 1, 0, "Planilha1"));
    w.escrever_celula(0, 6, 2, "=SOMA(Nm)".into());
    assert_eq!(w.valor(0, 6, 2), Value::Number(3.0));
    w.excluir_linhas(0, 3, 1);
    assert_eq!(w.valor(0, 5, 2), Value::Number(3.0));
    w.escrever_celula(0, 0, 0, "10".into());
    assert_eq!(w.valor(0, 5, 2), Value::Number(12.0));
}

#[test]
fn nome_acompanha_inserir_e_excluir_linha_e_coluna() {
    let mut w = Workbook::new();
    let dados = w.criar_aba("Dados");
    w.definir_nome("Nm", Rect::na_aba(0, 0, 3, 0, "Dados"));
    w.definir_nome("Outro", Rect::na_aba(5, 1, 5, 1, "Dados"));
    let area = |w: &Workbook, n: &str| w.nomeados().into_iter().find(|x| x.nome == n).map(|x| (x.area.r0, x.area.c0, x.area.r1, x.area.c1));
    w.inserir_linhas(dados, 0, 1);
    assert_eq!(area(&w, "Nm"), Some((1, 0, 4, 0)));
    w.excluir_linhas(dados, 2, 2);
    assert_eq!(area(&w, "Nm"), Some((1, 0, 2, 0)));
    w.inserir_colunas(dados, 0, 2);
    assert_eq!(area(&w, "Nm"), Some((1, 2, 2, 2)));
    w.excluir_colunas(dados, 3, 1);
    assert_eq!(area(&w, "Outro"), None, "área toda excluída");
    // Nome de outra aba não anda.
    w.inserir_linhas(0, 0, 5);
    assert_eq!(area(&w, "Nm"), Some((1, 2, 2, 2)));
}

#[test]
fn somarproduto_eleva_matriz_por_dentro() {
    let mut w = Workbook::new();
    for (i, v) in [3, 7, 9, 1].iter().enumerate() {
        w.escrever_celula(0, i as u32, 0, v.to_string());
    }
    w.escrever_celula(0, 0, 1, "=SOMARPRODUTO((A1:A4>5)*1)".into());
    w.escrever_celula(0, 1, 1, "=SOMARPRODUTO(A1:A4*2)".into());
    w.escrever_celula(0, 2, 1, "=SOMARPRODUTO(--(A1:A4>2))".into());
    assert_eq!(w.valor(0, 0, 1), Value::Number(2.0));
    assert_eq!(w.valor(0, 1, 1), Value::Number(40.0));
    assert_eq!(w.valor(0, 2, 1), Value::Number(3.0));
    // Datas de janeiro e março: MÊS também precisa virar matriz por dentro.
    w.escrever_celula(0, 0, 2, "=DATA(2026;1;5)".into());
    w.escrever_celula(0, 1, 2, "=DATA(2026;3;9)".into());
    w.escrever_celula(0, 3, 1, "=SOMARPRODUTO(MÊS(C1:C2))".into());
    assert_eq!(w.valor(0, 3, 1), Value::Number(4.0));
}

#[test]
fn nome_de_outra_aba_serve_de_intervalo_em_somases_e_corresp() {
    let mut w = Workbook::new();
    w.inserir_aba("Vendas", 1);
    for (i, (k, v)) in [("a", 10), ("b", 20), ("a", 5)].iter().enumerate() {
        w.escrever_celula(1, i as u32, 0, k.to_string());
        w.escrever_celula(1, i as u32, 1, v.to_string());
    }
    let mut chaves = Rect::new(0, 0, 2, 0); chaves.sheet = Some("Vendas".into());
    let mut valores = Rect::new(0, 1, 2, 1); valores.sheet = Some("Vendas".into());
    w.definir_nome("Chaves", chaves);
    w.definir_nome("Valores", valores);
    w.escrever_celula(0, 0, 0, "=SOMASES(Valores;Chaves;\"a\")".into());
    w.escrever_celula(0, 1, 0, "=CORRESP(\"b\";Chaves;0)".into());
    w.escrever_celula(0, 2, 0, "=SOMA(Valores)".into());
    assert_eq!(w.valor(0, 2, 0), Value::Number(35.0));
    assert_eq!(w.valor(0, 0, 0), Value::Number(15.0));
    assert_eq!(w.valor(0, 1, 0), Value::Number(2.0));
}

#[test]
fn ctrl_z_depois_de_inserir_linhas_nao_apaga_a_celula_errada() {
    let mut w = Workbook::new();
    w.escrever_celula(0, 2, 0, "manter".into());
    w.escrever_celula(0, 4, 0, "x".into());
    w.inserir_linhas(0, 0, 2);
    assert!(!w.aba_mut(0).unwrap().sheet.undo(), "o histórico velho foi esquecido");
    assert_eq!(w.aba(0).unwrap().sheet.get_raw(4, 0), "manter");
    assert_eq!(w.aba(0).unwrap().sheet.get_raw(6, 0), "x");
}

#[test]
fn cont_ses_de_coluna_inteira_conta_as_vazias_depois_da_area_usada() {
    use crate::celulas::values::Value;
    let mut w = Workbook::new();
    let dados = w.criar_aba("Dados");
    for (i, (a, b)) in [("x", "0"), ("y", "0"), ("x", "3")].iter().enumerate() {
        w.escrever_celula(dados, i as u32, 0, a.to_string());
        w.escrever_celula(dados, i as u32, 1, b.to_string());
    }
    w.escrever_celula(0, 0, 0, "=CONT.SES(Dados!A:A;\"x\";Dados!B:B;\"=0\")".into());
    // "<>x" aceita a célula vazia: as 1.048.573 linhas depois da área usada contam.
    w.escrever_celula(0, 0, 1, "=CONT.SES(Dados!A:A;\"<>x\")".into());
    w.escrever_celula(0, 0, 2, "=CONT.SES(Dados!A:B;\"<>x\")".into());
    assert_eq!(w.valor(0, 0, 0), Value::Number(1.0));
    let linhas = f64::from(crate::celulas::refs::MAX_ROWS);
    assert_eq!(w.valor(0, 0, 1), Value::Number(linhas - 2.0));
    assert_eq!(w.valor(0, 0, 2), Value::Number(2.0 * linhas - 2.0));
}

/// Pasta com uma aba "Dados" pequena para as funções de critério sobre
/// coluna inteira: A tem texto, número e vazio (A5 vazia, com B5 = 10), C tem
/// um `=""`, e o resto da coluna (1 milhão de linhas) é vazio.
fn pasta_de_criterios() -> Workbook {
    let mut w = Workbook::new();
    let dados = w.criar_aba("Dados");
    let linhas: [(&str, &str, &str); 6] = [
        ("x", "1", "a"), ("y", "2", "=\"\""), ("x", "3", ""), ("5", "4", "b"), ("", "10", ""), ("-2", "7", ""),
    ];
    for (r, (a, b, c)) in linhas.iter().enumerate() {
        for (col, v) in [a, b, c].iter().enumerate() {
            if !v.is_empty() {
                w.escrever_celula(dados, r as u32, col as u32, v.to_string());
            }
        }
    }
    w
}

#[test]
fn funcoes_de_criterio_em_coluna_inteira_dao_o_mesmo_que_a_faixa_curta() {
    use crate::celulas::values::Value;
    let mut w = pasta_de_criterios();
    let max = f64::from(crate::celulas::refs::MAX_ROWS);
    // (fórmula com coluna inteira, valor esperado; 0 = conferido só pela
    // mesma fórmula com `1:20`)
    let casos: &[(&str, f64)] = &[
        ("SOMASE(Dados!A:A;\"<>x\";Dados!B:B)", 2.0 + 4.0 + 10.0 + 7.0),
        ("SOMASE(Dados!A:A;\"\";Dados!B:B)", 10.0),
        ("SOMASE(Dados!A:A;\"=\";Dados!B:B)", 10.0),
        ("SOMASE(Dados!A:A;\">0\";Dados!B:B)", 4.0),
        ("SOMASE(Dados!B:B;\">2\")", 3.0 + 4.0 + 10.0 + 7.0),
        ("SOMASES(Dados!B:B;Dados!A:A;\"<>x\";Dados!B:B;\"<10\")", 2.0 + 4.0 + 7.0),
        ("CONT.SE(Dados!A:A;\"<>x\")", 0.0),
        ("CONT.SE(Dados!A:A;\"\")", 0.0),
        ("CONT.SE(Dados!A:A;\"=\")", 0.0),
        ("CONT.SE(Dados!A:A;\"<0\")", 1.0),
        ("CONT.SE(Dados!A:A;\"x\")", 2.0),
        ("MÉDIASE(Dados!A:A;\"<>x\";Dados!B:B)", (2.0 + 4.0 + 10.0 + 7.0) / 4.0),
        ("MÉDIASE(Dados!A:A;\"\";Dados!B:B)", 10.0),
        ("MÉDIASES(Dados!B:B;Dados!A:A;\"<>x\")", (2.0 + 4.0 + 10.0 + 7.0) / 4.0),
        ("MÁXIMOSES(Dados!B:B;Dados!A:A;\"<>x\";Dados!C:C;\"\")", 10.0),
        ("MÍNIMOSES(Dados!B:B;Dados!A:A;\"<>x\")", 2.0),
        ("SOMARPRODUTO(Dados!A:A;Dados!B:B)", 5.0 * 4.0 - 2.0 * 7.0),
        ("SOMARPRODUTO(Dados!B:C;Dados!B:C)", 1.0 + 4.0 + 9.0 + 16.0 + 100.0 + 49.0),
        ("CONTAR.VAZIO(Dados!C:C)", 0.0),
        ("CONTAR.VAZIO(Dados!A:C)", 0.0),
    ];
    // As contagens que aceitam vazio somam as linhas depois da faixa curta.
    let mais = |f: &str| match f {
        f if f.starts_with("CONT.SE(Dados!A:A;\"<>x") || f.starts_with("CONT.SE(Dados!A:A;\"\"")
            || f.starts_with("CONT.SE(Dados!A:A;\"=") || f.starts_with("CONTAR.VAZIO(Dados!C") => max - 20.0,
        f if f.starts_with("CONTAR.VAZIO(Dados!A:C") => 3.0 * (max - 20.0),
        _ => 0.0,
    };
    let curta = |f: &str| f.replace("A:A", "A1:A20").replace("B:B", "B1:B20").replace("C:C", "C1:C20")
        .replace("B:C", "B1:C20").replace("A:C", "A1:C20");
    for (i, (f, _)) in casos.iter().enumerate() {
        w.escrever_celula(0, i as u32, 0, format!("={f}"));
        w.escrever_celula(0, i as u32, 1, format!("={}", curta(f)));
    }
    for (i, (f, esperado)) in casos.iter().enumerate() {
        let (inteira, Value::Number(curta)) = (w.valor(0, i as u32, 0), w.valor(0, i as u32, 1)) else {
            panic!("{f}: a faixa curta não deu número");
        };
        assert_eq!(inteira, Value::Number(curta + mais(f)), "{f}");
        if *esperado != 0.0 {
            assert_eq!(inteira, Value::Number(*esperado), "{f}");
        }
    }
    // Faixa curta, contada à mão: A1:A20 tem 2 "x" e 15 vazias.
    assert_eq!(w.valor(0, 6, 1), Value::Number(18.0));
    assert_eq!(w.valor(0, 7, 1), Value::Number(15.0));
    // C1:C20: só "a" e "b" não são vazias (o `=""` conta como vazia).
    assert_eq!(w.valor(0, 18, 1), Value::Number(18.0));
    assert_eq!(w.valor(0, 19, 1), Value::Number(60.0 - 5.0 - 6.0 - 2.0));
}

#[test]
fn somarproduto_de_formatos_diferentes_continua_lendo_tudo() {
    use crate::celulas::values::Value;
    let mut w = pasta_de_criterios();
    // Tamanhos diferentes: #VALOR!, como antes; o mesmo número de células
    // em formatos diferentes fica no caminho de sempre (pareia pela ordem).
    w.escrever_celula(0, 0, 0, "=SOMARPRODUTO(Dados!B:B;Dados!B1:B10)".into());
    assert!(matches!(w.valor(0, 0, 0), Value::Error(_)));
    w.escrever_celula(0, 1, 0, "=SOMARPRODUTO(Dados!B1:B4;Dados!B1:C2)".into());
    assert_eq!(w.valor(0, 1, 0), Value::Number(1.0 * 1.0 + 2.0 * 0.0 + 3.0 * 2.0 + 4.0 * 0.0));
    // Erro dentro da área usada continua aparecendo.
    w.escrever_celula(1, 2, 1, "=1/0".into());
    w.escrever_celula(0, 2, 0, "=SOMARPRODUTO(Dados!B:B;Dados!A:A)".into());
    assert!(matches!(w.valor(0, 2, 0), Value::Error(_)));
}

#[test]
fn criterios_de_coluna_inteira_no_calculo_paralelo() {
    use crate::celulas::values::Value;
    let mut w = Workbook::new();
    // Os dados de `pasta_de_criterios` em F:H, e colunas de fórmula
    // empacotada (o mesmo padrão em 200 linhas) lendo F:F inteira: vão para
    // o cálculo paralelo, que também para na área usada (aqui, a linha 200).
    // Faixa de outra aba ainda fica avulsa (`pattern_check`).
    let dados: [(&str, &str, &str); 6] = [
        ("x", "1", "a"), ("y", "2", "=\"\""), ("x", "3", ""), ("5", "4", "b"), ("", "10", ""), ("-2", "7", ""),
    ];
    for (r, linha) in dados.iter().enumerate() {
        for (col, v) in [linha.0, linha.1, linha.2].iter().enumerate() {
            if !v.is_empty() {
                w.escrever_celula(0, r as u32, 5 + col as u32, v.to_string());
            }
        }
    }
    for r in 0..200u32 {
        w.escrever_celula(0, r, 1, "=SOMASE(F:F;\"<>x\";G:G)".into());
        w.escrever_celula(0, r, 2, "=CONT.SE(F:F;\"<>x\")".into());
        w.escrever_celula(0, r, 3, "=CONTAR.VAZIO(H:H)".into());
    }
    // Mexer nos dados suja as colunas, que o paralelo recalcula.
    w.escrever_celula(0, 0, 6, "1".into());
    assert!(w.calcular_em_paralelo() >= 600);
    let max = f64::from(crate::celulas::refs::MAX_ROWS);
    for r in [0u32, 1, 117, 199] {
        assert_eq!(w.valor(0, r, 1), Value::Number(23.0), "linha {}", r + 1);
        assert_eq!(w.valor(0, r, 2), Value::Number(max - 2.0), "linha {}", r + 1);
        assert_eq!(w.valor(0, r, 3), Value::Number(max - 2.0), "linha {}", r + 1);
    }
}

#[test]
fn soma_de_colunas_de_formula_da_o_mesmo_numero_toda_vez() {
    // #116: a `SOMA(B:M)` da linha somava as colunas de fórmula na ordem do
    // `HashMap` (outra a cada pasta), e o último dígito mudava. Parcelas de
    // grandezas bem diferentes, para a ordem aparecer no resultado.
    use crate::celulas::values::Value;
    const FATORES: [&str; 12] = ["1000000000000000", "0,3", "-1000000000000000", "0,7", "0,0011", "3,3",
        "-999999999999,9", "0,1", "17", "-0,013", "123456789", "0,5"];
    const LINHAS: u32 = 300;
    let montar = || {
        let mut w = Workbook::new();
        for r in 0..LINHAS {
            let n = r + 1;
            w.escrever_celula(0, r, 0, format!("{r},{}", 37 + r % 50));
            for (i, k) in FATORES.iter().enumerate() {
                w.escrever_celula(0, r, 1 + i as u32, format!("=A{n}*{k}"));
            }
            w.escrever_celula(0, r, 13, format!("=SOMA(B{n}:M{n})"));
            // Faixa grande (lida de uma vez): a ordem também é linha a linha.
            w.escrever_celula(0, r, 14, format!("=SOMA($B$1:$M${LINHAS})+A{n}"));
        }
        w
    };
    let bits = |w: &mut Workbook| -> Vec<u64> {
        (0..LINHAS).flat_map(|r| [13, 14].map(|c| (r, c))).map(|(r, c)| match w.valor(0, r, c) {
            Value::Number(x) => x.to_bits(),
            outro => panic!("({r},{c}): {outro:?}"),
        }).collect()
    };
    let serial = bits(&mut montar());
    for _ in 0..5 {
        let mut w = montar();
        assert!(w.calcular_em_paralelo() > 0);
        assert_eq!(bits(&mut w), serial);
    }
}

/// Medição do passo 6a (`ABRIR-XLSX-RAPIDO.md`): 100 mil linhas e fórmulas
/// de critério sobre coluna inteira, 4 de cada. Rodar com
/// `cargo test --release --lib medir_criterios_de_coluna_inteira -- --ignored --nocapture`.
#[test]
#[ignore]
fn medir_criterios_de_coluna_inteira() {
    let mut w = Workbook::new();
    let dados = w.criar_aba("Dados");
    for r in 0..100_000u32 {
        w.escrever_celula(dados, r, 0, format!("{}", r as i64 % 7 - 3));
        w.escrever_celula(dados, r, 1, format!("{}", r % 100));
        if r % 3 == 0 {
            w.escrever_celula(dados, r, 2, "c".into());
        }
    }
    let formulas = [
        "=SOMASE(Dados!A:A;\">0\";Dados!B:B)",
        "=SOMASES(Dados!B:B;Dados!A:A;\"<>0\")",
        "=CONT.SE(Dados!A:A;\"<>0\")",
        "=MÉDIASE(Dados!A:A;\">0\";Dados!B:B)",
        "=MÉDIASES(Dados!B:B;Dados!A:A;\"<>0\")",
        "=MÁXIMOSES(Dados!B:B;Dados!A:A;\"<>0\")",
        "=MÍNIMOSES(Dados!B:B;Dados!A:A;\"<>0\")",
        "=CONTAR.VAZIO(Dados!C:C)",
        "=SOMARPRODUTO(Dados!A:A;Dados!B:B)",
    ];
    for (i, f) in formulas.iter().enumerate() {
        for k in 0..4u32 {
            w.escrever_celula(0, k, i as u32, f.replace(">0", &format!(">{k}")).replace("<>0", &format!("<>{k}")));
        }
    }
    let total = std::time::Instant::now();
    for (i, f) in formulas.iter().enumerate() {
        let t = std::time::Instant::now();
        let v: Vec<_> = (0..4u32).map(|k| w.valor(0, k, i as u32)).collect();
        eprintln!("{f} ×4: {:?} → {:?}", t.elapsed(), v);
    }
    eprintln!("total: {:?}", total.elapsed());
}

/// Blocos de 200 km por trecho (pedido do usuário, 28/10/2026): chave
/// EH|Curva|Ramal|Linha, mín/máx do _KM pelo `MÍNIMOSES`/`MÁXIMOSES` e a faixa
/// alinhada em múltiplos de 200. Confere cada linha contra a conta feita à mão
/// e mede coluna a coluna: `FEATHERSHEET_LINHAS=1000000 cargo test --release
/// --lib blocos_de_200_por_trecho -- --nocapture`.
#[test]
fn blocos_de_200_por_trecho() {
    use crate::celulas::values::Value;
    let n: u32 = std::env::var("FEATHERSHEET_LINHAS").ok().and_then(|v| v.parse().ok()).unwrap_or(3000);
    let mut w = Workbook::new();
    let a = w.criar_aba("Trechos");
    // Mínimos de propósito: múltiplo de 200 (400), qualquer (350), ponto único.
    let mut semente = 12345u64;
    let mut sorteio = |m: u64| { semente = semente.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); (semente >> 33) % m };
    let mut linhas = vec![vec!["EH".into(), "Curva ou tangente".into(), "Ramal".into(), "Linha".into(), "_KM".into()]];
    for _ in 0..n {
        let (eh, ct, ramal, linha) = (sorteio(2), sorteio(2), sorteio(3) + 1, sorteio(5) + 1);
        let chave = (eh * 2 + ct) * 15 + (ramal - 1) * 5 + (linha - 1);
        let base = [350, 400, 0, 1999, 200][chave as usize % 5];
        let km = if chave == 7 { 800 } else { base + sorteio(1200) };
        linhas.push(vec![format!("EH{}", eh + 1), ["Curva", "Tangente"][ct as usize].into(),
            ramal.to_string(), linha.to_string(), km.to_string()]);
    }
    let kms: Vec<f64> = linhas[1..].iter().map(|l| l[4].parse().unwrap()).collect();
    let chaves: Vec<String> = linhas[1..].iter().map(|l| l[..4].join("|")).collect();
    let t = std::time::Instant::now();
    w.aba_mut(a).unwrap().sheet.gravar_bloco_literais(0, 0, linhas);
    drop(std::mem::take(&mut Vec::<u8>::new()));
    let rss = || std::fs::read_to_string("/proc/self/status").ok().and_then(|s| s.lines()
        .find(|l| l.starts_with("VmRSS:")).and_then(|l| l.split_whitespace().nth(1)?.parse::<u64>().ok())).unwrap_or(0) / 1024;
    eprintln!("dados: {:?} · memória {} MB", t.elapsed(), rss());
    let formulas = ["=A2&\"|\"&B2&\"|\"&C2&\"|\"&D2", "=MÍNIMOSES(E:E;F:F;F2)", "=MÁXIMOSES(E:E;F:F;F2)",
        "=(MÁXIMO(TETO.MAT(H2;200);ARREDMULTB.MAT(G2;200)+200)-ARREDMULTB.MAT(G2;200))/200",
        "=MÁXIMO(TETO.MAT(E2;200);ARREDMULTB.MAT(G2;200)+200)", "=(J2-ARREDMULTB.MAT(G2;200))/200",
        "=MÁXIMO(G2;J2-200)&\" - \"&MÍNIMO(H2;J2)"];
    let t = std::time::Instant::now();
    // O caminho do Ctrl+D do app (`preencher_formulas_em_bloco`): a coluna
    // empacotada, quando a fórmula cabe nela.
    for (i, f) in formulas.iter().enumerate() {
        let c = 5 + i as u32;
        w.escrever_celula(a, 1, c, f.to_string());
        let sheet = &mut w.aba_mut(a).unwrap().sheet;
        let primeira = crate::operacoes::fill::shift_formula(f, 1, 0);
        assert!(sheet.formula_cabe_em_bloco(c, 2, &primeira), "não cabe no bloco: {f}");
        sheet.preencher_formula_faixa_vazia(c, 2, n, &primeira);
    }
    eprintln!("fórmulas preenchidas: {:?} · memória {} MB", t.elapsed(), rss());
    if std::env::var("FEATHERSHEET_PARALELO").is_ok() {
        let t = std::time::Instant::now();
        w.calcular_em_paralelo();
        eprintln!("calcular em paralelo: {:?} · memória {} MB", t.elapsed(), rss());
    }
    // Esperado, pela conta à mão.
    let mut lim: std::collections::HashMap<&str, (f64, f64)> = Default::default();
    for (c, &k) in chaves.iter().zip(&kms) {
        let e = lim.entry(c).or_insert((k, k)); e.0 = e.0.min(k); e.1 = e.1.max(k);
    }
    let piso = |x: f64| (x / 200.).floor() * 200.;
    let teto = |x: f64| (x / 200.).ceil() * 200.;
    for col in 5..12u32 {
        let t = std::time::Instant::now();
        let v: Vec<Value> = if std::env::var("FEATHERSHEET_SO_MEMORIA").is_ok() {
            for r in 1..=n { let _ = w.valor(a, r, col); }
            Vec::new()
        } else { (1..=n).map(|r| w.valor(a, r, col)).collect() };
        let rss = std::fs::read_to_string("/proc/self/status").ok().and_then(|s| s.lines()
            .find(|l| l.starts_with("VmRSS:")).map(|l| l.split_whitespace().nth(1).unwrap_or("0").to_owned())).unwrap_or_default();
        eprintln!("coluna {}: {:?} · memória {} MB", (b'A' + col as u8) as char, t.elapsed(), rss.parse::<u64>().unwrap_or(0) / 1024);
        for (i, valor) in v.iter().enumerate() {
            let (mn, mx) = lim[chaves[i].as_str()];
            let tb = teto(kms[i]).max(piso(mn) + 200.);
            let esperado = match col {
                5 => Value::Text(chaves[i].clone()),
                6 => Value::Number(mn), 7 => Value::Number(mx),
                8 => Value::Number((teto(mx).max(piso(mn) + 200.) - piso(mn)) / 200.),
                9 => Value::Number(tb), 10 => Value::Number((tb - piso(mn)) / 200.),
                _ => Value::Text(format!("{} - {}", mn.max(tb - 200.), mx.min(tb))),
            };
            assert_eq!(valor, &esperado, "linha {} coluna {col}, chave {} km {}", i + 2, chaves[i], kms[i]);
        }
    }
    // O exemplo do pedido: mín 350, máx 753 → 350-400, 400-600, 600-753.
    let mut w = Workbook::new();
    let a = w.criar_aba("Ex");
    for (r, km) in ["350", "380", "400", "401", "600", "650", "753"].iter().enumerate() {
        w.escrever_celula(a, r as u32, 0, km.to_string());
        w.escrever_celula(a, r as u32, 1, format!("=MÁXIMO(TETO.MAT(A{0};200);ARREDMULTB.MAT(350;200)+200)", r + 1));
        w.escrever_celula(a, r as u32, 2, format!("=MÁXIMO(350;B{0}-200)&\" - \"&MÍNIMO(753;B{0})", r + 1));
    }
    let faixas: Vec<Value> = (0..7).map(|r| w.valor(a, r, 2)).collect();
    let t = |s: &str| Value::Text(s.into());
    assert_eq!(faixas, [t("350 - 400"), t("350 - 400"), t("350 - 400"), t("400 - 600"), t("400 - 600"), t("600 - 753"), t("600 - 753")]);
}

/// A fórmula só na linha 2, como quem escreve antes do Ctrl+D: quanto custa a
/// tela pedir uma célula (28/10/2026: a janela travou com o 2026_03).
#[test]
#[ignore]
fn uma_celula_de_minimoses_sobre_coluna_quase_vazia() {
    let n: u32 = std::env::var("FEATHERSHEET_LINHAS").ok().and_then(|v| v.parse().ok()).unwrap_or(1_000_000);
    let mut w = Workbook::new();
    let a = w.criar_aba("Dados");
    let linhas: Vec<Vec<String>> = (0..n).map(|r| vec![format!("R{}", r % 37), (r as f64 * 0.25).to_string()]).collect();
    w.aba_mut(a).unwrap().sheet.gravar_bloco_literais(1, 0, linhas);
    w.escrever_celula(a, 1, 2, "=A2&\"|\"".into());
    w.escrever_celula(a, 1, 3, "=MÍNIMOSES(B:B;C:C;C2)".into());
    for (nome, c) in [("chave", 2u32), ("mínimo", 3)] {
        let t = std::time::Instant::now();
        let v = w.valor(a, 1, c);
        eprintln!("{nome}: {:?} → {v:?}", t.elapsed());
    }
}

/// O índice do MÍNIMOSES no cálculo paralelo com a faixa maior que a cópia
/// (4 milhões de células): antes cada linha varria a coluna inteira e 13,7
/// milhões de linhas não terminavam (28/10/2026). Pesado: rodar com
/// `cargo test --release --lib minimoses_paralelo_acima_da_copia -- --ignored --nocapture`.
#[test]
#[ignore]
fn minimoses_paralelo_acima_da_copia() {
    use crate::celulas::values::Value;
    let n = 4_200_000u32;
    let mut w = Workbook::new();
    let a = w.criar_aba("Dados");
    let linhas: Vec<Vec<String>> = (0..n).map(|r| vec![format!("k{}", r % 5000), ((r * 7919) % 100_003).to_string()]).collect();
    w.aba_mut(a).unwrap().sheet.gravar_bloco_literais(1, 0, linhas);
    w.escrever_celula(a, 1, 2, "=MÍNIMOSES(B:B;A:A;A2)".into());
    assert!(w.aba_mut(a).unwrap().sheet.preencher_formula_faixa_vazia(2, 2, n, "=MÍNIMOSES(B:B;A:A;A3)"));
    let t = std::time::Instant::now();
    let calculadas = w.calcular_em_paralelo();
    eprintln!("calcular em paralelo: {:?} ({calculadas} células)", t.elapsed());
    assert!(t.elapsed().as_secs() < 60, "o índice não foi usado");
    let mut minimo = vec![u32::MAX; 5000];
    for r in 0..n { let k = (r % 5000) as usize; minimo[k] = minimo[k].min((r * 7919) % 100_003); }
    for r in [1u32, 2, 4999, 5000, n / 2, n] {
        assert_eq!(w.valor(a, r, 2), Value::Number(minimo[((r - 1) % 5000) as usize] as f64), "linha {}", r + 1);
    }
}

/// As fórmulas da coluna B do Resumo da Planilha Pesada (`scripts/gerar_xlsx_pesado.py`),
/// uma a uma, sobre colunas do mesmo tipo: região e categoria em texto, mês e valor em
/// número. No app a coluna levava 3,4 s com 1 milhão de linhas (29/10/2026). Padrão de
/// 200 mil linhas; `FEATHERSHEET_LINHAS=1000000 cargo test --release --lib
/// medir_indicadores_do_resumo -- --ignored --nocapture`.
#[test]
#[ignore]
fn medir_indicadores_do_resumo() {
    let n: u32 = std::env::var("FEATHERSHEET_LINHAS").ok().and_then(|v| v.parse().ok()).unwrap_or(200_000);
    let mut w = Workbook::new();
    let dados = w.criar_aba("Dados");
    let regioes = ["Norte", "Nordeste", "Centro-Oeste", "Sudeste", "Sul"];
    let categorias = ["Eletrônicos", "Casa", "Moda", "Esporte", "Livros"];
    let faixas = ["Baixo", "Médio", "Alto"];
    let mut linhas = vec![vec!["".to_string(); 13]];
    for r in 0..n as usize {
        let mut l = vec![String::new(); 13];
        l[2] = regioes[r % 5].into();
        l[8] = format!("{}", 10 + (r * 37) % 900);
        l[9] = format!("{}", 1 + (r / 7) % 12);
        l[11] = categorias[(r / 3) % 5].into();
        l[12] = faixas[(r / 11) % 3].into();
        linhas.push(l);
    }
    w.aba_mut(dados).unwrap().sheet.gravar_bloco_literais(0, 0, linhas);
    let u = n + 1;
    let r = |c: &str| format!("Dados!${c}$2:${c}${u}");
    let formulas = [
        format!("=SOMASES({};{};\"Sul\";{};3)", r("I"), r("C"), r("J")),
        format!("=CONT.SES({};\"Sul\";{};3)", r("C"), r("J")),
        format!("=SOMA({})", r("I")),
        format!("=SOMARPRODUTO(({}=\"Sul\")*({}=\"Alto\"))", r("C"), r("M")),
        format!("=SOMARPRODUTO(({}=\"Sudeste\")*({}=\"Alto\")*{})", r("C"), r("M"), r("I")),
        format!("=MÉDIA({})", r("I")),
        format!("=MÁXIMO({})", r("I")),
        format!("=MÉDIASES({};{};\"Eletrônicos\")", r("I"), r("L")),
    ];
    for (i, f) in formulas.iter().enumerate() {
        w.escrever_celula(0, i as u32, 0, f.clone());
    }
    let total = std::time::Instant::now();
    for (i, f) in formulas.iter().enumerate() {
        let t = std::time::Instant::now();
        let v = w.valor(0, i as u32, 0);
        eprintln!("{:>8.1} ms  {f} → {v:?}", t.elapsed().as_secs_f64() * 1e3);
    }
    eprintln!("total: {:?}", total.elapsed());
}

/// #123: a cadeia mais funda que o parser aceita (1.024 níveis) calcula sem estourar
/// a pilha (a thread de teste tem só 2 MB), e a fórmula maliciosa vira erro.
#[test]
fn formula_no_limite_calcula_e_maliciosa_vira_erro() {
    use crate::celulas::values::Value;
    let mut w = Workbook::new();
    let n = 1023;
    w.escrever_celula(0, 0, 0, format!("={}1", "1+".repeat(n - 1)));
    assert_eq!(w.valor(0, 0, 0), Value::Number(n as f64));
    w.escrever_celula(0, 1, 0, format!("={}1{}", "(".repeat(50_000), ")".repeat(50_000)));
    assert!(matches!(w.valor(0, 1, 0), Value::Error(_)), "{:?}", w.valor(0, 1, 0));
}

/// #124 e #125: LAMBDA que chama a si mesma e REPT gigante viram erro na célula, sem
/// estourar a pilha nem pedir gigabytes; o uso normal continua igual.
#[test]
fn lambda_sem_fim_e_rept_gigante_viram_erro() {
    use crate::celulas::values::Value;
    let mut w = Workbook::new();
    w.escrever_celula(0, 0, 0, "=LET(f;LAMBDA(x;x(x));f(f))".into());
    assert!(matches!(w.valor(0, 0, 0), Value::Error(_)), "{:?}", w.valor(0, 0, 0));
    w.escrever_celula(0, 1, 0, "=LET(f;LAMBDA(g;n;SE(n=0;0;n+g(g;n-1)));f(f;50))".into());
    assert_eq!(w.valor(0, 1, 0), Value::Number(1275.0));
    w.escrever_celula(0, 2, 0, "=REPT(\"x\";2000000000)".into());
    assert!(matches!(w.valor(0, 2, 0), Value::Error(_)));
    w.escrever_celula(0, 3, 0, "=REPT(\"ab\";3)".into());
    assert_eq!(w.valor(0, 3, 0), Value::Text("ababab".into()));
}

/// `CONT.SE` com faixa no critério conta cada item, como no Excel (#136): `SOMA` soma as
/// contagens e `MENOR(SE(CONT.SE(…)=1;…))` vê uma por item.
#[test]
fn cont_se_com_faixa_no_criterio_conta_cada_item() {
    let mut w = Workbook::new();
    for (i, v) in [1, 2, 4, 6, 3].iter().enumerate() {
        w.escrever_celula(0, 0, i as u32, v.to_string()); // A1:E1
    }
    for (i, v) in [1, 2, 3, 4, 5].iter().enumerate() {
        w.escrever_celula(0, 1, i as u32, v.to_string()); // A2:E2
    }
    w.escrever_celula(0, 3, 0, "=SOMA(CONT.SE(A1:E1;A2:E2))".into());
    w.escrever_celula(0, 3, 1, "=CONT.SE(A1:E1;A2)".into());
    w.escrever_celula(0, 3, 2, "=MENOR(SE(CONT.SE(A1:E1;A2:E2)=1;\"\";A2:E2);1)".into());
    assert_eq!(w.valor(0, 3, 0), Value::Number(4.0));
    assert_eq!(w.valor(0, 3, 1), Value::Number(1.0));
    assert_eq!(w.valor(0, 3, 2), Value::Number(5.0));
}

#[test]
fn areas_citadas_guardadas_acompanham_a_formula_de_vinculo() {
    let mut w = Workbook::new();
    w.escrever_celula(0, 0, 0, "=[Vendas.xlsx]Dados!A1".into());
    assert_eq!(w.areas_citadas().len(), 1);
    // Largura de coluna não muda a lista (e não relê as fórmulas).
    w.editar(0, |s| { s.definir_dimensao(true, 3, 200); });
    assert_eq!(w.areas_citadas()[0].arquivo, "Vendas.xlsx");
    // Trocar a fórmula no mesmo lugar troca a lista.
    w.escrever_celula(0, 0, 0, "=[Compras.xlsx]Dados!B2".into());
    let areas = w.areas_citadas();
    assert_eq!(areas.len(), 1);
    assert_eq!(areas[0].arquivo, "Compras.xlsx");
    w.escrever_celula(0, 0, 0, "1".into());
    assert!(w.areas_citadas().is_empty());
}

#[test]
fn total_no_topo_e_dados_lendo_a_coluna_do_total_vao_em_paralelo() {
    // E1 soma D; D3:D200 lê E na própria linha (vazia). Por coluna era um
    // ciclo (D lê E, E lê D) e tudo ia para o cálculo sob demanda; por linha, não.
    let mut w = Workbook::new();
    for r in 2..200u32 {
        w.escrever_celula(0, r, 0, "1".into());
        w.escrever_celula(0, r, 3, format!("=A{}+E{}", r + 1, r + 1));
    }
    w.escrever_celula(0, 0, 4, "=SOMA(D3:D200)".into());
    w.escrever_celula(0, 2, 0, "5".into());
    assert!(w.calcular_em_paralelo() >= 198);
    assert_eq!(w.valor(0, 2, 3), Value::Number(5.0));
    assert_eq!(w.valor(0, 0, 4), Value::Number(202.0));
}

#[test]
fn codinome_do_vba_acompanha_a_aba_quando_outra_entra_antes() {
    let mut w = Workbook::new();
    w.criar_aba("Dados");
    w.definir_vba(vec![1, 2, 3], "EstaPasta_de_trabalho".into(), vec![Some("Planilha1".into()), None]);
    assert_eq!(w.codinome_da_aba(0), Some("Planilha1"));
    assert_eq!(w.codinome_da_aba(1), None);
    w.inserir_aba("Nova", 0);
    assert_eq!(w.codinome_da_aba(0), None);
    assert_eq!(w.codinome_da_aba(1), Some("Planilha1"));
}

#[test]
fn excluir_a_primeira_linha_encolhe_o_intervalo_das_formulas_da_aba() {
    // ROB-2: avulsa e empacotada (uma coluna de fórmulas iguais), na mesma aba.
    use crate::celulas::values::Value;
    let mut w = Workbook::new();
    for l in 1..2000 { w.escrever_celula(0, l, 8, "1".into()); }
    w.escrever_celula(0, 0, 10, "=SOMA($I$2:$I$2000)".into());
    for l in 1..50 { w.escrever_celula(0, l, 11, "=SOMA($I$2:$I$2000)+0".into()); }
    w.excluir_linhas(0, 1, 1);
    let s = &w.aba(0).unwrap().sheet;
    assert_eq!(s.get_raw(0, 10), "=SOMA($I$2:$I$1999)");
    assert_eq!(s.get_raw(1, 11), "=SOMA($I$2:$I$1999)+0");
    assert_eq!(s.get_raw(47, 11), "=SOMA($I$2:$I$1999)+0");
    assert_eq!(w.valor(0, 0, 10), Value::Number(1998.0));
}

#[test]
#[ignore]
fn medir_minimoses_em_milhoes_com_criterio_vazio() {
    let mut w = Workbook::new();
    w.escrever_celula(0, 0, 0, "a".into());
    w.escrever_celula(0, 0, 1, "5".into());
    w.escrever_celula(0, 0, 2, "=MÍNIMOSES(B:B;A:A;A1)".into());
    let t = std::time::Instant::now();
    w.editar(0, |aba| {
        aba.abrir_transacao();
        aba.preencher_formula_faixa_vazia(2, 1, 2_999_999, "=MÍNIMOSES(B:B;A:A;A2)");
        aba.fechar_transacao();
    });
    eprintln!("preencher {:?}", t.elapsed());
    let t = std::time::Instant::now();
    let v = w.valor(0, 0, 2);
    eprintln!("valor C1 {:?} {v:?}", t.elapsed());
    let t = std::time::Instant::now();
    let v = w.valor(0, 5, 2);
    eprintln!("valor C6 {:?} {v:?}", t.elapsed());
}

#[test]
fn ses_com_criterio_vazio_zero_e_texto_vazio_da_o_mesmo_com_e_sem_agregado() {
    // ROB-8: o agregado (critério indexável) contra a varredura célula a célula
    // (uma volátil na pasta desliga o agregado).
    let montar = |volatil: bool| {
        let mut w = Workbook::new();
        let tipos = ["", "0", "=\"\"", "FALSO", "Sul", "=0", "VERDADEIRO", "5"];
        for l in 0..4000u32 {
            let t = tipos[(l as usize * 7 + l as usize / 3) % tipos.len()];
            if !t.is_empty() { w.escrever_celula(0, l, 0, t.into()); }
            if l % 5 != 0 { w.escrever_celula(0, l, 1, format!("{}", (l % 97) as i32 - 40)); }
        }
        w.escrever_celula(0, 0, 9, "0".into());
        w.escrever_celula(0, 1, 9, "=\"\"".into());
        // Outra coluna estica a área usada além das faixas lidas.
        w.escrever_celula(0, 7999, 25, "1".into());
        if volatil { w.escrever_celula(0, 0, 20, "=ALEATÓRIO()".into()); }
        let formulas = [
            "=CONT.SES(A1:A6000;J1)", "=CONT.SES(A1:A6000;J2)", "=CONT.SES(A1:A6000;J3)",
            "=CONT.SES(A1:A6000;0)", "=CONT.SES(A1:A6000;\"\")",
            "=SOMASES(B1:B6000;A1:A6000;J3)", "=SOMASES(B1:B6000;A1:A6000;0)",
            "=MÍNIMOSES(B1:B6000;A1:A6000;J3)", "=MÁXIMOSES(B1:B6000;A1:A6000;\"\")",
            "=MÉDIASES(B1:B6000;A1:A6000;J3)", "=CONT.SES(A1:A6000;J3;B1:B6000;J3)",
            "=CONT.SE(A1:A6000;J3)", "=SOMASE(A1:A6000;0;B1:B6000)",
        ];
        for (i, f) in formulas.iter().enumerate() { w.escrever_celula(0, i as u32, 12, (*f).into()); }
        (0..formulas.len() as u32).map(|i| w.valor(0, i, 12)).collect::<Vec<_>>()
    };
    let (rapido, gabarito) = (montar(false), montar(true));
    assert_eq!(rapido, gabarito);
    // Critério 0 conta só os zeros, não as vazias (Excel; auditoria de 13/11/2026).
    assert!(matches!(gabarito[0], crate::celulas::values::Value::Number(n) if n > 500.0 && n < 1000.0), "{gabarito:?}");
}

/// Aba com nome que parece endereço (S1, ABA1) citada sem aspas, como alguns geradores de
/// .xlsx gravam: antes dava #NOME? ("Caractere inesperado !").
#[test]
fn aba_com_nome_de_endereco_sem_aspas() {
    let mut w = Workbook::new();
    w.criar_aba("S1");
    w.criar_aba("ABA1");
    w.escrever_celula(1, 1, 2, "7".into());
    w.escrever_celula(2, 1, 2, "5".into());
    w.escrever_celula(0, 0, 0, "=SOMA(S1!C2:C3)+ABA1!C2".into());
    w.escrever_celula(0, 0, 1, "='S1'!C2*2".into());
    w.calcular_em_paralelo();
    assert_eq!(w.valor(0, 0, 0), crate::celulas::values::Value::Number(12.0));
    assert_eq!(w.valor(0, 0, 1), crate::celulas::values::Value::Number(14.0));
}

/// Mudar a célula de um nome definido recalcula quem usa o nome, também em outra aba
/// (a Taxa mudava e o total ficava o antigo).
#[test]
fn mudar_a_celula_do_nome_recalcula_quem_usa_o_nome() {
    use crate::celulas::values::Value;
    let mut w = Workbook::new();
    w.criar_aba("Mes");
    w.escrever_celula(0, 1, 1, "0,05".into());
    let primeira = w.aba(0).unwrap().sheet.name.clone();
    w.definir_nome("Taxa", Rect::na_aba(1, 1, 1, 1, primeira));
    w.escrever_celula(1, 0, 0, "100".into());
    w.escrever_celula(1, 0, 1, "=A1*(1+Taxa)".into());
    w.escrever_celula(0, 0, 0, "=Mes!B1*2".into());
    w.calcular_em_paralelo();
    assert_eq!(w.valor(1, 0, 1), Value::Number(105.0));
    w.escrever_celula(0, 1, 1, "0,1".into());
    let perto = |v: Value, x: f64| matches!(v, Value::Number(n) if (n - x).abs() < 1e-9);
    assert!(perto(w.valor(1, 0, 1), 110.0), "{:?}", w.valor(1, 0, 1));
    assert!(perto(w.valor(0, 0, 0), 220.0), "{:?}", w.valor(0, 0, 0));
}

/// Cadeia entre abas de dois saltos (Plan1!B2 → Mes!B1 → Plan1!A1): mudar a ponta chega ao fim.
#[test]
fn cadeia_entre_abas_de_dois_saltos_recalcula() {
    use crate::celulas::values::Value;
    let mut w = Workbook::new();
    w.criar_aba("Mes");
    let primeira = w.aba(0).unwrap().sheet.name.clone();
    w.escrever_celula(0, 1, 1, "5".into());
    w.escrever_celula(1, 0, 1, format!("={primeira}!B2*10"));
    w.escrever_celula(0, 0, 0, "=Mes!B1*2".into());
    w.calcular_em_paralelo();
    assert_eq!(w.valor(0, 0, 0), Value::Number(100.0));
    w.escrever_celula(0, 1, 1, "7".into());
    assert_eq!(w.valor(1, 0, 1), Value::Number(70.0));
    assert_eq!(w.valor(0, 0, 0), Value::Number(140.0));
}

#[test]
fn modelo_dr_das_tabelas_colunas_e_linhas() {
    let mut w = Workbook::new();
    for (r, (a, b)) in [("Produto", "Preço"), ("Prego", "2"), ("Martelo", "40"), ("Serrote", "25")].iter().enumerate() {
        w.escrever_celula(0, r as u32, 0, (*a).into());
        w.escrever_celula(0, r as u32, 1, (*b).into());
    }
    w.aba_mut(0).unwrap().sheet.tb = Some(r#"[{"id":"t1","nome":"Vendas","area":{"r0":0,"c0":0,"r1":3,"c1":1},"temCabecalho":true,"filtros":[]}]"#.into());
    let casos = [
        ("=SOMA(Vendas.dr.Preço)", Value::Number(67.0)),
        ("=SOMA(Vendas.dr.2)", Value::Number(67.0)),
        ("=SOMA(Vendas.dr.B)", Value::Number(67.0)),
        ("=CONT.VALORES(Vendas.dr)", Value::Number(6.0)),
        ("=PROCV(\"Martelo\";Vendas.dr;2;FALSO)", Value::Number(40.0)),
        ("=Vendas.cabecalho", Value::Number(1.0)),
        ("=Vendas.ultima", Value::Number(4.0)),
        ("=Vendas.rodapé", Value::Number(5.0)),
        ("=MÉDIA(Vendas.dr.Preço)", Value::Number(67.0 / 3.0)),
    ];
    for (f, esperado) in casos {
        w.escrever_celula(0, 9, 4, f.into());
        assert_eq!(w.valor(0, 9, 4), esperado, "{f}");
    }
}

/// `[@Preço]` do Excel ("esta linha", o `preço@(row)` do fadi123go, #185): a célula da coluna na
/// linha da fórmula, com e sem o nome da tabela, e com o nome entre colchetes.
#[test]
fn referencia_estruturada_desta_linha() {
    let mut w = Workbook::new();
    for (r, (a, b)) in [("Produto", "Preço unit"), ("Prego", "2"), ("Martelo", "40"), ("Serrote", "25")].iter().enumerate() {
        w.escrever_celula(0, r as u32, 0, (*a).into());
        w.escrever_celula(0, r as u32, 1, (*b).into());
    }
    w.escrever_celula(0, 0, 2, "Imposto".into());
    w.aba_mut(0).unwrap().sheet.tb = Some(r#"[{"id":"t1","nome":"Vendas","area":{"r0":0,"c0":0,"r1":3,"c1":2},"temCabecalho":true,"filtros":[]}]"#.into());
    w.escrever_celula(0, 1, 2, "=[@[Preço unit]]*10%".into());
    w.escrever_celula(0, 2, 2, "=Vendas[@[Preço unit]]*10%".into());
    w.escrever_celula(0, 3, 2, "=[@Produto]".into());
    assert_eq!(w.valor(0, 1, 2), Value::Number(0.2));
    assert_eq!(w.valor(0, 2, 2), Value::Number(4.0));
    assert_eq!(w.valor(0, 3, 2), Value::Text("Serrote".into()));
    // Mudou o preço: a linha acompanha.
    w.escrever_celula(0, 2, 1, "50".into());
    assert_eq!(w.valor(0, 2, 2), Value::Number(5.0));
    // A mesma fórmula a coluna toda (vira padrão, a coluna empacotada): cada linha lê a sua.
    for r in 1..=3 { w.escrever_celula(0, r, 5, "=Vendas[@Produto]".into()); }
    let col: Vec<_> = (1..=3).map(|r| w.valor(0, r, 5)).collect();
    assert_eq!(col, ["Prego", "Martelo", "Serrote"].map(|t| Value::Text(t.into())));
    // Fora das linhas da tabela não existe.
    w.escrever_celula(0, 8, 2, "=Vendas[@Produto]".into());
    assert!(matches!(w.valor(0, 8, 2), Value::Error(_)));
    // Linha de total do Excel: a coluna inteira sem o nome da tabela.
    w.escrever_celula(0, 9, 1, "=SUBTOTAL(109;[Preço unit])".into());
    assert_eq!(w.valor(0, 9, 1), Value::Number(77.0));
}

/// Excel 365: função de argumento escalar com intervalo derrama uma resposta por item (01/12/2026).
#[test]
fn funcao_escalar_com_intervalo_derrama_como_no_excel_365() {
    let mut w = Workbook::new();
    for (r, (a, b)) in [("abc", "1,26"), ("", "2,5"), ("feather", "-3,49")].iter().enumerate() {
        w.escrever_celula(0, r as u32, 0, (*a).into());
        w.escrever_celula(0, r as u32, 1, (*b).into());
    }
    let col = |w: &Workbook, c: u32, n: u32| (0..n).map(|r| w.valor(0, r, c)).collect::<Vec<_>>();
    let num = |x: f64| Value::Number(x);
    // Texto, com a célula vazia no meio (vale 0, como no Excel).
    w.escrever_celula(0, 0, 3, "=NÚM.CARACT(A1:A3)".into());
    assert_eq!(col(&w, 3, 3), [num(3.0), num(0.0), num(7.0)]);
    // Número com argumento fixo; e o nome em inglês.
    w.escrever_celula(0, 0, 4, "=ARRED(B1:B3;1)".into());
    assert_eq!(col(&w, 4, 3), [num(1.3), num(2.5), num(-3.5)]);
    w.escrever_celula(0, 0, 5, "=LEFT(A1:A3;2)".into());
    assert_eq!(col(&w, 5, 3), ["ab", "", "fe"].map(|t| Value::Text(t.into())));
    // Matriz calculada no argumento e SEERRO item a item.
    w.escrever_celula(0, 0, 6, "=SEERRO(1/B1:B3*0+ABS(B1:B3);\"x\")".into());
    assert_eq!(col(&w, 6, 3), [num(1.26), num(2.5), num(3.49)]);
    // Dentro de uma soma: o total, numa célula só.
    w.escrever_celula(0, 5, 0, "=SOMA(NÚM.CARACT(A1:A3))".into());
    assert_eq!(w.valor(0, 5, 0), num(10.0));
    // Tamanhos diferentes: o que falta dá #N/D.
    w.escrever_celula(0, 0, 7, "=ESQUERDA(A1:A3;{1;2})".into());
    assert_eq!(w.valor(0, 1, 7), Value::Text("".into()));
    assert!(matches!(w.valor(0, 2, 7), Value::Error(_)));
    // SINGLE (o @ do Excel) continua pegando um item só.
    w.escrever_celula(0, 1, 9, "=SINGLE(NÚM.CARACT(A1:A3))".into());
    assert_eq!(w.valor(0, 1, 9), num(0.0));
    assert_eq!(w.valor(0, 2, 9), Value::Empty);
}

/// LAMBDA com nome, como no Gerenciador de Nomes do Excel (01/12/2026): chamar pelo nome, recursão pelo
/// nome, e mudar a definição recalcula quem usa.
#[test]
fn lambda_com_nome_e_chamada_como_funcao() {
    let mut w = Workbook::new();
    w.escrever_celula(0, 0, 0, "200".into());
    w.definir_nome_formula("IMPOSTO", "=LAMBDA(x;x*15%)", None);
    w.definir_nome_formula("FATORIAL", "=LAMBDA(n;SE(n<=1;1;n*FATORIAL(n-1)))", None);
    w.escrever_celula(0, 0, 1, "=IMPOSTO(A1)".into());
    w.escrever_celula(0, 0, 2, "=fatorial(5)+IMPOSTO(100)".into());
    assert_eq!(w.valor(0, 0, 1), Value::Number(30.0));
    assert_eq!(w.valor(0, 0, 2), Value::Number(135.0));
    w.definir_nome_formula("IMPOSTO", "=LAMBDA(x;x*10%)", None);
    assert_eq!(w.valor(0, 0, 1), Value::Number(20.0));
    // Nome que não é LAMBDA, chamado como função: #NOME?, como antes.
    w.definir_nome_formula("ALIQUOTA", "=0,15", None);
    w.escrever_celula(0, 0, 3, "=ALIQUOTA(1)".into());
    let v = w.valor(0, 0, 3);
    assert!(matches!(&v, Value::Error(e) if e.code == crate::celulas::values::ErrorCode::Name), "{v:?}");
    // Com intervalo, derrama uma por item (Excel 365).
    w.escrever_celula(0, 1, 0, "300".into());
    w.escrever_celula(0, 0, 5, "=IMPOSTO(A1:A2)".into());
    assert_eq!((w.valor(0, 0, 5), w.valor(0, 1, 5)), (Value::Number(20.0), Value::Number(30.0)));
}

/// `[@Coluna]` a coluna toda mora na coluna empacotada (01/12/2026) e recalcula certo: a linha mexida, o
/// cabeçalho renomeado e a tabela trocada (`tb`).
#[test]
fn esta_linha_empacotada_recalcula_certo() {
    let mut w = Workbook::new();
    w.escrever_celula(0, 0, 0, "Preco".into());
    w.escrever_celula(0, 0, 1, "Qtd".into());
    for r in 1..=50u32 {
        w.escrever_celula(0, r, 0, r.to_string());
        w.escrever_celula(0, r, 1, "2".into());
    }
    w.editar(0, |s| { s.alterar_tabelas(Some(r#"[{"id":"t1","nome":"Vendas","area":{"r0":0,"c0":0,"r1":50,"c1":2},"temCabecalho":true,"filtros":[]}]"#.into()), &Rect::new(0, 0, 50, 2)); });
    for r in 1..=50u32 { w.escrever_celula(0, r, 2, "=[@Preco]*[@Qtd]".into()); }
    assert!(w.aba(0).unwrap().sheet.formulas.has(10, 2), "mora na coluna empacotada");
    assert_eq!(w.valor(0, 10, 2), Value::Number(20.0));
    assert_eq!(w.valor(0, 11, 2), Value::Number(22.0));
    // A linha mexida recalcula; a vizinha continua.
    w.escrever_celula(0, 10, 1, "5".into());
    assert_eq!(w.valor(0, 10, 2), Value::Number(50.0));
    assert_eq!(w.valor(0, 11, 2), Value::Number(22.0));
    // Cabeçalho renomeado: o nome antigo não existe mais.
    w.escrever_celula(0, 0, 0, "Valor".into());
    assert!(matches!(w.valor(0, 11, 2), Value::Error(_)), "{:?}", w.valor(0, 11, 2));
    w.escrever_celula(0, 0, 0, "Preco".into());
    assert_eq!(w.valor(0, 11, 2), Value::Number(22.0));
    // A tabela encolheu: a linha 40 ficou fora dela.
    w.editar(0, |s| { s.alterar_tabelas(Some(r#"[{"id":"t1","nome":"Vendas","area":{"r0":0,"c0":0,"r1":30,"c1":2},"temCabecalho":true,"filtros":[]}]"#.into()), &Rect::new(0, 0, 50, 2)); });
    assert!(matches!(w.valor(0, 40, 2), Value::Error(_)));
    assert_eq!(w.valor(0, 20, 2), Value::Number(40.0));
}

#[test]
fn coluna_com_colchete_e_aspas_simples_no_nome() {
    // O Excel protege `[`, `]`, `#` e `'` no nome da coluna com `'`.
    let mut w = Workbook::new();
    for (r, (a, b)) in [("Preço[R$]", "O'Brien #1"), ("2", "x"), ("40", "y")].iter().enumerate() {
        w.escrever_celula(0, r as u32, 0, (*a).into());
        w.escrever_celula(0, r as u32, 1, (*b).into());
    }
    w.aba_mut(0).unwrap().sheet.tb = Some(r#"[{"id":"t1","nome":"Vendas","area":{"r0":0,"c0":0,"r1":2,"c1":1},"temCabecalho":true,"filtros":[]}]"#.into());
    w.escrever_celula(0, 5, 0, "=SOMA(Vendas[Preço'[R$']])".into());
    w.escrever_celula(0, 5, 1, "=CONT.VALORES(Vendas[O''Brien '#1])".into());
    w.escrever_celula(0, 1, 2, "=[@[Preço'[R$']]]*2".into());
    assert_eq!(w.valor(0, 5, 0), Value::Number(42.0));
    assert_eq!(w.valor(0, 5, 1), Value::Number(2.0));
    assert_eq!(w.valor(0, 1, 2), Value::Number(4.0));
}
