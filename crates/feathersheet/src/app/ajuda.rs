//! UI-013: Ajuda nativa da planilha; corresponde à estrutura do TS.
//! A fonte dos tópicos é o JSON pt-BR original. Fórmulas vêm do core Rust,
//! macros do guia compilado em Rust e atalhos de tabelas portadas do TS.
use super::{ajuda_atalhos, ajuda_macros};
use feather_ui::ajuda::{Catalogo, Estado, Linha, Secao, Topico};
use feathersheet_core::{
    funcoes::function_help::{help_for, CATEGORIES},
    formula::assistente::aliases_of,
};
use serde_json::Value;
use std::sync::OnceLock;
const JSON_PT: &str = include_str!("../../../../src/idiomas/pt-BR.json");
const JSON_EN: &str = include_str!("../../../../src/idiomas/en-US.json");
const JSON_ES: &str = include_str!("../../../../src/idiomas/es-ES.json");
const JSON_FR: &str = include_str!("../../../../src/idiomas/fr-FR.json");
const TOPICOS: &[&str] = &[
    "comecar", "formulas", "preencher", "abas", "formatar", "tabelas",
    "celulas", "auditoria", "previsao", "vinculos", "objetos", "graficos",
    "comentarios", "desenhar", "impressao", "dados", "macros", "vba",
    "arquivos", "config",
];
/// As fotos dos tópicos de "Como usar", uma por língua (pt, en, es, fr), feitas por
/// `scripts/ajuda_fotos.sh` (modo de captura, 960×600, 256 cores). Faltar uma não compila.
macro_rules! fotos {
    ($($t:literal),* $(,)?) => { &[$(($t, [
        include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/ajuda_fotos/pt-BR/", $t, ".png")) as &[u8],
        include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/ajuda_fotos/en-US/", $t, ".png")),
        include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/ajuda_fotos/es-ES/", $t, ".png")),
        include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/ajuda_fotos/fr-FR/", $t, ".png")),
    ])),*] };
}
const FOTOS: &[(&str, [&[u8]; 4])] = fotos!(
    "comecar", "formulas", "preencher", "abas", "formatar", "tabelas",
    "celulas", "auditoria", "previsao", "vinculos", "objetos", "graficos",
    "comentarios", "desenhar", "impressao", "dados", "featherquery", "macros", "vba",
    "arquivos", "config",
    "fq-obter", "fq-transformar", "fq-salvas", "fq-editor", "fq-atalhos",
    "fq-faixa-inicio", "fq-faixa-transformar", "fq-faixa-adicionar", "fq-faixa-exibir",
);

/// A legenda da foto de cada cartão da seção FeatherQuery (chave dos dicionários).
const LEGENDAS_FQ: &[(&str, &str)] = &[
    ("fq-obter", "Obter dados ▸ Arquivo: Excel, FeatherSheet, CSV, JSON, Parquet, SQLite, DBF ou uma pasta inteira."),
    ("fq-transformar", "Agrupar por, com a prévia do resultado antes de confirmar a etapa."),
    ("fq-salvas", "Dependências: de onde cada consulta lê e para onde escreve."),
    ("fq-editor", "O Editor avançado com o script das etapas e a lista de métodos."),
    ("fq-atalhos", "A setinha do cabeçalho abre o filtro pela lista de valores."),
    ("fq-faixa-inicio", "A aba Página Inicial da faixa do FeatherQuery."),
    ("fq-faixa-transformar", "A aba Transformar da faixa do FeatherQuery."),
    ("fq-faixa-adicionar", "A aba Adicionar Coluna da faixa do FeatherQuery."),
    ("fq-faixa-exibir", "A aba Exibir da faixa do FeatherQuery."),
];
/// A seção FeatherQuery (como a de Macros): a visão geral com a foto, um tópico por assunto
/// (`comoUsar.featherquery`: cada linha sem "• " depois da primeira abre um tópico) e um por
/// aba da faixa, com o que faz cada botão (`descricoes::FAIXA`, o mesmo texto das dicas).
fn topicos_featherquery(json: &Value, lingua: usize) -> Vec<Topico> {
    let fq = &json["ajuda"]["comoUsar"]["featherquery"];
    let corpo: Vec<&str> = fq["corpo"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
    let mut linhas = corpo.first().map(|l| vec![Linha::Texto((*l).to_owned())]).unwrap_or_default();
    if let Some((_, png)) = FOTOS.iter().find(|(t, _)| *t == "featherquery") {
        linhas.push(Linha::Imagem { png: png[lingua.min(3)], legenda: fq["legenda"].as_str().unwrap_or_default().to_owned() });
    }
    // Ids fixos (a ordem dos assuntos é a mesma nas quatro línguas): o ícone de cada cartão sai deles.
    const ASSUNTOS: [&str; 5] = ["fq-obter", "fq-transformar", "fq-grandes", "fq-salvas", "fq-editor"];
    const ABAS: [&str; 4] = ["fq-faixa-inicio", "fq-faixa-transformar", "fq-faixa-adicionar", "fq-faixa-exibir"];
    let mut topicos = vec![Topico { id: "fq-visao".into(), titulo: tr!("Visão geral").to_owned(), linhas }];
    for l in corpo.iter().skip(1) {
        match l.strip_prefix("• ") {
            Some(item) => if let Some(t) = topicos.last_mut() { t.linhas.push(Linha::Marcador(item.to_owned())) },
            None => topicos.push(Topico {
                id: ASSUNTOS.get(topicos.len() - 1).map_or_else(|| format!("fq-{}", topicos.len()), |s| (*s).to_owned()),
                titulo: l.trim_end_matches([':', ' ', '\u{a0}']).to_owned(),
                linhas: Vec::new(),
            }),
        }
    }
    for (i, (aba, botoes)) in super::openquery_ui::descricoes::FAIXA.iter().enumerate() {
        let nome = |r: &str| tr!(r).replace('\n', " ").replace(" ▾", "");
        topicos.push(Topico {
            id: ABAS.get(i).map_or_else(|| format!("fq-faixa-{i}"), |s| (*s).to_owned()),
            titulo: crate::trf!("Faixa: {}", tr!(aba)),
            linhas: botoes.iter().map(|(r, d)| Linha::Marcador(format!("{}: {}", nome(r), tr!(d)))).collect(),
        });
    }
    // Os atalhos do editor (despacho_teclado: F1, F2, Ctrl+Z/Y, Esc; botão direito em janela.rs).
    topicos.push(Topico {
        id: "fq-atalhos".into(),
        titulo: tr!("Atalhos").to_owned(),
        linhas: [
            (tr!("Ajuda do FeatherQuery"), "F1"),
            (tr!("Renomear a coluna selecionada"), "F2"),
            (tr!("Desfazer e refazer a etapa"), "Ctrl+Z / Ctrl+Y"),
            (tr!("Fechar o assistente aberto ou o editor"), "Esc"),
            (tr!("Ações da coluna (no cabeçalho)"), tr!("Botão direito")),
            (tr!("Filtrar pela lista de valores"), tr!("Setinha do cabeçalho")),
        ].into_iter().map(|(d, t)| Linha::Atalho { descricao: d.to_owned(), tecla: t.to_owned() }).collect(),
    });
    // A foto de cada cartão, depois da primeira linha.
    for t in topicos.iter_mut().skip(1) {
        let (Some((_, png)), Some((_, legenda))) = (FOTOS.iter().find(|(f, _)| *f == t.id), LEGENDAS_FQ.iter().find(|(f, _)| *f == t.id)) else { continue };
        // Nas abas da faixa a foto vem antes da lista de botões.
        let onde = if t.id.starts_with("fq-faixa") { 0 } else { t.linhas.len().min(1) };
        t.linhas.insert(onde, Linha::Imagem { png: png[lingua.min(3)], legenda: tr!(legenda).to_owned() });
    }
    topicos
}
fn tr(root: &Value, secao: &str, key: &str) -> String {
    root[secao][key].as_str().unwrap_or(key).to_owned()
}
/// `lingua`: 0 pt, 1 en, 2 es, 3 fr (a foto de cada tópico, depois da primeira linha).
fn topicos_uso(json: &Value, lingua: usize) -> Vec<Topico> {
    TOPICOS.iter().map(|id| {
        let topic = &json["ajuda"]["comoUsar"][*id];
        let mut linhas: Vec<Linha> = topic["corpo"].as_array().into_iter().flatten()
            .filter_map(Value::as_str).map(|l| {
                match l.strip_prefix("• ") {
                    Some(item) => Linha::Marcador(item.to_owned()),
                    None => Linha::Texto(l.to_owned()),
                }
            }).collect();
        if let Some((_, png)) = FOTOS.iter().find(|(t, _)| t == id) {
            let legenda = topic["legenda"].as_str().unwrap_or_default().to_owned();
            linhas.insert(linhas.len().min(1), Linha::Imagem { png: png[lingua.min(3)], legenda });
        }
        Topico { id:(*id).into(), titulo:topic["titulo"].as_str().unwrap_or(id).into(), linhas }
    }).collect()
}
fn topicos_funcoes(json: &Value, idioma: &str) -> Vec<Topico> {
    CATEGORIES.iter().map(|(categoria, nomes)| {
        let mut linhas=Vec::new();
        for nome in *nomes {
            if let Some(ajuda) = help_for(nome) {
                let apelidos = aliases_of(nome);
                let lingua = crate::idioma::Lingua::de_codigo(idioma);
                // O nome do de-para do idioma (SOMA, SUM, SUMA).
                let principal = crate::idioma::funcoes_de(lingua).nomes.get(*nome).map(String::as_str)
                    .unwrap_or_else(|| if idioma.starts_with("pt") { apelidos.first().copied().unwrap_or(nome) } else { nome });
                let (args, doc) = crate::idioma::ajuda_funcao_em(nome, idioma)
                    .unwrap_or_else(|| (ajuda.args.iter().map(|a| (*a).to_owned()).collect(), ajuda.doc.to_owned()));
                let sep = if idioma.starts_with("en") { ", " } else { "; " };
                linhas.push(Linha::Exemplo(format!("{}({})", principal, args.join(sep))));
                linhas.push(Linha::Texto(doc));
                // Português + nome internacional permanecem encontráveis.
                if !apelidos.is_empty() {
                    linhas.push(Linha::Texto(format!(
                        "{}: {}, {}",json["ajuda"]["rotulos"]["apelidos"]
                            .as_str().unwrap_or(tr!("Também")),nome,apelidos.join(", ")
                    )));
                }
            }
        }
        Topico {
            id:(*categoria).to_owned(),
            titulo:json["funcoes"]["categorias"][*categoria].as_str()
                .or_else(|| (!idioma.starts_with("pt")).then(||
                    crate::idioma::funcoes_de(crate::idioma::Lingua::de_codigo(idioma))
                        .categorias.get(*categoria).map(String::as_str)).flatten())
                .unwrap_or(categoria).into(),
            linhas,
        }
    }).collect()
}
fn secao(json: &Value, id: &str, topicos: Vec<Topico>) -> Secao {
    Secao {
        id:id.into(),
        titulo:tr(&json["ajuda"],"rotulos",id),
        introducao:tr(&json["ajuda"],"introducoes",id),
        topicos,
    }
}
fn construir(idioma:&str) -> Catalogo {
    let origem = if idioma.starts_with("en") { JSON_EN }
        else if idioma.starts_with("es") { JSON_ES }
        else if idioma.starts_with("fr") { JSON_FR } else { JSON_PT };
    let json:Value=serde_json::from_str(origem).expect("Ajuda de planilha inválida");
    Catalogo {
        titulo:tr(&json["ajuda"],"rotulos","titulo"),
        busca_rotulo:tr(&json["ajuda"],"rotulos","busca"),
        nada_encontrado:tr(&json["ajuda"],"rotulos","semResultado"),
        anterior:tr(&json["ajuda"],"rotulos","anterior"),
        proximo:tr(&json["ajuda"],"rotulos","proximo"),
        nesta_secao:tr(&json["ajuda"],"rotulos","nestaSecao"),
        secoes:vec![
            secao(&json,"uso",topicos_uso(&json, ["pt","en","es","fr"].iter().position(|l| idioma.starts_with(l)).unwrap_or(0))),
            secao(&json,"funcoes",topicos_funcoes(&json, idioma)),
            secao(&json,"macros",ajuda_macros::montar(&json)),
            secao(&json,"featherquery",topicos_featherquery(&json, ["pt","en","es","fr"].iter().position(|l| idioma.starts_with(l)).unwrap_or(0))),
            secao(&json,"atalhos",ajuda_atalhos::montar(&json)),
        ],
    }
}
/// Idioma da Ajuda: segue Configurações → Idioma (ver [`definir_idioma`]).
static IDIOMA_AJUDA: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

/// Chamado na abertura e ao trocar o idioma nas Configurações.
pub fn definir_idioma(idioma: &str) {
    // A interface inteira (menus, janelas, status) segue o mesmo idioma.
    crate::idioma::definir(idioma);
    // Global do processo: nos testes (paralelos) a Ajuda fica sempre em pt-BR.
    if cfg!(test) { return; }
    let i = match crate::idioma::Lingua::de_codigo(idioma) {
        crate::idioma::Lingua::Pt => 0, crate::idioma::Lingua::En => 1, crate::idioma::Lingua::Es => 2,
        crate::idioma::Lingua::Fr => 3,
    };
    IDIOMA_AJUDA.store(i, std::sync::atomic::Ordering::Relaxed);
}
pub fn modelo() -> &'static Catalogo {
    static PT:OnceLock<Catalogo>=OnceLock::new();
    static EN:OnceLock<Catalogo>=OnceLock::new();
    static ES:OnceLock<Catalogo>=OnceLock::new();
    static FR:OnceLock<Catalogo>=OnceLock::new();
    match IDIOMA_AJUDA.load(std::sync::atomic::Ordering::Relaxed) {
        1 => EN.get_or_init(|| construir("en-US")),
        2 => ES.get_or_init(|| construir("es-ES")),
        3 => FR.get_or_init(|| construir("fr-FR")),
        _ => PT.get_or_init(|| construir("pt-BR")),
    }
}
/// F1 dentro de fórmula: busca a assinatura da função ativa; não altera célula.
/// A ajuda inteira em Markdown, no idioma em uso (#71): uma seção por `##`,
/// um tópico por `###`, exemplos em bloco de código.
pub fn markdown(c: &Catalogo) -> String {
    let mut md = format!("# {}\n", c.titulo);
    for s in &c.secoes {
        md.push_str(&format!("\n## {}\n", s.titulo));
        if !s.introducao.is_empty() { md.push_str(&format!("\n{}\n", s.introducao)); }
        for t in &s.topicos {
            md.push_str(&format!("\n### {}\n\n", t.titulo));
            for l in &t.linhas {
                match l {
                    Linha::Texto(x) => md.push_str(&format!("{x}\n\n")),
                    Linha::Marcador(x) => md.push_str(&format!("- {x}\n")),
                    Linha::Atalho { descricao, tecla } => md.push_str(&format!("- **{tecla}**: {descricao}\n")),
                    Linha::Exemplo(x) => md.push_str(&format!("```\n{x}\n```\n\n")),
                    Linha::Imagem { legenda, .. } => md.push_str(&format!("*{legenda}*\n\n")),
                }
            }
        }
    }
    md
}

pub fn abrir_funcao(estado:&mut Estado, nome: &str) {
    estado.abrir(modelo(),"funcoes",None);
    if !nome.trim().is_empty() {
        estado.busca=nome.trim().to_owned();
    }
}
/// Texto que o evento pede para pôr na área de transferência (botão Copiar).
pub fn texto_a_copiar(evento: &feather_ui::ajuda::Evento) -> Option<&str> {
    match evento {
        feather_ui::ajuda::Evento::Copiar(texto) => Some(texto),
        _ => None,
    }
}
/// Só para a captura de tela: vai direto à página do primeiro tópico que tem um
/// exemplo com o termo da busca (em vez da lista de resultados).
pub fn abrir_pagina_da_busca(estado: &mut Estado) {
    let termo = feather_ui::ajuda::normalizar(estado.busca.trim());
    let achado = modelo().secoes.iter().enumerate().find_map(|(s, sec)| {
        sec.topicos.iter().position(|t| t.linhas.iter().any(|l| matches!(l,
            Linha::Exemplo(x) if feather_ui::ajuda::normalizar(x).contains(&termo))))
            .map(|i| (s, i))
    });
    if let Some((s, i)) = achado {
        estado.secao = s;
        estado.topico = Some(i);
        estado.busca.clear();
    }
}
/// Primeiro exemplo (sintaxe/código) da página aberta;
/// usado só pela captura de tela para simular o clique em Copiar.
pub fn primeiro_exemplo(estado: &Estado) -> Option<String> {
    let cat = modelo();
    let topico = cat.secoes.get(estado.secao)?.topicos.get(estado.topico?)?;
    topico.linhas.iter().find_map(|l| match l { Linha::Exemplo(x) => Some(x.clone()), _ => None })
}
#[cfg(test)]
mod tests {
    use super::*;
    /// A seção FeatherQuery tem a visão geral com foto, os tópicos por assunto e todos os
    /// botões da faixa, cada um com descrição.
    #[test] fn secao_featherquery_tem_assuntos_e_todos_os_botoes() {
        let json: Value = serde_json::from_str(JSON_PT).unwrap();
        let t = topicos_featherquery(&json, 0);
        assert!(t[0].linhas.iter().any(|l| matches!(l, Linha::Imagem { .. })));
        let titulos: Vec<&str> = t.iter().map(|x| x.titulo.as_str()).collect();
        assert!(titulos.contains(&"Obter dados") && titulos.contains(&"Dados grandes"), "{titulos:?}");
        let botoes: usize = super::super::openquery_ui::descricoes::FAIXA.iter().map(|(_, b)| b.len()).sum();
        let listados: usize = t.iter().filter(|x| x.id.starts_with("fq-faixa"))
            .map(|x| x.linhas.iter().filter(|l| matches!(l, Linha::Marcador(_))).count()).sum();
        assert!(t.iter().filter(|x| x.id != "fq-grandes").all(|x| x.linhas.iter().any(|l| matches!(l, Linha::Imagem { .. }))),
            "todo cartão (menos Dados grandes) tem foto");
        assert_eq!(listados, botoes);
        assert!(t.iter().all(|x| !x.linhas.is_empty()), "nenhum tópico vazio");
    }

    /// Toda foto da Ajuda abre, e todo tópico com foto tem legenda nas quatro línguas.
    #[test] fn fotos_da_ajuda_abrem_e_tem_legenda() {
        for (topico, pngs) in FOTOS {
            assert!(TOPICOS.contains(topico) || topico.starts_with("fq-") || *topico == "featherquery", "{topico}");
            assert!(!topico.starts_with("fq-") || LEGENDAS_FQ.iter().any(|(f, _)| f == topico), "{topico} sem legenda");
            for png in pngs { assert!(pelicano::Image::from_png(png).is_some(), "{topico}"); }
        }
        for origem in [JSON_PT, JSON_EN, JSON_ES, JSON_FR] {
            let json: Value = serde_json::from_str(origem).unwrap();
            for (topico, _) in FOTOS.iter().filter(|(t, _)| !t.starts_with("fq-")) {
                assert!(json["ajuda"]["comoUsar"][*topico]["legenda"].as_str().is_some_and(|l| !l.is_empty()), "{topico}");
            }
            let uso = topicos_uso(&json, 1);
            assert!(uso.iter().all(|t| t.linhas.iter().any(|l| matches!(l, Linha::Imagem { .. }))));
        }
    }
    #[test] fn markdown_tem_todas_as_secoes_e_os_exemplos() {
        let c = construir("pt-BR");
        let md = markdown(&c);
        assert!(md.starts_with(&format!("# {}\n", c.titulo)));
        for s in &c.secoes { assert!(md.contains(&format!("\n## {}\n", s.titulo)), "{}", s.titulo); }
        assert!(md.contains("### SOMA") || md.contains("SOMA("), "funções com exemplo");
        assert!(md.contains("```\n"), "exemplos em bloco de código");
    }
    #[test] fn ambos_os_idiomas_carregam_guia_completo() {
        for idioma in ["pt-BR","en-US","es-ES","fr-FR"] {
            let c=construir(idioma);
            assert_eq!(c.secoes.len(),5);
            // Todo tópico de "Como usar" existe no JSON do idioma (não cai no id).
            for t in &c.secoes[0].topicos { assert!(!t.linhas.is_empty(),"{idioma}: {}",t.titulo); }
            assert_eq!(c.secoes[2].topicos.len(),15);
            assert_eq!(c.secoes[4].topicos.len(),1 + crate::app::atalhos_teclado::grupos().len());
        }
    }
    #[test] fn migracao_cobre_quatro_secoes_todas_as_funcoes_e_macros() {
        let cat=construir("pt-BR");
        assert_eq!(cat.secoes.iter().map(|s|s.id.as_str()).collect::<Vec<_>>(),
            ["uso","funcoes","macros","featherquery","atalhos"]);
        assert_eq!(cat.secoes[0].topicos.len(),20);
        // Um tópico por categoria do catálogo de funções do motor.
        assert_eq!(cat.secoes[1].topicos.len(),CATEGORIES.len());
        assert_eq!(cat.secoes[2].topicos.len(),15);
        assert_eq!(cat.secoes[4].topicos.len(),1 + crate::app::atalhos_teclado::grupos().len());
        // Cada função consta do catálogo compilado no core, não da lista TS.
        for (_,nomes) in CATEGORIES {
            for nome in *nomes {assert!(help_for(nome).is_some(),"{nome}");}
        }
        assert!(cat.quantidade_encontrada("ctrl+shift+v")>0);
        assert!(cat.quantidade_encontrada("sheet.set")>0);
        assert!(cat.quantidade_encontrada("soma")>0);
    }
    #[test] fn f1_em_formula_abre_busca_da_funcao_sem_editar_planilha() {
        let mut estado=Estado::default();
        abrir_funcao(&mut estado,"PROCV");
        assert_eq!(estado.secao,1);
        assert_eq!(estado.busca,"PROCV");
        assert!(modelo().quantidade_encontrada("PROCV")>0);
    }
    #[test] fn copiar_leva_o_texto_exato_do_exemplo_e_marca_copiado() {
        use feather_ui::ajuda::Evento;
        // Cada exemplo (sintaxe de função ou código de macro) vira a mensagem de copiar
        // com o mesmo texto exibido, nos dois idiomas.
        for idioma in ["pt-BR","en-US","es-ES","fr-FR"] {
            let cat=construir(idioma);
            let exemplos:Vec<&String>=cat.secoes.iter().flat_map(|s|&s.topicos)
                .flat_map(|t|&t.linhas).filter_map(|l|match l {Linha::Exemplo(x)=>Some(x),_=>None}).collect();
            assert!(exemplos.len()>300,"{idioma}: {}",exemplos.len());
            for x in exemplos {
                let ev=Evento::Copiar(x.clone());
                assert_eq!(texto_a_copiar(&ev),Some(x.as_str()));
            }
        }
        // pt-BR copia a fórmula em português com `;`; en-US em inglês com `,`.
        let pt=construir("pt-BR");
        assert!(pt.secoes[1].topicos.iter().flat_map(|t|&t.linhas)
            .any(|l|matches!(l,Linha::Exemplo(x) if x.starts_with("SOMA(") && x.contains(';'))));
        let mut estado=Estado::default();
        let texto="SOMA(valor1; valor2)".to_string();
        estado.atualizar(Evento::Copiar(texto.clone()),&pt);
        assert_eq!(estado.copiado.as_deref(),Some(texto.as_str()));
        let _:pelicano::Element<'_,Evento>=pt.view(&estado);
        estado.atualizar(Evento::LimparCopiado,&pt);
        assert!(estado.copiado.is_none());
        estado.atualizar(Evento::Copiar(texto),&pt);
        estado.atualizar(Evento::Buscar("x".into()),&pt);
        assert!(estado.copiado.is_none());
        assert!(texto_a_copiar(&Evento::Proximo).is_none());
    }
}
