//! Leitor em fluxo do bloco Arrow IPC (formato de arquivo) de uma aba do
//! `.fshz`: lê mensagem a mensagem direto do gzip e põe cada buffer na sua
//! coluna, sem guardar o bloco nem as tabelas Arrow.
//!
//! Antes (até 17/10/2026) a abertura guardava o bloco inteiro descomprimido,
//! decodificava em `RecordBatch` (outra cópia) e só então copiava cada coluna
//! para um vetor (a terceira): o `2026_03.fshz`, 13,7 milhões de linhas que
//! ocupam 4,4 GB abertas, batia 13–14 GB de pico. Aqui o pico é o das colunas
//! mais um buffer de cada vez — inclusive nos arquivos da v0.1.0, que gravavam
//! a aba num lote só.
//!
//! Só o que o gravador do `.fshz` produz: campos `Float64` e `Int32`, sem
//! compressão de buffer nem dicionário Arrow. Outra coisa é recusada.
use std::collections::HashMap;
use std::io::Read;

use arrow::ipc::{root_as_message, MessageHeader, Type};
use feathersheet_core::planilha::column_store::{ChunkedColumn, Valor, CHUNK_MASK, CHUNK_SHIFT, CHUNK_SIZE};

/// Uma coluna lida: valores (posição sem dado fica 0) e máscara de presença
/// (1 bit por linha, menos significativo primeiro).
pub(crate) enum ColunaArrow {
    Float(Vec<f64>, Vec<u8>),
    Int(Vec<i32>, Vec<u8>),
    /// Coluna de números montada em blocos já compactados (ver [`Plano`]).
    NumBlocos(Montador<f64>),
    /// Coluna de texto em blocos compactados, com os ids já do pool da aba.
    TxtBlocos(Montador<i32>, Vec<i32>),
}

/// O que fazer com um campo ao ler: sem plano, a coluna vem inteira em vetor;
/// com plano, em blocos de `CHUNK_SIZE` linhas compactados assim que ficam
/// prontos, e o pico da abertura fica perto do tamanho final (só um bloco cru
/// por coluna de cada vez).
pub(crate) enum Plano {
    Num,
    /// Posição no dicionário do arquivo → id no pool da aba (`< 0`: célula vazia).
    Txt(Vec<i32>),
}

/// Monta uma `ChunkedColumn` bloco a bloco, linhas em ordem crescente.
pub(crate) struct Montador<T: Valor> {
    pub(crate) coluna: ChunkedColumn<T>,
    idx: usize,
    valores: Vec<T>,
    mascara: Vec<u8>,
    sujo: bool,
}

impl<T: Valor> Montador<T> {
    fn novo() -> Self {
        Self { coluna: ChunkedColumn::new(), idx: 0, valores: vec![T::default(); CHUNK_SIZE], mascara: vec![0; CHUNK_SIZE >> 3], sujo: false }
    }

    fn por(&mut self, linha: usize, v: T) {
        let idx = linha >> CHUNK_SHIFT;
        if idx != self.idx {
            self.fechar();
            self.idx = idx;
        }
        let o = linha & CHUNK_MASK as usize;
        self.valores[o] = v;
        self.mascara[o >> 3] |= 1 << (o & 7);
        self.sujo = true;
    }

    fn fechar(&mut self) {
        if !self.sujo { return; }
        let valores = std::mem::replace(&mut self.valores, vec![T::default(); CHUNK_SIZE]);
        let mascara = std::mem::replace(&mut self.mascara, vec![0; CHUNK_SIZE >> 3]);
        self.coluna.colocar_bloco(self.idx, valores.into_boxed_slice(), mascara.into_boxed_slice());
        self.coluna.compactar_bloco(self.idx);
        self.sujo = false;
    }
}

/// Lê `n` bytes sem reservar o tamanho declarado de antemão: um arquivo
/// forjado pode dizer gigabytes e trazer meia dúzia de bytes.
/// Teto de células (campos × linhas) que um `.fshz` pode declarar: ~8 GB de números.
pub(crate) const MAX_CELULAS_DECLARADAS: u64 = 1_000_000_000;

fn ler_exato<R: Read>(r: &mut std::io::Take<R>, n: usize) -> Result<Vec<u8>, String> {
    if n as u64 > r.limit() {
        return Err("Bloco Arrow truncado".into());
    }
    let mut v = Vec::new();
    r.by_ref().take(n as u64).read_to_end(&mut v).map_err(|e| format!("Bloco Arrow truncado: {e}"))?;
    if v.len() != n {
        return Err("Bloco Arrow truncado".into());
    }
    Ok(v)
}

fn pular<R: Read>(r: &mut R, n: u64) -> Result<(), String> {
    let pulados = std::io::copy(&mut r.by_ref().take(n), &mut std::io::sink()).map_err(|e| e.to_string())?;
    if pulados != n {
        return Err("Bloco Arrow truncado".into());
    }
    Ok(())
}

/// Lê os `len` bytes do bloco Arrow da aba em `origem` e devolve as colunas
/// pelo nome do campo, cada uma com `linhas` posições.
pub(crate) fn ler_colunas<R: Read>(origem: R, len: usize, linhas: u32) -> Result<HashMap<String, ColunaArrow>, String> {
    ler_colunas_com_plano(origem, len, linhas, HashMap::new())
}

/// Maior lote que a leitura por lote aceita (o gravador de hoje grava de 64 mil a 4 milhões de
/// linhas por lote, conforme o número de colunas).
pub(crate) const MAX_LINHAS_POR_LOTE: usize = 262_144;
/// O erro de [`ler_lotes`] para lote grande demais: quem chama abre inteiro.
pub(crate) const LOTE_GRANDE: &str = "lote grande demais para ler por lote";

/// [`ler_colunas`] com um [`Plano`] por nome de campo; campo sem plano vem em vetor.
pub(crate) fn ler_colunas_com_plano<R: Read>(origem: R, len: usize, linhas: u32, planos: HashMap<String, Plano>) -> Result<HashMap<String, ColunaArrow>, String> {
    ler_colunas_e_lotes(origem, len, linhas, planos, None)
}

/// Uma coluna por campo para cada `RecordBatch` do bloco, entregue a `emitir(linha0, colunas)`
/// assim que o lote é lido (as linhas do lote começam em 0): a carga do FeatherQuery (#172)
/// lê o arquivo sem a aba inteira na memória.
pub(crate) fn ler_lotes<R: Read>(origem: R, len: usize, linhas: u32,
    emitir: &mut dyn FnMut(usize, HashMap<String, ColunaArrow>) -> Result<(), String>) -> Result<(), String> {
    ler_colunas_e_lotes(origem, len, linhas, HashMap::new(), Some(emitir)).map(|_| ())
}

fn ler_colunas_e_lotes<R: Read>(origem: R, len: usize, linhas: u32, mut planos: HashMap<String, Plano>,
    mut por_lote: Option<&mut dyn FnMut(usize, HashMap<String, ColunaArrow>) -> Result<(), String>>) -> Result<HashMap<String, ColunaArrow>, String> {
    if linhas > feathersheet_core::MAX_ROWS {
        return Err(feathersheet_core::trf!("Aba com {linhas} linhas passa do limite da planilha"));
    }
    let linhas = linhas as usize;
    let mut r = origem.take(len as u64);
    let magico = ler_exato(&mut r, 6)?;
    if magico != b"ARROW1" {
        return Err(feathersheet_core::tr!("Bloco Arrow sem assinatura").into());
    }
    // Depois da assinatura vêm zeros até o alinhamento (8 ou 64 bytes,
    // conforme a versão do arrow que gravou); a primeira mensagem começa no
    // primeiro byte diferente de zero (o 0xFF da continuação).
    let mut primeiro = [0u8; 1];
    let mut zeros = 0;
    loop {
        r.read_exact(&mut primeiro).map_err(|e| format!("Bloco Arrow truncado: {e}"))?;
        if primeiro[0] != 0 { break; }
        zeros += 1;
        if zeros > 64 { return Err(feathersheet_core::tr!("Bloco Arrow sem mensagens").into()); }
    }
    let mut adiantado = Some(primeiro[0]);
    let mut nomes: Vec<String> = Vec::new();
    let mut colunas: Vec<ColunaArrow> = Vec::new();
    // Por lote: os tipos dos campos, para montar as colunas de cada lote.
    let mut campos: Vec<(bool, bool, String)> = Vec::new();
    let mut linha0 = 0usize;
    loop {
        let mut quatro = [0u8; 4];
        match adiantado.take() {
            Some(b) => {
                quatro[0] = b;
                r.read_exact(&mut quatro[1..]).map_err(|e| format!("Bloco Arrow truncado: {e}"))?;
            }
            None => r.read_exact(&mut quatro).map_err(|e| format!("Bloco Arrow truncado: {e}"))?,
        }
        let mut tamanho = i32::from_le_bytes(quatro);
        let continuacao = tamanho == -1;
        if continuacao {
            r.read_exact(&mut quatro).map_err(|e| format!("Bloco Arrow truncado: {e}"))?;
            tamanho = i32::from_le_bytes(quatro);
        }
        // Fim do fluxo; depois dele vem só o rodapé do formato de arquivo.
        if tamanho <= 0 {
            break;
        }
        let meta = ler_exato(&mut r, tamanho as usize)?;
        let msg = root_as_message(&meta).map_err(|e| feathersheet_core::trf!("Mensagem Arrow inválida: {e}"))?;
        let corpo = u64::try_from(msg.bodyLength()).map_err(|_| feathersheet_core::tr!("Corpo Arrow inválido"))?;
        match msg.header_type() {
            MessageHeader::Schema => {
                let esquema = msg.header_as_schema().ok_or_else(|| feathersheet_core::tr!("Esquema Arrow inválido"))?;
                let mut alocadas = 0u64;
                for campo in esquema.fields().into_iter().flatten() {
                    let nome = campo.name().unwrap_or_default().to_owned();
                    // Linhas e campos vêm do arquivo: um `.fshz` de 100 KB declarando 100 milhões de
                    // linhas em mil campos pedia ~800 GB (no Windows, o programa fechava).
                    if !planos.contains_key(&nome) {
                        alocadas += linhas as u64;
                        if alocadas > MAX_CELULAS_DECLARADAS {
                            return Err(feathersheet_core::trf!("O arquivo declara células demais ({} campos × {linhas} linhas).", colunas.len() + 1));
                        }
                    }
                    let int32 = campo.type_type() == Type::Int && campo.type_as_int().is_some_and(|i| i.bitWidth() == 32);
                    campos.push((campo.type_type() == Type::FloatingPoint, int32, format!("{:?}", campo.type_type())));
                    if por_lote.is_some() { nomes.push(nome); continue; }
                    colunas.push(coluna_do_campo(&nome, campo.type_type() == Type::FloatingPoint, int32, &format!("{:?}", campo.type_type()), &mut planos, linhas)?);
                    nomes.push(nome);
                }
                pular(&mut r, corpo)?;
            }
            // O apache-arrow do app antigo (TypeScript) grava o esquema só no rodapé: o lote chega antes
            // dele. Remonta o bloco na memória (arquivos dessa época são pequenos) e lê pelo rodapé.
            MessageHeader::RecordBatch if nomes.is_empty() && por_lote.is_some() => {
                return Err(feathersheet_core::tr!("Bloco Arrow sem esquema no começo").into());
            }
            MessageHeader::RecordBatch if nomes.is_empty() => {
                let mut bloco = b"ARROW1".to_vec();
                bloco.resize(6 + zeros, 0);
                if continuacao { bloco.extend_from_slice(&[0xff; 4]); }
                bloco.extend_from_slice(&tamanho.to_le_bytes());
                bloco.extend_from_slice(&meta);
                r.read_to_end(&mut bloco).map_err(|e| format!("Bloco Arrow truncado: {e}"))?;
                return ler_pelo_rodape(bloco, linhas, planos);
            }
            MessageHeader::RecordBatch => {
                let lote = msg.header_as_record_batch().ok_or_else(|| feathersheet_core::tr!("Lote Arrow inválido"))?;
                if lote.compression().is_some() {
                    return Err(feathersheet_core::tr!("Lote Arrow comprimido não é do .fshz").into());
                }
                let n = usize::try_from(lote.length()).map_err(|_| feathersheet_core::tr!("Lote Arrow inválido"))?;
                // Por lote: colunas do tamanho do lote, a partir da linha 0. Lote grande demais
                // (arquivo gravado antes dos lotes de 64 mil linhas) pesaria mais que abrir inteiro.
                if por_lote.is_some() && n > MAX_LINHAS_POR_LOTE {
                    return Err(LOTE_GRANDE.into());
                }
                let (base, teto) = if por_lote.is_some() {
                    colunas = nomes.iter().zip(&campos)
                        .map(|(nome, (float, int32, outro))| coluna_do_campo(nome, *float, *int32, outro, &mut planos, n))
                        .collect::<Result<_, _>>()?;
                    (0, n)
                } else { (linha0, linhas) };
                // Lote inteiro depois das linhas pedidas (a prévia do FeatherQuery): só descomprime.
                if por_lote.is_none() && linha0 >= linhas {
                    pular(&mut r, corpo)?;
                    linha0 += n;
                    continue;
                }
                let nos = lote.nodes().ok_or_else(|| feathersheet_core::tr!("Lote Arrow sem campos"))?;
                let buffers = lote.buffers().ok_or_else(|| feathersheet_core::tr!("Lote Arrow sem buffers"))?;
                if nos.len() != colunas.len() || buffers.len() != 2 * colunas.len() {
                    return Err(feathersheet_core::tr!("Lote Arrow não bate com o esquema").into());
                }
                let mut pos = 0u64;
                for (i, coluna) in colunas.iter_mut().enumerate() {
                    let (validade, valores) = (buffers.get(2 * i), buffers.get(2 * i + 1));
                    let nulos = nos.get(i).null_count();
                    // A máscara do lote (vazia = todas presentes).
                    let inicio = u64::try_from(validade.offset()).map_err(|_| feathersheet_core::tr!("Buffer Arrow inválido"))?;
                    pular(&mut r, inicio.checked_sub(pos).ok_or_else(|| feathersheet_core::tr!("Buffers Arrow fora de ordem"))?)?;
                    let bits = ler_exato(&mut r, usize::try_from(validade.length()).map_err(|_| feathersheet_core::tr!("Buffer Arrow inválido"))?)?;
                    pos = inicio + bits.len() as u64;
                    if bits.is_empty() && nulos > 0 {
                        return Err(feathersheet_core::tr!("Lote Arrow com nulos sem máscara").into());
                    }
                    let presente = |k: usize| bits.is_empty() || bits.get(k >> 3).is_some_and(|b| b & (1 << (k & 7)) != 0);
                    let inicio = u64::try_from(valores.offset()).map_err(|_| feathersheet_core::tr!("Buffer Arrow inválido"))?;
                    pular(&mut r, inicio.checked_sub(pos).ok_or_else(|| feathersheet_core::tr!("Buffers Arrow fora de ordem"))?)?;
                    let largura = match coluna { ColunaArrow::Float(..) | ColunaArrow::NumBlocos(..) => 8, ColunaArrow::Int(..) | ColunaArrow::TxtBlocos(..) => 4 };
                    let total = usize::try_from(valores.length()).map_err(|_| feathersheet_core::tr!("Buffer Arrow inválido"))?;
                    let tamanho_do_lote = n.checked_mul(largura).ok_or_else(|| feathersheet_core::tr!("Lote Arrow inválido"))?;
                    if total < tamanho_do_lote {
                        return Err(feathersheet_core::tr!("Buffer Arrow menor que o lote").into());
                    }
                    // Os valores em pedaços de 1 MB, direto para a coluna.
                    let mut pedaco = vec![0u8; (1 << 20) / largura * largura];
                    let mut k = 0usize;
                    let mut lidos = 0usize;
                    while lidos < tamanho_do_lote {
                        let quer = pedaco.len().min(tamanho_do_lote - lidos);
                        r.read_exact(&mut pedaco[..quer]).map_err(|e| format!("Bloco Arrow truncado: {e}"))?;
                        for bytes in pedaco[..quer].chunks_exact(largura) {
                            let linha = base + k;
                            if linha < teto && presente(k) {
                                match coluna {
                                    ColunaArrow::Float(v, m) => {
                                        v[linha] = f64::from_le_bytes(bytes.try_into().expect("8 bytes"));
                                        m[linha >> 3] |= 1 << (linha & 7);
                                    }
                                    ColunaArrow::Int(v, m) => {
                                        v[linha] = i32::from_le_bytes(bytes.try_into().expect("4 bytes"));
                                        m[linha >> 3] |= 1 << (linha & 7);
                                    }
                                    ColunaArrow::NumBlocos(m) => m.por(linha, f64::from_le_bytes(bytes.try_into().expect("8 bytes"))),
                                    ColunaArrow::TxtBlocos(m, mapa) => {
                                        let i = i32::from_le_bytes(bytes.try_into().expect("4 bytes"));
                                        // Fora do dicionário, texto vazio ou pool cheio: célula vazia.
                                        if let Some(&id) = usize::try_from(i).ok().and_then(|i| mapa.get(i)) {
                                            if id >= 0 { m.por(linha, id); }
                                        }
                                    }
                                }
                            }
                            k += 1;
                        }
                        lidos += quer;
                    }
                    pular(&mut r, (total - lidos) as u64)?;
                    pos = inicio + total as u64;
                }
                pular(&mut r, corpo.checked_sub(pos).ok_or_else(|| feathersheet_core::tr!("Corpo Arrow menor que os buffers"))?)?;
                if let Some(emitir) = por_lote.as_mut() {
                    emitir(linha0, nomes.iter().cloned().zip(std::mem::take(&mut colunas)).collect())?;
                }
                linha0 += n;
            }
            _ => pular(&mut r, corpo)?,
        }
    }
    // O rodapé do formato de arquivo: não serve para ler em sequência.
    let resto = r.limit();
    pular(&mut r, resto)?;
    for coluna in &mut colunas {
        match coluna {
            ColunaArrow::NumBlocos(m) => m.fechar(),
            ColunaArrow::TxtBlocos(m, _) => m.fechar(),
            _ => {}
        }
    }
    Ok(nomes.into_iter().zip(colunas).collect())
}

/// A coluna vazia de um campo do esquema, conforme o tipo e o [`Plano`].
fn coluna_do_campo(nome: &str, float: bool, int32: bool, outro: &str, planos: &mut HashMap<String, Plano>, linhas: usize) -> Result<ColunaArrow, String> {
    Ok(match (planos.remove(nome), float, int32) {
        (Some(Plano::Num), true, _) => ColunaArrow::NumBlocos(Montador::novo()),
        (Some(Plano::Txt(mapa)), _, true) => ColunaArrow::TxtBlocos(Montador::novo(), mapa),
        (Some(_), ..) => return Err(feathersheet_core::trf!("Tipo Arrow {outro:?} no campo \"{nome}\" não bate com a coluna")),
        (None, true, _) => ColunaArrow::Float(vec![0.0; linhas], vec![0u8; linhas.div_ceil(8)]),
        (None, _, true) => ColunaArrow::Int(vec![0; linhas], vec![0u8; linhas.div_ceil(8)]),
        (None, ..) => return Err(feathersheet_core::trf!("Tipo Arrow {outro:?} no campo \"{nome}\" não é do .fshz")),
    })
}

/// O bloco inteiro lido pelo rodapé do formato de arquivo (esquema só no rodapé, como no app antigo).
fn ler_pelo_rodape(bloco: Vec<u8>, linhas: usize, mut planos: HashMap<String, Plano>) -> Result<HashMap<String, ColunaArrow>, String> {
    use arrow::array::{Array, Float64Array, Int32Array};
    use arrow::datatypes::DataType;
    let leitor = arrow::ipc::reader::FileReader::try_new(std::io::Cursor::new(bloco), None)
        .map_err(|e| feathersheet_core::trf!("Bloco Arrow FSH3 inválido: {e}"))?;
    let esquema = leitor.schema();
    if (esquema.fields().len() as u64).saturating_mul(linhas as u64) > MAX_CELULAS_DECLARADAS {
        return Err(feathersheet_core::trf!("O arquivo declara células demais ({} campos × {linhas} linhas).", esquema.fields().len()));
    }
    let mut colunas = esquema.fields().iter()
        .map(|f| coluna_do_campo(f.name(), *f.data_type() == DataType::Float64, *f.data_type() == DataType::Int32, &format!("{}", f.data_type()), &mut planos, linhas))
        .collect::<Result<Vec<_>, _>>()?;
    let mut linha0 = 0usize;
    for lote in leitor {
        let lote = lote.map_err(|e| feathersheet_core::trf!("Bloco Arrow FSH3 inválido: {e}"))?;
        for (coluna, dados) in colunas.iter_mut().zip(lote.columns()) {
            for k in (0..dados.len()).filter(|&k| dados.is_valid(k) && linha0 + k < linhas) {
                let linha = linha0 + k;
                let num = || dados.as_any().downcast_ref::<Float64Array>().map(|a| a.value(k));
                let int = || dados.as_any().downcast_ref::<Int32Array>().map(|a| a.value(k));
                match coluna {
                    ColunaArrow::Float(v, m) => if let Some(x) = num() { v[linha] = x; m[linha >> 3] |= 1 << (linha & 7); },
                    ColunaArrow::Int(v, m) => if let Some(x) = int() { v[linha] = x; m[linha >> 3] |= 1 << (linha & 7); },
                    ColunaArrow::NumBlocos(m) => if let Some(x) = num() { m.por(linha, x); },
                    ColunaArrow::TxtBlocos(m, mapa) => {
                        if let Some(&id) = int().and_then(|i| usize::try_from(i).ok()).and_then(|i| mapa.get(i)) {
                            if id >= 0 { m.por(linha, id); }
                        }
                    }
                }
            }
        }
        linha0 += lote.num_rows();
    }
    for coluna in &mut colunas {
        match coluna {
            ColunaArrow::NumBlocos(m) => m.fechar(),
            ColunaArrow::TxtBlocos(m, _) => m.fechar(),
            _ => {}
        }
    }
    Ok(esquema.fields().iter().map(|f| f.name().clone()).zip(colunas).collect())
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn tamanhos_forjados_dao_erro_sem_reservar_memoria() {
        // Linhas acima do teto da planilha: antes reservava 32 GB por campo.
        assert!(ler_colunas(&b"ARROW1"[..], 6, u32::MAX).is_err());
        // Mensagem que diz 2 GB num bloco de 14 bytes.
        let mut b = b"ARROW1\0\0".to_vec();
        b.extend_from_slice(&[0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x7f]);
        assert!(ler_colunas(b.as_slice(), usize::MAX, 10).is_err());
    }
    use arrow::array::{ArrayRef, Float64Array, Int32Array, RecordBatch};
    use arrow::datatypes::{DataType, Field, Schema};
    use arrow::ipc::writer::FileWriter;
    use std::sync::Arc;

    /// Dois lotes, com nulos, como o gravador em fatias produz.
    #[test]
    fn le_lotes_com_nulos_igual_ao_leitor_do_arrow() {
        let esquema = Arc::new(Schema::new(vec![
            Field::new("n0", DataType::Float64, true),
            Field::new("t1", DataType::Int32, true),
        ]));
        let mut bytes = Vec::new();
        {
            let mut w = FileWriter::try_new(&mut bytes, &esquema).unwrap();
            for base in [0i32, 5] {
                let n: ArrayRef = Arc::new(Float64Array::from_iter((0..5).map(|k| (k != 2).then_some((base + k) as f64))));
                let t: ArrayRef = Arc::new(Int32Array::from_iter((0..5).map(|k| Some(base + k * 10))));
                w.write(&RecordBatch::try_new(esquema.clone(), vec![n, t]).unwrap()).unwrap();
            }
            w.finish().unwrap();
        }
        let mut colunas = ler_colunas(bytes.as_slice(), bytes.len(), 10).unwrap();
        let Some(ColunaArrow::Float(v, m)) = colunas.remove("n0") else { panic!("n0") };
        assert_eq!(v, [0., 1., 0., 3., 4., 5., 6., 0., 8., 9.]);
        // Linhas 2 e 7 vazias.
        assert_eq!(m, [0b0111_1011, 0b0000_0011]);
        let Some(ColunaArrow::Int(t, _)) = colunas.remove("t1") else { panic!("t1") };
        assert_eq!(t, [0, 10, 20, 30, 40, 5, 15, 25, 35, 45]);
    }
}
