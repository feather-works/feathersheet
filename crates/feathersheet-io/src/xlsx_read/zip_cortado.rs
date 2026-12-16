//! `.xlsx` cortado no fim (cópia ou download que parou no meio): o índice do zip (diretório central) mora no fim
//! e se perdeu, mas cada parte começa com o próprio cabeçalho. Percorre os cabeçalhos do começo, para na primeira
//! parte incompleta e escreve um índice novo só com as inteiras. Os bytes das partes não mudam (sem descompactar);
//! a soma de conferência de cada uma ainda é conferida na leitura.

const LOCAL: u32 = 0x0403_4b50;

fn u16_em(b: &[u8], i: usize) -> Option<u16> { b.get(i..i + 2).map(|x| u16::from_le_bytes([x[0], x[1]])) }
fn u32_em(b: &[u8], i: usize) -> Option<u32> { b.get(i..i + 4).map(|x| u32::from_le_bytes([x[0], x[1], x[2], x[3]])) }

/// O zip com as partes inteiras do começo de `bytes` e um índice novo, e os nomes delas. `None` se nenhuma parte
/// inteira (não é zip, ou cortado já na primeira).
pub fn remontar(bytes: &[u8]) -> Option<(Vec<u8>, Vec<String>)> {
    let mut indice = Vec::new();
    let mut nomes = Vec::new();
    let mut i = 0usize;
    while u32_em(bytes, i) == Some(LOCAL) && nomes.len() < u16::MAX as usize {
        let flags = u16_em(bytes, i + 6)?;
        let tamanho = u32_em(bytes, i + 18)?;
        let (n_nome, n_extra) = (u16_em(bytes, i + 26)? as usize, u16_em(bytes, i + 28)? as usize);
        // Tamanho só no fim da parte (bit 3) ou zip64: sem como saber onde ela acaba, para aqui.
        if flags & 8 != 0 || tamanho == u32::MAX { break; }
        let fim = i + 30 + n_nome + n_extra + tamanho as usize;
        if fim > bytes.len() { break; }
        let nome = &bytes[i + 30..i + 30 + n_nome];
        nomes.push(String::from_utf8_lossy(nome).into_owned());
        // Registro do índice: os campos do cabeçalho local, mais o deslocamento dele.
        indice.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        indice.extend_from_slice(&20u16.to_le_bytes());
        indice.extend_from_slice(&bytes[i + 4..i + 26]); // versão, flags, método, hora, data, crc, tamanhos
        indice.extend_from_slice(&(n_nome as u16).to_le_bytes());
        indice.extend_from_slice(&[0; 12]); // extra, comentário, disco, atributos
        indice.extend_from_slice(&u32::try_from(i).ok()?.to_le_bytes());
        indice.extend_from_slice(nome);
        i = fim;
    }
    if nomes.is_empty() { return None; }
    let mut saida = Vec::with_capacity(i + indice.len() + 22);
    saida.extend_from_slice(&bytes[..i]);
    saida.extend_from_slice(&indice);
    saida.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    saida.extend_from_slice(&[0; 4]);
    saida.extend_from_slice(&(nomes.len() as u16).to_le_bytes());
    saida.extend_from_slice(&(nomes.len() as u16).to_le_bytes());
    saida.extend_from_slice(&u32::try_from(indice.len()).ok()?.to_le_bytes());
    saida.extend_from_slice(&u32::try_from(i).ok()?.to_le_bytes());
    saida.extend_from_slice(&[0; 2]);
    Some((saida, nomes))
}

#[cfg(test)]
mod testes {
    use super::remontar;
    use std::io::{Cursor, Read, Write};

    fn zip(partes: &[(&str, &str)]) -> Vec<u8> {
        let mut saida = Cursor::new(Vec::new());
        let mut z = zip::ZipWriter::new(&mut saida);
        for (n, c) in partes {
            z.start_file(*n, zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(c.as_bytes()).unwrap();
        }
        z.finish().unwrap();
        saida.into_inner()
    }

    #[test]
    fn fica_com_as_partes_inteiras() {
        let longo = "x".repeat(5000) + &(0..2000).map(|i| i.to_string()).collect::<String>();
        let b = zip(&[("a.xml", "<a/>"), ("b.xml", &longo), ("c.xml", "<c/>")]);
        // Cortado no meio da segunda parte: só a primeira.
        let ini_b = b.windows(5).position(|w| w == b"b.xml").unwrap();
        let (novo, nomes) = remontar(&b[..ini_b + 40]).unwrap();
        assert_eq!(nomes, ["a.xml"]);
        let mut z = zip::ZipArchive::new(Cursor::new(novo)).unwrap();
        let mut t = String::new();
        z.by_name("a.xml").unwrap().read_to_string(&mut t).unwrap();
        assert_eq!(t, "<a/>");
        // Só sem o índice: as três.
        let indice = b.windows(4).rposition(|w| w == [0x50, 0x4b, 0x01, 0x02]).unwrap();
        let (novo, nomes) = remontar(&b[..indice]).unwrap();
        assert_eq!(nomes, ["a.xml", "b.xml", "c.xml"]);
        let mut z = zip::ZipArchive::new(Cursor::new(novo)).unwrap();
        let mut t = String::new();
        z.by_name("b.xml").unwrap().read_to_string(&mut t).unwrap();
        assert_eq!(t, longo);
        // Não é zip, ou cortado já no começo.
        assert!(remontar(b"nada").is_none());
        assert!(remontar(&b[..20]).is_none());
    }
}
