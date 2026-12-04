//! Registro FeatherQuery no campo legado Sheet.oq, já persistido pelo FSHZ.
//! Compatível com ConsultaItem do TypeScript. O campo adicional _feather
//! registra proveniência e área gerada para atualização segura in-place.
use super::*;
use serde_json::{json, Value as Json};
use std::collections::HashSet;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone)]
pub(super) struct Salva {
    pub dados: Json,
}

fn registros(w: &Workbook, aba: usize) -> Result<Vec<Json>, String> {
    let raw = w.aba(aba).ok_or(tr!("Aba de consultas não existe"))?
        .sheet.oq.as_deref();
    match raw {
        Some(raw) => serde_json::from_str::<Vec<Json>>(raw)
            .map_err(|_| trf!("Metadados FeatherQuery da aba {} estão inválidos; nada foi alterado", aba + 1)),
        None => Ok(Vec::new()),
    }
}

/// A versão TS pode duplicar a lista inteira em diversas abas.
pub(super) fn listar(w: &Workbook) -> Result<Vec<Salva>, String> {
    let mut vistas = HashSet::new();
    let mut resultado = Vec::new();
    for i in 0..w.len() {
        for consulta in registros(w, i)? {
            if let Some(id) = consulta.get("id").and_then(Json::as_str) {
                if vistas.insert(id.to_string()) {
                    resultado.push(Salva { dados: consulta });
                }
            }
        }
    }
    Ok(resultado)
}

pub(super) fn buscar(w: &Workbook, id: &str) -> Result<Salva, String> {
    listar(w)?.into_iter().find(|e| e.dados["id"].as_str() == Some(id))
        .ok_or_else(|| trf!("Consulta '{id}' não encontrada"))
}

pub(super) fn proximo_id(w: &Workbook) -> Result<String, String> {
    let usados: HashSet<_> = listar(w)?.into_iter()
        .filter_map(|q| q.dados["id"].as_str().map(str::to_owned)).collect();
    for seq in 1.. {
        let id = format!("query-{seq}");
        if !usados.contains(&id) { return Ok(id) }
    }
    unreachable!()
}

fn agora() -> String {
    let ms = SystemTime::now().duration_since(UNIX_EPOCH)
        .unwrap_or_default().as_millis();
    ms.to_string()
}

fn valor_json(v: &Value) -> Json {
    match v {
        Value::Empty => Json::Null,
        Value::Number(n) => json!(n),
        Value::Bool(b) => json!(b),
        Value::Text(s) => json!(s),
        Value::Error(e) => json!(e.to_string()),
    }
}

fn json_valor(v: &Json) -> Value {
    match v {
        Json::Null => Value::Empty,
        Json::Bool(b) => Value::Bool(*b),
        Json::Number(n) => n.as_f64().map(Value::Number).unwrap_or(Value::Empty),
        Json::String(s) => Value::Text(s.clone()),
        _ => Value::Empty,
    }
}

fn serializar_tabela(t: &Tabela) -> Json {
    json!({
        "cabecalho": t.cabecalho,
        "linhas": t.linhas.iter().map(|linha|
            linha.iter().map(valor_json).collect::<Vec<_>>()
        ).collect::<Vec<_>>(),
    })
}

pub(super) fn fonte_snapshot(reg: &Json) -> Result<Tabela, String> {
    let dados = reg.get("fonte").ok_or(tr!("Consulta sem fonte salvo"))?;
    let cabecalho = dados["cabecalho"].as_array()
        .ok_or(tr!("Consulta sem cabeçalho"))?.iter().map(|v| v.as_str().unwrap_or("").to_owned()).collect::<Vec<_>>();
    let linhas = dados["linhas"].as_array()
        .ok_or(tr!("Consulta sem linhas"))?;
    let linhas = linhas.iter().map(|linha| {
        linha.as_array().ok_or(tr!("Linha de fonte inválida")).map(|celulas|
            celulas.iter().map(json_valor).collect::<Vec<_>>()
        )
    }).collect::<Result<Vec<_>, _>>()?;
    Ok(Tabela { cabecalho, linhas })
}

fn area_json(area: &Rect) -> Json {
    json!({"r0":area.r0,"r1":area.r1,"c0":area.c0,"c1":area.c1})
}
fn ler_area(obj: &Json) -> Option<Rect> {
    let r0 = u32::try_from(obj["r0"].as_u64()?).ok()?;
    let c0 = u32::try_from(obj["c0"].as_u64()?).ok()?;
    let r1 = u32::try_from(obj["r1"].as_u64()?).ok()?;
    let c1 = u32::try_from(obj["c1"].as_u64()?).ok()?;
    (r0 <= r1 && c0 <= c1 && r1 < MAX_ROWS && c1 < MAX_COLS)
        .then(|| Rect::new(r0, c0, r1, c1))
}
pub(super) fn origem(reg: &Json) -> Option<(String, Rect)> {
    let f = &reg["_feather"];
    Some((origem_interna(f["origemAba"].as_str()?), ler_area(&f["origemArea"])?))
}

/// Até 06/11/2026 a origem era gravada traduzida ("File: x.csv", "Manual entry"):
/// volta ao nome interno, que é o que diz como atualizar.
fn origem_interna(o: &str) -> String {
    for (traduzido, interno) in [("File: ", "Arquivo: "), ("Archivo: ", "Arquivo: ")] {
        if let Some(resto) = o.strip_prefix(traduzido) { return format!("{interno}{resto}"); }
    }
    match o {
        "Manual entry" | "Entrada manual" => "Entrada manual".into(),
        outro => outro.into(),
    }
}
pub(super) fn area_saida(reg: &Json) -> Option<Rect> {
    ler_area(&reg["_feather"]["areaSaida"])
}
/// As fontes adicionais vindas de arquivo vão inteiras no registro (`_feather.fontesArquivo`): ao atualizar, são
/// relidas daqui, nunca do disco sem a pessoa pedir (como a fonte principal de arquivo).
pub(super) fn gravar_fontes_de_arquivo(reg: &mut Json, fontes: &std::collections::HashMap<String, Tabela>) {
    let mapa: serde_json::Map<String, Json> = fontes.iter()
        .filter(|(n, _)| n.starts_with("Arquivo: "))
        .map(|(n, t)| (n.clone(), serializar_tabela(t))).collect();
    if !mapa.is_empty() { reg["_feather"]["fontesArquivo"] = Json::Object(mapa); }
}

/// A foto de uma fonte adicional de arquivo ([`gravar_fontes_de_arquivo`]).
pub(super) fn fonte_de_arquivo(reg: &Json, nome: &str) -> Result<Tabela, String> {
    let foto = reg["_feather"]["fontesArquivo"].get(nome)
        .ok_or_else(|| trf!("A fonte adicional '{nome}' não foi guardada na consulta; escolha o arquivo de novo"))?;
    fonte_snapshot(&json!({ "fonte": foto }))
}

pub(super) fn fontes_extra(reg: &Json) -> Vec<String> {
    reg["_feather"]["fontesAdicionais"].as_array().into_iter()
        .flatten().filter_map(Json::as_str).map(str::to_owned).collect()
}
pub(super) fn destino(reg: &Json) -> Option<&str> {
    reg["destino"]["nomeAba"].as_str()
}

/// Fonte que é aba da pasta é relida ao abrir (`abrir_consulta_salva`):
/// guardar a cópia só dobraria o arquivo. Arquivo, Web e entrada manual não
/// têm de onde reler, e vão inteiros.
fn fonte_guardada<'a>(fonte: &'a Tabela, origem_aba: &str) -> std::borrow::Cow<'a, Tabela> {
    if origem_aba.starts_with("Arquivo: ") || origem_aba.starts_with("Pasta: ") || origem_aba.starts_with("Web: ") || origem_aba.starts_with("Banco: ") || origem_aba == "Entrada manual" {
        std::borrow::Cow::Borrowed(fonte)
    } else {
        std::borrow::Cow::Owned(Tabela { cabecalho: fonte.cabecalho.clone(), linhas: Vec::new() })
    }
}

pub(super) fn montar(
    id: &str, nome: &str, fonte: &Tabela, passos: &[Passo],
    origem_aba: &str, origem_area: &Rect, aba_destino: &str,
    area_saida: &Rect, fontes_adicionais: &[String],
) -> Result<Json, String> {
    let passos_json: Json = serde_json::from_str(&json_passos::escrever(passos)?)
        .map_err(|e| e.to_string())?;
    Ok(json!({
        "id":id,
        "nome":nome,
        "fonte":serializar_tabela(&fonte_guardada(fonte, origem_aba)),
        "passos":passos_json,
        "destino":{"modo":"nova_aba","nomeAba":aba_destino},
        "status":{"sucesso":true,"ultimaAtualizacao":agora(),
                  "linhasAfetadas":area_saida.r1.saturating_sub(area_saida.r0)},
        "_feather":{
            "origemAba":origem_aba,
            "origemArea":area_json(origem_area),
            "areaSaida":area_json(area_saida),
            "fontesAdicionais":fontes_adicionais,
        }
    }))
}

/// A pasta da consulta no painel (#93), em `_feather.pasta`.
pub(super) fn pasta(reg: &Json) -> Option<&str> {
    reg["_feather"]["pasta"].as_str().filter(|p| !p.is_empty())
}
/// Põe a consulta `id` na pasta (ou tira, com `None`), em toda aba que guarda o registro.
pub(super) fn mover_para_pasta(w: &mut Workbook, id: &str, pasta: Option<&str>) -> Result<(), String> {
    let mut mudancas = Vec::new();
    for i in 0..w.len() {
        let mut lista = registros(w, i)?;
        let mut achou = false;
        for r in lista.iter_mut().filter(|v| v["id"].as_str() == Some(id)) {
            match pasta {
                Some(p) => r["_feather"]["pasta"] = json!(p),
                None => { if let Some(f) = r["_feather"].as_object_mut() { f.remove("pasta"); } }
            }
            achou = true;
        }
        if achou { mudancas.push((i, serde_json::to_string(&lista).map_err(|e| e.to_string())?)); }
    }
    if mudancas.is_empty() { return Err(tr!("Consulta não encontrada").into()); }
    aplicar_gravacao(w, mudancas);
    Ok(())
}

/// Nome e descrição de cada etapa (#94), em `_feather.etapas`: `[{"nome","descricao"}]`.
pub(super) fn etapas_info(reg: &Json) -> Vec<(String, String)> {
    reg["_feather"]["etapas"].as_array().into_iter().flatten().map(|e| (
        e["nome"].as_str().unwrap_or("").to_owned(), e["descricao"].as_str().unwrap_or("").to_owned(),
    )).collect()
}
/// Grava [`etapas_info`] só até o número de etapas, e só quando alguma tem nome ou descrição.
pub(super) fn gravar_etapas_info(reg: &mut Json, info: &[(String, String)], etapas: usize) {
    let lista: Vec<&(String, String)> = info.iter().take(etapas).collect();
    if lista.iter().any(|(n, d)| !n.is_empty() || !d.is_empty()) {
        reg["_feather"]["etapas"] = Json::Array(lista.iter().map(|(n, d)| json!({"nome": n, "descricao": d})).collect());
    }
}

/// O mapa das consultas gravadas: (nome, fontes, destino), as que leem outra
/// consulta depois dela.
pub(super) fn dependencias(w: &Workbook) -> Vec<(String, Vec<String>, String)> {
    let mut itens: Vec<(String, Vec<String>, String)> = listar(w).unwrap_or_default().into_iter().map(|s| {
        let r = &s.dados;
        let mut fontes: Vec<String> = origem(r).map(|(o, _)| o).into_iter().collect();
        fontes.extend(fontes_extra(r));
        let destino = match r["destino"]["modo"].as_str() {
            Some("apenas_conexao") => tr!("só conexão").to_string(),
            _ => destino(r).map(|d| trf!("aba {}", d)).unwrap_or_else(|| tr!("só conexão").to_string()),
        };
        (r["nome"].as_str().unwrap_or("").to_owned(), fontes, destino)
    }).collect();
    // Quem lê "Consulta: X" vai depois de X (ordem estável, no máximo uma passada por item).
    let n = itens.len();
    for _ in 0..n {
        let Some(i) = (0..itens.len()).find(|&i| itens[i].1.iter().any(|f| f.strip_prefix("Consulta: ")
            .is_some_and(|x| itens[i + 1..].iter().any(|o| o.0 == x)))) else { break };
        let item = itens.remove(i);
        itens.push(item);
    }
    itens
}

/// A consulta é recalculada sempre que o arquivo abre (o "Atualizar ao abrir o arquivo" do Excel).
/// A fonte era um arquivo grande: a consulta guarda só o cabeçalho dela, não as linhas (#172).
pub(super) fn fonte_grande(reg: &Json) -> bool {
    reg["_feather"]["fonteGrande"].as_bool() == Some(true)
}

pub(super) fn atualiza_ao_abrir(reg: &Json) -> bool {
    reg["_feather"]["atualizarAoAbrir"].as_bool() == Some(true)
}

/// Liga ou desliga o [`atualiza_ao_abrir`] da consulta `id`, em toda aba que a guarda.
pub(super) fn marcar_ao_abrir(w: &mut Workbook, id: &str, ligado: bool) -> Result<(), String> {
    let mut mudancas = Vec::new();
    for i in 0..w.len() {
        let mut lista = registros(w, i)?;
        let mut achou = false;
        for r in lista.iter_mut().filter(|v| v["id"].as_str() == Some(id)) {
            r["_feather"]["atualizarAoAbrir"] = json!(ligado);
            achou = true;
        }
        if achou { mudancas.push((i, serde_json::to_string(&lista).map_err(|e| e.to_string())?)); }
    }
    if mudancas.is_empty() { return Err(tr!("Consulta não encontrada").into()); }
    aplicar_gravacao(w, mudancas);
    Ok(())
}

/// Valida os metadados *antes* de alterar as células.
pub(super) fn preparar_gravacao(
    w: &Workbook, aba_destino: usize, registro: &Json
) -> Result<Vec<(usize, String)>, String> {
    let id = registro["id"].as_str().ok_or(tr!("Consulta sem id"))?;
    // Editar ou atualizar a consulta mantém a opção de atualizar ao abrir.
    let mut registro = registro.clone();
    if listar(w)?.iter().any(|s| s.dados["id"].as_str() == Some(id) && atualiza_ao_abrir(&s.dados)) {
        registro["_feather"]["atualizarAoAbrir"] = json!(true);
    }
    // E a pasta do painel.
    if let Some(p) = listar(w)?.iter().find(|s| s.dados["id"].as_str() == Some(id)).and_then(|s| pasta(&s.dados).map(str::to_owned)) {
        registro["_feather"]["pasta"] = json!(p);
    }
    let registro = &registro;
    let mut mudancas = Vec::new();
    for i in 0..w.len() {
        let mut itens = registros(w, i)?;
        let antes = itens.len();
        itens.retain(|v| v["id"].as_str() != Some(id));
        if i == aba_destino { itens.push(registro.clone()); }
        if antes != itens.len() || i == aba_destino {
            mudancas.push((i, serde_json::to_string(&itens)
                .map_err(|e| e.to_string())?));
        }
    }
    Ok(mudancas)
}

pub(super) fn aplicar_gravacao(w: &mut Workbook, mudancas: Vec<(usize, String)>) {
    for (aba, raw) in mudancas {
        w.editar(aba, move |sheet| sheet.oq = Some(raw));
    }
    // As consultas mudaram (salva, atualizada, renomeada, excluída): `=CONSULTA(...)` pergunta de novo.
    esquecer_respostas(w);
}

/// Esquece o resultado de `=CONSULTA(...)` guardado; quem pediu recalcula e pergunta de novo.
pub(in crate::app) fn esquecer_respostas(w: &Workbook) {
    for i in 0..w.len() {
        let Some(aba) = w.aba(i) else { continue };
        let quem = aba.sheet.assincronos.borrow_mut().esquecer("consulta:");
        aba.sheet.sujar_celulas(&quem);
    }
}
/// Troca o nome da consulta `id` e o `Consulta: nome` de quem a lê (origem, fontes
/// extras e o `fonte` das etapas de juntar/acrescentar), em toda aba que guarda o registro.
pub(super) fn renomear(w: &mut Workbook, id: &str, novo: &str) -> Result<(), String> {
    let novo = novo.trim();
    if novo.is_empty() { return Err(tr!("O nome da consulta não pode ficar vazio").into()); }
    let todas = listar(w)?;
    let antigo = todas.iter().find(|s| s.dados["id"].as_str() == Some(id))
        .and_then(|s| s.dados["nome"].as_str()).ok_or(tr!("Consulta não encontrada"))?.to_owned();
    if todas.iter().any(|s| s.dados["id"].as_str() != Some(id) && s.dados["nome"].as_str() == Some(novo)) {
        return Err(trf!("Já existe uma consulta chamada '{novo}'"));
    }
    let (de, para) = (format!("Consulta: {antigo}"), Json::String(format!("Consulta: {novo}")));
    fn trocar(v: &mut Json, de: &str, para: &Json) {
        match v {
            Json::String(s) if s == de => *v = para.clone(),
            Json::Array(a) => a.iter_mut().for_each(|x| trocar(x, de, para)),
            Json::Object(o) => o.values_mut().for_each(|x| trocar(x, de, para)),
            _ => {}
        }
    }
    let mut mudancas = Vec::new();
    for i in 0..w.len() {
        let mut lista = registros(w, i)?;
        if lista.is_empty() { continue; }
        for r in lista.iter_mut() {
            if r["id"].as_str() == Some(id) { r["nome"] = json!(novo); }
            trocar(r, &de, &para);
        }
        mudancas.push((i, serde_json::to_string(&lista).map_err(|e| e.to_string())?));
    }
    aplicar_gravacao(w, mudancas);
    Ok(())
}

pub(super) fn excluir(w: &mut Workbook, id: &str) -> Result<(), String> {
    let mut mudancas = Vec::new();
    for i in 0..w.len() {
        let mut lista = registros(w, i)?;
        let anterior = lista.len();
        lista.retain(|v| v["id"].as_str() != Some(id));
        if anterior != lista.len() {
            mudancas.push((i, serde_json::to_string(&lista).map_err(|e| e.to_string())?));
        }
    }
    if mudancas.is_empty() { return Err(tr!("Consulta não encontrada").into()); }
    aplicar_gravacao(w, mudancas);
    Ok(())
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn registrar_e_recuperar_consulta_compatibilidade_ts() {
        let mut wb = Workbook::new();
        let fonte = Tabela { cabecalho: vec!["Nome".into()], linhas: vec![vec![Value::Text("A".into())]] };
        let reg = montar("query-1", "Teste", &fonte, &[], "Planilha1",
            &Rect::new(0,0,1,0), "Consulta", &Rect::new(0,0,1,0), &[]).unwrap();
        let dest = wb.criar_aba("Consulta");
        let plano = preparar_gravacao(&wb, dest, &reg).unwrap();
        aplicar_gravacao(&mut wb, plano);
        assert_eq!(listar(&wb).unwrap().len(), 1);
        let achou = buscar(&wb, "query-1").unwrap();
        assert_eq!(achou.dados["destino"]["nomeAba"], "Consulta");
        // Fonte que é aba não é copiada para o arquivo: reabrir relê a aba.
        assert!(fonte_snapshot(&achou.dados).unwrap().linhas.is_empty());
        assert!(origem(&achou.dados).is_some());
        let de_arquivo = montar("query-2", "CSV", &fonte, &[], "Arquivo: x.csv",
            &Rect::new(0,0,1,0), "Consulta", &Rect::new(0,0,1,0), &[]).unwrap();
        assert_eq!(fonte_snapshot(&de_arquivo).unwrap().linhas, fonte.linhas);
    }

    #[test]
    fn atualizar_sem_duplicar_e_preservar_consultas_legadas() {
        let mut wb = Workbook::new();
        wb.aba_mut(0).unwrap().sheet.oq = Some(
            r#"[{"id":"antigo","nome":"Legado","fonte":{"cabecalho":[],"linhas":[]}}]"#.into());
        let aba = wb.criar_aba("Resultado");
        let fonte = Tabela { cabecalho: vec!["C".into()], linhas: vec![] };
        let novo = montar("query-1","Novo", &fonte,&[],"Planilha1",
            &Rect::new(0,0,0,0),"Resultado",&Rect::new(0,0,0,0),&[]).unwrap();
        let plano = preparar_gravacao(&wb, aba, &novo).unwrap();
        aplicar_gravacao(&mut wb, plano);
        assert_eq!(listar(&wb).unwrap().len(),2);
        let mudado = montar("query-1","Mudou", &fonte,&[],"Planilha1",
            &Rect::new(0,0,0,0),"Resultado",&Rect::new(0,0,0,0),&[]).unwrap();
        let plano = preparar_gravacao(&wb, aba, &mudado).unwrap();
        aplicar_gravacao(&mut wb, plano);
        assert_eq!(listar(&wb).unwrap().len(),2);
        assert_eq!(buscar(&wb,"antigo").unwrap().dados["nome"],"Legado");
        assert_eq!(buscar(&wb,"query-1").unwrap().dados["nome"],"Mudou");
    }

    #[test]
    fn renomear_troca_o_nome_e_quem_le_a_consulta() {
        let mut wb = Workbook::new();
        wb.aba_mut(0).unwrap().sheet.oq = Some(json!([
            {"id":"a","nome":"Base"},
            {"id":"b","nome":"Filha","_feather":{"origemAba":"Consulta: Base","fontesAdicionais":["Consulta: Base"]},
             "passos":[{"tipo":"juntar","fonte":"Consulta: Base"}]},
        ]).to_string());
        assert!(renomear(&mut wb, "a", "Filha").is_err());
        assert!(renomear(&mut wb, "a", "  ").is_err());
        renomear(&mut wb, "a", " Vendas ").unwrap();
        assert_eq!(buscar(&wb, "a").unwrap().dados["nome"], "Vendas");
        let filha = buscar(&wb, "b").unwrap().dados;
        assert_eq!(origem_interna(filha["_feather"]["origemAba"].as_str().unwrap()), "Consulta: Vendas");
        assert_eq!(fontes_extra(&filha), ["Consulta: Vendas"]);
        assert_eq!(filha["passos"][0]["fonte"], "Consulta: Vendas");
    }

    #[test]
    fn metadados_invalidos_nao_sao_sobrescritos() {
        let mut wb = Workbook::new();
        wb.aba_mut(0).unwrap().sheet.oq = Some("{quebrado".into());
        assert!(listar(&wb).is_err());
        assert!(preparar_gravacao(&wb, 0, &json!({"id":"x"})).is_err());
    }
}
