//! Classificar mais linhas do que cabem na memória (#172), como o Power Query faz com o
//! disco: os blocos são ordenados na memória e gravados em arquivos temporários; no fim,
//! a junção lê uma linha de cada bloco por vez. Estável como o `sort_by`: no empate, o
//! bloco mais antigo (e, dentro dele, a linha mais antiga) sai primeiro.

use std::cmp::Ordering;
use std::collections::BinaryHeap;
use std::fs::File;
use std::io::{BufReader, BufWriter, Read, Write};

use crate::celulas::values::{CellError, ErrorCode, Value};
use crate::consulta::query::{comparar_linhas, ChaveOrdenacao};

pub struct OrdenacaoEmDisco {
    por: Vec<ChaveOrdenacao>,
    bloco: Vec<Vec<Value>>,
    celulas: usize,
    limite_celulas: usize,
    blocos: Vec<std::path::PathBuf>,
    /// Classificar + Manter primeiras N: só os N do topo importam (nunca vai para o disco).
    manter: Option<usize>,
}

impl OrdenacaoEmDisco {
    /// "Os N maiores": guarda no máximo 2N linhas; ao encher, ordena e corta em N. Estável: no
    /// empate fica a que chegou antes (o `sort_by` mantém a ordem de chegada no bloco).
    pub fn com_limite(por: Vec<ChaveOrdenacao>, n: usize) -> Self {
        let mut o = Self::nova(por, usize::MAX);
        o.manter = Some(n);
        o
    }

    /// `limite_celulas`: quantas células ficam na memória antes de ir para o disco.
    pub fn nova(por: Vec<ChaveOrdenacao>, limite_celulas: usize) -> Self {
        Self { por, bloco: Vec::new(), celulas: 0, limite_celulas: limite_celulas.max(1), blocos: Vec::new(), manter: None }
    }

    pub fn somar(&mut self, linha: Vec<Value>) -> Result<(), String> {
        self.celulas += linha.len().max(1);
        self.bloco.push(linha);
        if let Some(n) = self.manter {
            if self.bloco.len() >= (2 * n).max(1024) {
                let por = &self.por;
                self.bloco.sort_by(|a, b| comparar_linhas(a, b, por));
                self.bloco.truncate(n);
            }
            return Ok(());
        }
        if self.celulas >= self.limite_celulas { self.gravar_bloco()?; }
        Ok(())
    }

    /// Quantos blocos foram para o disco até agora.
    pub fn blocos_no_disco(&self) -> usize { self.blocos.len() }

    fn gravar_bloco(&mut self) -> Result<(), String> {
        let por = &self.por;
        self.bloco.sort_by(|a, b| comparar_linhas(a, b, por));
        let caminho = std::env::temp_dir().join(format!("featherquery-ordenar-{}-{:p}-{}.bin",
            std::process::id(), self as *const _, self.blocos.len()));
        let erro = |e: std::io::Error| crate::trf!("Não consegui gravar o arquivo temporário da ordenação: {e}");
        let mut w = BufWriter::new(File::create(&caminho).map_err(erro)?);
        self.blocos.push(caminho);
        for linha in self.bloco.drain(..) { escrever_linha(&mut w, &linha).map_err(erro)?; }
        w.flush().map_err(erro)?;
        self.celulas = 0;
        Ok(())
    }

    /// As linhas em ordem. Sem bloco no disco, ordena na memória como sempre.
    pub fn terminar(mut self) -> Result<Linhas, String> {
        if self.blocos.is_empty() {
            let por = &self.por;
            self.bloco.sort_by(|a, b| comparar_linhas(a, b, por));
            return Ok(Linhas::Memoria(std::mem::take(&mut self.bloco).into_iter()));
        }
        if !self.bloco.is_empty() { self.gravar_bloco()?; }
        let mut leitores = Vec::new();
        for c in &self.blocos {
            leitores.push(BufReader::new(File::open(c).map_err(|e| crate::trf!("Não consegui ler o arquivo temporário da ordenação: {e}"))?));
        }
        let mut juncao = Juncao { por: std::mem::take(&mut self.por), leitores, fila: BinaryHeap::new(), caminhos: std::mem::take(&mut self.blocos) };
        for i in 0..juncao.leitores.len() { juncao.puxar(i); }
        Ok(Linhas::Disco(juncao))
    }
}

impl Drop for OrdenacaoEmDisco {
    fn drop(&mut self) {
        for c in &self.blocos { let _ = std::fs::remove_file(c); }
    }
}

pub enum Linhas {
    Memoria(std::vec::IntoIter<Vec<Value>>),
    Disco(Juncao),
}

impl Iterator for Linhas {
    type Item = Vec<Value>;
    fn next(&mut self) -> Option<Vec<Value>> {
        match self {
            Linhas::Memoria(i) => i.next(),
            Linhas::Disco(j) => j.proxima(),
        }
    }
}

pub struct Juncao {
    por: Vec<ChaveOrdenacao>,
    leitores: Vec<BufReader<File>>,
    fila: BinaryHeap<Cabeca>,
    caminhos: Vec<std::path::PathBuf>,
}

struct Cabeca { linha: Vec<Value>, bloco: usize, por: *const [ChaveOrdenacao] }

impl Cabeca {
    fn ordem(&self, outra: &Self) -> Ordering {
        // SAFETY: `por` aponta para o `Vec` da Juncao, que vive mais que a fila e não muda.
        let por = unsafe { &*self.por };
        comparar_linhas(&self.linha, &outra.linha, por).then(self.bloco.cmp(&outra.bloco))
    }
}
impl PartialEq for Cabeca { fn eq(&self, o: &Self) -> bool { self.ordem(o) == Ordering::Equal } }
impl Eq for Cabeca {}
impl PartialOrd for Cabeca { fn partial_cmp(&self, o: &Self) -> Option<Ordering> { Some(self.cmp(o)) } }
// O BinaryHeap tira o maior: invertido, sai a menor linha.
impl Ord for Cabeca { fn cmp(&self, o: &Self) -> Ordering { o.ordem(self) } }

impl Juncao {
    fn puxar(&mut self, bloco: usize) {
        if let Some(linha) = ler_linha(&mut self.leitores[bloco]) {
            self.fila.push(Cabeca { linha, bloco, por: self.por.as_slice() as *const _ });
        }
    }
    fn proxima(&mut self) -> Option<Vec<Value>> {
        let Cabeca { linha, bloco, .. } = self.fila.pop()?;
        self.puxar(bloco);
        Some(linha)
    }
}

impl Drop for Juncao {
    fn drop(&mut self) {
        self.fila.clear();
        for c in &self.caminhos { let _ = std::fs::remove_file(c); }
    }
}

fn escrever_linha(w: &mut impl Write, linha: &[Value]) -> std::io::Result<()> {
    w.write_all(&(linha.len() as u32).to_le_bytes())?;
    for v in linha {
        match v {
            Value::Empty => w.write_all(&[0])?,
            Value::Number(n) => { w.write_all(&[1])?; w.write_all(&n.to_le_bytes())?; }
            Value::Text(t) => { w.write_all(&[2])?; texto(w, t)?; }
            Value::Bool(b) => w.write_all(&[3, u8::from(*b)])?,
            Value::Error(e) => {
                w.write_all(&[4])?;
                texto(w, e.code.as_str())?;
                texto(w, e.detail.as_deref().unwrap_or(""))?;
            }
        }
    }
    Ok(())
}

fn texto(w: &mut impl Write, t: &str) -> std::io::Result<()> {
    w.write_all(&(t.len() as u32).to_le_bytes())?;
    w.write_all(t.as_bytes())
}

fn ler_linha(r: &mut impl Read) -> Option<Vec<Value>> {
    let n = ler_u32(r)? as usize;
    let mut linha = Vec::with_capacity(n);
    for _ in 0..n {
        let mut tag = [0u8; 1];
        r.read_exact(&mut tag).ok()?;
        linha.push(match tag[0] {
            0 => Value::Empty,
            1 => { let mut b = [0u8; 8]; r.read_exact(&mut b).ok()?; Value::Number(f64::from_le_bytes(b)) }
            2 => Value::Text(ler_texto(r)?),
            3 => { let mut b = [0u8; 1]; r.read_exact(&mut b).ok()?; Value::Bool(b[0] != 0) }
            _ => {
                let code = ErrorCode::from_code(&ler_texto(r)?).unwrap_or(ErrorCode::Value);
                let detalhe = ler_texto(r)?;
                Value::Error(CellError { code, detail: (!detalhe.is_empty()).then_some(detalhe) })
            }
        });
    }
    Some(linha)
}

fn ler_u32(r: &mut impl Read) -> Option<u32> {
    let mut b = [0u8; 4];
    r.read_exact(&mut b).ok()?;
    Some(u32::from_le_bytes(b))
}

fn ler_texto(r: &mut impl Read) -> Option<String> {
    let mut b = vec![0u8; ler_u32(r)? as usize];
    r.read_exact(&mut b).ok()?;
    String::from_utf8(b).ok()
}

#[cfg(test)]
mod testes {
    use super::*;

    /// Com blocos no disco dá o mesmo que o `sort_by` estável da memória, inclusive empates,
    /// textos, vazios, lógicos e erros; e os arquivos temporários somem no fim.
    #[test]
    fn com_disco_igual_a_memoria() {
        let linhas: Vec<Vec<Value>> = (0..5_000u32).map(|i| vec![
            match i % 7 { 0 => Value::Empty, 1 => Value::Text(format!("t{}", i % 13)), 2 => Value::Bool(i % 2 == 0),
                3 => Value::erro(ErrorCode::Na), _ => Value::Number(f64::from(i % 50)) },
            Value::Number(f64::from(i)),
        ]).collect();
        let por = vec![ChaveOrdenacao { col: 0, desc: Some(true) }];
        let mut esperado = linhas.clone();
        esperado.sort_by(|a, b| comparar_linhas(a, b, &por));
        let mut o = OrdenacaoEmDisco::nova(por.clone(), 900);
        for l in linhas.clone() { o.somar(l).unwrap(); }
        assert!(o.blocos_no_disco() >= 10);
        let caminhos = o.blocos.clone();
        let saida: Vec<_> = o.terminar().unwrap().collect();
        assert_eq!(saida, esperado);
        assert!(caminhos.iter().all(|c| !c.exists()), "temporários apagados");
        // Os 37 do topo, sem disco: o mesmo começo da ordenação inteira.
        let mut o = OrdenacaoEmDisco::com_limite(por.clone(), 37);
        for l in linhas.clone() { o.somar(l).unwrap(); }
        assert_eq!(o.blocos_no_disco(), 0);
        assert!(o.bloco.len() < 2_000);
        assert_eq!(o.terminar().unwrap().take(37).collect::<Vec<_>>(), esperado[..37]);
        // Sem passar do limite: só memória.
        let mut o = OrdenacaoEmDisco::nova(por, 1_000_000);
        for l in linhas { o.somar(l).unwrap(); }
        assert_eq!(o.blocos_no_disco(), 0);
        assert_eq!(o.terminar().unwrap().collect::<Vec<_>>(), esperado);
    }
}
