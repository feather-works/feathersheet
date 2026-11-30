//! Pseudo-mesclagem (#182, modelo do fadi123go): numa coluna marcada da tabela, células vizinhas com o
//! mesmo texto são DESENHADAS como uma mescla, mas continuam separadas (setas, filtro e classificação
//! andam célula a célula). Calculada a cada quadro, então acompanha a edição sem reaplicar.

/// Trechos `(início, fim)` de linhas iguais seguidas que tocam as `visiveis`, dentro de `ini..=fim`.
/// Célula vazia não junta. O trecho segue além da tela (até `ALEM` linhas) para o texto ficar no
/// meio do grupo inteiro, como na mescla de verdade.
pub(super) fn trechos(visiveis: &[u32], ini: u32, fim: u32, texto: impl Fn(u32) -> String) -> Vec<(u32, u32)> {
    // shortcut: grupo maior que 2000 linhas fora da tela centraliza só pelo pedaço lido; ler mais se incomodar.
    const ALEM: u32 = 2000;
    let mut saida: Vec<(u32, u32)> = Vec::new();
    for &r in visiveis {
        if r < ini || r > fim || saida.last().is_some_and(|&(_, b)| r <= b) { continue; }
        let t = texto(r);
        if t.is_empty() { continue; }
        let mut a = r;
        while a > ini && r - a < ALEM && texto(a - 1) == t { a -= 1; }
        let mut b = r;
        while b < fim && b - r < ALEM && texto(b + 1) == t { b += 1; }
        if b > a { saida.push((a, b)); }
    }
    saida
}

#[cfg(test)]
mod testes {
    use super::trechos;

    #[test]
    fn junta_iguais_seguidos_e_pula_vazios() {
        let col = ["Cidade", "Rio", "Rio", "Rio", "", "", "SP", "Rio"];
        let t = |r: u32| col[r as usize].to_owned();
        // Tela mostra da linha 2 em diante: o grupo do Rio começa fora dela (linha 1).
        assert_eq!(trechos(&[2, 3, 4, 5, 6, 7], 1, 7, t), vec![(1, 3)]);
        // O cabeçalho (linha 0) fica fora do `ini`, mesmo igual.
        let col2 = ["A", "A", "A"];
        assert_eq!(trechos(&[0, 1, 2], 1, 2, |r| col2[r as usize].to_owned()), vec![(1, 2)]);
    }
}
