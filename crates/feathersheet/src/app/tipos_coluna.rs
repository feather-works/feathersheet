//! Tipo de cada coluna de uma tabela (#182, modelo do fadi123go): a faixa sob o cabeçalho congelado
//! (`grade::banda_tipos`) mostra o tipo; escolhido, ele vira formato de número e validação dos dados da
//! coluna. "Ligada a" puxa a lista de outra tabela (`Clientes.dr.Nome`, com a busca da seta) e o ↗ da
//! célula leva à linha de origem. O tipo fica no JSON da tabela (`tipos`), por coluna relativa.
use super::*;
use feathersheet_core::operacoes::validation::{DataOp, NumeroOp, QuandoValidacao, Regra, Validacao};

/// O que a grade precisa para desenhar a faixa: a linha do cabeçalho, as colunas e o último dado.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Banda {
    pub linha: u32,
    pub c0: u32,
    pub c1: u32,
    pub r1: u32,
    pub rotulos: Vec<String>,
    /// A origem de cada coluna ligada (`Clientes.dr.Nome`).
    pub ligadas: Vec<Option<String>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tipo { Qualquer, Texto, Numero, Data, Logico, Porcentagem, Ligada }

const TIPOS: [(Tipo, &str); 7] = [
    (Tipo::Qualquer, "qualquer"), (Tipo::Texto, "texto"), (Tipo::Numero, "numero"), (Tipo::Data, "data"),
    (Tipo::Logico, "logico"), (Tipo::Porcentagem, "porcentagem"), (Tipo::Ligada, "ligada"),
];

impl Tipo {
    fn rotulo(self) -> &'static str {
        match self {
            Tipo::Qualquer => tr!("Qualquer"), Tipo::Texto => tr!("Texto"), Tipo::Numero => tr!("Número"),
            Tipo::Data => tr!("Data"), Tipo::Logico => tr!("Lógico"), Tipo::Porcentagem => tr!("Porcentagem"),
            Tipo::Ligada => tr!("Ligada a…"),
        }
    }
    fn chave(self) -> &'static str { TIPOS.iter().find(|(t, _)| *t == self).map_or("qualquer", |(_, c)| c) }
}

/// `"numero"` ou `"ligada:Clientes.dr.Nome"` → (tipo, origem).
fn ler_tipo(valor: Option<&str>) -> (Tipo, Option<String>) {
    let v = valor.unwrap_or("");
    if let Some(origem) = v.strip_prefix("ligada:") { return (Tipo::Ligada, Some(origem.to_owned())); }
    (TIPOS.iter().find(|(_, c)| *c == v).map_or(Tipo::Qualquer, |(t, _)| *t), None)
}

#[derive(Debug, Clone)]
pub enum Evento { Abrir(u32), Escolher(Tipo), Origem(String), Aplicar, Fechar, IrOrigem(u32, u32) }

#[derive(Debug, Clone)]
pub(super) struct Estado { coluna: u32, tipo: Tipo, origem: String, erro: Option<String> }

impl App {
    /// A tabela da aba ativa cujo cabeçalho está congelado (Design da Tabela ▸ Congelar cabeçalho).
    fn tabela_da_banda(&self) -> Option<(serde_json::Value, Rect)> {
        let (linhas, _) = self.congelamento_atual();
        let aba = self.workbook.aba(self.folha)?;
        tabelas::listar(&aba.sheet).ok()?.into_iter()
            .filter(|t| t["soFiltro"] != true && t["temCabecalho"] != false)
            .find_map(|t| tabelas::area_de(&t).filter(|a| a.r0 + 1 == linhas).map(|a| (t, a)))
    }

    pub(super) fn banda_tipos(&self) -> Option<Banda> {
        let (t, a) = self.tabela_da_banda()?;
        let (mut rotulos, mut ligadas) = (Vec::new(), Vec::new());
        for c in a.c0..=a.c1 {
            let (tipo, origem) = ler_tipo(t["tipos"][(c - a.c0).to_string()].as_str());
            rotulos.push(match (&origem, tipo) { (Some(o), _) => o.clone(), (None, t) => t.rotulo().to_owned() });
            ligadas.push(origem);
        }
        Some(Banda { linha: a.r0, c0: a.c0, c1: a.c1, r1: a.r1, rotulos, ligadas })
    }

    pub(super) fn evento_tipo_coluna(&mut self, e: Evento) -> Task<Msg> {
        match e {
            Evento::Abrir(c) => {
                let Some((t, a)) = self.tabela_da_banda() else { return Task::none() };
                let (tipo, origem) = ler_tipo(t["tipos"][(c - a.c0).to_string()].as_str());
                self.tipo_coluna = Some(Estado { coluna: c, tipo, origem: origem.unwrap_or_default(), erro: None });
            }
            Evento::Escolher(t) => if let Some(s) = &mut self.tipo_coluna { s.tipo = t; s.erro = None; },
            Evento::Origem(o) => if let Some(s) = &mut self.tipo_coluna { s.origem = o; s.erro = None; },
            Evento::Fechar => self.tipo_coluna = None,
            Evento::Aplicar => {
                if let Err(erro) = self.aplicar_tipo_coluna() {
                    if let Some(s) = &mut self.tipo_coluna { s.erro = Some(erro); }
                } else {
                    self.tipo_coluna = None;
                }
            }
            Evento::IrOrigem(r, c) => self.ir_a_origem(r, c),
        }
        Task::none()
    }

    fn aplicar_tipo_coluna(&mut self) -> Result<(), String> {
        let s = self.tipo_coluna.clone().ok_or_else(String::new)?;
        let (t, area) = self.tabela_da_banda().ok_or_else(|| tr!("A tabela não está mais com o cabeçalho congelado").to_string())?;
        let origem = s.origem.trim().trim_start_matches('=').to_owned();
        if s.tipo == Tipo::Ligada && self.workbook.resolver_dr(&origem).is_none() {
            return Err(trf!("Não achei \"{origem}\": use Tabela.dr.Coluna, como Clientes.dr.Nome"));
        }
        // Os dados da coluna, sem o cabeçalho: o intervalo da validação e do formato.
        let dados = Rect::new(area.r0 + 1, s.coluna, area.r1.max(area.r0 + 1), s.coluna);
        let regra = match s.tipo {
            Tipo::Numero | Tipo::Porcentagem => Some(Regra::Numero { op: NumeroOp::Entre, a: -1e300, b: Some(1e300), inteiro: false }),
            Tipo::Data => Some(Regra::Data { op: DataOp::Depois, a: "1900-01-01".into(), b: None }),
            Tipo::Logico => Some(Regra::Lista { valores: vec![feathersheet_core::celulas::locale::texto_logico(true), feathersheet_core::celulas::locale::texto_logico(false)] }),
            Tipo::Ligada => Some(Regra::Formula { formula: format!("={origem}") }),
            Tipo::Texto | Tipo::Qualquer => None,
        };
        let mut regras = validacao_ui::carregar_regras(self.workbook.aba(self.folha).and_then(|a| a.sheet.va.as_deref()))?;
        regras.retain(|v| v.ranges != [dados.clone()]);
        if let Some(regra) = regra {
            regras.push(Validacao { ranges: vec![dados.clone()], regra, quando: QuandoValidacao::Recusar,
                mensagem: Some(trf!("Esta coluna é do tipo {}", s.tipo.rotulo())), mensagens: Default::default() });
        }
        let va = serde_json::to_string(&regras).map_err(|e| e.to_string())?;
        let formato = match s.tipo {
            Tipo::Data => Campo::Texto("dd/mm/yyyy".into()),
            Tipo::Porcentagem => Campo::Texto("0%".into()),
            _ => Campo::Nulo,
        };
        let mut patch = EstiloParcial::new();
        patch.insert("numFmt".into(), formato);
        self.workbook.editar(self.folha, |sheet| {
            sheet.abrir_transacao();
            sheet.va = Some(va);
            sheet.set_style(&dados, &patch);
            sheet.fechar_transacao();
        });
        let valor = if s.tipo == Tipo::Ligada { format!("ligada:{origem}") } else { s.tipo.chave().to_owned() };
        tabelas::definir_tipo_coluna(&mut self.workbook, self.folha, t["id"].as_str().unwrap_or(""), s.coluna - area.c0, &valor)?;
        self.alterado = true;
        self.status = trf!("Coluna {} agora é do tipo {}", feathersheet_core::celulas::refs::col_name(s.coluna), s.tipo.rotulo());
        Ok(())
    }

    /// ↗ de uma célula ligada: a linha da origem com o mesmo valor.
    fn ir_a_origem(&mut self, r: u32, c: u32) {
        let Some(origem) = self.banda_tipos().and_then(|b| b.ligadas.get((c - b.c0) as usize).cloned().flatten()) else { return };
        let valor = feathersheet_core::celulas::values::to_text(&self.workbook.valor(self.folha, r, c));
        let Some(rect) = self.workbook.resolver_dr(&origem) else { return };
        let aba = rect.sheet.as_deref().and_then(|n| self.workbook.indice_por_nome(n)).unwrap_or(self.folha);
        let achada = (rect.r0..=rect.r1).find(|&l| feathersheet_core::celulas::values::to_text(&self.workbook.valor(aba, l, rect.c0)) == valor);
        match achada {
            Some(l) => {
                if aba != self.folha { let _ = self.update(Msg::Aba(aba)); }
                self.trocar_selecao(l, rect.c0);
            }
            None => self.status = trf!("\"{valor}\" não está em {origem}"),
        }
    }

    pub(super) fn sobrepor_tipo_coluna<'a>(&'a self, base: Element<'a, Msg>) -> Element<'a, Msg> {
        let Some(s) = &self.tipo_coluna else { return base };
        let ev = Msg::TipoColuna;
        let mut lista = pelicano::column![].spacing(6);
        for (tipo, _) in TIPOS {
            lista = lista.push(pelicano::radio(tipo.rotulo(), tipo, Some(s.tipo), move |t| ev(Evento::Escolher(t))).size(13));
        }
        if s.tipo == Tipo::Ligada {
            lista = lista.push(text_input("Clientes.dr.Nome", &s.origem).on_input(move |t| ev(Evento::Origem(t)))
                .on_submit(ev(Evento::Aplicar)).size(13).padding([6, 8]));
            lista = lista.push(text(tr!("A seta da célula lista essa coluna (com busca) e o ↗ leva à linha de origem."))
                .size(11.5).color(COR_TEXTO_MUTED()));
        }
        if let Some(erro) = &s.erro { lista = lista.push(text(erro.clone()).size(12).color(COR_ERRO())); }
        self.dialogo(trf!("Tipo da coluna {}", feathersheet_core::celulas::refs::col_name(s.coluna)), lista)
            .icone("table")
            .largura(360.0)
            .ao_fechar(ev(Evento::Fechar))
            .secundario(tr!("Cancelar"), Some(ev(Evento::Fechar)))
            .primario("OK", Some(ev(Evento::Aplicar)))
            .sobre(base)
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn tipo_vira_validacao_formato_e_coluna_ligada_vai_a_origem() {
        let mut app = App::default();
        let _ = app.update(Msg::Colar("Cliente\tCidade\nAna\tRecife\nBeto\tNatal".into()));
        let _ = app.update(Msg::IrPara("A1".into()));
        let _ = app.update(Msg::TabelaAbrir);
        let _ = app.update(Msg::TabelaConfirmar);
        let _ = app.update(Msg::IrPara("E1".into()));
        let _ = app.update(Msg::Colar("Produto\tPreço\tComprador\nPrego\t2\tAna\nMartelo\t40\tBeto".into()));
        let _ = app.update(Msg::IrPara("E1".into()));
        let _ = app.update(Msg::TabelaAbrir);
        let _ = app.update(Msg::TabelaConfirmar);
        let nome_clientes = tabelas::sob_celula(&app.workbook, 0, 0, 0).unwrap()["nome"].as_str().unwrap().to_owned();
        let _ = app.update(Msg::CongelarCabecalhoTabela);
        let banda = app.banda_tipos().expect("cabeçalho congelado mostra a faixa");
        assert_eq!((banda.linha, banda.c0, banda.c1), (0, 4, 6));
        let _ = app.update(Msg::TipoColuna(Evento::Abrir(5)));
        let _ = app.update(Msg::TipoColuna(Evento::Escolher(Tipo::Numero)));
        let _ = app.update(Msg::TipoColuna(Evento::Aplicar));
        let regras = validacao_ui::carregar_regras(app.workbook.aba(0).unwrap().sheet.va.as_deref()).unwrap();
        assert!(regras.iter().any(|v| v.ranges == [Rect::new(1, 5, 2, 5)] && matches!(v.regra, Regra::Numero { .. })));
        assert_eq!(app.banda_tipos().unwrap().rotulos[1], tr!("Número"));
        // Coluna ligada: origem inválida dá erro; válida vira lista da outra tabela e o ↗ acha a linha.
        let _ = app.update(Msg::TipoColuna(Evento::Abrir(6)));
        let _ = app.update(Msg::TipoColuna(Evento::Escolher(Tipo::Ligada)));
        let _ = app.update(Msg::TipoColuna(Evento::Origem("Nada.dr.X".into())));
        let _ = app.update(Msg::TipoColuna(Evento::Aplicar));
        assert!(app.tipo_coluna.as_ref().is_some_and(|s| s.erro.is_some()));
        let _ = app.update(Msg::TipoColuna(Evento::Origem(format!("{nome_clientes}.dr.Cliente"))));
        let _ = app.update(Msg::TipoColuna(Evento::Aplicar));
        assert!(app.tipo_coluna.is_none());
        let _ = app.update(Msg::TipoColuna(Evento::IrOrigem(2, 6)));
        assert_eq!((app.linha, app.coluna), (2, 0), "Beto está na linha 3 da tabela de clientes");
    }
}
