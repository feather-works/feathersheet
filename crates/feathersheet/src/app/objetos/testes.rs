//! Testes da camada de objetos: desfazer por gesto, âncora nas células,
//! alvo das alças, barra/menus/aba montando nos dois temas, contexto,
//! texto, macro e área de transferência das formas.
use super::camada::{Alca, Camada, TipoGesto, TAMANHO_PADRAO};
use super::interface::SUB_FRENTE;
use crate::app::menu_contexto::ItemMenu;
use super::*;
use pelicano::Point;
use crate::compat::Retangulo as _;

fn app() -> App {
    let mut app = App::default();
    app.config.zoom = 100;
    // O catálogo de macros salvo na máquina não entra no teste.
    app.macro_catalogo = Default::default();
    app
}

fn lidos(app: &App) -> ObjetosAba {
    ObjetosAba::ler(app.workbook.aba(0).unwrap().sheet.ob.as_deref()).unwrap()
}

fn criar(app: &mut App, forma: &'static str, ret: Retangulo) -> u64 {
    let _ = app.update(Msg::Objetos(Evento::Escolher(forma)));
    assert_eq!(app.objetos.inserir, Some(forma));
    let _ = app.update(Msg::Objetos(Evento::Criar { forma, ret, espelhar: false }));
    assert!(app.objetos.inserir.is_none());
    app.objetos.selecionado.expect("a forma nova fica selecionada").1
}

#[test]
fn criar_mover_formatar_e_apagar_sao_um_desfazer_cada() {
    let mut app = app();
    let id = criar(&mut app, "retangulo", Retangulo::novo(130.0, 45.0, 160.0, 60.0));
    let criado = app.workbook.aba(0).unwrap().sheet.ob.clone();
    let o = lidos(&app).obter(id).cloned().unwrap();
    assert_eq!((o.de.linha, o.de.coluna), (1, 1), "âncora na célula B2");
    let ret = Retangulo::novo(300.0, 200.0, 160.0, 60.0);
    let _ = app.update(Msg::Objetos(Evento::Transformar { id, ret, giro: 30.0, medida: Medida::default() }));
    let _ = app.update(Msg::Objetos(Evento::Preenchimento(Some("#c00000"))));
    let _ = app.update(Msg::Objetos(Evento::Espessura(4.5)));
    let o = lidos(&app).obter(id).cloned().unwrap();
    assert_eq!((o.giro, o.aparencia.preenchimento.as_deref(), o.aparencia.espessura), (30.0, Some("#c00000"), 4.5));
    assert_eq!(o.retangulo(&ReguaAba(&app.workbook.aba(0).unwrap().sheet)), ret);
    // Delete apaga; quatro Ctrl+Z voltam ao recém-criado.
    assert!(app.apagar_objeto_selecionado());
    assert!(lidos(&app).objetos.is_empty());
    for _ in 0..4 {
        app.historico(false);
    }
    assert_eq!(app.workbook.aba(0).unwrap().sheet.ob, criado);
    app.historico(false);
    assert!(app.workbook.aba(0).unwrap().sheet.ob.is_none());
    // Seleção órfã depois do Ctrl+Z não quebra nada.
    assert!(app.objeto_selecionado().is_none());
    assert!(!app.apagar_objeto_selecionado());
    app.historico(true);
    assert_eq!(app.workbook.aba(0).unwrap().sheet.ob, criado);
}

#[test]
fn largura_da_coluna_estica_a_forma_e_esc_desfaz_a_escolha() {
    let mut app = app();
    let id = criar(&mut app, "elipse", Retangulo::novo(130.0, 45.0, 600.0, 60.0));
    let largura = |app: &App| lidos(app).obter(id).unwrap().retangulo(&ReguaAba(&app.workbook.aba(0).unwrap().sheet)).largura;
    let antes = largura(&app);
    app.workbook.aba_mut(0).unwrap().sheet.col_widths.insert(2, 300);
    assert!(
        (largura(&app) - antes - (300.0 - crate::grade::largura_padrao_da(&app.workbook.aba(0).unwrap().sheet))).abs() < 0.01,
        "coluna C (inteira dentro da elipse) mais larga estica a elipse"
    );
    let _ = app.update(Msg::Objetos(Evento::Escolher("estrela-5")));
    assert!(app.esc_objetos());
    assert!(app.objetos.inserir.is_none());
    let _ = app.update(Msg::Objetos(Evento::Selecionar(id)));
    assert!(app.objeto_selecionado().is_some());
    assert!(app.esc_objetos(), "Esc tira a seleção");
    assert!(!app.esc_objetos());
}

#[test]
fn camada_acha_alca_giro_e_objeto_e_ignora_area_vazia() {
    let mut app = app();
    let id = criar(&mut app, "elipse", Retangulo::novo(100.0, 100.0, 200.0, 100.0));
    let vista = app.vista_tinta().unwrap();
    let aba = app.workbook.aba(0).unwrap();
    let itens: Vec<ItemTela> = lidos(&app).objetos.iter().map(|o| ItemTela::de(o, &ReguaAba(&aba.sheet))).collect();
    let camada = Camada { itens, graficos: Vec::new(), selecionado: Some(id), marcados: vec![], inserir: None, vista, travar: false, editando: None };
    let r = camada.ret_tela(Retangulo::novo(100.0, 100.0, 200.0, 100.0));
    assert_eq!(camada.alvo(Point::new(r.x + r.width, r.y + r.height), false), Some((id, TipoGesto::Alca(Alca::Se))));
    assert_eq!(camada.alvo(Point::new(r.center_x(), r.y - 22.0), false), Some((id, TipoGesto::Girar)));
    assert_eq!(camada.alvo(r.center(), false), Some((id, TipoGesto::Mover)));
    assert_eq!(camada.alvo(Point::new(r.x + r.width + 40.0, r.center_y()), false), None);
    // Ponto da tela → absoluto.
    let p = camada.absoluto(Point::new(r.x, r.y));
    assert!((p.x - 100.0).abs() < 0.01 && (p.y - 100.0).abs() < 0.01, "{p:?}");
}

#[test]
fn forma_com_macro_executa_no_clique_e_ctrl_seleciona() {
    let mut app = app();
    app.macro_catalogo.macros.push(feather_macros::Macro { name: "Relatorio".into(), code: "log('ok')".into(), auto: false });
    let id = criar(&mut app, "retangulo", Retangulo::novo(100.0, 100.0, 200.0, 100.0));
    let _ = app.update(Msg::Objetos(Evento::AtribuirMacro));
    let _ = app.update(Msg::Objetos(Evento::MacroEscolher(Some("Relatorio".into()))));
    let _: Element<'_, Msg> = app.sobrepor_menu_formas(text("base").into());
    let _ = app.update(Msg::Objetos(Evento::MacroConfirmar));
    assert!(app.objetos.macro_dialogo.is_none());
    assert_eq!(lidos(&app).obter(id).unwrap().macro_nome.as_deref(), Some("Relatorio"));
    let _ = app.update(Msg::Objetos(Evento::Desselecionar));
    let vista = app.vista_tinta().unwrap();
    let aba = app.workbook.aba(0).unwrap();
    let itens: Vec<ItemTela> = lidos(&app).objetos.iter().map(|o| ItemTela::de(o, &ReguaAba(&aba.sheet))).collect();
    let camada = Camada { itens, graficos: Vec::new(), selecionado: None, marcados: vec![], inserir: None, vista, travar: false, editando: None };
    let centro = camada.ret_tela(Retangulo::novo(100.0, 100.0, 200.0, 100.0)).center();
    assert_eq!(camada.alvo(centro, false), Some((id, TipoGesto::Macro)));
    assert_eq!(camada.alvo(centro, true), Some((id, TipoGesto::Mover)), "Ctrl+clique seleciona");
    // "Nenhuma" tira a macro (outro Ctrl+Z).
    let _ = app.update(Msg::Objetos(Evento::Selecionar(id)));
    let _ = app.update(Msg::Objetos(Evento::AtribuirMacro));
    let _ = app.update(Msg::Objetos(Evento::MacroEscolher(None)));
    let _ = app.update(Msg::Objetos(Evento::MacroConfirmar));
    assert!(lidos(&app).obter(id).unwrap().macro_nome.is_none());
    app.historico(false);
    assert_eq!(lidos(&app).obter(id).unwrap().macro_nome.as_deref(), Some("Relatorio"));
}

#[test]
fn texto_da_forma_confirma_e_esc_cancela() {
    let mut app = app();
    let id = criar(&mut app, "elipse", Retangulo::novo(50.0, 50.0, 160.0, 80.0));
    let _ = app.update(Msg::Objetos(Evento::EditarTexto(id)));
    let _ = app.update(Msg::Objetos(Evento::TextoDigitado("  Etapa 1 ".into())));
    let _: Element<'_, Msg> = app.grade_com_objetos(text("grade").into());
    let _ = app.update(Msg::Objetos(Evento::TextoConfirmar));
    assert_eq!(lidos(&app).obter(id).unwrap().texto.as_deref(), Some("Etapa 1"));
    let _ = app.update(Msg::Objetos(Evento::EditarTexto(id)));
    let _ = app.update(Msg::Objetos(Evento::TextoDigitado("outro".into())));
    assert!(app.esc_objetos());
    assert_eq!(lidos(&app).obter(id).unwrap().texto.as_deref(), Some("Etapa 1"));
}

#[test]
fn copiar_colar_duplicar_e_ordem_pela_area_interna() {
    let mut app = app();
    let a = criar(&mut app, "retangulo", Retangulo::novo(40.0, 40.0, 100.0, 60.0));
    let _b = criar(&mut app, "elipse", Retangulo::novo(200.0, 40.0, 100.0, 60.0));
    let _ = app.update(Msg::Objetos(Evento::Selecionar(a)));
    let _ = app.update(Msg::Objetos(Evento::Copiar));
    let _ = app.update(Msg::Objetos(Evento::Colar));
    let _ = app.update(Msg::Objetos(Evento::Colar));
    let o = lidos(&app);
    assert_eq!(o.objetos.len(), 4);
    let regua = ReguaAba(&app.workbook.aba(0).unwrap().sheet);
    let ultimo = o.objetos.last().unwrap().retangulo(&regua);
    assert!((ultimo.x - 72.0).abs() < 0.01, "a segunda colagem anda mais um passo: {ultimo:?}");
    let _ = app.update(Msg::Objetos(Evento::Duplicar));
    assert_eq!(lidos(&app).objetos.len(), 5);
    // Ordem: a primeira vai para a frente (fim da lista).
    let _ = app.update(Msg::Objetos(Evento::Selecionar(a)));
    let _ = app.update(Msg::Objetos(Evento::Ordem(Ordem::Frente)));
    assert_eq!(lidos(&app).objetos.last().unwrap().id, a);
    // Recortar tira a forma; um Ctrl+Z a devolve.
    let _ = app.update(Msg::Objetos(Evento::Recortar));
    assert!(lidos(&app).obter(a).is_none());
    app.historico(false);
    assert!(lidos(&app).obter(a).is_some());
}

#[test]
fn trocar_forma_e_arredondar_cantos_pela_aba() {
    let mut app = app();
    let id = criar(&mut app, "retangulo", Retangulo::novo(40.0, 40.0, 200.0, 100.0));
    let _ = app.update(Msg::Objetos(Evento::CampoRaio("20".into())));
    let _ = app.update(Msg::Objetos(Evento::AplicarRaio));
    assert_eq!(lidos(&app).obter(id).unwrap().ajustes, vec![0.2; 4]);
    let _ = app.update(Msg::Objetos(Evento::AlternarMenu(ModoMenu::Trocar)));
    assert_eq!(app.objetos.menu, Some(ModoMenu::Trocar));
    let _ = app.update(Msg::Objetos(Evento::Escolher("losango")));
    let o = lidos(&app).obter(id).cloned().unwrap();
    assert_eq!((o.forma.as_str(), o.ajustes.len()), ("losango", 0));
    assert!(app.objetos.menu.is_none());
    // Tamanho com proporção travada.
    let _ = app.update(Msg::Objetos(Evento::TravarProporcao(true)));
    let _ = app.update(Msg::Objetos(Evento::CampoLargura("100".into())));
    assert_eq!(app.objetos.campos.altura, "50");
    let _ = app.update(Msg::Objetos(Evento::AplicarTamanho));
    let r = lidos(&app).obter(id).unwrap().retangulo(&ReguaAba(&app.workbook.aba(0).unwrap().sheet));
    assert!((r.largura - 100.0).abs() < 0.01 && (r.altura - 50.0).abs() < 0.01, "{r:?}");
}

#[test]
fn barra_menus_contexto_e_aba_montam_nos_dois_temas() {
    for escuro in [false, true] {
        let mut app = app();
        app.config.escuro = escuro;
        let id = criar(&mut app, "estrela-5", Retangulo::novo(50.0, 50.0, 100.0, 100.0));
        for p in [Painel::Contorno, Painel::Preenchimento] {
            let _ = app.update(Msg::Objetos(Evento::AbrirPainel(p)));
            let _: Element<'_, Msg> = app.grade_com_objetos(text("grade").into());
            let _: Element<'_, Msg> = app.sobrepor_menu_formas(text("base").into());
        }
        let _ = app.update(Msg::Objetos(Evento::AlternarMenu(ModoMenu::Inserir)));
        assert_eq!(app.objetos.menu, Some(ModoMenu::Inserir));
        let _: Element<'_, Msg> = app.sobrepor_menu_formas(text("base").into());
        let _ = app.update(Msg::Objetos(Evento::FecharMenu));
        assert!(app.objetos.menu.is_none());
        // Menu de contexto com o submenu "Trazer para frente" aberto.
        let _ = app.update(Msg::Objetos(Evento::Contexto(id)));
        let _ = app.update(Msg::Objetos(Evento::ContextoSub(Some(SUB_FRENTE))));
        let o = app.objeto_selecionado().unwrap();
        assert!(matches!(&app.itens_contexto(&o)[SUB_FRENTE], ItemMenu::Sub { rotulo, .. } if rotulo == "Trazer para frente"));
        let _: Element<'_, Msg> = app.sobrepor_menu_formas(text("base").into());
        let _ = app.update(Msg::Objetos(Evento::DoContexto(Box::new(Evento::Duplicar))));
        assert!(app.objetos.contexto.is_none());
        assert_eq!(lidos(&app).objetos.len(), 2);
        // Aba Editar forma: grupos e larguras batem; menus ▾ abrem.
        let _ = app.update(Msg::Objetos(Evento::FormatarForma));
        assert_eq!(app.faixa_ativa, AbaFaixa::EditarForma);
        assert_eq!(app.montar_grupos_faixa().len(), app.faixa_larguras().len());
        for m in [MenuFaixa::Frente, MenuFaixa::Tras, MenuFaixa::Girar, MenuFaixa::Alinhar] {
            let _ = app.update(Msg::Objetos(Evento::MenuFaixa(m)));
            let _: Element<'_, Msg> = app.sobrepor_menu_formas(text("base").into());
        }
        let _: Element<'_, Msg> = app.aba_editar_forma();
        // Tirar a seleção volta para Inserir.
        assert!(app.esc_objetos());
        while app.esc_objetos() {}
        assert_eq!(app.faixa_ativa, AbaFaixa::Inserir);
        assert_eq!(app.montar_grupos_faixa().len(), app.faixa_larguras().len());
    }
}

#[test]
fn captura_insere_formas_de_exemplo_e_seleciona_a_estrela() {
    let mut app = app();
    app.preparar_captura_objetos("1");
    let o = lidos(&app);
    assert_eq!(o.objetos.len(), 8);
    assert_eq!(app.objeto_selecionado().unwrap().forma, "estrela-5");
    assert!(o.objetos.iter().any(|x| x.texto.as_deref() == Some("Etapa 1")));
    assert_eq!(decimal(0.75), "0,75");
    assert_eq!(decimal(3.0), "3");
    for modo in ["menu", "painel", "contexto", "faixa", "ajuste"] {
        let mut app = self::app();
        app.preparar_captura_objetos(modo);
        let _: Element<'_, Msg> = app.grade_com_objetos(text("grade").into());
        let _: Element<'_, Msg> = app.sobrepor_menu_formas(text("base").into());
    }
    assert!(TAMANHO_PADRAO.0 > 0.0);
}

#[test]
fn icone_entra_na_celula_ativa_selecionado_so_traco_e_um_desfazer() {
    let mut app = app();
    let _ = app.update(Msg::Objetos(Evento::AlternarMenu(ModoMenu::Icones)));
    assert_eq!(app.objetos.menu, Some(ModoMenu::Icones));
    let _ = app.update(Msg::Objetos(Evento::BuscaIcones("casa".into())));
    assert!(feather_shapes::icones::buscar(&app.objetos.busca_icones, 10).iter().any(|i| i.id == "home"));
    app.linha = 3;
    app.coluna = 2;
    let _ = app.update(Msg::Objetos(Evento::InserirIcone("home")));
    assert!(app.objetos.menu.is_none(), "inserir fecha a galeria");
    let id = app.objetos.selecionado.expect("o ícone novo fica selecionado").1;
    let o = lidos(&app).obter(id).cloned().unwrap();
    assert_eq!((o.tipo, o.forma.as_str()), (modelo::TipoObjeto::Icone, "home"));
    assert_eq!((o.de.linha, o.de.coluna), (3, 2), "âncora na célula ativa C4");
    assert!(o.aparencia.preenchimento.is_none() && o.aparencia.contorno.is_some());
    let regua = ReguaAba(&app.workbook.aba(0).unwrap().sheet);
    let it = ItemTela::de(&o, &regua);
    assert!(it.icone && !it.linha && it.preenchimento.is_none());
    // "heart" também é um prstGeom de forma: o tipo decide, não o nome.
    let _ = app.update(Msg::Objetos(Evento::InserirIcone("heart")));
    let coracao = lidos(&app).objetos.last().cloned().unwrap();
    assert!(ItemTela::de(&coracao, &ReguaAba(&app.workbook.aba(0).unwrap().sheet)).icone);
    app.historico(false);
    app.historico(false);
    assert!(lidos(&app).objetos.is_empty());
}

#[test]
fn galeria_sem_busca_traz_todos_os_icones_uma_vez_com_os_populares_primeiro() {
    let mut app = app();
    let lista = app.icones_da_busca();
    let todos = feather_shapes::icones::todos().len();
    assert_eq!(lista.len(), todos, "rolagem infinita: todos, sem repetir");
    let unicos: std::collections::HashSet<&str> = lista.iter().map(|i| i.id).collect();
    assert_eq!(unicos.len(), todos);
    assert_eq!(lista[0].id, feather_shapes::icones::buscar("", 1)[0].id);
    // Mesmo termo: a mesma lista (cache), sem refazer a busca.
    assert!(Arc::ptr_eq(&lista, &app.icones_da_busca()));
    let _ = app.update(Msg::Objetos(Evento::RolarIcones(4000.0)));
    let _ = app.update(Msg::Objetos(Evento::BuscaIcones("seta".into())));
    assert_eq!(app.objetos.rolagem_icones, 0.0, "busca nova volta ao topo");
    let setas = app.icones_da_busca();
    assert!(setas.len() > 160, "sem o teto antigo de 160 resultados");
}

#[test]
fn wordart_insere_na_celula_ativa_desenha_contorno_e_cada_mudanca_e_um_desfazer() {
    use feather_shapes::wordart::{Transformacao, ESTILOS};
    let mut app = app();
    let _ = app.update(Msg::Objetos(Evento::AlternarMenu(ModoMenu::WordArt)));
    assert_eq!(app.objetos.menu, Some(ModoMenu::WordArt));
    let _: Element<'_, Msg> = app.sobrepor_menu_formas(text("base").into());
    app.linha = 4;
    app.coluna = 1;
    let _ = app.update(Msg::Objetos(Evento::EstiloWordArt(2)));
    let id = app.objetos.selecionado.expect("o WordArt novo fica selecionado").1;
    let o = lidos(&app).obter(id).cloned().unwrap();
    assert_eq!((o.tipo, o.forma.as_str()), (modelo::TipoObjeto::Wordart, "reto"));
    assert_eq!((o.de.linha, o.de.coluna), (4, 1), "âncora na célula ativa B5");
    assert_eq!(o.texto.as_deref(), Some(wordart::TEXTO_PADRAO));
    assert_eq!(o.aparencia.preenchimento.as_deref(), Some(ESTILOS[2].preenchimento));
    assert_eq!(wordart::chave_estilo(&o), Some("dourado"));
    assert!(o.extras.contains_key("sombra"), "Dourado tem sombra");
    let it = ItemTela::de(&o, &ReguaAba(&app.workbook.aba(0).unwrap().sheet));
    assert!(it.wordart.is_some() && !it.linha && !it.icone);
    // Contorno não vazio, com o miolo do "O" e a deformação mudando os pontos.
    let reto = wordart::contornos("O", Transformacao::Reto, 1.0);
    assert!(reto.0.len() >= 2, "O tem contorno externo e interno");
    assert_ne!(reto.0, wordart::contornos("O", Transformacao::Arco, 1.0).0);
    assert!(wordart::caminho("Seu texto", it.wordart.as_ref().unwrap(), 300.0, 80.0, (false, false)).is_some());
    // Galeria e barra montam com o WordArt selecionado (deformação à vista).
    let _: Element<'_, Msg> = app.sobrepor_menu_formas(text("base").into());
    let _: Element<'_, Msg> = app.grade_com_objetos(text("grade").into());
    let _ = app.grupos_editar_forma();

    // Trocar estilo, deformar e sombra: um Ctrl+Z cada.
    let _ = app.update(Msg::Objetos(Evento::EstiloWordArt(1)));
    let o = lidos(&app).obter(id).cloned().unwrap();
    assert_eq!(wordart::chave_estilo(&o), Some("contornado"));
    assert_eq!(o.aparencia.contorno.as_deref(), Some(ESTILOS[1].contorno));
    assert!(!o.extras.contains_key("sombra"), "Contornado não tem sombra");
    assert_eq!(lidos(&app).objetos.len(), 1, "com WordArt selecionado o estilo troca, não insere");
    let _ = app.update(Msg::Objetos(Evento::DeformarWordArt(Transformacao::Arco, 0.7)));
    let _ = app.update(Msg::Objetos(Evento::SombraWordArt(true)));
    let o = lidos(&app).obter(id).cloned().unwrap();
    assert_eq!((o.forma.as_str(), o.ajustes.clone()), ("arco", vec![0.7]));
    assert!(o.extras.contains_key("sombra"));
    app.historico(false);
    assert!(!lidos(&app).obter(id).unwrap().extras.contains_key("sombra"));
    app.historico(false);
    assert_eq!(lidos(&app).obter(id).unwrap().forma, "reto");
    app.historico(false);
    assert_eq!(wordart::chave_estilo(lidos(&app).obter(id).unwrap()), Some("dourado"));
    app.historico(false);
    assert!(lidos(&app).objetos.is_empty(), "inserir é um Ctrl+Z só");
}

#[test]
fn wordart_texto_pelo_f2_e_captura_abre_a_galeria() {
    let mut app = app();
    let _ = app.update(Msg::Objetos(Evento::EstiloWordArt(0)));
    let id = app.objetos.selecionado.unwrap().1;
    let _ = app.update(Msg::Objetos(Evento::EditarTexto(id)));
    let _ = app.update(Msg::Objetos(Evento::TextoDigitado("Vendas".into())));
    let _ = app.update(Msg::Objetos(Evento::TextoConfirmar));
    assert_eq!(lidos(&app).obter(id).unwrap().texto.as_deref(), Some("Vendas"));

    let mut app = self::app();
    app.preparar_captura_objetos("wordart");
    assert_eq!(app.objetos.menu, Some(ModoMenu::WordArt));
    let lista = lidos(&app);
    assert_eq!(lista.objetos.iter().filter(|o| o.tipo == modelo::TipoObjeto::Wordart).count(), 4);
    let _: Element<'_, Msg> = app.sobrepor_menu_formas(text("base").into());
}

#[test]
fn alinhamento_do_texto_grava_desfaz_e_posiciona() {
    let mut app = app();
    let id = criar(&mut app, "retangulo", Retangulo::novo(100.0, 50.0, 200.0, 100.0));
    assert!(!app.workbook.aba(0).unwrap().sheet.ob.as_deref().unwrap().contains("alinhar"), "padrão não grava");
    let _ = app.update(Msg::Objetos(Evento::AlinharTextoH(modelo::AlinharH::Esquerda)));
    let _ = app.update(Msg::Objetos(Evento::AlinharTextoV(modelo::AlinharV::Topo)));
    let o = lidos(&app).obter(id).cloned().unwrap();
    assert_eq!((o.alinhar.h, o.alinhar.v), (modelo::AlinharH::Esquerda, modelo::AlinharV::Topo));
    assert!(app.workbook.aba(0).unwrap().sheet.ob.as_deref().unwrap().contains("\"alinhar\""));
    let r = crate::compat::Rectangle::new(Point::new(10.0, 20.0), pelicano::Size::new(200.0, 100.0));
    let (p, h, v) = super::camada::posicao_texto(r, o.alinhar, 1.0);
    assert_eq!((p.x, p.y), (17.0, 27.0));
    assert_eq!((h, v), (pelicano::Align::Start, pelicano::Align::Start));
    app.historico(false);
    assert_eq!(lidos(&app).obter(id).unwrap().alinhar.h, modelo::AlinharH::Esquerda);
    app.historico(false);
    assert!(lidos(&app).obter(id).unwrap().alinhar.e_padrao(), "dois Ctrl+Z voltam ao centro/meio");
}

#[test]
fn caixa_de_texto_nasce_branca_e_editando() {
    let mut app = app();
    let _ = app.update(Msg::Objetos(Evento::CaixaTexto));
    assert_eq!(app.objetos.inserir, Some("retangulo"));
    let _ = app.update(Msg::Objetos(Evento::Criar { forma: "retangulo", ret: Retangulo::novo(10.0, 10.0, 120.0, 60.0), espelhar: false }));
    let o = &lidos(&app).objetos[0];
    assert_eq!(o.aparencia.preenchimento.as_deref(), Some("#ffffff"));
    assert_eq!(app.objetos.texto.as_ref().map(|t| t.0), Some(o.id));
    // A próxima forma do menu volta ao normal.
    let id = criar(&mut app, "retangulo", Retangulo::novo(200.0, 10.0, 50.0, 50.0));
    assert_ne!(lidos(&app).objetos.iter().find(|o| o.id == id).unwrap().aparencia.preenchimento.as_deref(), Some("#ffffff"));
}

/// #49: arquivo do disco com forma ligada a macro fica bloqueado, e o clique
/// na forma não roda a macro até a pessoa ativar.
#[test]
fn forma_com_macro_respeita_o_bloqueio_de_macros() {
    let mut app = app();
    app.macro_catalogo.macros.push(feather_macros::Macro { name: "Marcar".into(), code: "sheet.set('A1','RODOU')".into(), auto: false });
    let id = criar(&mut app, "retangulo", Retangulo::novo(100.0, 100.0, 200.0, 100.0));
    let _ = app.update(Msg::Objetos(Evento::AtribuirMacro));
    let _ = app.update(Msg::Objetos(Evento::MacroEscolher(Some("Marcar".into()))));
    let _ = app.update(Msg::Objetos(Evento::MacroConfirmar));
    app.bloquear_macros_do_arquivo();
    assert!(app.macros_bloqueadas, "a forma com macro conta para o aviso");
    app.aviso_macros = false;
    let _ = app.update(Msg::Objetos(Evento::ExecutarMacro(id)));
    assert_eq!(app.workbook.aba(0).unwrap().sheet.get_raw(0, 0), "", "bloqueada: não roda");
    assert!(app.aviso_macros, "o clique reabre o Ativar macros?");
    app.macros_bloqueadas = false;
    let _ = app.update(Msg::Objetos(Evento::ExecutarMacro(id)));
    assert_eq!(app.workbook.aba(0).unwrap().sheet.get_raw(0, 0), "RODOU");
}

#[test]
fn macro_move_e_esconde_a_forma() {
    let mut w = feathersheet_core::planilha::workbook::Workbook::new();
    w.editar(0, |s| { s.alterar_objetos(Some(r##"{"v":1,"objetos":[{"id":1,"forma":"rect","de":{"linha":0,"coluna":0},"ate":{"linha":2,"coluna":2},"nome":"Botão 1"}]}"##.into())); });
    let r = feathersheet_macros::executar(&mut w, 0, r#"const b = sheet.shape("Button 1"); b.left = 75; b.top = 30; b.width = 150; b.height = 45; b.visible = false;"#);
    assert!(r.erro.is_none(), "{:?}", r.erro);
    assert!(super::aplicar_formas_da_macro(&mut w, &r.formas).is_empty());
    let aba = w.aba(0).unwrap();
    let id = aba.id;
    let o = &modelo::ler_da_aba(&aba.sheet).objetos[0];
    let ret = o.retangulo(&ReguaAba(&aba.sheet));
    assert_eq!((ret.x.round(), ret.y.round(), ret.largura.round(), ret.altura.round()), (100.0, 40.0, 200.0, 60.0), "pontos × 4/3");
    assert_eq!(o.extras.get("oculto"), Some(&serde_json::Value::Bool(true)));
    assert!(!super::aplicar_formas_da_macro(&mut w, &[feathersheet_macros::PedidoForma { aba: id, nome: "Nada".into(), esquerda: Some(1.0), topo: None, largura: None, altura: None }]).is_empty());
}

/// O CopyPicture + Paste da macro vira uma figura: PNG que abre, no canto pedido, com a largura
/// em pontos e a altura na proporção; um Ctrl+Z tira.
#[test]
fn macro_cola_imagem_do_intervalo() {
    let mut app = app();
    app.workbook.inserir_aba("Dados", 1);
    app.workbook.escrever_celula(1, 0, 0, "Total".into());
    app.workbook.escrever_celula(1, 1, 1, "=2+3".into());
    let codigo = "sheet.pastePicture('A1:B3', 'C5', { sheet: 'Dados' }).width = 300;";
    let r = app.rodar_macro(historico_macros::GatilhoMacro::manual("teste"), "M", codigo, Vec::new()).unwrap();
    assert!(r.erro.is_none() && app.macro_mensagens.is_empty(), "{:?} {:?}", r.erro, app.macro_mensagens);
    let o = lidos(&app).objetos.pop().expect("figura colada");
    assert_eq!(o.tipo, modelo::TipoObjeto::Imagem);
    assert_eq!((o.de.linha, o.de.coluna), (4, 2), "canto em C5");
    let regua = ReguaAba(&app.workbook.aba(0).unwrap().sheet);
    let ret = o.retangulo(&regua);
    assert!((ret.largura - 400.0).abs() < 0.5, "300 pt = 400 px: {}", ret.largura);
    assert!((ret.altura - 400.0 * 84.0 / 244.0).abs() < 0.5, "proporção de 244 × 84 px: {}", ret.altura);
    let img = figura::pixels(o.imagem.as_ref().unwrap()).expect("PNG válido");
    assert_eq!(img.dimensions(), (488, 168), "no dobro da resolução");
    app.update(Msg::Desfazer);
    assert!(lidos(&app).objetos.is_empty(), "um Ctrl+Z tira a figura");
}


#[test]
fn smartart_insere_todas_as_formas_do_modelo_num_desfazer_so() {
    use feather_shapes::diagramas::{modelo, Categoria};
    let mut app = app();
    let _ = app.update(Msg::Objetos(Evento::AlternarMenu(ModoMenu::Diagramas)));
    assert_eq!(app.objetos.menu, Some(ModoMenu::Diagramas));
    let k = Categoria::TODAS.iter().position(|&c| c == Categoria::Processos).unwrap();
    let _ = app.update(Msg::Objetos(Evento::InserirDiagrama(k)));
    assert!(app.objetos.menu.is_none(), "inserir fecha o menu");
    let esperado = modelo(Categoria::Processos, 0.0, 0.0, 480.0, 240.0);
    let objs = lidos(&app).objetos.clone();
    assert_eq!(objs.len(), esperado.len());
    assert!(objs.iter().any(|o| o.texto.as_deref() == Some("Executar")), "texto do modelo vira texto da forma");
    assert!(app.objetos.selecionado.is_some());
    app.historico(false);
    assert!(lidos(&app).objetos.is_empty(), "um Ctrl+Z tira o diagrama inteiro");
}

#[test]
fn painel_de_selecao_oculta_e_muda_a_ordem() {
    let mut app = app();
    let a = criar(&mut app, "retangulo", Retangulo::novo(130.0, 45.0, 100.0, 60.0));
    let b = criar(&mut app, "elipse", Retangulo::novo(300.0, 45.0, 100.0, 60.0));
    let _ = app.update(Msg::Objetos(Evento::PainelSelecao));
    assert!(app.objetos.painel_selecao);
    // Ocultar o selecionado tira a seleção; mostrar volta.
    let _ = app.update(Msg::Objetos(Evento::AlternarOculto(b)));
    assert_eq!(lidos(&app).obter(b).unwrap().extras.get("oculto"), Some(&serde_json::Value::Bool(true)));
    assert!(app.objeto_selecionado().is_none());
    let _ = app.update(Msg::Objetos(Evento::AlternarOculto(b)));
    assert!(lidos(&app).obter(b).unwrap().extras.get("oculto").is_none());
    // Avançar o de trás (a) o leva para a frente de b.
    let _ = app.update(Msg::Objetos(Evento::OrdemDe(a, Ordem::Avancar)));
    let ordem: Vec<u64> = lidos(&app).objetos.iter().map(|o| o.id).collect();
    assert_eq!(ordem, [b, a]);
    // O grupo Organizar aparece na aba Layout da Página.
    let _ = app.grupos_layout_pagina();
}

#[test]
fn agrupar_move_junto_e_desagrupar_solta() {
    let mut app = app();
    let a = criar(&mut app, "retangulo", Retangulo::novo(40.0, 40.0, 100.0, 60.0));
    let b = criar(&mut app, "elipse", Retangulo::novo(200.0, 40.0, 100.0, 60.0));
    let regua_ret = |app: &App, id| lidos(app).obter(id).unwrap().retangulo(&ReguaAba(&app.workbook.aba(0).unwrap().sheet));
    // Sem a segunda forma na seleção, Agrupar não faz nada.
    let _ = app.update(Msg::Objetos(Evento::Selecionar(a)));
    let _ = app.update(Msg::Objetos(Evento::Agrupar));
    assert!(super::grupo_de(lidos(&app).obter(a).unwrap()).is_none());
    let _ = app.update(Msg::Objetos(Evento::SelecionarMais(b)));
    assert_eq!(app.objetos.mais, vec![b]);
    let _ = app.update(Msg::Objetos(Evento::Agrupar));
    assert_eq!(super::grupo_de(lidos(&app).obter(b).unwrap()), super::grupo_de(lidos(&app).obter(a).unwrap()));
    assert!(super::grupo_de(lidos(&app).obter(a).unwrap()).is_some());
    // Mover a leva b pelo mesmo tanto.
    let antes_b = regua_ret(&app, b);
    let _ = app.update(Msg::Objetos(Evento::Transformar { id: a, ret: Retangulo::novo(140.0, 100.0, 100.0, 60.0), giro: 0.0, medida: Medida::default() }));
    let depois_b = regua_ret(&app, b);
    assert!(((depois_b.x - antes_b.x) - 100.0).abs() < 0.5 && ((depois_b.y - antes_b.y) - 60.0).abs() < 0.5, "{antes_b:?} → {depois_b:?}");
    // A cópia colada não entra no grupo.
    let _ = app.update(Msg::Objetos(Evento::Duplicar));
    let copia = app.objetos.selecionado.unwrap().1;
    assert!(super::grupo_de(lidos(&app).obter(copia).unwrap()).is_none());
    // Desagrupar solta as duas; um Ctrl+Z volta o grupo.
    let _ = app.update(Msg::Objetos(Evento::Selecionar(b)));
    let _ = app.update(Msg::Objetos(Evento::Desagrupar));
    assert!(lidos(&app).objetos.iter().all(|o| super::grupo_de(o).is_none()));
    app.historico(false);
    assert!(super::grupo_de(lidos(&app).obter(a).unwrap()).is_some());
}

/// #79: esticar uma forma do grupo estica o grupo inteiro a partir da borda parada; girar uma forma (pela alça ou
/// por Girar 90°) roda o grupo em volta do centro dele, e cada forma ganha o mesmo giro.
#[test]
fn grupo_estica_e_gira_inteiro() {
    let mut app = app();
    let a = criar(&mut app, "retangulo", Retangulo::novo(40.0, 40.0, 100.0, 60.0));
    let b = criar(&mut app, "elipse", Retangulo::novo(200.0, 40.0, 100.0, 60.0));
    let _ = app.update(Msg::Objetos(Evento::Selecionar(a)));
    let _ = app.update(Msg::Objetos(Evento::SelecionarMais(b)));
    let _ = app.update(Msg::Objetos(Evento::Agrupar));
    let ret = |app: &App, id| lidos(app).obter(id).unwrap().retangulo(&ReguaAba(&app.workbook.aba(0).unwrap().sheet));
    let perto = |r: Retangulo, x: f32, y: f32, l: f32, h: f32| (r.x - x).abs() < 1.0 && (r.y - y).abs() < 1.0
        && (r.largura - l).abs() < 1.0 && (r.altura - h).abs() < 1.0;
    // a dobra de largura puxando a borda direita (x parado em 40): b, a 160 px da borda, vai para 320 e dobra.
    let _ = app.update(Msg::Objetos(Evento::Transformar { id: a, ret: Retangulo::novo(40.0, 40.0, 200.0, 60.0), giro: 0.0, medida: Medida::default() }));
    let rb = ret(&app, b);
    assert!(perto(rb, 360.0, 40.0, 200.0, 60.0), "{rb:?}");
    // Girar a 180° pela alça: o grupo (x de 40 a 560, centro 300) troca de lado; b ganha o giro.
    let _ = app.update(Msg::Objetos(Evento::Transformar { id: a, ret: ret(&app, a), giro: 180.0, medida: Medida::default() }));
    let (ra, rb) = (ret(&app, a), ret(&app, b));
    assert!(perto(ra, 360.0, 40.0, 200.0, 60.0) && perto(rb, 40.0, 40.0, 200.0, 60.0), "{ra:?} {rb:?}");
    assert!((lidos(&app).obter(b).unwrap().giro - 180.0).abs() < 0.01);
    // Girar 90° pelo menu, com a selecionada no grupo: as duas giram e trocam de lugar em volta do centro.
    let _ = app.update(Msg::Objetos(Evento::Selecionar(a)));
    let _ = app.update(Msg::Objetos(Evento::Girar(Giro::Direita90)));
    let (oa, ob) = (lidos(&app).obter(a).unwrap().clone(), lidos(&app).obter(b).unwrap().clone());
    assert!((oa.giro - 270.0).abs() < 0.01 && (ob.giro - 270.0).abs() < 0.01, "{} {}", oa.giro, ob.giro);
    let (ra, rb) = (ret(&app, a), ret(&app, b));
    assert!((ra.x - rb.x).abs() < 1.0 && (ra.y - rb.y).abs() > 100.0, "lado a lado vira um sobre o outro: {ra:?} {rb:?}");
    // Forma solta continua girando sozinha.
    let c = criar(&mut app, "retangulo", Retangulo::novo(600.0, 300.0, 50.0, 50.0));
    let _ = app.update(Msg::Objetos(Evento::Selecionar(c)));
    let _ = app.update(Msg::Objetos(Evento::Girar(Giro::Direita90)));
    assert!((lidos(&app).obter(c).unwrap().giro - 90.0).abs() < 0.01);
    assert!((lidos(&app).obter(b).unwrap().giro - 270.0).abs() < 0.01, "o grupo não mexe");
}

/// Texto alternativo: só imagem abre o diálogo; OK grava (aparado), em branco tira, Ctrl+Z volta.
#[test]
fn texto_alternativo_da_imagem() {
    let mut app = app();
    let id = criar(&mut app, "retangulo", Retangulo::novo(100.0, 100.0, 200.0, 100.0));
    let _ = app.update(Msg::Objetos(Evento::TextoAlt));
    assert!(app.objetos.texto_alt.is_none(), "forma comum não tem texto alternativo");
    let mut ob = lidos(&app);
    let o = ob.objetos.iter_mut().find(|o| o.id == id).unwrap();
    o.tipo = modelo::TipoObjeto::Imagem;
    o.imagem = Some(modelo::ImagemObjeto { src: "data:image/png;base64,".into(), duotom: None, recorte: None, texto_alt: None });
    app.workbook.editar(0, |s| s.ob = ob.gravar());
    let _ = app.update(Msg::Objetos(Evento::TextoAlt));
    let _ = app.update(Msg::Objetos(Evento::TextoAltDigitado("  Logo da firma ".into())));
    let _: Element<'_, Msg> = app.sobrepor_menu_formas(text("base").into());
    let _ = app.update(Msg::Objetos(Evento::TextoAltConfirmar));
    let alt = |app: &App| lidos(app).obter(id).unwrap().imagem.clone().unwrap().texto_alt;
    assert_eq!(alt(&app).as_deref(), Some("Logo da firma"));
    let _ = app.update(Msg::Objetos(Evento::TextoAlt));
    let _ = app.update(Msg::Objetos(Evento::TextoAltDigitado("   ".into())));
    let _ = app.update(Msg::Objetos(Evento::TextoAltConfirmar));
    assert_eq!(alt(&app), None);
    app.update(Msg::Desfazer);
    assert_eq!(alt(&app).as_deref(), Some("Logo da firma"));
}

/// Seleção de várias sem agrupar: arrastar uma das marcadas leva as outras; Delete leva todas num Ctrl+Z só.
#[test]
fn selecao_de_varias_move_e_exclui_junto() {
    let mut app = app();
    let a = criar(&mut app, "retangulo", Retangulo::novo(40.0, 40.0, 100.0, 60.0));
    let b = criar(&mut app, "elipse", Retangulo::novo(200.0, 40.0, 100.0, 60.0));
    let c = criar(&mut app, "elipse", Retangulo::novo(400.0, 40.0, 100.0, 60.0));
    let ret = |app: &App, id| lidos(app).obter(id).unwrap().retangulo(&ReguaAba(&app.workbook.aba(0).unwrap().sheet));
    let _ = app.update(Msg::Objetos(Evento::Selecionar(a)));
    let _ = app.update(Msg::Objetos(Evento::SelecionarMais(b)));
    let (antes_a, antes_c) = (ret(&app, a), ret(&app, c));
    // Arrasta b (a marcada, não a principal): a anda o mesmo tanto, c fica.
    let _ = app.update(Msg::Objetos(Evento::Transformar { id: b, ret: Retangulo::novo(250.0, 70.0, 100.0, 60.0), giro: 0.0, medida: Medida::default() }));
    let depois_a = ret(&app, a);
    assert!(((depois_a.x - antes_a.x) - 50.0).abs() < 0.5 && ((depois_a.y - antes_a.y) - 30.0).abs() < 0.5, "{antes_a:?} → {depois_a:?}");
    assert_eq!(ret(&app, c).x, antes_c.x);
    assert_eq!(app.objetos.mais, vec![b], "mover não desfaz a seleção");
    assert!(app.apagar_objeto_selecionado());
    assert!(lidos(&app).obter(a).is_none() && lidos(&app).obter(b).is_none() && lidos(&app).obter(c).is_some());
    app.historico(false);
    assert!(lidos(&app).obter(a).is_some() && lidos(&app).obter(b).is_some());
}
