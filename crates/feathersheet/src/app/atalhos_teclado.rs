//! Os atalhos de teclado da planilha numa tabela só: o teclado, Configurações ▸ Atalhos e a Ajuda F1 leem
//! daqui. Os padrões são os do Excel; cada um pode ser trocado (o `id` é a chave em `config.atalhos`) e os
//! `outros` (variantes do Excel, como Ctrl+2 para negrito) valem enquanto o atalho não foi trocado.
use super::*;

pub(super) struct Atalho {
    pub id: &'static str,
    pub nome: &'static str,
    pub grupo: &'static str,
    pub padrao: &'static str,
    pub outros: &'static [&'static str],
}

const fn a(id: &'static str, nome: &'static str, grupo: &'static str, padrao: &'static str, outros: &'static [&'static str]) -> Atalho {
    Atalho { id, nome, grupo, padrao, outros }
}

const ARQ: &str = "Arquivo";
const EDI: &str = "Edição";
const FMT: &str = "Formatação";
const SEL: &str = "Seleção, linhas e colunas";
const ABA: &str = "Abas";
const DAD: &str = "Dados";
const FOR: &str = "Fórmulas";
const EXI: &str = "Exibir";

pub(super) const ATALHOS: &[Atalho] = &[
    a("novo", "Nova pasta", ARQ, "Ctrl+N", &[]),
    a("abrir", "Abrir", ARQ, "Ctrl+O", &["Ctrl+F12"]),
    a("save", "Salvar documento", ARQ, "Ctrl+S", &["Shift+F12"]),
    a("saveAs", "Salvar como…", ARQ, "Ctrl+Shift+S", &[]),
    a("imprimir", "Imprimir", ARQ, "Ctrl+P", &["Ctrl+F2"]),
    a("fechar", "Fechar pasta", ARQ, "Ctrl+W", &["Ctrl+F4"]),

    a("desfazer", "Desfazer", EDI, "Ctrl+Z", &[]),
    a("refazer", "Refazer", EDI, "Ctrl+Y", &["Ctrl+Shift+Z"]),
    a("recortar", "Recortar", EDI, "Ctrl+X", &[]),
    a("copiar", "Copiar", EDI, "Ctrl+C", &[]),
    a("colar", "Colar", EDI, "Ctrl+V", &[]),
    a("colarEspecial", "Colar especial…", EDI, "Ctrl+Alt+V", &[]),
    a("colarValores", "Colar somente valores", EDI, "Ctrl+Shift+V", &[]),
    a("localizar", "Localizar", EDI, "Ctrl+F", &["Shift+F5"]),
    a("findReplace", "Localizar e substituir", EDI, "Ctrl+H", &[]),
    a("irPara", "Ir para…", EDI, "Ctrl+G", &["F5"]),
    a("preencherBaixo", "Preencher para baixo", EDI, "Ctrl+D", &[]),
    a("preencherDireita", "Preencher para a direita", EDI, "Ctrl+R", &[]),
    a("preenchimentoRelampago", "Preenchimento relâmpago", EDI, "Ctrl+E", &[]),
    a("dataDeHoje", "Data de hoje", EDI, "Ctrl+;", &[]),
    a("horaAgora", "Hora de agora", EDI, "Ctrl+Shift+:", &["Ctrl+Shift+;"]),
    a("inserirCelulas", "Inserir células…", EDI, "Ctrl+Shift+=", &["Ctrl++", "Ctrl+Shift++"]),
    a("excluirCelulas", "Excluir células…", EDI, "Ctrl+-", &[]),
    a("link", "Inserir link", EDI, "Ctrl+K", &[]),
    a("pesquisarComandos", "Pesquisar comandos", EDI, "Alt+Q", &[]),
    a("comentario", "Novo comentário", EDI, "Shift+F2", &[]),
    a("ortografia", "Verificar ortografia", EDI, "F7", &[]),

    a("negrito", "Negrito", FMT, "Ctrl+B", &["Ctrl+2"]),
    a("italico", "Itálico", FMT, "Ctrl+I", &["Ctrl+3"]),
    a("sublinhado", "Sublinhado", FMT, "Ctrl+U", &["Ctrl+4"]),
    a("tachado", "Tachado", FMT, "Ctrl+5", &[]),
    a("formatarCelulas", "Formatar células…", FMT, "Ctrl+1", &[]),
    a("formatoGeral", "Formato Geral", FMT, "Ctrl+Shift+~", &["Ctrl+Shift+`"]),
    a("formatoNumero", "Formato Número", FMT, "Ctrl+Shift+!", &["Ctrl+Shift+1"]),
    a("formatoData", "Formato Data", FMT, "Ctrl+Shift+#", &["Ctrl+Shift+3"]),
    a("formatoHora", "Formato Hora", FMT, "Ctrl+Shift+@", &["Ctrl+Shift+2"]),
    a("formatoMoeda", "Formato Moeda", FMT, "Ctrl+Shift+$", &["Ctrl+Shift+4"]),
    a("formatoPorcentagem", "Formato Porcentagem", FMT, "Ctrl+Shift+%", &["Ctrl+Shift+5"]),
    a("bordaContorno", "Bordas em volta", FMT, "Ctrl+Shift+&", &["Ctrl+Shift+7"]),
    a("semBordas", "Sem bordas", FMT, "Ctrl+Shift+_", &["Ctrl+Shift+-"]),
    a("recuoMais", "Aumentar recuo", FMT, "Ctrl+Alt+Tab", &[]),
    a("recuoMenos", "Diminuir recuo", FMT, "Ctrl+Alt+Shift+Tab", &[]),

    a("selecionarTudo", "Selecionar tudo", SEL, "Ctrl+A", &["Ctrl+Shift+Space"]),
    a("selecionarColuna", "Selecionar a coluna", SEL, "Ctrl+Space", &[]),
    a("selecionarLinha", "Selecionar a linha", SEL, "Shift+Space", &[]),
    a("regiaoAtual", "Selecionar a região atual", SEL, "Ctrl+Shift+*", &["Ctrl+Shift+8", "Ctrl+*"]),
    a("somenteVisiveis", "Selecionar só as visíveis", SEL, "Alt+;", &[]),
    a("selecionarComentarios", "Selecionar células com comentário", SEL, "Ctrl+Shift+O", &[]),
    a("precedentes", "Selecionar precedentes", SEL, "Ctrl+[", &[]),
    a("dependentes", "Selecionar dependentes", SEL, "Ctrl+]", &[]),
    a("matrizDerramada", "Selecionar a matriz derramada", SEL, "Ctrl+/", &["Ctrl+Shift+/"]),
    a("ocultarLinha", "Ocultar linhas", SEL, "Ctrl+9", &[]),
    a("ocultarColuna", "Ocultar colunas", SEL, "Ctrl+0", &[]),
    a("reexibirLinhas", "Reexibir linhas", SEL, "Ctrl+Shift+(", &["Ctrl+Shift+9"]),
    a("reexibirColunas", "Reexibir colunas", SEL, "Ctrl+Shift+)", &["Ctrl+Shift+0"]),
    a("agrupar", "Agrupar", SEL, "Alt+Shift+ArrowRight", &[]),
    a("desagrupar", "Desagrupar", SEL, "Alt+Shift+ArrowLeft", &[]),

    a("novaAba", "Nova aba", ABA, "Shift+F11", &["Alt+Shift+F1"]),
    a("proximaAba", "Próxima aba", ABA, "Ctrl+PageDown", &[]),
    a("abaAnterior", "Aba anterior", ABA, "Ctrl+PageUp", &[]),
    a("moverAbaDireita", "Mover a aba para a direita", ABA, "Alt+Shift+PageDown", &[]),
    a("moverAbaEsquerda", "Mover a aba para a esquerda", ABA, "Alt+Shift+PageUp", &[]),

    a("createTable", "Criar tabela", DAD, "Ctrl+T", &["Ctrl+L"]),
    a("toggleFilter", "Alternar filtro", DAD, "Ctrl+Shift+L", &[]),
    a("reaplicarFiltro", "Reaplicar filtro", DAD, "Ctrl+Alt+L", &[]),
    a("autoSoma", "AutoSoma", DAD, "Alt+=", &[]),
    a("inserirGrafico", "Inserir gráfico", DAD, "Alt+F1", &[]),

    a("toggleFormulas", "Mostrar fórmulas", FOR, "Ctrl+`", &[]),
    a("inserirFuncao", "Inserir função", FOR, "Shift+F3", &[]),
    a("gerenciadorNomes", "Gerenciador de nomes", FOR, "Ctrl+F3", &[]),
    a("criarNomes", "Criar nomes da seleção", FOR, "Ctrl+Shift+F3", &[]),
    a("calcularAgora", "Calcular agora", FOR, "F9", &[]),
    a("calcularPlanilha", "Calcular a planilha", FOR, "Shift+F9", &[]),
    a("calcularTudo", "Recalcular tudo", FOR, "Ctrl+Alt+F9", &[]),

    a("telaInteira", "Tela inteira", EXI, "F11", &[]),
    a("memoryProfiler", "Monitor de memória", EXI, "Ctrl+Shift+M", &[]),
    a("macros", "Editor de macros", EXI, "Alt+F11", &[]),
];

/// Os grupos na ordem da tabela, para Configurações e a Ajuda.
pub(super) fn grupos() -> Vec<&'static str> {
    let mut v: Vec<&'static str> = Vec::new();
    for x in ATALHOS { if !v.contains(&x.grupo) { v.push(x.grupo); } }
    v
}

/// O atalho em uso: o escolhido pelo usuário ou o padrão.
pub(super) fn em_uso<'a>(app: &'a App, x: &'a Atalho) -> &'a str {
    app.config.atalhos.get(x.id).map(String::as_str).unwrap_or(x.padrao)
}

/// A combinação aciona este atalho? As variantes do Excel só enquanto o padrão não foi trocado.
fn aciona(app: &App, x: &Atalho, combo: &str) -> bool {
    match app.config.atalhos.get(x.id) {
        Some(escolhido) => escolhido == combo,
        None => x.padrao == combo || x.outros.contains(&combo),
    }
}

/// O comando da combinação pressionada, se alguma linha da tabela a usa.
pub(super) fn comando_do_atalho(app: &App, combo: &str) -> Option<Msg> {
    ATALHOS.iter().find(|x| aciona(app, x, combo)).and_then(|x| comando(app, x.id))
}

/// Ninguém mais pode usar a combinação; Ctrl/Alt ou tecla de função, para não engolir a digitação.
pub(super) fn atalho_valido(app: &App, id: &str, combo: &str) -> Result<(), &'static str> {
    let funcao = combo.rsplit('+').next().is_some_and(|t| t.len() >= 2 && t.starts_with('F') && t[1..].chars().all(|c| c.is_ascii_digit()));
    if (!combo.contains("Ctrl+") && !combo.contains("Alt+") && !funcao) || combo.len() > 40 {
        return Err(tr!("Escolha um atalho com Ctrl ou Alt."));
    }
    // F1, Ctrl+F1 e F12 são da suíte (Ajuda, faixa e Monitor); F2 (editar) e F4 ($A$1) são fixos da edição.
    if matches!(combo, "F1" | "Ctrl+F1" | "F12" | "F2" | "F4") {
        return Err(tr!("Combinação reservada por outro comando."));
    }
    if ATALHOS.iter().any(|x| x.id != id && aciona(app, x, combo)) {
        return Err(tr!("Este atalho já está em uso."));
    }
    Ok(())
}

/// Hoje (ou agora) no fuso de quem usa, como se digita na célula: dia/mês/ano, ou ano-mês-dia em inglês.
fn data_hora_de_agora(app: &App, hora: bool) -> String {
    use feathersheet_core::celulas::date_serial::{serial_to_ymd, timestamp_to_serial};
    let serial = timestamp_to_serial(feathersheet_core::funcoes::fn_date::agora_local_ms());
    if hora {
        let minutos = ((serial.fract() * 1440.0).floor() as i64).rem_euclid(1440);
        return format!("{:02}:{:02}", minutos / 60, minutos % 60);
    }
    let (y, m, d) = serial_to_ymd(serial.floor() as i64);
    if app.config.idioma == "en-US" { format!("{y:04}-{m:02}-{d:02}") } else { format!("{d:02}/{m:02}/{y:04}") }
}

/// A aba visível ao lado da atual (as ocultas ficam no arquivo e não pegam a seleção).
pub(super) fn aba_vizinha(app: &App, direita: bool) -> Option<usize> {
    let visiveis: Vec<usize> = app.workbook.abas_visiveis().collect();
    let pos = visiveis.iter().position(|&i| i == app.folha)?;
    if direita { visiveis.get(pos + 1).copied() } else { pos.checked_sub(1).map(|p| visiveis[p]) }
}

fn formato(f: &str) -> Msg { Msg::EstiloMenu("format".into(), Campo::Texto(f.into())) }

fn comando(app: &App, id: &str) -> Option<Msg> {
    use ir_para::{Evento as Ir, Opcao};
    Some(match id {
        "novo" => Msg::NovaPasta,
        "pesquisarComandos" => Msg::FocarBuscaComandos,
        "abrir" => Msg::Abrir,
        "save" => Msg::Salvar,
        "saveAs" => Msg::SalvarComo,
        "imprimir" => Msg::Impressao(EventoImpressao::Abrir),
        "fechar" => Msg::Fechar(app.janelas.principal?),
        "desfazer" => Msg::Desfazer,
        "refazer" => Msg::Refazer,
        "recortar" => Msg::Recortar,
        "copiar" => Msg::Copiar,
        "colar" => Msg::ColarSolicitar,
        "colarEspecial" => Msg::ColarEspecialJanela(colar_especial::Evento::Abrir),
        "colarValores" => Msg::ColarValoresSolicitar,
        "localizar" => Msg::BuscaAba(false),
        "findReplace" => Msg::BuscaAba(true),
        "irPara" => Msg::IrParaJanela(Ir::Abrir),
        "preencherBaixo" => Msg::Preencher(DirecaoPreenchimento::Baixo),
        "preencherDireita" => Msg::Preencher(DirecaoPreenchimento::Direita),
        "preenchimentoRelampago" => Msg::PreenchimentoRelampago,
        "dataDeHoje" => Msg::InserirSimbolo(data_hora_de_agora(app, false)),
        "horaAgora" => Msg::InserirSimbolo(data_hora_de_agora(app, true)),
        "inserirCelulas" => Msg::Celulas(celulas_dialogo::Evento::Abrir(true)),
        "excluirCelulas" => Msg::Celulas(celulas_dialogo::Evento::Abrir(false)),
        "link" => Msg::LinkEditar,
        "comentario" => Msg::Comentario(comentarios_ui::Evento::Novo),
        "ortografia" => Msg::Ortografia(ortografia_ui::Evento::Abrir),
        "negrito" => Msg::AlternarEstilo("bold".into()),
        "italico" => Msg::AlternarEstilo("italic".into()),
        "sublinhado" => Msg::AlternarEstilo("underline".into()),
        "tachado" => Msg::AlternarEstilo("strike".into()),
        "formatarCelulas" => Msg::FormatarCelulasAbrir,
        "formatoGeral" => formato("auto"),
        "formatoNumero" => formato("number"),
        "formatoData" => formato("date"),
        "formatoHora" => formato("time"),
        "formatoMoeda" => formato("currency"),
        "formatoPorcentagem" => formato("percent"),
        "bordaContorno" => Msg::FaixaOpcao("borda", "Externas"),
        "semBordas" => Msg::FaixaOpcao("borda", "Nenhuma"),
        "recuoMais" => Msg::AlterarRecuo(1),
        "recuoMenos" => Msg::AlterarRecuo(-1),
        "selecionarTudo" => Msg::SelecionarTudo,
        "selecionarColuna" => Msg::SelecionarColuna(app.coluna),
        "selecionarLinha" => Msg::SelecionarLinha(app.linha),
        "regiaoAtual" => Msg::SelecionarRegiaoAtual,
        "somenteVisiveis" => Msg::IrParaJanela(Ir::Direto(Opcao::SomenteVisiveis)),
        "selecionarComentarios" => Msg::IrParaJanela(Ir::Direto(Opcao::Comentarios)),
        "precedentes" => Msg::IrParaJanela(Ir::Direto(Opcao::Precedentes)),
        "dependentes" => Msg::IrParaJanela(Ir::Direto(Opcao::Dependentes)),
        "matrizDerramada" => Msg::Formulas(formulas_ui::Evento::SelecionarDerramada),
        "ocultarLinha" => Msg::OcultarDimensoes(false),
        "ocultarColuna" => Msg::OcultarDimensoes(true),
        "reexibirLinhas" => Msg::ReexibirDimensoes(false),
        "reexibirColunas" => Msg::ReexibirDimensoes(true),
        "agrupar" => Msg::Topicos(topicos_ui::Evento::Agrupar),
        "desagrupar" => Msg::Topicos(topicos_ui::Evento::Desagrupar),
        "novaAba" => Msg::AdicionarAba,
        "proximaAba" => Msg::Aba(aba_vizinha(app, true)?),
        "abaAnterior" => Msg::Aba(aba_vizinha(app, false)?),
        "moverAbaDireita" => Msg::MoverAba(app.folha, aba_vizinha(app, true)?),
        "moverAbaEsquerda" => Msg::MoverAba(app.folha, aba_vizinha(app, false)?),
        "createTable" => Msg::TabelaAbrir,
        "toggleFilter" => Msg::TabelaAcao(tabelas::Acao::AlternarAutoFiltro),
        "reaplicarFiltro" => Msg::TabelaAcao(tabelas::Acao::Reaplicar),
        "autoSoma" => Msg::AutoSoma,
        "inserirGrafico" => Msg::Grafico(graficos::Evento::AbrirNoCentro),
        "toggleFormulas" => Msg::AlternarMostrarFormulas,
        "inserirFuncao" => Msg::MostrarCatalogoFuncoes,
        "gerenciadorNomes" => Msg::NomesAbrir(false),
        "criarNomes" => Msg::NomesAbrir(true),
        "calcularAgora" => Msg::Formulas(formulas_ui::Evento::CalcularAgora),
        "calcularPlanilha" => Msg::Formulas(formulas_ui::Evento::CalcularPlanilha),
        "calcularTudo" => Msg::Formulas(formulas_ui::Evento::CalcularTudo),
        "telaInteira" => Msg::TelaInteira,
        "memoryProfiler" => Msg::Monitor,
        "macros" => Msg::Macros,
        _ => return None,
    })
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn todo_atalho_tem_comando_e_nenhuma_combinacao_se_repete() {
        let mut app = App::default();
        app.janelas.principal = Some(crate::compat::window::novo_id());
        app.workbook.criar_aba("Segunda");
        let mut vistas = std::collections::HashSet::new();
        for x in ATALHOS {
            assert!(comando(&app, x.id).is_some() || x.id == "abaAnterior" || x.id == "moverAbaEsquerda", "{} sem comando", x.id);
            for c in std::iter::once(&x.padrao).chain(x.outros) {
                assert!(vistas.insert(*c), "{c} repetido ({})", x.id);
            }
        }
        assert!(matches!(comando_do_atalho(&app, "Ctrl+2"), Some(Msg::AlternarEstilo(s)) if s == "bold"));
        assert!(matches!(comando_do_atalho(&app, "Ctrl+PageDown"), Some(Msg::Aba(1))));
        // Trocado o atalho, a variante do Excel deixa de valer e a combinação nova passa a valer.
        app.config.atalhos.insert("negrito".into(), "Alt+N".into());
        assert!(comando_do_atalho(&app, "Ctrl+2").is_none() && comando_do_atalho(&app, "Ctrl+B").is_none());
        assert!(matches!(comando_do_atalho(&app, "Alt+N"), Some(Msg::AlternarEstilo(_))));
        assert_eq!(atalho_valido(&app, "italico", "Alt+N"), Err(tr!("Este atalho já está em uso.")));
        assert!(atalho_valido(&app, "italico", "F8").is_ok(), "tecla de função sozinha vale");
        assert!(atalho_valido(&app, "italico", "F2").is_err(), "F2 edita a célula");
        assert!(atalho_valido(&app, "italico", "Shift+K").is_err(), "sem Ctrl/Alt engoliria a digitação");
        let hoje = data_hora_de_agora(&app, false);
        assert!(matches!(feathersheet_core::celulas::input::parse_literal(&hoje).format,
            Some(feathersheet_core::celulas::input::NumberFormat::Date)), "{hoje}");
        for g in grupos() { assert!(!tr!(g).is_empty()); }
    }
}
