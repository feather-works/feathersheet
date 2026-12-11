//! Auditoria da linha do tempo da dinâmica no `.xlsx` (commit 98f37f6, #145).
use std::collections::BTreeMap;
use std::io::{Cursor, Read, Write};

use feathersheet_core::planilha::workbook::Workbook;
use feathersheet_io::xlsx_read::ler_xlsx_workbook;
use feathersheet_io::xlsx_write::{gerar_xlsx, montar_partes};
use serde_json::{json, Value as Json};

fn pasta(cabecalho_data: &str, datas: &[f64]) -> Workbook {
    let mut w = Workbook::new();
    assert!(w.renomear_aba(0, "Dados"));
    w.criar_aba("Resumo");
    w.criar_aba("Outro");
    let regioes = ["Sul", "Norte", "Leste"];
    for (c, t) in ["Região", "Produto", cabecalho_data, "Valor"].iter().enumerate() {
        let _ = w.escrever_celula(0, 0, c as u32, t.to_string());
    }
    for (r, d) in datas.iter().enumerate() {
        let r = r as u32 + 1;
        let _ = w.escrever_celula(0, r, 0, regioes[r as usize % 3].to_string());
        let _ = w.escrever_celula(0, r, 1, "A".to_string());
        let _ = w.escrever_celula(0, r, 2, d.to_string());
        let _ = w.escrever_celula(0, r, 3, "10".to_string());
    }
    w
}

const DIAS: [f64; 6] = [45300.0, 45323.0, 45351.0, 45400.0, 45700.0, 45500.0];

fn meta(id: &str, col_destino: i64, troca: Json) -> Json {
    let mut m = json!({
        "id": id,
        "fonte": {"aba": "Dados", "area": {"r0": 0, "r1": 6, "c0": 0, "c1": 3}},
        "destino": {"row": 0, "col": col_destino},
        "linhas": [0], "colunas": [], "valores": [{"col": 3, "como": "soma"}], "datas": [],
        "areaResultado": {"r0": 0, "c0": col_destino, "r1": 4, "c1": col_destino + 1},
        "layout": "compacto", "repetirRotulos": false, "subtotais": false,
        "tema": "padrao", "recolhidos": [], "filtros": [], "calculados": [],
    });
    for (k, v) in troca.as_object().unwrap() { m[k] = v.clone(); }
    m
}

fn tempo() -> Json { json!([{"col": 2, "nivel": "meses", "min": 45300.0, "max": 45700.0, "de": 45323.0, "ate": 45351.0}]) }

fn partes(w: &Workbook) -> BTreeMap<String, String> {
    montar_partes(w).into_iter().map(|(n, b)| (n, String::from_utf8(b).unwrap())).collect()
}

fn bem_formado(nome: &str, xml: &str) {
    use quick_xml::events::Event;
    let mut leitor = quick_xml::Reader::from_str(xml);
    let mut buf = Vec::new();
    let mut pilha: Vec<Vec<u8>> = Vec::new();
    loop {
        match leitor.read_event_into(&mut buf) {
            Ok(Event::Eof) => break,
            Ok(Event::Start(e)) => {
                for a in e.attributes() { a.unwrap_or_else(|err| panic!("{nome}: atributo ruim {err}")); }
                pilha.push(e.name().as_ref().to_vec());
            }
            Ok(Event::Empty(e)) => { for a in e.attributes() { a.unwrap_or_else(|err| panic!("{nome}: atributo ruim {err}")); } }
            Ok(Event::End(e)) => assert_eq!(pilha.pop().as_deref(), Some(e.name().as_ref()), "{nome}: fechamento trocado"),
            Ok(_) => {}
            Err(e) => panic!("{nome}: XML mal formado: {e}"),
        }
        buf.clear();
    }
    assert!(pilha.is_empty(), "{nome}: elemento sem fechar");
}

/// Toda parte bem formada, todo alvo de `.rels` existe e toda parte XML tem tipo de conteúdo.
fn pacote_coerente(p: &BTreeMap<String, String>) {
    for (nome, xml) in p {
        if nome.ends_with(".xml") || nome.ends_with(".rels") { bem_formado(nome, xml); }
    }
    let tipos = &p["[Content_Types].xml"];
    for nome in p.keys() {
        if nome.ends_with(".rels") || nome == "[Content_Types].xml" { continue; }
        let ext = nome.rsplit('.').next().unwrap();
        assert!(tipos.contains(&format!("PartName=\"/{nome}\"")) || tipos.contains(&format!("Extension=\"{ext}\"")) && ext != "xml"
            || tipos.contains(&format!("PartName=\"/{nome}\"")), "{nome} sem tipo de conteúdo");
    }
    for (nome, xml) in p.iter().filter(|(n, _)| n.ends_with(".rels")) {
        let base = nome.replace("_rels/", "").trim_end_matches(".rels").to_string();
        let pasta = base.rsplit_once('/').map_or("", |(a, _)| a).to_string();
        for alvo in xml.split("Target=\"").skip(1).map(|s| s.split('"').next().unwrap()) {
            if xml.contains(&format!("Target=\"{alvo}\" TargetMode=\"External\"")) { continue; }
            let mut partes: Vec<&str> = if pasta.is_empty() { Vec::new() } else { pasta.split('/').collect() };
            for seg in alvo.trim_start_matches('/').split('/') {
                if seg == ".." { partes.pop(); } else { partes.push(seg); }
            }
            let caminho = if alvo.starts_with('/') { alvo.trim_start_matches('/').to_string() } else { partes.join("/") };
            assert!(p.contains_key(&caminho), "{nome}: alvo {alvo} ({caminho}) não existe");
        }
    }
}

fn dinamicas(w: &Workbook, aba: usize) -> Vec<Json> {
    serde_json::from_str(w.aba(aba).unwrap().sheet.dn.as_deref().unwrap_or("[]")).unwrap()
}

fn ler(bytes: Vec<u8>) -> Workbook { ler_xlsx_workbook(bytes).expect("ler").0 }

fn trocar_parte(bytes: &[u8], nome: &str, f: impl Fn(String) -> String) -> Vec<u8> {
    let mut z = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut saida = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for i in 0..z.len() {
        let mut e = z.by_index(i).unwrap();
        let n = e.name().to_string();
        let mut buf = Vec::new();
        e.read_to_end(&mut buf).unwrap();
        if n == nome { buf = f(String::from_utf8(buf).unwrap()).into_bytes(); }
        saida.start_file(n, zip::write::SimpleFileOptions::default()).unwrap();
        saida.write_all(&buf).unwrap();
    }
    saida.finish().unwrap().into_inner()
}

fn ler_parte(bytes: &[u8], nome: &str) -> String {
    let mut z = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut s = String::new();
    z.by_name(nome).unwrap().read_to_string(&mut s).unwrap();
    s
}

// ------------------------------------------------------------------ casos

/// Ida e volta e ida de novo: o `NativeTimeline_Ano` (`#N/A`) volta como nome da pasta e,
/// regravado, sai duas vezes no `definedNames` (o Excel recusa nome repetido).
#[test]
fn regravar_nao_repete_o_nome_definido_da_linha_do_tempo() {
    let mut w = pasta("Ano", &DIAS);
    w.aba_mut(1).unwrap().sheet.dn = Some(json!([meta("d1", 0, json!({"linhasTempo": tempo(), "segmentacoes": [{"col": 0, "sel": []}]}))]).to_string());
    let lida = ler(gerar_xlsx(&w).unwrap());
    assert_eq!(dinamicas(&lida, 1)[0]["linhasTempo"], tempo());
    let p = partes(&lida);
    let livro = &p["xl/workbook.xml"];
    let tempo_n = livro.matches("<definedName name=\"NativeTimeline_Ano\"").count();
    let fatia_n = livro.matches("<definedName name=\"Slicer_Região\"").count();
    let mut nomes: Vec<&str> = livro.split("<definedName name=\"").skip(1).map(|s| s.split('"').next().unwrap()).collect();
    let total = nomes.len();
    nomes.sort_unstable_by_key(|n| n.to_lowercase());
    nomes.dedup_by_key(|n| n.to_lowercase());
    assert_eq!((tempo_n, fatia_n, nomes.len()), (1, 1, total), "nomes repetidos no workbook.xml regravado: {livro}");
}

/// Duas dinâmicas na mesma aba com linha do tempo no mesmo campo, mais uma em outra aba com segmentação e
/// linha do tempo no mesmo campo: nomes, ids, partes e relações únicos e coerentes; tudo volta.
#[test]
fn varias_dinamicas_e_abas() {
    let mut w = pasta("Ano", &DIAS);
    w.aba_mut(1).unwrap().sheet.dn = Some(json!([
        meta("d1", 0, json!({"linhasTempo": tempo()})),
        meta("d2", 10, json!({"linhasTempo": tempo()})),
    ]).to_string());
    w.aba_mut(2).unwrap().sheet.dn = Some(json!([
        meta("d3", 0, json!({"linhasTempo": tempo(), "segmentacoes": [{"col": 2, "sel": []}]})),
    ]).to_string());
    let p = partes(&w);
    pacote_coerente(&p);
    let caches: Vec<&String> = p.iter().filter(|(n, _)| n.starts_with("xl/timelineCaches/")).map(|(_, x)| x).collect();
    assert_eq!(caches.len(), 3);
    let livro = &p["xl/workbook.xml"];
    let mut nomes: Vec<&str> = livro.split("<definedName name=\"").skip(1).map(|s| s.split('"').next().unwrap()).collect();
    let total = nomes.len();
    nomes.sort_unstable_by_key(|n| n.to_lowercase());
    nomes.dedup_by_key(|n| n.to_lowercase());
    assert_eq!(nomes.len(), total, "{livro}");
    // Nomes dos cartões de linha do tempo e segmentação: únicos na pasta.
    let mut cartoes: Vec<String> = p.iter().filter(|(n, _)| n.starts_with("xl/timelines/") || n.starts_with("xl/slicers/"))
        .flat_map(|(_, x)| x.split(" name=\"").skip(1).map(|s| s.split('"').next().unwrap().to_lowercase()).collect::<Vec<_>>()).collect();
    let n = cartoes.len();
    cartoes.sort();
    cartoes.dedup();
    assert_eq!(cartoes.len(), n);
    assert!(p.contains_key("xl/timelines/timeline2.xml") && p.contains_key("xl/timelines/timeline3.xml"));
    // Cada dinâmica: um filtro dateBetween com o nome do próprio cache.
    for k in 1..=3 {
        let t = &p[&format!("xl/pivotTables/pivotTable{k}.xml")];
        assert_eq!(t.matches("<filter ").count(), 1, "{t}");
    }
    let lida = ler(gerar_xlsx(&w).unwrap());
    let r = dinamicas(&lida, 1);
    let o = dinamicas(&lida, 2);
    assert_eq!((r.len(), o.len()), (2, 1));
    assert_eq!(r[0]["linhasTempo"], tempo());
    assert_eq!(r[1]["linhasTempo"], tempo());
    assert_eq!(o[0]["linhasTempo"], tempo());
    assert_eq!(o[0]["segmentacoes"], json!([{"col": 2, "sel": []}]));
    let avisos = feathersheet_io::xlsx_read::nao_convertidos::nao_convertidos(gerar_xlsx(&w).unwrap()).unwrap();
    assert!(avisos.is_empty(), "{avisos:?}");
}

/// Nome de campo com `&`, `<`, `"` e acento: XML bem formado, nome definido só com o que o Excel aceita.
#[test]
fn campo_com_caracteres_de_xml() {
    let campo = "Data & <Hora> \"x\" ção";
    let mut w = pasta(campo, &DIAS);
    w.aba_mut(1).unwrap().sheet.dn = Some(json!([meta("d1", 0, json!({"linhasTempo": tempo(), "linhas": [2]}))]).to_string());
    let p = partes(&w);
    pacote_coerente(&p);
    let livro = &p["xl/workbook.xml"];
    let nome = livro.split("<definedName name=\"").nth(1).unwrap().split('"').next().unwrap();
    assert!(nome.starts_with("NativeTimeline_") && nome.chars().all(|c| c.is_alphanumeric() || c == '_'), "{nome}");
    let d = &dinamicas(&ler(gerar_xlsx(&w).unwrap()), 1)[0];
    assert_eq!(d["linhasTempo"], tempo());
}

/// Período ao contrário (de > até) e fora da extensão dos dados: o XML segue bem formado e o período volta igual.
#[test]
fn periodo_invertido_e_fora_da_extensao() {
    for (de, ate) in [(45351.0, 45323.0), (30000.0, 30010.0), (50000.0, 60000.0)] {
        let t = json!([{"col": 2, "nivel": "dias", "min": 45300.0, "max": 45700.0, "de": de, "ate": ate}]);
        let mut w = pasta("Ano", &DIAS);
        w.aba_mut(1).unwrap().sheet.dn = Some(json!([meta("d1", 0, json!({"linhasTempo": t}))]).to_string());
        pacote_coerente(&partes(&w));
        assert_eq!(dinamicas(&ler(gerar_xlsx(&w).unwrap()), 1)[0]["linhasTempo"], t);
    }
}

/// Data e hora inteiras (sem fração de segundo) num campo de Linhas com linha do tempo: o filtro de itens
/// ocultos volta (o `<d>` relido dá o mesmo serial).
#[test]
fn data_e_hora_voltam_com_o_filtro() {
    let dias = [45300.75, 45300.416666666664, 45351.5, 45400.0, 45700.25, 45500.0];
    let mut w = pasta("Ano", &dias);
    let chave = feathersheet_core::celulas::values::to_text(&feathersheet_core::celulas::values::Value::Number(45300.416666666664));
    w.aba_mut(1).unwrap().sheet.dn = Some(json!([meta("d1", 0, json!({"linhas": [2], "linhasTempo": tempo(),
        "filtros": [{"col": 2, "valores": [chave], "excluir": true}]}))]).to_string());
    let d = &dinamicas(&ler(gerar_xlsx(&w).unwrap()), 1)[0];
    assert_eq!(d["filtros"][0]["valores"], json!([chave]), "{d}");
}

/// Data e hora com fração de segundo (AGORA(), importação com milissegundos) num campo de Linhas com
/// linha do tempo: o `<d>` vai arredondado ao segundo e, relido, a chave do item oculto não bate mais.
#[test]
fn fracao_de_segundo_no_campo_da_linha_do_tempo() {
    let dias = [45300.123456789, 45300.12345679, 45351.5, 45400.0, 45700.25, 45500.0];
    let mut w = pasta("Ano", &dias);
    let chave = feathersheet_core::celulas::values::to_text(&feathersheet_core::celulas::values::Value::Number(45300.123456789));
    w.aba_mut(1).unwrap().sheet.dn = Some(json!([meta("d1", 0, json!({"linhas": [2], "linhasTempo": tempo(),
        "filtros": [{"col": 2, "valores": [chave], "excluir": true}]}))]).to_string());
    let p = partes(&w);
    let cache = &p["xl/pivotCache/pivotCacheDefinition1.xml"];
    let iguais = cache.matches("<d v=\"2024-01-09T02:57:47\"/>").count();
    let d = &dinamicas(&ler(gerar_xlsx(&w).unwrap()), 1)[0];
    let volta = d["filtros"].get(0).map(|f| f["valores"].clone());
    assert_eq!((iguais, volta), (1, Some(json!([chave]))), "{cache}\n{d}");
}

/// Linha do tempo cujo campo não é coluna do cache (o caso da fonte OLAP/Modelo de Dados, `sourceName`
/// `[Tabela].[Data]`): a leitura deixa de fora; o aviso de "não convertido" precisa contar.
#[test]
fn linha_do_tempo_que_a_leitura_descarta_avisa() {
    let mut w = pasta("Ano", &DIAS);
    w.aba_mut(1).unwrap().sheet.dn = Some(json!([meta("d1", 0, json!({"linhasTempo": tempo()}))]).to_string());
    let bytes = gerar_xlsx(&w).unwrap();
    let cache = ler_parte(&bytes, "xl/timelineCaches/timelineCache1.xml");
    assert!(cache.contains("sourceName=\"Ano\""));
    let olap = trocar_parte(&bytes, "xl/timelineCaches/timelineCache1.xml", |x| x.replace("sourceName=\"Ano\"", "sourceName=\"[Tabela1].[Ano]\""));
    let d = &dinamicas(&ler(olap.clone()), 1)[0];
    let lida = d.get("linhasTempo").cloned();
    let avisos = feathersheet_io::xlsx_read::nao_convertidos::nao_convertidos(olap).unwrap();
    assert!(lida.is_some() || !avisos.is_empty(), "linha do tempo sumiu sem aviso: {d}");
}

/// Linha do tempo sem `state` e com nível inválido: a leitura não quebra.
#[test]
fn cache_sem_state_e_nivel_invalido_nao_quebram() {
    let mut w = pasta("Ano", &DIAS);
    w.aba_mut(1).unwrap().sheet.dn = Some(json!([meta("d1", 0, json!({"linhasTempo": tempo()}))]).to_string());
    let bytes = gerar_xlsx(&w).unwrap();
    let nivel = trocar_parte(&bytes, "xl/timelines/timeline2.xml", |x| x.replace("level=\"2\"", "level=\"9\"").replace("level=\"2\"", "level=\"x\""));
    let d = &dinamicas(&ler(nivel), 1)[0];
    assert_eq!(d["linhasTempo"][0]["nivel"], "meses");
    let sem = trocar_parte(&bytes, "xl/timelineCaches/timelineCache1.xml", |x| {
        let i = x.find("<state").unwrap();
        let f = x.find("</state>").unwrap() + "</state>".len();
        format!("{}{}", &x[..i], &x[f..])
    });
    let _ = ler(sem);
}

/// Coluna toda vazia ou com um texto no meio: a linha do tempo sai do `.xlsx` (o Excel não a aceita);
/// a dinâmica e os outros filtros continuam.
#[test]
fn campo_vazio_ou_misto_deixa_a_dinamica_inteira() {
    let mut w = pasta("Ano", &DIAS);
    let _ = w.escrever_celula(0, 3, 2, "sem data".to_string());
    w.aba_mut(1).unwrap().sheet.dn = Some(json!([meta("d1", 0, json!({"linhasTempo": tempo(), "segmentacoes": [{"col": 0, "sel": ["Sul"]}]}))]).to_string());
    let p = partes(&w);
    pacote_coerente(&p);
    assert!(!p.keys().any(|k| k.contains("timeline")));
    let d = &dinamicas(&ler(gerar_xlsx(&w).unwrap()), 1)[0];
    assert_eq!(d["segmentacoes"], json!([{"col": 0, "sel": ["Sul"]}]));
}
