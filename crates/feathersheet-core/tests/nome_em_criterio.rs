//! Nome definido usado como intervalo em CONT.SE e como lista em CORRESP (item do ROADMAP), e o erro
//! certo quando o argumento que devia ser intervalo não é: nome inexistente dá #NOME?, como no Excel.

use feathersheet_core::celulas::refs::Rect;
use feathersheet_core::celulas::values::ErrorCode;
use feathersheet_core::planilha::workbook::Workbook;
use feathersheet_core::Value;

fn pasta() -> Workbook {
    let mut wb = Workbook::new();
    let dados = wb.criar_aba("Dados");
    for (r, v) in ["maçã", "pera", "maçã", "uva"].iter().enumerate() { wb.escrever_celula(dados, r as u32, 0, (*v).into()); }
    wb.definir_nome("Frutas", Rect { r0: 0, c0: 0, r1: 3, c1: 0, sheet: Some("Dados".into()) });
    wb.definir_nome_formula("Lista", "=Dados!$A$1:$A$4", None);
    wb.definir_nome_formula("Coluna", "=Dados!$A:$A", None);
    wb.definir_nome_formula("DaAba", "=Dados!$A$1:$A$4", Some("Planilha1"));
    wb
}

fn calcula(wb: &mut Workbook, formula: &str) -> Value {
    wb.escrever_celula(0, 0, 0, formula.into());
    wb.valor(0, 0, 0)
}

#[test]
fn nome_de_intervalo_em_contse_e_corresp() {
    let mut wb = pasta();
    for (f, esperado) in [
        ("=CONT.SE(Frutas;\"maçã\")", 2.0), ("=CORRESP(\"uva\";Frutas;0)", 4.0),
        ("=CONT.SE(Lista;\"maçã\")", 2.0), ("=CORRESP(\"uva\";Lista;0)", 4.0),
        ("=CONT.SE(Coluna;\"maçã\")", 2.0), ("=CORRESP(\"uva\";Coluna;0)", 4.0),
        ("=CONT.SE(DaAba;\"uva\")", 1.0), ("=CORRESP(\"pera\";DaAba;0)", 2.0),
        ("=CONT.SES(Frutas;\"pera\")", 1.0),
    ] {
        assert_eq!(calcula(&mut wb, f), Value::Number(esperado), "{f}");
    }
}

#[test]
fn faixa_que_nao_existe_da_o_erro_dela() {
    let mut wb = pasta();
    for f in ["=CONT.SE(NaoExiste;1)", "=SOMASE(NaoExiste;1)", "=CONT.SES(NaoExiste;1)", "=MÉDIASE(NaoExiste;1)",
              "=PROCV(1;NaoExiste;1;0)", "=PROCX(1;NaoExiste;Frutas)", "=CONTAR.VAZIO(NaoExiste)", "=SOMASES(NaoExiste;Frutas;\"uva\")"] {
        assert!(matches!(calcula(&mut wb, f), Value::Error(ref e) if e.code == ErrorCode::Name), "{f}: {:?}", wb.valor(0, 0, 0));
    }
    // Um número no lugar da faixa continua #VALOR!.
    assert!(matches!(calcula(&mut wb, "=CONT.SE(5;1)"), Value::Error(ref e) if e.code == ErrorCode::Value));
}
