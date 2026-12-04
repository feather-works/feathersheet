//! Ponte entre CSV/TSV compartilhado e a pasta colunar nativa do FeatherSheet.
//!
//! Somente a leitura tabular reutiliza featheroffice-io::csv_lotes.
//! XLSX e FSHZ continuam com seus leitores, escritores e validações próprios.
//! A callback drena os lotes para a aba, evitando acumular a matriz inteira.

use crate::csv::{dividir_csv_em_lotes, escolher_separador, LINHAS_POR_LOTE};
use feathersheet_core::{
    celulas::refs::{MAX_COLS, MAX_ROWS},
    planilha::workbook::Workbook,
};

/// Importação do disco: o texto completo nunca coexiste com a pasta viva.
/// Vai por colunas (ver `csv_colunas`); TSV é sempre TAB, e no CSV o
/// separador do idioma só vale se dividir o cabeçalho.
pub fn importar_csv_tsv_arquivo(
    caminho: &std::path::Path,
    tsv: bool,
    separador: Option<char>,
) -> Result<Workbook, String> {
    let arquivo = std::fs::File::open(caminho).map_err(|e| e.to_string())?;
    let mut workbook = Workbook::new();
    let aba = &mut workbook.aba_mut(0).unwrap().sheet;
    let inicio = std::time::Instant::now();
    let leitor = std::io::BufReader::with_capacity(64 * 1024, crate::progresso::Contador(arquivo));
    let (delim, linguas, leitor) = crate::csv_colunas::separador_e_leitor(leitor, tsv, separador)
        .map_err(|e| feathersheet_core::trf!("Não consegui ler CSV/TSV UTF-8: {e}"))?;
    if !delim.is_ascii() {
        importar_celula_a_celula(leitor, delim, aba)?;
        return Ok(workbook);
    }
    let celulas = crate::csv_colunas::importar(leitor, delim as u8, &linguas, aba)?;
    feathersheet_core::anotar!(
        "[abrir] CSV: {celulas} células em {:.1} s · {} núcleos · por colunas",
        inicio.elapsed().as_secs_f64(), feathersheet_core::paralelismo::nucleos());
    Ok(workbook)
}

/// A prévia do FeatherQuery (#172): só as primeiras `max_linhas` linhas do arquivo, lidas como
/// a importação lê (mesmo separador e mesma leitura de número por coluna), e quantas linhas o
/// arquivo tem, contadas sem guardar o resto. Quebra de linha dentro de aspas não conta como
/// registro nem corta a prévia.
pub fn importar_csv_tsv_previa(caminho: &std::path::Path, tsv: bool, max_linhas: usize) -> Result<(Workbook, u64), String> {
    use std::io::BufRead;
    let arquivo = std::fs::File::open(caminho).map_err(|e| e.to_string())?;
    let mut leitor = std::io::BufReader::with_capacity(1 << 20, arquivo);
    let mut bytes = Vec::new();
    let (mut lidas, mut dentro_de_aspas) = (0u64, false);
    while (lidas as usize) < max_linhas || dentro_de_aspas {
        let antes = bytes.len();
        if leitor.read_until(b'\n', &mut bytes).map_err(|e| e.to_string())? == 0 { break; }
        if bytes[antes..].iter().filter(|&&b| b == b'"').count() % 2 == 1 { dentro_de_aspas = !dentro_de_aspas; }
        if !dentro_de_aspas { lidas += 1; }
    }
    let mut total = lidas;
    let mut ultimo = bytes.last().copied();
    loop {
        let pedaco = leitor.fill_buf().map_err(|e| e.to_string())?;
        if pedaco.is_empty() { break; }
        if !dentro_de_aspas && !pedaco.contains(&b'"') {
            total += pedaco.iter().filter(|&&b| b == b'\n').count() as u64;
        } else {
            for &b in pedaco {
                if b == b'"' { dentro_de_aspas = !dentro_de_aspas; } else if b == b'\n' && !dentro_de_aspas { total += 1; }
            }
        }
        ultimo = pedaco.last().copied();
        let n = pedaco.len();
        leitor.consume(n);
    }
    if ultimo.is_some_and(|b| b != b'\n') && total > lidas { total += 1; }
    let mut workbook = Workbook::new();
    let aba = &mut workbook.aba_mut(0).unwrap().sheet;
    let (delim, linguas, leitor) = crate::csv_colunas::separador_e_leitor(std::io::Cursor::new(bytes), tsv, None)
        .map_err(|e| feathersheet_core::trf!("Não consegui ler CSV/TSV UTF-8: {e}"))?;
    if delim.is_ascii() {
        crate::csv_colunas::importar(leitor, delim as u8, &linguas, aba)?;
    } else {
        importar_celula_a_celula(leitor, delim, aba)?;
    }
    Ok((workbook, total))
}

/// O CSV lido aos pedaços (#172, a carga do FeatherQuery): cada pedaço de até `por_lote`
/// registros vira uma pasta pequena, importada como a importação inteira importa (o separador
/// e a leitura de número de cada coluna saem da amostra do começo do arquivo, uma vez). A
/// memória fica no tamanho de um pedaço, qualquer que seja o tamanho do arquivo.
pub struct CsvEmLotes {
    leitor: Box<dyn std::io::BufRead + Send>,
    delim: char,
    linguas: Vec<crate::csv_colunas::ColunaCsv>,
    por_lote: usize,
}

impl CsvEmLotes {
    pub fn abrir(caminho: &std::path::Path, tsv: bool, por_lote: usize) -> Result<Self, String> {
        let arquivo = std::fs::File::open(caminho).map_err(|e| e.to_string())?;
        let leitor = std::io::BufReader::with_capacity(1 << 20, arquivo);
        let (delim, linguas, leitor) = crate::csv_colunas::separador_e_leitor(leitor, tsv, None)
            .map_err(|e| feathersheet_core::trf!("Não consegui ler CSV/TSV UTF-8: {e}"))?;
        Ok(Self { leitor, delim, linguas, por_lote: por_lote.max(1) })
    }

    /// O próximo pedaço (a primeira linha do arquivo, o cabeçalho, vem no primeiro); `None` no fim.
    /// O corte só cai entre registros: campo entre aspas com quebra de linha fica inteiro.
    pub fn proximo(&mut self) -> Result<Option<Workbook>, String> {
        use std::io::BufRead;
        let mut bytes = Vec::new();
        let (mut registros, mut dentro_de_aspas) = (0usize, false);
        while registros < self.por_lote || dentro_de_aspas {
            let antes = bytes.len();
            if self.leitor.read_until(b'\n', &mut bytes).map_err(|e| e.to_string())? == 0 { break; }
            if bytes[antes..].iter().filter(|&&b| b == b'"').count() % 2 == 1 { dentro_de_aspas = !dentro_de_aspas; }
            if !dentro_de_aspas { registros += 1; }
        }
        if bytes.is_empty() { return Ok(None); }
        let mut workbook = Workbook::new();
        let aba = &mut workbook.aba_mut(0).unwrap().sheet;
        if self.delim.is_ascii() {
            crate::csv_colunas::importar(std::io::Cursor::new(bytes), self.delim as u8, &self.linguas, aba)?;
        } else {
            importar_celula_a_celula(std::io::Cursor::new(bytes), self.delim, aba)?;
        }
        Ok(Some(workbook))
    }
}

/// Separador fora do ASCII (só por quem chama a biblioteca; a interface
/// passa `,` ou `;`): o caminho célula a célula.
fn importar_celula_a_celula(
    leitor: impl std::io::BufRead,
    delim: char,
    aba: &mut feathersheet_core::planilha::sheet::Sheet,
) -> Result<(), String> {
    let mut linha = 0u32;
    let mut excedeu = false;
    let entregar = |lote: &mut Vec<Vec<String>>| {
        for campos in lote.drain(..) {
            if linha >= MAX_ROWS || campos.len() > MAX_COLS as usize {
                excedeu = true;
                continue;
            }
            for (coluna, valor) in campos.into_iter().enumerate() {
                if crate::csv_colunas::codigo_com_zero(valor.trim()) {
                    aba.set_cell_valor(linha, coluna as u32, feathersheet_core::Value::Text(valor.trim().to_owned()));
                } else if !valor.is_empty() {
                    aba.set_cell_raw(linha, coluna as u32, valor, None);
                }
            }
            linha += 1;
        }
    };
    feather_io::csv_lotes::dividir_csv_leitor(leitor, Some(delim), 512, entregar)
        .map_err(|e| feathersheet_core::trf!("Não consegui ler CSV/TSV UTF-8: {e}"))?;
    if excedeu {
        return Err(feathersheet_core::tr!("CSV/TSV excede os limites de linhas ou colunas da planilha").into());
    }
    Ok(())
}

/// Abre texto CSV/TSV UTF-8 em uma pasta colunar, sem converter valores para
/// uma tabela genérica: assim fórmulas, a engine de células e os formatos
/// nativos permanecem sob responsabilidade do FeatherSheet.
///
/// `tsv` força separador TAB; CSV detecta a partir da primeira linha.
/// A importação é transacional para o chamador: erro descarta a pasta local.
pub fn importar_csv_tsv(bytes: Vec<u8>, tsv: bool) -> Result<Workbook, String> {
    importar_csv_tsv_com_separador(bytes, tsv, None)
}

/// `None` detecta o arquivo; `Some` usa o separador escolhido na UI.
pub fn importar_csv_tsv_com_separador(
    bytes: Vec<u8>,
    tsv: bool,
    separador: Option<char>,
) -> Result<Workbook, String> {
    let conteudo = crate::csv_colunas::decodificar(bytes);
    let separador = if tsv {
        '\t'
    } else {
        escolher_separador(&conteudo, separador)
    };
    let mut workbook = Workbook::new();
    let aba = &mut workbook
        .aba_mut(0)
        .expect("Workbook::new cria a primeira aba")
        .sheet;
    let mut linha: u32 = 0;
    let mut excedeu = false;
    // A mesma amostra do caminho do disco decide a língua de cada coluna.
    let mut corte = conteudo.len().min(crate::csv_colunas::AMOSTRA_CSV);
    while !conteudo.is_char_boundary(corte) { corte -= 1; }
    let linguas = crate::csv_colunas::linguas_da_amostra(&conteudo[..corte], separador, corte < conteudo.len());

    // O parser comum retira BOM e entrega linhas completas mesmo quando
    // um campo citado contém CRLF. O motor nativo armazena só não vazios.
    dividir_csv_em_lotes(&conteudo, separador, LINHAS_POR_LOTE, |lote| {
        for campos in lote.drain(..) {
            if linha >= MAX_ROWS || campos.len() > MAX_COLS as usize {
                excedeu = true;
                continue;
            }
            for (coluna, valor) in campos.into_iter().enumerate() {
                if crate::csv_colunas::codigo_com_zero(valor.trim()) {
                    aba.set_cell_valor(linha, coluna as u32, feathersheet_core::Value::Text(valor.trim().to_owned()));
                } else if !valor.is_empty() {
                    let valor = crate::csv_colunas::sem_milhar_da_coluna(&valor, &linguas, coluna).unwrap_or(valor);
                    aba.set_cell_raw(linha, coluna as u32, valor, None);
                }
            }
            linha += 1;
        }
    });
    if excedeu {
        return Err(feathersheet_core::tr!("CSV/TSV excede os limites de linhas ou colunas da planilha").into());
    }
    Ok(workbook)
}

/// Escreve apenas a aba ativa, linha a linha, sem materializar uma matriz ou
/// um único String gigante. Fórmulas são exportadas pelo VALOR calculado,
/// como o texto exibido no TypeScript; não pelo texto "=..." da fórmula.
///
/// UTF-8 com BOM, como o "CSV UTF-8" do Excel. CSV usa vírgula; TSV usa TAB. Aspas, quebras de linha e o separador
/// recebem escape RFC 4180, válido também para o parser TSV da importação.
pub fn exportar_delimitado<W: std::io::Write>(
    workbook: &Workbook, indice: usize, tsv: bool, destino: &mut W,
) -> std::io::Result<()> {
    exportar_com_separador(workbook, indice, if tsv { '\t' } else { ',' }, destino)
}

/// Com `;` (o CSV do Excel em português) o número sai com vírgula decimal, para reabrir igual.
pub fn exportar_com_separador<W: std::io::Write>(
    workbook: &Workbook, indice: usize, separador: char, destino: &mut W,
) -> std::io::Result<()> {
    use feathersheet_core::Value;
    let sheet = &workbook.aba(indice).ok_or_else(|| std::io::Error::new(
        std::io::ErrorKind::NotFound, feathersheet_core::tr!("Aba para exportação não encontrada"),
    ))?.sheet;
    if sheet.is_empty() { return Ok(()); }
    // Sem o BOM o Excel lê o arquivo como ANSI e estraga os acentos.
    destino.write_all(b"\xEF\xBB\xBF")?;
    let utilizado = sheet.used_rect();
    let sep = [separador as u8];
    for linha in 0..=utilizado.r1 {
        for coluna in 0..=utilizado.c1 {
            if coluna > 0 { destino.write_all(&sep)?; }
            let valor = workbook.valor(indice, linha, coluna);
            // Número com formato escolhido (data, %, moeda): sai como a célula mostra, como o Excel
            // grava o CSV. Sem formato fica o número cru, que reabre igual.
            let estilo = matches!(valor, Value::Number(_)).then(|| sheet.estilo_resolvido(linha, coluna)).flatten()
                .filter(|e| e.format != feathersheet_core::celulas::style::NumberFormat::Auto || e.code.is_some());
            let celula = match valor {
                // O formato personalizado (`0000` do CEP) vale como na grade.
                Value::Number(n) if estilo.is_some() => feathersheet_core::celulas::style::format_value(&Value::Number(n), estilo.as_ref()),
                Value::Empty => String::new(),
                // A mesma escrita da tela (1e21, 1e-7), não a do Rust.
                Value::Number(v) if separador == ';' => feathersheet_core::celulas::number::to_js_string(v).replace('.', ","),
                Value::Number(v) => feathersheet_core::celulas::number::to_js_string(v),
                Value::Text(s) => s,
                Value::Bool(true) => "VERDADEIRO".to_owned(),
                Value::Bool(false) => "FALSO".to_owned(),
                Value::Error(e) => e.to_string(),
            };
            crate::csv::escrever_campo(destino, &celula, separador)?;
        }
        // Quebra de linha igual à exportação TypeScript.
        if linha < utilizado.r1 { destino.write_all(b"\n")?; }
    }
    Ok(())
}

/// O separador do CSV que já está em `path` (pelo começo do arquivo), se houver.
fn separador_do_arquivo(path: &std::path::Path) -> Option<char> {
    use std::io::Read;
    let mut inicio = Vec::with_capacity(64 * 1024);
    std::fs::File::open(path).ok()?.take(64 * 1024).read_to_end(&mut inicio).ok()?;
    if inicio.is_empty() { return None; }
    // Só separador de verdade: com um título na 1ª linha o detector responde "sem separador" (`\0`).
    Some(escolher_separador(&texto_de_bytes(inicio), None)).filter(|c| matches!(c, ',' | ';' | '\t'))
}

/// Gravação atômica em streaming: não altera o .fshz aberto e preserva
/// o destino anterior caso ocorra qualquer erro de exportação.
pub fn gravar_csv_tsv(
    workbook: &Workbook, indice: usize, path: &std::path::Path, tsv: bool,
) -> std::io::Result<()> {
    use std::io::{BufWriter, Write};
    // Regravar um CSV que já existe mantém o separador dele (o `;` não vira `,`).
    let separador = if tsv { '\t' } else { separador_do_arquivo(path).unwrap_or(',') };
    crate::arquivo::gravar_atomico_com(path, |arquivo| {
        let mut escrita = BufWriter::with_capacity(64 * 1024, arquivo);
        exportar_com_separador(workbook, indice, separador, &mut escrita)?;
        escrita.flush()
    })
}


/// Texto de bytes de fora (página da web, arquivo) em UTF-8: aceita UTF-16
/// com BOM e cai para Windows-1252 quando não é UTF-8, como o CSV.
pub fn texto_de_bytes(bytes: Vec<u8>) -> String {
    crate::csv_colunas::decodificar(bytes)
}

#[cfg(test)]
mod testes {

    /// #172: a prévia lê só o começo e conta as linhas do arquivo inteiro.
    #[test]
    fn previa_le_o_comeco_e_conta_o_resto() {
        let dir = std::env::temp_dir().join(format!("csv_previa_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for final_ in ["\n", ""] {
            let caminho = dir.join("p.csv");
            let mut texto = String::from("Nome;Valor\n");
            for n in 1..=5000 { texto.push_str(&format!("item {n};{n},5\n")); }
            texto.pop();
            texto.push_str(final_);
            std::fs::write(&caminho, texto).unwrap();
            let (wb, total) = importar_csv_tsv_previa(&caminho, false, 1001).unwrap();
            assert_eq!(total, 5001, "fim {final_:?}");
            assert_eq!(wb.aba(0).unwrap().sheet.used_rect().r1, 1000);
            assert_eq!(wb.valor(0, 1000, 0), feathersheet_core::Value::Text("item 1000".into()));
            assert_eq!(wb.valor(0, 1000, 1), feathersheet_core::Value::Number(1000.5));
        }
        // Quebra dentro de aspas no registro do corte e depois dele: não corta nem conta a mais.
        let caminho = dir.join("aspas.csv");
        let mut texto = String::from("Nome;Valor\n");
        for n in 1..=5000 {
            if n == 1000 || n == 3000 { texto.push_str(&format!("\"linha\num {n}\";{n}\n")); } else { texto.push_str(&format!("item {n};{n}\n")); }
        }
        std::fs::write(&caminho, texto).unwrap();
        let (wb, total) = importar_csv_tsv_previa(&caminho, false, 1001).unwrap();
        assert_eq!(total, 5001);
        assert_eq!(wb.aba(0).unwrap().sheet.used_rect().r1, 1000);
        assert_eq!(wb.valor(0, 1000, 0), feathersheet_core::Value::Text("linha\num 1000".into()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// #172: lido aos pedaços, o CSV dá as mesmas células que a importação inteira, e o corte
    /// não parte campo entre aspas com quebra de linha.
    #[test]
    fn em_lotes_igual_a_importacao_inteira() {
        let dir = std::env::temp_dir().join(format!("csv_lotes_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let caminho = dir.join("l.csv");
        let mut texto = String::from("Nome;Valor;Obs\n");
        for n in 1..=250 { texto.push_str(&format!("item {n};{n},5;{}\n", if n % 7 == 0 { "\"linha 1\nlinha 2\"" } else { "0123" })); }
        std::fs::write(&caminho, &texto).unwrap();
        let inteira = importar_csv_tsv_arquivo(&caminho, false, None).unwrap();
        let mut lotes = CsvEmLotes::abrir(&caminho, false, 40).unwrap();
        let mut r = 0u32;
        let mut pedacos = 0;
        while let Some(wb) = lotes.proximo().unwrap() {
            pedacos += 1;
            let n = wb.aba(0).unwrap().sheet.used_rect().r1;
            for i in 0..=n {
                for c in 0..3 { assert_eq!(wb.valor(0, i, c), inteira.valor(0, r + i, c), "linha {} coluna {c}", r + i); }
            }
            r += n + 1;
        }
        assert_eq!((r, pedacos), (251, 7));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn formato_personalizado_sai_no_csv_como_na_grade() {
        use feathersheet_core::celulas::estilo_parcial::{Campo, EstiloParcial};
        let mut wb = Workbook::new();
        let mut cep = EstiloParcial::new();
        cep.insert("numFmt".into(), Campo::Texto("0000".into()));
        let s = &mut wb.aba_mut(0).unwrap().sheet;
        let i = s.registrar_parcial(cep).unwrap();
        s.set_cell_raw(0, 0, "7".into(), Some(i));
        let mut out = Vec::new();
        exportar_delimitado(&wb, 0, false, &mut out).unwrap();
        assert_eq!(String::from_utf8(out).unwrap().trim_start_matches('\u{feff}'), "0007");
    }

    #[test]
    fn csv_grava_data_e_porcento_como_a_celula_mostra() {
        let mut w = feathersheet_core::planilha::workbook::Workbook::new();
        w.escrever_celula(0, 0, 0, "01/11/2026".into());
        w.escrever_celula(0, 0, 1, "15%".into());
        w.escrever_celula(0, 0, 2, "1250,5".into());
        let mut saida = Vec::new();
        super::exportar_com_separador(&w, 0, ';', &mut saida).unwrap();
        let texto = String::from_utf8(saida).unwrap();
        assert!(texto.contains("01/11/2026") && texto.contains("15,00%"), "{texto}");
        // Sem formato escolhido, o número cru (reabre igual).
        assert!(texto.contains("1250,5"), "{texto}");
    }

    use super::*;

    #[test]
    fn csv_com_bom_locale_e_aspas_multilinha_vira_pasta_colunar() {
        let dados = "\u{feff}Nome;Valor;Observação\r\nJoão;1.234,56;\"Primeira\r\nSegunda\"\r\nAna;-0,25;\"\"\r\n";
        let pasta = importar_csv_tsv(dados.as_bytes().to_vec(), false).unwrap();
        let aba = &pasta.aba(0).unwrap().sheet;
        assert_eq!(aba.get_raw(0, 0), "Nome");
        assert_eq!(aba.get_raw(1, 0), "João");
        // O motor normaliza a representação textual dos números importados.
        assert_eq!(
            aba.get_value(1, 1),
            feathersheet_core::Value::Number(1234.56)
        );
        assert_eq!(aba.get_raw(1, 2), "Primeira\r\nSegunda");
        assert_eq!(aba.get_value(2, 1), feathersheet_core::Value::Number(-0.25));
        assert_eq!(aba.get_raw(2, 2), "");
    }

    #[test]
    #[allow(clippy::approx_constant)] // 3.14 e 3.142 são números digitados, não o π
    fn csv_le_cada_coluna_pelo_decimal_que_ela_mostra() {
        use feathersheet_core::Value;
        // Coluna A: formato americano (ponto decimal, vírgula de milhar entre aspas).
        // Coluna B: formato brasileiro. Coluna C: sem sinal, lida como sempre foi.
        let dados = "a,b,c\n\"12,345\",\"3,14\",\"1,234\"\n3.14,1.234,5\n\"$1,234.50\",\"1.234,56\",1.234\n";
        let caminho = std::env::temp_dir().join(format!("fs-csv-decimal-{}.csv", std::process::id()));
        std::fs::write(&caminho, dados).unwrap();
        let disco = importar_csv_tsv_arquivo(&caminho, false, None).unwrap();
        std::fs::remove_file(&caminho).ok();
        let memoria = importar_csv_tsv(dados.as_bytes().to_vec(), false).unwrap();
        for pasta in [&disco, &memoria] {
            let aba = &pasta.aba(0).unwrap().sheet;
            let lido: Vec<Value> = (1..4).flat_map(|r| (0..3).map(move |c| (r, c))).map(|(r, c)| aba.get_value(r, c)).collect();
            let esperado = [12345.0, 3.14, 1.234, 3.14, 1234.0, 5.0, 1234.5, 1234.56, 1.234].map(Value::Number);
            assert_eq!(lido, esperado);
        }
    }

    #[test]
    fn tsv_forca_tab_e_preserva_formulas_sem_trocar_engine() {
        let pasta = importar_csv_tsv(b"5\t=A1*2\n8\t=A2*2".to_vec(), true).unwrap();
        let aba = &pasta.aba(0).unwrap().sheet;
        assert_eq!(aba.get_raw(0, 1), "=A1*2");
        assert_eq!(aba.get_raw(1, 1), "=A2*2");
        assert_eq!(aba.get_raw(1, 0), "8");
    }

    #[test]
    fn csv_multiplos_lotes_mantem_linha_absoluta() {
        let mut dados = String::from("ID;Nome\n");
        for i in 0..(LINHAS_POR_LOTE + 3) {
            dados.push_str(&format!("{i};linha{i}\n"));
        }
        let pasta = importar_csv_tsv(dados.into_bytes(), false).unwrap();
        let aba = &pasta.aba(0).unwrap().sheet;
        assert_eq!(aba.get_raw(1, 0), "0");
        assert_eq!(
            aba.get_raw(LINHAS_POR_LOTE as u32, 1),
            format!("linha{}", LINHAS_POR_LOTE - 1)
        );
        assert_eq!(
            aba.get_raw((LINHAS_POR_LOTE + 3) as u32, 1),
            format!("linha{}", LINHAS_POR_LOTE + 2)
        );
    }

    #[test]
    fn substituto_do_worker_importa_mais_de_dez_mil_linhas_com_aspas_multilinha() {
        // O worker TS cortava por quebras físicas e já não tinha seu
        // import delimited.ts. O caminho de arquivo Rust não pode fazer isso.
        let caminho=std::env::temp_dir().join(format!(
            "feathersheet-csv-worker-{}.csv",std::process::id()
        ));
        let mut dados=String::from("\u{feff}Código;Descrição;Estado\r\n");
        for i in 0..10_019 {
            let descricao=if i==9_999 {
                "\"linha\r\nseguinte; ç\""
            } else { "normal" };
            dados.push_str(&format!("{i};{descricao};ok\r\n"));
        }
        std::fs::write(&caminho,&dados).unwrap();
        let disco=importar_csv_tsv_arquivo(&caminho,false,None).unwrap();
        let buffer=importar_csv_tsv(dados.into_bytes(),false).unwrap();
        let a=&disco.aba(0).unwrap().sheet;
        let b=&buffer.aba(0).unwrap().sheet;
        assert_eq!(a.get_raw(0,0),"Código");
        assert_eq!(a.get_raw(10_000,1),"linha\r\nseguinte; ç");
        assert_eq!(a.get_raw(10_019,0),"10018");
        assert_eq!(a.max_row,b.max_row);
        for r in [0,1,9_999,10_000,10_001,10_019] {
            for c in 0..3 {
                assert_eq!(a.get_raw(r,c),b.get_raw(r,c),"linha {r}, coluna {c}");
            }
        }
        std::fs::remove_file(&caminho).unwrap();
    }

    #[test]
    fn arquivo_incremental_equivale_a_importacao_inteira() {
        let caminho =
            std::env::temp_dir().join(format!("feathersheet-csv-fluxo-{}.csv", std::process::id()));
        let mut texto = String::from("\u{feff}Nome;Valor;Fórmula;Nota\r\n");
        for i in 0..1030 {
            texto.push_str(&format!(
                "João{i};1.234,56;=B{}*2;\"ação\r\nç;\"\"fim\"\"\"\r\n",
                i + 2
            ));
        }
        std::fs::write(&caminho, &texto).unwrap();
        for separador in [None, Some(';'), Some(',')] {
            let antiga =
                importar_csv_tsv_com_separador(texto.as_bytes().to_vec(), false, separador)
                    .unwrap();
            let nova = importar_csv_tsv_arquivo(&caminho, false, separador).unwrap();
            let a = &antiga.aba(0).unwrap().sheet;
            let b = &nova.aba(0).unwrap().sheet;
            assert_eq!((a.max_row, a.max_col), (b.max_row, b.max_col));
            for r in 0..=a.max_row {
                for c in 0..=a.max_col {
                    assert_eq!(a.get_raw(r, c), b.get_raw(r, c));
                }
            }
        }
        std::fs::write(&caminho, "ação\t2\r\nç\t3").unwrap();
        let tsv = importar_csv_tsv_arquivo(&caminho, true, Some(';')).unwrap();
        assert_eq!(tsv.aba(0).unwrap().sheet.get_raw(1, 1), "3");
        std::fs::write(&caminho, [b'a', b';', 0xe9]).unwrap();
        let ansi = importar_csv_tsv_arquivo(&caminho, false, None).unwrap();
        assert_eq!(ansi.aba(0).unwrap().sheet.get_raw(0, 1), "é");
        std::fs::remove_file(caminho).unwrap();
    }

    #[test]
    fn csv_que_nao_e_utf8_e_lido_como_windows_1252() {
        let pasta = importar_csv_tsv(vec![b'A', b',', 0xC9], false).unwrap();
        assert_eq!(pasta.aba(0).unwrap().sheet.get_raw(0, 1), "É");
    }

    #[test]
    fn formatos_nativos_continuam_com_codecs_originais() {
        let mut wb = Workbook::new();
        wb.escrever_celula(0, 0, 0, "9".into());
        wb.escrever_celula(0, 0, 1, "=A1*2".into());

        // O parser CSV não participa do FSHZ: fórmulas e formato colunar
        // devem continuar sendo persistidos pelo codec nativo.
        let fshz = crate::da_workbook::pasta_gravar_bytes(&wb, 0).unwrap();
        let lida = crate::fshz_read::ler_fshz(&fshz).unwrap();
        let volta = crate::para_workbook::para_workbook(&lida);
        assert_eq!(volta.aba(0).unwrap().sheet.get_raw(0, 1), "=A1*2");

        // O caminho XLSX também continua usando o gravador/leitor próprios.
        let xlsx = crate::xlsx_write::gerar_xlsx(&wb).unwrap();
        let json = crate::xlsx_read::ler_xlsx_bytes(xlsx).unwrap();
        assert_eq!(json["sheets"][0]["name"], "Planilha1");
        assert_eq!(json["sheets"][0]["cells"]["0"]["raw"], "9");
    }

    #[test]
    fn csv_escapa_aspas_virgulas_linhas_e_valores_de_formula() {
        let mut livro = Workbook::new();
        livro.escrever_celula(0, 0, 0, "Nome".into());
        livro.escrever_celula(0, 0, 1, "Observação".into());
        livro.escrever_celula(0, 1, 0, "João".into());
        livro.escrever_celula(0, 1, 1, "Com, vírgula e \"aspas\"".into());
        livro.escrever_celula(0, 2, 0, "2".into());
        livro.escrever_celula(0, 2, 1, "=A3*10".into());
        livro.escrever_celula(0, 3, 0, "Ana\nSilva".into());
        let mut bytes = Vec::new();
        exportar_delimitado(&livro, 0, false, &mut bytes).unwrap();
        let texto = String::from_utf8(bytes).unwrap();
        assert_eq!(texto,
            "\u{feff}Nome,Observação\nJoão,\"Com, vírgula e \"\"aspas\"\"\"\n2,20\n\"Ana\nSilva\",");
        // A exportação não altera a fórmula original.
        assert_eq!(livro.aba(0).unwrap().sheet.get_raw(2, 1), "=A3*10");
    }

    #[test]
    fn tsv_cita_tab_sem_corromper_aspas_ou_quebras() {
        let mut livro = Workbook::new();
        livro.escrever_celula(0, 0, 0, "A\tB".into());
        livro.escrever_celula(0, 0, 1, "Sim".into());
        let mut bytes = Vec::new();
        exportar_delimitado(&livro, 0, true, &mut bytes).unwrap();
        assert_eq!(String::from_utf8(bytes).unwrap(), "\u{feff}\"A\tB\"\tSim");
    }

    #[test]
    fn csv_aba_vazia_e_aba_inexistente() {
        let livro=Workbook::new();
        let mut bytes=Vec::new();
        exportar_delimitado(&livro,0,false,&mut bytes).unwrap();
        assert!(bytes.is_empty());
        assert_eq!(exportar_delimitado(&livro,42,false,&mut bytes)
            .unwrap_err().kind(),std::io::ErrorKind::NotFound);
    }

    #[test]
    fn escrita_atomica_csv_e_tsv_preserva_workbook() {
        use std::sync::atomic::{AtomicU64,Ordering};
        static SEQ:AtomicU64=AtomicU64::new(0);
        let dir=std::env::temp_dir().join(format!(
            "csv-workbook-{}-{}",std::process::id(),SEQ.fetch_add(1,Ordering::Relaxed)
        ));
        std::fs::create_dir(&dir).unwrap();
        let path=dir.join("arquivo.csv");
        let mut workbook=Workbook::new();
        workbook.escrever_celula(0,0,0,"Nome".into());
        workbook.escrever_celula(0,1,0,"Ana".into());
        gravar_csv_tsv(&workbook,0,&path,false).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(),"\u{feff}Nome\nAna");
        gravar_csv_tsv(&workbook,0,&path,true).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(),"\u{feff}Nome\nAna");
        assert_eq!(workbook.aba(0).unwrap().sheet.get_raw(1,0),"Ana");
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(),1);
        std::fs::remove_file(path).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn regravar_csv_com_ponto_e_virgula_mantem_o_separador() {
        let dir = std::env::temp_dir().join(format!("fs-csv-sep-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("br.csv");
        std::fs::write(&path, "nome;valor\nCaneta;1,5\n").unwrap();
        let livro = importar_csv_tsv(std::fs::read(&path).unwrap(), false).unwrap();
        gravar_csv_tsv(&livro, 0, &path, false).unwrap();
        let texto = String::from_utf8(std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(texto.trim_start_matches('\u{feff}'), "nome;valor\nCaneta;1,5");
        // Título na primeira linha: não pode virar separador `\0`.
        std::fs::write(&path, "Relatório de vendas\nnome,valor\nCaneta,2\n").unwrap();
        gravar_csv_tsv(&livro, 0, &path, false).unwrap();
        assert!(!std::fs::read(&path).unwrap().contains(&0u8));
        // Arquivo novo continua com vírgula e ponto.
        let novo = dir.join("novo.csv");
        gravar_csv_tsv(&livro, 0, &novo, false).unwrap();
        assert!(String::from_utf8(std::fs::read(&novo).unwrap()).unwrap().ends_with("Caneta,1.5"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
