//! Segmentação de dados de tabela dinâmica vinda do `.xlsx` (#145): o `xl/slicerCaches/slicerCacheK.xml` diz o
//! campo (`sourceName`), as dinâmicas que ele filtra (`tabId` + nome) e, item a item do cache, se está escolhido.
//! O `mod.rs` casa isso com as dinâmicas lidas e grava `segmentacoes` (e `liga`) no JSON da primeira.
//! A de tabela comum (Excel 2013, `x15:tableSlicerCache` no `extLst`) só cita a tabela e a coluna: a escolha mora
//! no filtro da própria tabela (`autoFilter`), que já é lido com ela.
use super::xml::XmlNode;

/// (`tableId`, `column`) da segmentação de tabela comum: os `id` do `tableN.xml` e da `tableColumn`.
pub(super) fn ler_de_tabela(raiz: &XmlNode) -> Option<(String, String)> {
    let t = raiz.child("extLst")?.children_named("ext").find_map(|e| e.child("tableSlicerCache"))?;
    Some((t.attr("tableId")?.to_string(), t.attr("column")?.to_string()))
}

pub(super) struct Lida {
    pub campo: String,
    /// (`sheetId`, nome da dinâmica), na ordem do arquivo: a primeira é a dona, as outras são as ligadas.
    pub dinamicas: Vec<(String, String)>,
    /// (`x`, escolhido) de cada item; nenhum desmarcado = sem filtro.
    pub itens: Vec<(usize, bool)>,
}

pub(super) fn ler(raiz: &XmlNode) -> Option<Lida> {
    let tabular = raiz.child("data")?.child("tabular")?;
    let itens = tabular.child("items").map(|i| i.children_named("i").filter_map(|i| {
        Some((i.attr("x")?.parse().ok()?, matches!(i.attr("s"), Some("1") | Some("true"))))
    }).collect()).unwrap_or_default();
    let dinamicas = raiz.child("pivotTables")?.children_named("pivotTable")
        .filter_map(|p| Some((p.attr("tabId")?.to_string(), p.attr("name")?.to_string()))).collect::<Vec<_>>();
    (!dinamicas.is_empty()).then(|| Lida { campo: raiz.attr("sourceName").unwrap_or_default().to_string(), dinamicas, itens })
}

/// Uma linha do tempo de dinâmica (`xl/timelineCaches/timelineCacheK.xml`, x15).
pub(super) struct TempoLido {
    /// O `name` do cache, que o `timeline` da aba cita (e de onde vem o nível).
    pub nome: String,
    pub campo: String,
    /// (`sheetId`, nome) da primeira dinâmica citada.
    pub dinamica: (String, String),
    /// O período escolhido (dias inteiros, inclusive); `None` = sem filtro.
    pub escolha: Option<(f64, f64)>,
    /// O `bounds`: de 1º de janeiro do primeiro ano ao 1º de janeiro seguinte ao último.
    pub limites: Option<(f64, f64)>,
}

pub(super) fn ler_tempo(raiz: &XmlNode) -> Option<TempoLido> {
    use crate::xlsx_write_segmentacao::serial_do_iso;
    let p = raiz.child("pivotTables")?.children_named("pivotTable").next()?;
    let estado = raiz.child("state")?;
    let faixa = |n: &str| estado.child(n).and_then(|f| Some((serial_do_iso(f.attr("startDate")?)?.floor(), serial_do_iso(f.attr("endDate")?)?.floor())));
    Some(TempoLido {
        nome: raiz.attr("name")?.to_string(),
        campo: raiz.attr("sourceName")?.to_string(),
        dinamica: (p.attr("tabId")?.to_string(), p.attr("name")?.to_string()),
        escolha: faixa("selection").filter(|_| estado.attr("filterType").is_some_and(|t| t != "unknown")),
        limites: faixa("bounds"),
    })
}
