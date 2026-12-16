//! Segmentação de dados no `.xlsx` (#145): o caminho inverso do leitor (`xlsx_read/segmentacoes.rs`). Pelo
//! MS-XLSX (extensões do Excel 2010), cada segmentação são quatro coisas:
//!
//! - `xl/slicerCaches/slicerCacheK.xml`: o campo (`sourceName`), a dinâmica que ele filtra e os itens, cada um
//!   pela posição no `sharedItems` do cache da dinâmica (`x`), escolhido com `s="1"`;
//! - `xl/slicers/slicerN.xml` da aba: o cartão (nome, legenda), ligado ao cache pelo nome;
//! - um `graphicFrame` no desenho da aba (`sle:slicer`, dentro de `mc:AlternateContent`) que põe o cartão na tela;
//! - o nome definido `Slicer_<campo>` (`#N/A`), o `x14:slicerCaches` do livro e o `x14:slicerList` da aba.
//!
//! A escolha também já vai como filtro da própria dinâmica (itens ocultos, `xlsx_write_dinamica`): o resultado
//! que o Excel mostra é o mesmo, com ou sem a segmentação.
// shortcut: a segmentação cita só a dinâmica dela. As ligadas (Conexões de relatório, `liga`) vão com o filtro,
// mas sem a corrente: no Excel, segmentação de várias dinâmicas exige que elas dividam o mesmo cache, e cada
// dinâmica daqui grava o seu. Juntar os caches de mesma origem quando alguém pedir a corrente no Excel.
//!
//! A segmentação de tabela comum (Excel 2013) tem as mesmas peças, mas o cache só cita a tabela e a coluna
//! (`x15:tableSlicerCache` no `extLst`), sem itens: a escolha vai como filtro da tabela (`autoFilter`). O livro a
//! lista no `x15:slicerCaches` e a aba no `slicerList` de uma `ext` x15, num `slicerN.xml` à parte.
//!
//! A linha do tempo (Excel 2013, `x15`) tem as mesmas peças, com outros nomes: `xl/timelineCaches/timelineCacheK.xml`
//! (campo, dinâmica, `state` com o período em `selection` e a extensão em `bounds`), `xl/timelines/timelineN.xml`
//! da aba (nível), o `graphicFrame` `tsle:timeslicer`, o nome `NativeTimeline_<campo>`, o `x15:timelineCacheRefs`
//! do livro e o `x15:timelineRefs` da aba. O período também vai como filtro `dateBetween` da dinâmica, que é o que
//! o Excel aplica. O campo vai como datas no cache (`xlsx_write_dinamica`).

use std::collections::HashSet;
use std::fmt::Write as _;

use crate::xlsx_write::escape_xml;
use crate::xlsx_write_dinamica::ParteDinamica;

const NS: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
const NS_X14: &str = "http://schemas.microsoft.com/office/spreadsheetml/2009/9/main";
const NS_MC: &str = "http://schemas.openxmlformats.org/markup-compatibility/2006";
const NS_A14: &str = "http://schemas.microsoft.com/office/drawing/2010/main";
const NS_SLE: &str = "http://schemas.microsoft.com/office/drawing/2010/slicer";
const REL_CACHE: &str = "http://schemas.microsoft.com/office/2007/relationships/slicerCache";
const REL_SEGMENTACAO: &str = "http://schemas.microsoft.com/office/2007/relationships/slicer";
const TIPO_CACHE: &str = "application/vnd.ms-excel.slicerCache+xml";
const TIPO_SEGMENTACAO: &str = "application/vnd.ms-excel.slicer+xml";
const EXT_LIVRO: &str = "{BBE1A952-AA13-448e-AADC-164F8A28A991}";
const EXT_ABA: &str = "{A8765BA9-456A-4dab-B4F3-ACF838C121DE}";
const NS_X15: &str = "http://schemas.microsoft.com/office/spreadsheetml/2010/11/main";
const NS_TSLE: &str = "http://schemas.microsoft.com/office/drawing/2012/timeslicer";
const REL_CACHE_TEMPO: &str = "http://schemas.microsoft.com/office/2011/relationships/timelineCache";
const REL_TEMPO: &str = "http://schemas.microsoft.com/office/2011/relationships/timeline";
const TIPO_CACHE_TEMPO: &str = "application/vnd.ms-excel.timelineCache+xml";
const TIPO_TEMPO: &str = "application/vnd.ms-excel.timeline+xml";
const EXT_LIVRO_TEMPO: &str = "{D0CA8CA8-9F24-4464-BF8E-62219DCF47F9}";
const EXT_ABA_TEMPO: &str = "{7E03D99C-DC04-49d9-9315-930204A7B6E9}";
/// `x15:tableSlicerCache` no cache, `x15:slicerCaches` no livro e o `slicerList` das de tabela na aba.
const EXT_CACHE_TABELA: &str = "{2F2917AC-EB37-4324-AD4E-5DD8C200BD13}";
const EXT_LIVRO_TABELA: &str = "{46BE6895-7355-4a93-B00E-2C351335B9C9}";
const EXT_ABA_TABELA: &str = "{3A4CF648-6AED-40f4-86FF-DC5316D8AED3}";
/// `x15:pivotFilter` (`useWholeDay`) no filtro da dinâmica.
const EXT_FILTRO_X15: &str = "{0605FD5F-26C8-4aeb-8148-2DB25E43C511}";
const XML_DECL: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n";

/// Uma segmentação de uma dinâmica: o nome do campo e, item a item do cache, se está escolhido.
pub(crate) struct Segmentacao {
    pub campo: String,
    pub escolhidos: Vec<bool>,
}

/// Uma segmentação de tabela comum: o `id` da tabela no pacote, a coluna (`tableColumn id`, a partir de 1), o
/// nome dela e a área da tabela (o cartão vai à direita).
pub(crate) struct SegmentacaoTabela {
    pub tabela: usize,
    pub coluna: usize,
    pub campo: String,
    pub area: (u32, u32, u32, u32),
}

/// Uma linha do tempo de uma dinâmica: o campo (índice e nome), o nível (0 anos, 1 trimestres, 2 meses, 3 dias),
/// o primeiro e o último dia da origem e o período escolhido (dias inteiros, inclusive).
pub(crate) struct LinhaTempo {
    pub fld: usize,
    pub campo: String,
    pub nivel: u8,
    pub min: f64,
    pub max: f64,
    pub escolha: Option<(f64, f64)>,
}

/// A data do Excel (serial) em `xsd:dateTime`, como o `.xlsx` a grava fora das células.
pub(crate) fn iso(serial: f64) -> String {
    let dia = serial.floor();
    let (y, m, d) = feathersheet_core::celulas::date_serial::serial_to_ymd(dia as i64);
    let s = (((serial - dia) * 86_400.0).round() as i64).min(86_399);
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
}

/// O inverso de [`iso`]: `2024-03-01T12:00:00` (fuso e frações de segundo ignorados) → serial.
pub(crate) fn serial_do_iso(t: &str) -> Option<f64> {
    let (data, hora) = t.split_once('T').unwrap_or((t, ""));
    let mut p = data.splitn(3, '-').map(|x| x.parse::<i32>().ok());
    let (y, m, d) = (p.next()??, p.next()??, p.next()??);
    let hora = hora.trim_end_matches('Z');
    let segundos: f64 = hora.split(':').take(3).zip([3600.0, 60.0, 1.0])
        .map(|(x, peso)| x.parse::<f64>().unwrap_or(0.0) * peso).sum();
    Some(feathersheet_core::funcoes::fn_date::ymd_to_serial(y, m, d) + segundos / 86_400.0)
}

/// 1º de janeiro do ano do dia `serial` (+ `anos`).
fn virada_do_ano(serial: f64, anos: i32) -> f64 {
    let (y, _, _) = feathersheet_core::celulas::date_serial::serial_to_ymd(serial.floor() as i64);
    feathersheet_core::funcoes::fn_date::ymd_to_serial(y + anos, 1, 1)
}

/// As segmentações e linhas do tempo de uma aba, prontas para o pacote.
pub(crate) struct DaAba {
    /// O `xl/slicers/slicerN.xml`.
    pub xml: Option<String>,
    /// O `xl/timelines/timelineN.xml`.
    pub tempo: Option<String>,
    /// O `xl/slicers/slicerTabelaN.xml`: as segmentações de tabela comum.
    pub xml_tabela: Option<String>,
    /// As âncoras para o desenho da aba (vão antes de `</xdr:wsDr>`).
    pub ancoras: String,
}

/// Os caches de todas as abas: (nome definido, XML), na ordem do número do arquivo.
#[derive(Default)]
pub(crate) struct Livro {
    caches: Vec<(String, String)>,
    /// Números das abas com `slicerN.xml`.
    abas: Vec<usize>,
    /// Os caches das segmentações de tabela (numerados depois dos de dinâmica) e as abas com `slicerTabelaN.xml`.
    caches_tabela: Vec<(String, String)>,
    abas_tabela: Vec<usize>,
    /// Os caches das linhas do tempo: (nome definido, XML).
    caches_tempo: Vec<(String, String)>,
    /// Números das abas com `timelineN.xml`.
    abas_tempo: Vec<usize>,
    usados: HashSet<String>,
}

/// O cartão da segmentação no desenho da aba: o `sle:slicer` com a forma reserva (`mc:Fallback`) de quem não o lê.
fn ancora_do_cartao(ancoras: &mut String, id: usize, n: &str, de: &str, ate: &str) {
    let _ = write!(ancoras,
        "<xdr:twoCellAnchor editAs=\"oneCell\"><xdr:from>{de}</xdr:from><xdr:to>{ate}</xdr:to><mc:AlternateContent xmlns:mc=\"{NS_MC}\" xmlns:a14=\"{NS_A14}\"><mc:Choice Requires=\"a14\"><xdr:graphicFrame macro=\"\"><xdr:nvGraphicFramePr><xdr:cNvPr id=\"{id}\" name=\"{n}\"/><xdr:cNvGraphicFramePr/></xdr:nvGraphicFramePr><xdr:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"0\" cy=\"0\"/></xdr:xfrm><a:graphic><a:graphicData uri=\"{NS_SLE}\"><sle:slicer xmlns:sle=\"{NS_SLE}\" name=\"{n}\"/></a:graphicData></a:graphic></xdr:graphicFrame></mc:Choice><mc:Fallback><xdr:sp macro=\"\" textlink=\"\"><xdr:nvSpPr><xdr:cNvPr id=\"{id}\" name=\"{n}\"/><xdr:cNvSpPr><a:spLocks noTextEdit=\"1\"/></xdr:cNvSpPr></xdr:nvSpPr><xdr:spPr><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></xdr:spPr><xdr:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:t>Slicer: {n}</a:t></a:r></a:p></xdr:txBody></xdr:sp></mc:Fallback></mc:AlternateContent><xdr:clientData/></xdr:twoCellAnchor>",
    );
}

/// O nome único na pasta (sem diferenciar maiúsculas), como o Excel: "Campo", "Campo 1"…
fn unico(usados: &mut HashSet<String>, base: &str, separador: &str) -> String {
    let mut nome = base.to_string();
    let mut k = 1;
    while !usados.insert(nome.to_lowercase()) {
        nome = format!("{base}{separador}{k}");
        k += 1;
    }
    nome
}

/// `Slicer_<campo>` só com o que um nome definido aceita.
fn nome_do_cache(campo: &str) -> String {
    let limpo: String = campo.chars().map(|c| if c.is_alphanumeric() || c == '_' { c } else { '_' }).collect();
    format!("Slicer_{limpo}")
}

impl Livro {
    /// Começa com os nomes que já existem na pasta, para os dos caches não repetirem nenhum.
    pub(crate) fn com_nomes(nomes: impl IntoIterator<Item = String>) -> Self {
        Livro { usados: nomes.into_iter().map(|n| n.to_lowercase()).collect(), ..Default::default() }
    }

    /// As segmentações das dinâmicas desta aba (`aba` a partir de 1 = `sheetId`/número do arquivo).
    /// Põe o filtro de datas de cada linha do tempo no XML da dinâmica.
    pub(crate) fn da_aba(&mut self, partes: &mut [ParteDinamica], tabelas: &[SegmentacaoTabela], aba: usize) -> Option<DaAba> {
        let mut cartoes = String::new();
        let mut ancoras = String::new();
        let ponto = |c: u32, r: u32| format!("<xdr:col>{c}</xdr:col><xdr:colOff>0</xdr:colOff><xdr:row>{r}</xdr:row><xdr:rowOff>0</xdr:rowOff>");
        let mut k = 0;
        for p in partes.iter() {
            for s in &p.segmentacoes {
                let nome = unico(&mut self.usados, &s.campo, " ");
                let cache = unico(&mut self.usados, &nome_do_cache(&s.campo), "");
                let itens: String = s.escolhidos.iter().enumerate()
                    .map(|(x, &sim)| if sim { format!("<i x=\"{x}\" s=\"1\"/>") } else { format!("<i x=\"{x}\"/>") })
                    .collect();
                self.caches.push((cache.clone(), format!(
                    "{XML_DECL}<slicerCacheDefinition xmlns=\"{NS_X14}\" xmlns:mc=\"{NS_MC}\" mc:Ignorable=\"x\" xmlns:x=\"{NS}\" name=\"{c}\" sourceName=\"{campo}\"><pivotTables><pivotTable tabId=\"{aba}\" name=\"{dinamica}\"/></pivotTables><data><tabular pivotCacheId=\"{id}\"><items count=\"{n}\">{itens}</items></tabular></data></slicerCacheDefinition>",
                    c = escape_xml(&cache), campo = escape_xml(&s.campo), dinamica = escape_xml(&p.nome), id = p.n,
                    n = s.escolhidos.len(),
                )));
                let _ = write!(cartoes, "<slicer name=\"{n}\" cache=\"{c}\" caption=\"{t}\" rowHeight=\"241300\"/>",
                    n = escape_xml(&nome), c = escape_xml(&cache), t = escape_xml(&s.campo));
                // À direita do resultado, lado a lado: 3 colunas e 10 linhas cada, como o cartão do app.
                let (r0, _, _, c1) = p.area;
                let c = c1 + 2 + 4 * k;
                let id = 200_000 + self.caches.len();
                let n = escape_xml(&nome);
                ancora_do_cartao(&mut ancoras, id, &n, &ponto(c, r0), &ponto(c + 3, r0 + 10));
                k += 1;
            }
        }
        let mut cartoes_tabela = String::new();
        for (j, s) in tabelas.iter().enumerate() {
            let nome = unico(&mut self.usados, &s.campo, " ");
            let cache = unico(&mut self.usados, &nome_do_cache(&s.campo), "");
            self.caches_tabela.push((cache.clone(), format!(
                "{XML_DECL}<slicerCacheDefinition xmlns=\"{NS_X14}\" xmlns:mc=\"{NS_MC}\" mc:Ignorable=\"x x15\" xmlns:x=\"{NS}\" xmlns:x15=\"{NS_X15}\" name=\"{c}\" sourceName=\"{campo}\"><extLst><x:ext uri=\"{EXT_CACHE_TABELA}\"><x15:tableSlicerCache tableId=\"{t}\" column=\"{col}\"/></x:ext></extLst></slicerCacheDefinition>",
                c = escape_xml(&cache), campo = escape_xml(&s.campo), t = s.tabela, col = s.coluna,
            )));
            let n = escape_xml(&nome);
            let _ = write!(cartoes_tabela, "<slicer name=\"{n}\" cache=\"{c}\" caption=\"{t}\" rowHeight=\"241300\"/>",
                c = escape_xml(&cache), t = escape_xml(&s.campo));
            // À direita da tabela, lado a lado, como as da dinâmica.
            let (r0, _, _, c1) = s.area;
            let c = c1 + 2 + 4 * j as u32;
            let id = 400_000 + self.caches_tabela.len();
            ancora_do_cartao(&mut ancoras, id, &n, &ponto(c, r0), &ponto(c + 3, r0 + 10));
        }
        let mut tempos = String::new();
        let mut t = 0;
        for p in partes.iter_mut() {
            let mut filtros = String::new();
            for (j, l) in p.linhas_tempo.iter().enumerate() {
                let nome = unico(&mut self.usados, &l.campo, " ");
                let cache = unico(&mut self.usados, &nome_do_cache(&l.campo).replacen("Slicer_", "NativeTimeline_", 1), "");
                // `bounds` vai de 1º de janeiro do primeiro ano ao 1º de janeiro seguinte ao último, como o Excel.
                let limites = format!("<bounds startDate=\"{}\" endDate=\"{}\"/>", iso(virada_do_ano(l.min, 0)), iso(virada_do_ano(l.max, 1)));
                let (tipo, escolha) = match l.escolha {
                    Some((de, ate)) => ("dateBetween", format!("<selection startDate=\"{}\" endDate=\"{}\"/>", iso(de.floor()), iso(ate.floor()))),
                    None => ("unknown", String::new()),
                };
                self.caches_tempo.push((cache.clone(), format!(
                    "{XML_DECL}<timelineCacheDefinition xmlns=\"{NS_X15}\" xmlns:mc=\"{NS_MC}\" mc:Ignorable=\"x\" xmlns:x=\"{NS}\" name=\"{c}\" sourceName=\"{campo}\"><pivotTables><pivotTable tabId=\"{aba}\" name=\"{dinamica}\"/></pivotTables><state minimalRefreshVersion=\"6\" lastRefreshVersion=\"6\" pivotCacheId=\"{id}\" filterType=\"{tipo}\">{escolha}{limites}</state></timelineCacheDefinition>",
                    c = escape_xml(&cache), campo = escape_xml(&l.campo), dinamica = escape_xml(&p.nome), id = p.n,
                )));
                let rolagem = iso(l.escolha.map_or(l.min, |e| e.0).floor());
                let _ = write!(tempos, "<timeline name=\"{n}\" cache=\"{c}\" caption=\"{t}\" level=\"{v}\" selectionLevel=\"{v}\" scrollPosition=\"{rolagem}\"/>",
                    n = escape_xml(&nome), c = escape_xml(&cache), t = escape_xml(&l.campo), v = l.nivel);
                if let Some((de, ate)) = l.escolha {
                    let _ = write!(filtros,
                        "<filter fld=\"{f}\" type=\"dateBetween\" evalOrder=\"-1\" id=\"{id}\" name=\"{c}\"><autoFilter ref=\"A1\"><filterColumn colId=\"0\"><customFilters and=\"1\"><customFilter operator=\"greaterThanOrEqual\" val=\"{de}\"/><customFilter operator=\"lessThanOrEqual\" val=\"{ate}\"/></customFilters></filterColumn></autoFilter><extLst><ext uri=\"{EXT_FILTRO_X15}\" xmlns:x15=\"{NS_X15}\"><x15:pivotFilter useWholeDay=\"1\"/></ext></extLst></filter>",
                        f = l.fld, id = j + 1, c = escape_xml(&cache), de = de.floor(), ate = ate.floor());
                }
                // Abaixo das segmentações, 6 colunas por 7 linhas (o tamanho que o Excel dá), uma embaixo da outra.
                let (r0, _, _, c1) = p.area;
                let (c, r) = (c1 + 2, r0 + 11 + 8 * t);
                let id = 300_000 + self.caches_tempo.len();
                let n = escape_xml(&nome);
                let _ = write!(ancoras,
                    "<xdr:twoCellAnchor editAs=\"oneCell\"><xdr:from>{de}</xdr:from><xdr:to>{ate}</xdr:to><mc:AlternateContent xmlns:mc=\"{NS_MC}\"><mc:Choice xmlns:tsle=\"{NS_TSLE}\" Requires=\"tsle\"><xdr:graphicFrame macro=\"\"><xdr:nvGraphicFramePr><xdr:cNvPr id=\"{id}\" name=\"{n}\"/><xdr:cNvGraphicFramePr/></xdr:nvGraphicFramePr><xdr:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"0\" cy=\"0\"/></xdr:xfrm><a:graphic><a:graphicData uri=\"{NS_TSLE}\"><tsle:timeslicer name=\"{n}\"/></a:graphicData></a:graphic></xdr:graphicFrame></mc:Choice><mc:Fallback><xdr:sp macro=\"\" textlink=\"\"><xdr:nvSpPr><xdr:cNvPr id=\"{id}\" name=\"{n}\"/><xdr:cNvSpPr><a:spLocks noTextEdit=\"1\"/></xdr:cNvSpPr></xdr:nvSpPr><xdr:spPr><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></xdr:spPr><xdr:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:t>Timeline: {n}</a:t></a:r></a:p></xdr:txBody></xdr:sp></mc:Fallback></mc:AlternateContent><xdr:clientData/></xdr:twoCellAnchor>",
                    de = ponto(c, r), ate = ponto(c + 6, r + 7),
                );
                t += 1;
            }
            // `filters` vem depois do `pivotTableStyleInfo`, no fim do CT_pivotTableDefinition.
            if !filtros.is_empty() {
                let quantos = filtros.matches("<filter ").count();
                if let Some(fim) = p.tabela.rfind("</pivotTableDefinition>") {
                    p.tabela.insert_str(fim, &format!("<filters count=\"{quantos}\">{filtros}</filters>"));
                }
            }
        }
        if k == 0 && t == 0 && tabelas.is_empty() { return None; }
        if k > 0 { self.abas.push(aba); }
        if !tabelas.is_empty() { self.abas_tabela.push(aba); }
        if t > 0 { self.abas_tempo.push(aba); }
        Some(DaAba {
            xml: (k > 0).then(|| format!("{XML_DECL}<slicers xmlns=\"{NS_X14}\" xmlns:mc=\"{NS_MC}\" mc:Ignorable=\"x\" xmlns:x=\"{NS}\">{cartoes}</slicers>")),
            tempo: (t > 0).then(|| format!("{XML_DECL}<timelines xmlns=\"{NS_X15}\" xmlns:mc=\"{NS_MC}\" mc:Ignorable=\"x\" xmlns:x=\"{NS}\">{tempos}</timelines>")),
            xml_tabela: (!tabelas.is_empty()).then(|| format!("{XML_DECL}<slicers xmlns=\"{NS_X14}\" xmlns:mc=\"{NS_MC}\" mc:Ignorable=\"x\" xmlns:x=\"{NS}\">{cartoes_tabela}</slicers>")),
            ancoras,
        })
    }

    /// As relações da aba para o `slicerN.xml` e o `timelineN.xml` dela.
    pub(crate) fn relacao_da_aba(d: &DaAba, aba: usize) -> String {
        let mut r = String::new();
        if d.xml.is_some() {
            let _ = write!(r, "<Relationship Id=\"rIdSegmentacoes\" Type=\"{REL_SEGMENTACAO}\" Target=\"../slicers/slicer{aba}.xml\"/>");
        }
        if d.tempo.is_some() {
            let _ = write!(r, "<Relationship Id=\"rIdLinhasTempo\" Type=\"{REL_TEMPO}\" Target=\"../timelines/timeline{aba}.xml\"/>");
        }
        if d.xml_tabela.is_some() {
            let _ = write!(r, "<Relationship Id=\"rIdSegmentacoesTabela\" Type=\"{REL_SEGMENTACAO}\" Target=\"../slicers/slicerTabela{aba}.xml\"/>");
        }
        r
    }

    /// Os arquivos da aba: o `slicerN.xml` e o `timelineN.xml`.
    pub(crate) fn arquivos_da_aba(d: &DaAba, aba: usize) -> Vec<(String, Vec<u8>)> {
        let mut v = Vec::new();
        if let Some(x) = &d.xml { v.push((format!("xl/slicers/slicer{aba}.xml"), x.clone().into_bytes())); }
        if let Some(x) = &d.tempo { v.push((format!("xl/timelines/timeline{aba}.xml"), x.clone().into_bytes())); }
        if let Some(x) = &d.xml_tabela { v.push((format!("xl/slicers/slicerTabela{aba}.xml"), x.clone().into_bytes())); }
        v
    }

    /// Os `<ext>` do `extLst` da aba (x14 antes do x15, como o Excel).
    pub(crate) fn ext_da_aba(d: &DaAba) -> String {
        let mut e = String::new();
        if d.xml.is_some() {
            let _ = write!(e, "<ext uri=\"{EXT_ABA}\" xmlns:x14=\"{NS_X14}\"><x14:slicerList><x14:slicer r:id=\"rIdSegmentacoes\"/></x14:slicerList></ext>");
        }
        if d.xml_tabela.is_some() {
            let _ = write!(e, "<ext uri=\"{EXT_ABA_TABELA}\" xmlns:x15=\"{NS_X15}\"><x14:slicerList xmlns:x14=\"{NS_X14}\"><x14:slicer r:id=\"rIdSegmentacoesTabela\"/></x14:slicerList></ext>");
        }
        if d.tempo.is_some() {
            let _ = write!(e, "<ext uri=\"{EXT_ABA_TEMPO}\" xmlns:x15=\"{NS_X15}\"><x15:timelineRefs><x15:timelineRef r:id=\"rIdLinhasTempo\"/></x15:timelineRefs></ext>");
        }
        e
    }

    /// Os `definedName` dos caches (o Excel cria um `#N/A` para cada).
    pub(crate) fn nomes_definidos(&self) -> String {
        self.caches.iter().chain(&self.caches_tabela).chain(&self.caches_tempo)
            .map(|(nome, _)| format!("<definedName name=\"{}\">#N/A</definedName>", escape_xml(nome))).collect()
    }

    /// O `extLst` do workbook.xml (último filho do CT_Workbook); vazio sem segmentação nem linha do tempo.
    pub(crate) fn ext_do_livro(&self) -> String {
        let mut e = String::new();
        if !self.caches.is_empty() {
            let itens: String = (1..=self.caches.len()).map(|k| format!("<x14:slicerCache r:id=\"rIdSegmentacao{k}\"/>")).collect();
            let _ = write!(e, "<ext uri=\"{EXT_LIVRO}\" xmlns:x14=\"{NS_X14}\"><x14:slicerCaches>{itens}</x14:slicerCaches></ext>");
        }
        if !self.caches_tabela.is_empty() {
            let de = self.caches.len();
            let itens: String = (de + 1..=de + self.caches_tabela.len()).map(|k| format!("<x14:slicerCache r:id=\"rIdSegmentacao{k}\"/>")).collect();
            let _ = write!(e, "<ext uri=\"{EXT_LIVRO_TABELA}\" xmlns:x15=\"{NS_X15}\"><x15:slicerCaches xmlns:x14=\"{NS_X14}\">{itens}</x15:slicerCaches></ext>");
        }
        if !self.caches_tempo.is_empty() {
            let itens: String = (1..=self.caches_tempo.len()).map(|k| format!("<x15:timelineCacheRef r:id=\"rIdLinhaTempo{k}\"/>")).collect();
            let _ = write!(e, "<ext uri=\"{EXT_LIVRO_TEMPO}\" xmlns:x15=\"{NS_X15}\"><x15:timelineCacheRefs>{itens}</x15:timelineCacheRefs></ext>");
        }
        if e.is_empty() { e } else { format!("<extLst>{e}</extLst>") }
    }

    pub(crate) fn relacoes_do_livro(&self) -> String {
        let fatias = (1..=self.caches.len() + self.caches_tabela.len()).map(|k| format!(
            "<Relationship Id=\"rIdSegmentacao{k}\" Type=\"{REL_CACHE}\" Target=\"slicerCaches/slicerCache{k}.xml\"/>"
        ));
        let tempos = (1..=self.caches_tempo.len()).map(|k| format!(
            "<Relationship Id=\"rIdLinhaTempo{k}\" Type=\"{REL_CACHE_TEMPO}\" Target=\"timelineCaches/timelineCache{k}.xml\"/>"
        ));
        fatias.chain(tempos).collect()
    }

    pub(crate) fn tipos_de_conteudo(&self) -> String {
        let caches = (1..=self.caches.len() + self.caches_tabela.len())
            .map(|k| format!("<Override PartName=\"/xl/slicerCaches/slicerCache{k}.xml\" ContentType=\"{TIPO_CACHE}\"/>"));
        let abas = self.abas.iter()
            .map(|a| format!("<Override PartName=\"/xl/slicers/slicer{a}.xml\" ContentType=\"{TIPO_SEGMENTACAO}\"/>"))
            .chain(self.abas_tabela.iter()
                .map(|a| format!("<Override PartName=\"/xl/slicers/slicerTabela{a}.xml\" ContentType=\"{TIPO_SEGMENTACAO}\"/>")));
        let caches_tempo = (1..=self.caches_tempo.len())
            .map(|k| format!("<Override PartName=\"/xl/timelineCaches/timelineCache{k}.xml\" ContentType=\"{TIPO_CACHE_TEMPO}\"/>"));
        let abas_tempo = self.abas_tempo.iter()
            .map(|a| format!("<Override PartName=\"/xl/timelines/timeline{a}.xml\" ContentType=\"{TIPO_TEMPO}\"/>"));
        caches.chain(abas).chain(caches_tempo).chain(abas_tempo).collect()
    }

    pub(crate) fn arquivos(self) -> Vec<(String, Vec<u8>)> {
        let fatias = self.caches.into_iter().chain(self.caches_tabela).enumerate()
            .map(|(k, (_, xml))| (format!("xl/slicerCaches/slicerCache{}.xml", k + 1), xml.into_bytes()));
        let tempos = self.caches_tempo.into_iter().enumerate()
            .map(|(k, (_, xml))| (format!("xl/timelineCaches/timelineCache{}.xml", k + 1), xml.into_bytes()));
        fatias.chain(tempos).collect()
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn nome_do_cache_nao_repete_nome_da_pasta() {
        let mut l = Livro::com_nomes(["nativetimeline_Ano".to_string()]);
        assert_eq!(unico(&mut l.usados, "NativeTimeline_Ano", ""), "NativeTimeline_Ano1");
    }
}
