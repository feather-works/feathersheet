//! A soma do `SOMASE` que passa da faixa escrita (`B1:B200` com critério de 500 linhas) continua recalculando depois
//! de gravar e abrir o `.fshz`, na célula avulsa e na coluna empacotada, lendo a própria aba ou outra.
use feathersheet_core::celulas::values::Value;
use feathersheet_core::planilha::workbook::Workbook;
use feathersheet_io::da_workbook::pasta_gravar_bytes;
use feathersheet_io::fshz_read::ler_fshz;
use feathersheet_io::para_workbook::para_workbook;

#[test]
fn editar_alem_da_faixa_somada_recalcula_depois_de_abrir() {
    let mut w = Workbook::new();
    w.criar_aba("Dados");
    for aba in 0..2 {
        for r in 0..500u32 {
            w.escrever_celula(aba, r, 0, "x".into());
            w.escrever_celula(aba, r, 1, "1".into());
        }
    }
    for r in 0..50u32 {
        w.escrever_celula(0, r, 5, "=SOMASE(A$1:A$500;\"x\";B$1:B$200)".into());
        w.escrever_celula(0, r, 6, "=SOMASE(Dados!A$1:A$500;\"x\";Dados!B$1:B$200)".into());
        assert_eq!(w.valor(0, r, 5), Value::Number(500.0));
        assert_eq!(w.valor(0, r, 6), Value::Number(500.0));
    }
    let mut w = para_workbook(&ler_fshz(&pasta_gravar_bytes(&w, 0).expect("gravar")).expect("ler"));
    // Lidos antes de editar: sem valor guardado, a fórmula calcularia de novo de qualquer jeito.
    for r in 0..50 {
        assert_eq!(w.valor(0, r, 5), Value::Number(500.0));
        assert_eq!(w.valor(0, r, 6), Value::Number(500.0));
    }
    for aba in 0..2 { w.escrever_celula(aba, 299, 1, "11".into()); }
    for r in 0..50 {
        assert_eq!(w.valor(0, r, 5), Value::Number(510.0));
        assert_eq!(w.valor(0, r, 6), Value::Number(510.0));
    }
}
