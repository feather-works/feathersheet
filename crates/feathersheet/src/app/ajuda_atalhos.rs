//! Atalhos na Ajuda F1: os fixos (navegação e edição, que não se trocam) e, por grupo, os da tabela
//! `atalhos_teclado::ATALHOS`, a mesma que o teclado e Configurações ▸ Atalhos usam.
use feather_ui::ajuda::{Linha,Topico};
use serde_json::Value;
use super::atalhos_teclado::{grupos, ATALHOS};
const FIXOS: &[(&str,&str)] = &[
    ("ajuda","F1"),
    ("dicasTecla","Alt"),
    ("faixa","Ctrl+F1"),
    ("editar","F2"),
    ("confirmar","Enter / Tab"),
    ("fimDosDados","Ctrl + ←↑→↓"),
    ("zoomRoda","Ctrl + roda do mouse"),
    ("selecionarAteOFim","Ctrl+Shift + ←↑→↓"),
    ("monitor","F12"),
    ("executarMacro","Ctrl+Enter"),
];
pub fn montar(json:&Value)->Vec<Topico>{
    let mut topicos = vec![Topico {
        id:"fixos".into(),
        titulo:json["ajuda"]["rotulos"]["fixos"].as_str().unwrap_or(tr!("Fixos")).into(),
        linhas:FIXOS.iter().map(|(id,tecla)|Linha::Atalho {
            descricao:json["ajuda"]["atalhosFixos"][*id].as_str().unwrap_or(id).into(),
            tecla:(*tecla).into(),
        }).collect()
    }];
    // Os padrões do Excel (as variantes depois da barra); trocar em Configurações ▸ Atalhos.
    for grupo in grupos() {
        topicos.push(Topico {
            id:format!("atalhos-{grupo}"),
            titulo:tr!(grupo).into(),
            linhas:ATALHOS.iter().filter(|x| x.grupo == grupo).map(|x| Linha::Atalho {
                descricao:tr!(x.nome).into(),
                tecla:std::iter::once(x.padrao).chain(x.outros.iter().copied()).collect::<Vec<_>>().join(" / "),
            }).collect()
        });
    }
    topicos
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn ajuda_lista_os_fixos_e_cada_grupo_da_tabela() {
        let j:Value=serde_json::from_str(include_str!("../../../../src/idiomas/pt-BR.json")).unwrap();
        for (id,_) in FIXOS {assert!(j["ajuda"]["atalhosFixos"][*id].is_string(), "{id}");}
        let t = montar(&j);
        assert_eq!(t.len(), 1 + grupos().len());
        assert_eq!(t.iter().skip(1).map(|t| t.linhas.len()).sum::<usize>(), ATALHOS.len());
    }
}
