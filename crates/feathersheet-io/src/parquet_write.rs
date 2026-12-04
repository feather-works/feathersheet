//! Grava a aba atual em `.parquet` (Apache Parquet, compressão Snappy, o padrão do pandas e do DuckDB): a
//! linha 1 dá o nome das colunas e cada coluna ganha um tipo de verdade, para o Python/DuckDB não ler tudo
//! como texto. Coluna só de números → inteiro (Int64) ou decimal (Float64); com formato de data → Date32 (ou
//! Timestamp em ms, se tiver hora); só VERDADEIRO/FALSO → Boolean; o resto → texto. Célula vazia e erro
//! viram nulo. Fórmulas saem pelo valor calculado, como no CSV. É o espelho do `parquet_read`.

use std::path::Path;
use std::sync::Arc;

use arrow::array::{ArrayRef, BooleanBuilder, Date32Builder, Float64Builder, Int64Builder, StringBuilder, TimestampMillisecondBuilder};
use arrow::datatypes::{DataType, Field, Schema, TimeUnit};
use arrow::record_batch::RecordBatch;
use feathersheet_core::celulas::style::NumberFormat;
use feathersheet_core::celulas::values::Value;
use feathersheet_core::planilha::workbook::Workbook;
use parquet::arrow::ArrowWriter;
use parquet::basic::Compression;
use parquet::file::properties::WriterProperties;

/// Dias entre 30/12/1899 (data 0 da planilha) e 01/01/1970 (data 0 do Arrow).
const DIAS_ATE_1970: f64 = 25_569.0;
/// Linhas por lote: a memória do lote fica pequena mesmo com milhões de linhas.
const POR_LOTE: u32 = 65_536;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Tipo { Inteiro, Decimal, Data, DataHora, Logico, Texto }

/// O tipo da coluna pelas células de dados (abaixo do cabeçalho).
fn tipo_da_coluna(wb: &Workbook, aba: usize, col: u32, fim: u32) -> Tipo {
    let sheet = &wb.aba(aba).expect("aba existe").sheet;
    let (mut numeros, mut logicos, mut texto, mut inteiros, mut data) = (0u32, 0u32, false, true, None::<bool>);
    for r in 1..=fim {
        match wb.valor(aba, r, col) {
            Value::Empty | Value::Error(_) => {}
            Value::Number(n) => {
                numeros += 1;
                if n.fract() != 0.0 || n.abs() > 9.0e15 { inteiros = false; }
                if data.is_none() {
                    let f = sheet.estilo_resolvido(r, col).map(|e| e.format).unwrap_or_default();
                    data = Some(matches!(f, NumberFormat::Date | NumberFormat::Datetime));
                }
            }
            Value::Bool(_) => logicos += 1,
            Value::Text(_) => { texto = true; break; }
        }
    }
    match () {
        _ if texto || (numeros > 0 && logicos > 0) => Tipo::Texto,
        _ if logicos > 0 => Tipo::Logico,
        _ if data == Some(true) => if inteiros { Tipo::Data } else { Tipo::DataHora },
        _ if numeros > 0 && inteiros => Tipo::Inteiro,
        _ if numeros > 0 => Tipo::Decimal,
        _ => Tipo::Texto,
    }
}

/// Nomes únicos e não vazios para as colunas (o Parquet aceita repetido, mas o pandas estranha).
fn nomes_das_colunas(wb: &Workbook, aba: usize, ultima: u32) -> Vec<String> {
    let mut nomes: Vec<String> = Vec::new();
    for c in 0..=ultima {
        let base = match wb.valor(aba, 0, c) {
            Value::Empty => feathersheet_core::trf!("Coluna {}", c + 1),
            v => texto_da_celula(v).unwrap_or_else(|| feathersheet_core::trf!("Coluna {}", c + 1)),
        };
        let mut nome = base.clone();
        let mut n = 2;
        while nomes.contains(&nome) { nome = format!("{base}_{n}"); n += 1; }
        nomes.push(nome);
    }
    nomes
}

fn texto_da_celula(v: Value) -> Option<String> {
    match v {
        Value::Empty | Value::Error(_) => None,
        Value::Number(n) => Some(feathersheet_core::celulas::number::to_js_string(n)),
        Value::Text(s) => Some(s),
        Value::Bool(b) => Some(if b { "VERDADEIRO" } else { "FALSO" }.into()),
    }
}

fn lote(wb: &Workbook, aba: usize, tipos: &[Tipo], de: u32, ate: u32) -> Vec<ArrayRef> {
    tipos.iter().enumerate().map(|(c, tipo)| {
        let c = c as u32;
        let numero = |r| match wb.valor(aba, r, c) { Value::Number(n) => Some(n), _ => None };
        let linhas = de..=ate;
        let n = (ate - de + 1) as usize;
        match tipo {
            Tipo::Inteiro => { let mut b = Int64Builder::with_capacity(n); for r in linhas { b.append_option(numero(r).map(|x| x as i64)); } Arc::new(b.finish()) as ArrayRef }
            Tipo::Decimal => { let mut b = Float64Builder::with_capacity(n); for r in linhas { b.append_option(numero(r)); } Arc::new(b.finish()) }
            Tipo::Data => { let mut b = Date32Builder::with_capacity(n); for r in linhas { b.append_option(numero(r).map(|x| (x - DIAS_ATE_1970).round() as i32)); } Arc::new(b.finish()) }
            Tipo::DataHora => {
                let mut b = TimestampMillisecondBuilder::with_capacity(n);
                for r in linhas { b.append_option(numero(r).map(|x| ((x - DIAS_ATE_1970) * 86_400_000.0).round() as i64)); }
                Arc::new(b.finish())
            }
            Tipo::Logico => { let mut b = BooleanBuilder::with_capacity(n); for r in linhas { b.append_option(match wb.valor(aba, r, c) { Value::Bool(x) => Some(x), _ => None }); } Arc::new(b.finish()) }
            Tipo::Texto => { let mut b = StringBuilder::new(); for r in linhas { b.append_option(texto_da_celula(wb.valor(aba, r, c))); } Arc::new(b.finish()) }
        }
    }).collect()
}

/// Grava a aba `aba` em `caminho` (gravação atômica: o arquivo antigo só some se tudo deu certo).
pub fn gravar_parquet(wb: &Workbook, aba: usize, caminho: &Path) -> Result<(), String> {
    let sheet = &wb.aba(aba).ok_or_else(|| feathersheet_core::tr!("Aba para exportação não encontrada"))?.sheet;
    if sheet.is_empty() { return Err(feathersheet_core::tr!("A aba está vazia: não há o que exportar.").into()); }
    let usado = sheet.used_rect();
    let (fim, ultima) = (usado.r1, usado.c1);
    let nomes = nomes_das_colunas(wb, aba, ultima);
    let tipos: Vec<Tipo> = (0..=ultima).map(|c| tipo_da_coluna(wb, aba, c, fim)).collect();
    let campos: Vec<Field> = nomes.iter().zip(&tipos).map(|(n, t)| Field::new(n, match t {
        Tipo::Inteiro => DataType::Int64,
        Tipo::Decimal => DataType::Float64,
        Tipo::Data => DataType::Date32,
        Tipo::DataHora => DataType::Timestamp(TimeUnit::Millisecond, None),
        Tipo::Logico => DataType::Boolean,
        Tipo::Texto => DataType::Utf8,
    }, true)).collect();
    let esquema = Arc::new(Schema::new(campos));
    let props = WriterProperties::builder().set_compression(Compression::SNAPPY).build();
    crate::arquivo::gravar_atomico_com(caminho, |arquivo| {
        let erro = |e: parquet::errors::ParquetError| std::io::Error::other(e.to_string());
        let mut escritor = ArrowWriter::try_new(arquivo, esquema.clone(), Some(props)).map_err(erro)?;
        let mut de = 1u32;
        while de <= fim {
            let ate = fim.min(de.saturating_add(POR_LOTE - 1));
            let colunas = lote(wb, aba, &tipos, de, ate);
            let lote = RecordBatch::try_new(esquema.clone(), colunas).map_err(|e| std::io::Error::other(e.to_string()))?;
            escritor.write(&lote).map_err(erro)?;
            crate::progresso::andamento(u64::from(ate), u64::from(fim));
            de = ate + 1;
        }
        escritor.close().map_err(erro)?;
        Ok(())
    }).map_err(|e| e.to_string())
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn ida_e_volta_mantem_tipos_e_valores() {
        let mut wb = Workbook::new();
        {
            let s = &mut wb.aba_mut(0).unwrap().sheet;
            for (c, t) in ["Nome", "Qtd", "Preço", "Ativo", "Dia", "", "Nome"].iter().enumerate() {
                if !t.is_empty() { s.set_cell_valor(0, c as u32, Value::Text((*t).into())); }
            }
            s.set_cell_valor(1, 0, Value::Text("Ana".into()));
            s.set_cell_valor(1, 1, Value::Number(3.0));
            s.set_cell_valor(1, 2, Value::Number(9.5));
            s.set_cell_valor(1, 3, Value::Bool(true));
            s.set_cell_valor(1, 4, Value::Number(46_000.0));
            s.set_cell_valor(2, 1, Value::Number(-7.0));
            s.set_cell_valor(2, 2, Value::Number(2.0));
            s.set_cell_valor(2, 3, Value::Bool(false));
            s.set_cell_valor(2, 6, Value::Text("x".into()));
            s.col_styles.entry(4).or_default().insert("format".into(), feathersheet_core::celulas::estilo_parcial::Campo::Texto("date".into()));
        }
        assert_eq!(tipo_da_coluna(&wb, 0, 1, 2), Tipo::Inteiro);
        assert_eq!(tipo_da_coluna(&wb, 0, 2, 2), Tipo::Decimal);
        assert_eq!(tipo_da_coluna(&wb, 0, 3, 2), Tipo::Logico);
        assert_eq!(tipo_da_coluna(&wb, 0, 4, 2), Tipo::Data);
        let dir = std::env::temp_dir().join(format!("parquet_escrita_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let caminho = dir.join("t.parquet");
        gravar_parquet(&wb, 0, &caminho).unwrap();
        let volta = crate::parquet_read::ler_parquet_arquivo(&caminho).unwrap();
        let v = |r, c| volta.valor(0, r, c);
        assert_eq!(v(0, 5), Value::Text("Coluna 6".into()), "cabeçalho vazio ganha nome");
        assert_eq!(v(0, 6), Value::Text("Nome_2".into()), "nome repetido ganha sufixo");
        assert_eq!((v(1, 0), v(1, 1), v(2, 1), v(1, 2)), (Value::Text("Ana".into()), Value::Number(3.0), Value::Number(-7.0), Value::Number(9.5)));
        assert_eq!((v(1, 3), v(2, 3)), (Value::Bool(true), Value::Bool(false)));
        assert_eq!(v(1, 4), Value::Number(46_000.0), "a data volta como o mesmo dia");
        let fmt = volta.aba(0).unwrap().sheet.estilo_resolvido(1, 4).map(|e| e.format);
        assert_eq!(fmt, Some(NumberFormat::Date), "e com formato de data");
        assert_eq!(v(2, 0), Value::Empty, "vazio vira nulo e volta vazio");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
