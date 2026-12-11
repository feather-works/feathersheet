//! Mapa com chave de célula (`u64`) e hash barato.
//!
//! O `HashMap` padrão usa SipHash, feito para resistir a chaves escolhidas
//! por um atacante — aqui a chave é a posição da célula, e o custo dele
//! aparecia em cada uma das milhões de gravações de uma abertura de arquivo
//! (13/10/2026: o mapa de estilos de 11 milhões de células).

use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};

/// Guarda a chave e mistura no fim com o finalizador do SplitMix64: a
/// chave é `linha × 16384 + coluna`, e uma multiplicação só (FxHash) deixa
/// os bits baixos iguais — 7× mais lento que o padrão, de tanta colisão.
#[derive(Default, Clone, Copy)]
pub struct HasherChave(u64);

impl Hasher for HasherChave {
    fn finish(&self) -> u64 {
        let mut z = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }
    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 = self.0.rotate_left(8) ^ b as u64;
        }
    }
    fn write_u64(&mut self, n: u64) {
        self.0 = self.0.rotate_left(29) ^ n;
    }
    fn write_u32(&mut self, n: u32) {
        self.write_u64(n as u64);
    }
    fn write_usize(&mut self, n: usize) {
        self.write_u64(n as u64);
    }
}

/// Mapa por número de coluna, com o mesmo hash barato.
pub type MapaColuna<V> = HashMap<u32, V, BuildHasherDefault<HasherChave>>;
pub type MapaChave<V> = HashMap<u64, V, BuildHasherDefault<HasherChave>>;
/// O conjunto com a mesma chave e o mesmo hash barato.
pub type ConjuntoChave = std::collections::HashSet<u64, BuildHasherDefault<HasherChave>>;

/// Hash barato para texto: palavras de 8 bytes misturadas como no FxHash e o
/// finalizador do SplitMix64 no fim (os bits baixos, que escolhem o balde,
/// ficam bons). O SipHash pesava a cada célula gravada ao abrir e a cada linha
/// do agregado do `SOMASES` (11/12/2026). O mapa compara a chave inteira: colisão
/// só custa tempo, nunca troca um texto por outro.
/// shortcut: sem a defesa do SipHash, um .xlsx feito de propósito com milhares de
/// textos que colidem abre devagar (quadrático); voltar ao SipHash nesses mapas se
/// aparecer arquivo assim.
#[derive(Default, Clone, Copy)]
pub struct HasherTexto(u64);

impl HasherTexto {
    fn juntar(&mut self, palavra: u64) {
        self.0 = (self.0.rotate_left(5) ^ palavra).wrapping_mul(0x51_7c_c1_b7_27_22_0a_95);
    }
}

impl Hasher for HasherTexto {
    fn finish(&self) -> u64 {
        HasherChave(self.0).finish()
    }
    fn write(&mut self, bytes: &[u8]) {
        let (palavras, resto) = bytes.as_chunks::<8>();
        for p in palavras {
            self.juntar(u64::from_le_bytes(*p));
        }
        if !resto.is_empty() {
            let mut ultima = [0u8; 8];
            ultima[..resto.len()].copy_from_slice(resto);
            // O tamanho entra junto: "a" e "a\0" não dão a mesma palavra.
            self.juntar(u64::from_le_bytes(ultima) ^ ((resto.len() as u64) << 59));
        }
    }
    fn write_u8(&mut self, n: u8) {
        self.juntar(u64::from(n));
    }
}

/// Mapa com chave de texto e o hash barato.
pub type MapaTexto<K, V> = HashMap<K, V, BuildHasherDefault<HasherTexto>>;

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn texto_parecido_nao_colide_no_mapa() {
        // Chaves que só diferem num byte, em qualquer posição, e prefixos com zero no fim.
        let mut m: MapaTexto<String, usize> = MapaTexto::default();
        let mut chaves: Vec<String> = (0..2_000).map(|i| format!("Produto {i:05} da região")).collect();
        chaves.extend(["a", "a\0", "", "\0", "ab", "ba"].map(String::from));
        for (i, k) in chaves.iter().enumerate() {
            assert!(m.insert(k.clone(), i).is_none(), "{k:?} repetida");
        }
        for (i, k) in chaves.iter().enumerate() {
            assert_eq!(m.get(k.as_str()), Some(&i));
        }
    }
}
