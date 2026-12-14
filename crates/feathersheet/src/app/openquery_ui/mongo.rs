//! FeatherQuery ▸ Banco de dados ▸ MongoDB (#70), pelo driver oficial (Rust puro, rustls). O leitor de comandos
//! é o do FeatherDB (`featherdb-core/src/mongo_banco.rs`), só com o que lê.
//!
//! - O Navegador lista as coleções (do banco escolhido ou de todos os bancos que o usuário vê); cada uma vira
//!   `db.getCollection("x").find({})`, e o campo de consulta aceita `db.x.find({...})` ou `db.x.aggregate([...])`.
//! - Cada documento vira uma linha; objeto dentro de objeto vira colunas `a.b`; listas ficam em JSON.
//!   As colunas são os campos na ordem em que aparecem.
//! - Só leitura: `find` e `aggregate` não gravam, e a agregação com `$out`/`$merge` (que grava) é recusada.
use super::*;
use mongodb::bson::{Bson, Document};
use std::time::Duration;

const DO_SISTEMA: [&str; 3] = ["admin", "local", "config"];

#[derive(Debug, PartialEq)]
pub(super) enum Comando {
    Find { colecao: String, filtro: Document, projecao: Option<Document>, ordem: Option<Document>, limite: Option<i64>, pular: Option<u64> },
    Aggregate { colecao: String, etapas: Vec<Document> },
}

/// O endereço com a senha. Servidor do Atlas (`*.mongodb.net`) vai por `mongodb+srv://` (sem porta, TLS sempre);
/// com usuário, ele é procurado no `admin`, onde o Atlas e o `MONGO_INITDB_ROOT_USERNAME` o criam.
// shortcut: só o Atlas usa mongodb+srv; outro servidor com registro SRV precisaria de uma opção na tela.
pub(super) fn endereco(c: &banco::Conexao, senha: &str) -> String {
    let codificar = |t: &str| -> String {
        t.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-._~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
    };
    let servidor = c.servidor.trim();
    let usuario = c.usuario.trim();
    let login = if usuario.is_empty() { String::new() } else { format!("{}:{}@", codificar(usuario), codificar(senha)) };
    let mut opcoes = Vec::new();
    if !usuario.is_empty() { opcoes.push("authSource=admin"); }
    let srv = servidor.to_ascii_lowercase().ends_with(".mongodb.net");
    let base = if srv {
        format!("mongodb+srv://{login}{servidor}/{}", c.banco.trim())
    } else {
        // Como o `require` dos outros bancos: criptografa sem conferir o certificado.
        if c.ssl { opcoes.extend(["tls=true", "tlsAllowInvalidCertificates=true"]); }
        let porta = c.porta.trim().parse::<u16>().unwrap_or(27017);
        format!("mongodb://{login}{servidor}:{porta}/{}", c.banco.trim())
    };
    if opcoes.is_empty() { base } else { format!("{base}?{}", opcoes.join("&")) }
}

pub(super) fn conectar(c: &banco::Conexao, senha: &str) -> Result<mongodb::sync::Client, String> {
    if c.servidor.trim().is_empty() { return Err(tr!("Preencha o servidor e o usuário.").into()); }
    let mut opcoes = mongodb::options::ClientOptions::parse(endereco(c, senha)).run().map_err(|e| e.to_string())?;
    opcoes.app_name = Some("FeatherSheet".into());
    opcoes.server_selection_timeout = Some(Duration::from_secs(15));
    opcoes.connect_timeout = Some(Duration::from_secs(15));
    let cliente = mongodb::sync::Client::with_options(opcoes).map_err(|e| e.to_string())?;
    // O driver só conecta no primeiro comando: o ping já mostra senha errada ou IP bloqueado.
    cliente.database("admin").run_command(mongodb::bson::doc! { "ping": 1 }).run().map_err(|e| erro(&e))?;
    Ok(cliente)
}

fn erro(e: &mongodb::error::Error) -> String {
    let texto = e.to_string();
    if texto.contains("Authentication failed") || texto.contains("bad auth") {
        return tr!("Usuário ou senha do banco errados (no Atlas é a senha do usuário do banco, em Database Access, não a do site).").into();
    }
    if texto.contains("Server selection timeout") { return tr!("O servidor não respondeu.").into(); }
    texto
}

/// As coleções: (banco, coleção, documentos estimados). Sem banco escolhido, as de todos os bancos que o usuário vê.
pub(super) fn colecoes(cliente: &mongodb::sync::Client, banco: &str, maximo: usize) -> Result<Vec<(String, String, usize)>, String> {
    let bancos = if banco.trim().is_empty() {
        cliente.list_database_names().run().map_err(|e| erro(&e))?.into_iter().filter(|b| !DO_SISTEMA.contains(&b.as_str())).collect()
    } else { vec![banco.trim().to_owned()] };
    let mut lista = Vec::new();
    for b in bancos {
        let db = cliente.database(&b);
        let mut nomes = db.list_collection_names().run().map_err(|e| erro(&e))?;
        nomes.retain(|n| !n.starts_with("system."));
        nomes.sort();
        for n in nomes {
            if lista.len() >= maximo { return Ok(lista); }
            let total = db.collection::<Document>(&n).estimated_document_count().run().unwrap_or(0) as usize;
            lista.push((b.clone(), n, total));
        }
    }
    Ok(lista)
}

/// O comando que lê uma coleção inteira.
pub(super) fn comando_da_colecao(colecao: &str) -> String {
    format!("db.getCollection({}).find({{}})", serde_json::Value::String(colecao.to_owned()))
}

/// Roda o comando no banco e devolve a grade (até `limite` linhas; passou disso, erro).
pub(super) fn consultar(cliente: &mongodb::sync::Client, banco: &str, comando: &str, limite: usize) -> Result<Tabela, String> {
    if banco.trim().is_empty() { return Err(tr!("Escreva o banco do MongoDB para rodar um comando.").into()); }
    let db = cliente.database(banco.trim());
    let docs: Box<dyn Iterator<Item = Result<Document, String>>> = match interpretar(comando)? {
        Comando::Find { colecao, filtro, projecao, ordem, limite: lim, pular } => {
            let mut o = mongodb::options::FindOptions::default();
            o.projection = projecao;
            o.sort = ordem;
            o.skip = pular;
            o.limit = Some(lim.map_or(limite as i64 + 1, |l| l.min(limite as i64 + 1)));
            Box::new(db.collection::<Document>(&colecao).find(filtro).with_options(o).run().map_err(|e| erro(&e))?.map(|d| d.map_err(|e| erro(&e))))
        }
        Comando::Aggregate { colecao, etapas } =>
            Box::new(db.collection::<Document>(&colecao).aggregate(etapas).run().map_err(|e| erro(&e))?.map(|d| d.map_err(|e| erro(&e)))),
    };
    em_grade(docs, limite)
}

/// Os documentos como tabela: campos aninhados viram `a.b`, as colunas na ordem em que aparecem.
fn em_grade(docs: impl Iterator<Item = Result<Document, String>>, limite: usize) -> Result<Tabela, String> {
    let mut colunas: Vec<String> = Vec::new();
    let mut indice: HashMap<String, usize> = HashMap::new();
    let mut linhas: Vec<Vec<Value>> = Vec::new();
    let mut campos = Vec::new();
    for d in docs {
        if linhas.len() >= limite {
            use banco::LIMITE_LINHAS;
            return Err(trf!("A consulta passa de {LIMITE_LINHAS} linhas: escreva um SQL com filtro."));
        }
        campos.clear();
        achatar("", &d?, &mut campos);
        let mut linha = vec![Value::Empty; colunas.len()];
        for (nome, v) in campos.drain(..) {
            let i = *indice.entry(nome.clone()).or_insert_with(|| { colunas.push(nome); colunas.len() - 1 });
            if linha.len() <= i { linha.resize(i + 1, Value::Empty); }
            linha[i] = v;
        }
        linhas.push(linha);
    }
    for l in &mut linhas { l.resize(colunas.len(), Value::Empty); }
    if colunas.is_empty() { colunas.push("_id".into()); }
    Ok(Tabela { cabecalho: colunas, linhas })
}

fn achatar(prefixo: &str, d: &Document, saida: &mut Vec<(String, Value)>) {
    for (k, v) in d {
        let nome = if prefixo.is_empty() { k.clone() } else { format!("{prefixo}.{k}") };
        match v {
            Bson::Document(filho) if !filho.is_empty() => achatar(&nome, filho, saida),
            _ => saida.push((nome, valor(v))),
        }
    }
}

/// Um valor do Mongo na célula. Datas como texto `aaaa-mm-dd hh:mm:ss`, como nos outros bancos.
fn valor(v: &Bson) -> Value {
    match v {
        Bson::Null | Bson::Undefined => Value::Empty,
        Bson::String(s) => Value::Text(s.clone()),
        Bson::Int32(i) => Value::Number(*i as f64),
        Bson::Int64(i) => if i.unsigned_abs() > 1 << 53 { Value::Text(i.to_string()) } else { Value::Number(*i as f64) },
        Bson::Double(d) if d.is_finite() => Value::Number(*d),
        Bson::Decimal128(d) => d.to_string().parse::<f64>().ok().filter(|n| n.is_finite()).map_or_else(|| Value::Text(d.to_string()), Value::Number),
        Bson::Boolean(b) => Value::Bool(*b),
        Bson::ObjectId(o) => Value::Text(o.to_hex()),
        Bson::DateTime(d) => match d.try_to_rfc3339_string() {
            Ok(t) => {
                let t = t.trim_end_matches('Z').replace('T', " ");
                let t = t.split('.').next().unwrap_or(&t).to_owned();
                Value::Text(t.strip_suffix(" 00:00:00").map(str::to_owned).unwrap_or(t))
            }
            Err(_) => Value::Text(d.to_string()),
        },
        outro => Value::Text(outro.clone().into_relaxed_extjson().to_string()),
    }
}

/// Lê `db.colecao.find(filtro, projecao).sort(...).skip(n).limit(n)`, `db.getCollection("x")...` e
/// `db.colecao.aggregate([...])` (o `.limit(n)` depois dele vira uma etapa `$limit`).
pub(super) fn interpretar(texto: &str) -> Result<Comando, String> {
    let t = texto.trim().trim_end_matches(';').trim();
    let resto = t.strip_prefix("db.").ok_or_else(|| tr!("Comando do MongoDB começa com db. (ex.: db.clientes.find({})).").to_string())?;
    let (colecao, resto) = if let Some(r) = resto.strip_prefix("getCollection(") {
        let (arg, r) = ate_fechar(r)?;
        let nome: String = json5::from_str(arg.trim()).map_err(|_| tr!("getCollection precisa do nome entre aspas.").to_string())?;
        (nome, r.strip_prefix('.').ok_or_else(|| tr!("Falta o método, como .find({}).").to_string())?)
    } else {
        let fim = resto.find('.').ok_or_else(|| tr!("Falta o método, como .find({}).").to_string())?;
        (resto[..fim].to_owned(), &resto[fim + 1..])
    };
    let mut chamadas = Vec::new();
    let mut resto = resto;
    while !resto.trim().is_empty() {
        let r = resto.trim().trim_start_matches('.');
        let abre = r.find('(').ok_or_else(|| tr!("Falta o método, como .find({}).").to_string())?;
        let (args, depois) = ate_fechar(&r[abre + 1..])?;
        chamadas.push((r[..abre].trim().to_owned(), argumentos(args)?));
        resto = depois;
    }
    let mut chamadas = chamadas.into_iter();
    let (metodo, args) = chamadas.next().ok_or_else(|| tr!("Falta o método, como .find({}).").to_string())?;
    let mut args = args.into_iter();
    let doc = |b: Option<Bson>| -> Result<Option<Document>, String> {
        match b { None => Ok(None), Some(Bson::Document(d)) => Ok(Some(d)), Some(_) => Err(tr!("Esperava um objeto { ... }.").into()) }
    };
    let mut c = match metodo.as_str() {
        "find" | "findOne" => Comando::Find {
            colecao, filtro: doc(args.next())?.unwrap_or_default(), projecao: doc(args.next())?,
            ordem: None, limite: (metodo == "findOne").then_some(1), pular: None,
        },
        "aggregate" => match args.next() {
            Some(Bson::Array(v)) => {
                let etapas: Vec<Document> = v.into_iter().map(|e| doc(Some(e)).map(Option::unwrap_or_default)).collect::<Result<_, _>>()?;
                if etapas.iter().any(|e| e.contains_key("$out") || e.contains_key("$merge")) {
                    return Err(tr!("Sem $out nem $merge: a consulta só lê.").into());
                }
                Comando::Aggregate { colecao, etapas }
            }
            _ => return Err(tr!("aggregate precisa de uma lista de etapas: aggregate([ {...}, {...} ]).").into()),
        },
        outro => return Err(trf!("Use find, findOne ou aggregate (o FeatherQuery só lê; {outro} não entra).")),
    };
    for (nome, a) in chamadas {
        let v = a.into_iter().next();
        let numero = |v: Option<Bson>| v.and_then(|v| v.as_i64().or_else(|| v.as_i32().map(i64::from)).or_else(|| v.as_f64().map(|f| f as i64)));
        match (&mut c, nome.as_str()) {
            (Comando::Find { ordem, .. }, "sort") => *ordem = doc(v)?,
            (Comando::Find { limite, .. }, "limit") => *limite = Some(numero(v).unwrap_or(0).max(0).min(limite.unwrap_or(i64::MAX))),
            (Comando::Find { pular, .. }, "skip") => *pular = numero(v).map(|n| n.max(0) as u64),
            (Comando::Aggregate { etapas, .. }, "limit") => etapas.push(mongodb::bson::doc! { "$limit": numero(v).unwrap_or(0).max(1) }),
            (_, "pretty" | "toArray") => {}
            (_, outro) => return Err(trf!("O FeatherQuery não entende .{outro}() aqui. Use sort, skip ou limit depois do find.")),
        }
    }
    Ok(c)
}

/// O texto até o `)` que fecha o `(` já aberto, respeitando aspas e parênteses dentro; e o que vem depois.
fn ate_fechar(s: &str) -> Result<(&str, &str), String> {
    let (mut nivel, mut aspas, mut anterior) = (0i32, None::<char>, ' ');
    for (i, c) in s.char_indices() {
        match (aspas, c) {
            (Some(q), c) if c == q && anterior != '\\' => aspas = None,
            (Some(_), _) => {}
            (None, '"' | '\'') => aspas = Some(c),
            (None, '(' | '[' | '{') => nivel += 1,
            (None, ')') if nivel == 0 => return Ok((&s[..i], &s[i + 1..])),
            (None, ')' | ']' | '}') => nivel -= 1,
            _ => {}
        }
        anterior = c;
    }
    Err(tr!("Falta fechar um parêntese.").into())
}

/// Os argumentos no jeito do shell (`{idade: {$gt: 30}}`), com `ObjectId("...")`, `ISODate("...")` e `new Date("...")`.
fn argumentos(texto: &str) -> Result<Vec<Bson>, String> {
    if texto.trim().is_empty() { return Ok(Vec::new()); }
    let mut t = texto.to_owned();
    for (funcao, chave) in [("ObjectId(", "$oid"), ("ISODate(", "$date"), ("new Date(", "$date")] {
        while let Some(i) = t.find(funcao) {
            let (arg, _) = ate_fechar(&t[i + funcao.len()..])?;
            let fim = i + funcao.len() + arg.len() + 1;
            let novo = format!("{{\"{chave}\": {}}}", arg.trim());
            t.replace_range(i..fim, &novo);
        }
    }
    let valor: serde_json::Value = json5::from_str(&format!("[{t}]")).map_err(|e| trf!("Não entendi os argumentos: {e}"))?;
    let serde_json::Value::Array(itens) = valor else { return Ok(Vec::new()) };
    itens.into_iter().map(|v| Bson::try_from(v).map_err(|e| e.to_string())).collect()
}

#[cfg(test)]
mod testes {
    use super::*;
    use mongodb::bson::doc;

    #[test]
    fn le_os_comandos_que_so_leem() {
        assert_eq!(
            interpretar("db.clientes.find({idade: {$gt: 30}}, {nome: 1}).sort({nome: -1}).limit(5);").unwrap(),
            Comando::Find { colecao: "clientes".into(), filtro: doc! {"idade": {"$gt": 30}}, projecao: Some(doc! {"nome": 1}), ordem: Some(doc! {"nome": -1}), limite: Some(5), pular: None }
        );
        let Comando::Find { filtro, .. } = interpretar(r#"db.getCollection("meus pedidos").find({_id: ObjectId("65a1b2c3d4e5f60718293a4b")})"#).unwrap() else { panic!() };
        assert_eq!(filtro.get_object_id("_id").unwrap().to_hex(), "65a1b2c3d4e5f60718293a4b");
        let Comando::Aggregate { etapas, .. } = interpretar("db.vendas.aggregate([{$match: {ano: 2026}}, {$group: {_id: '$loja', total: {$sum: '$valor'}}}]).limit(8)").unwrap() else { panic!() };
        assert_eq!(etapas.len(), 3, "o limit vira $limit");
        assert!(interpretar("db.vendas.aggregate([{$match: {}}, {$out: 'copia'}])").is_err(), "$out grava");
        assert!(interpretar("db.vendas.aggregate([{$merge: {into: 'x'}}])").is_err());
        for nao in ["db.x.drop()", "db.x.deleteMany({})", "db.x.insertOne({a: 1})", "select * from x", "db.x.find({a: 1"] {
            assert!(interpretar(nao).is_err(), "{nao}");
        }
        // O limit da prévia não aumenta o que a pessoa pediu.
        let Comando::Find { limite, .. } = interpretar(&format!("{}.limit(8)", "db.x.find({}).limit(3)")).unwrap() else { panic!() };
        assert_eq!(limite, Some(3));
        assert_eq!(comando_da_colecao("a\"b"), r#"db.getCollection("a\"b").find({})"#);
        assert!(matches!(interpretar(&comando_da_colecao("a\"b")).unwrap(), Comando::Find { colecao, .. } if colecao == "a\"b"));
    }

    #[test]
    fn documentos_viram_tabela_com_campos_aninhados() {
        let docs = vec![
            Ok(doc! {"_id": 1, "nome": "Ana", "end": {"cidade": "BH", "uf": "MG"}, "tags": ["a", "b"]}),
            Ok(doc! {"_id": 2, "idade": 30_i64, "ok": true, "quando": mongodb::bson::DateTime::from_millis(1_765_670_400_000)}),
        ];
        let t = em_grade(docs.into_iter(), 10).unwrap();
        assert_eq!(t.cabecalho, ["_id", "nome", "end.cidade", "end.uf", "tags", "idade", "ok", "quando"]);
        assert_eq!(t.linhas[0][2], Value::Text("BH".into()));
        assert_eq!(t.linhas[0][4], Value::Text(r#"["a","b"]"#.into()));
        assert_eq!(t.linhas[0][5], Value::Empty, "a linha curta completa com vazio");
        assert_eq!(t.linhas[1][5..], [Value::Number(30.0), Value::Bool(true), Value::Text("2025-12-14".into())]);
        assert!(em_grade(vec![Ok(doc! {}), Ok(doc! {})].into_iter(), 1).is_err(), "passou do teto");
    }

    #[test]
    fn endereco_com_senha_codificada() {
        let c = |servidor: &str, usuario: &str, ssl: bool| banco::Conexao {
            tipo: banco::Tipo::Mongo, servidor: servidor.into(), porta: "27017".into(), banco: "loja".into(), usuario: usuario.into(), ssl,
        };
        assert_eq!(endereco(&c("localhost", "", false), ""), "mongodb://localhost:27017/loja");
        assert_eq!(endereco(&c("h", "ana", true), "p@ss w"), "mongodb://ana:p%40ss%20w@h:27017/loja?authSource=admin&tls=true&tlsAllowInvalidCertificates=true");
        assert_eq!(endereco(&c("c0.ab.mongodb.net", "ana", false), "s"), "mongodb+srv://ana:s@c0.ab.mongodb.net/loja?authSource=admin");
    }

    /// Contra um Mongo de verdade com o banco `loja` (coleção `pedidos`, 3 documentos) e `rh`:
    /// `FEATHERSHEET_TESTE_MONGO='mongodb://ana@localhost:27017' FEATHERSHEET_TESTE_MONGO_SENHA=… cargo test -- --ignored mongo_de_verdade`.
    #[test]
    #[ignore]
    fn mongo_de_verdade() {
        let url = std::env::var("FEATHERSHEET_TESTE_MONGO").expect("FEATHERSHEET_TESTE_MONGO");
        let senha = std::env::var("FEATHERSHEET_TESTE_MONGO_SENHA").unwrap_or_default();
        let (c, _) = banco::Conexao::da_origem(&format!("Banco: {url}/")).unwrap();
        assert_eq!(c.tipo, banco::Tipo::Mongo);
        // Sem banco: as coleções de todos os bancos, cada item lendo do seu.
        let (itens, origem) = banco::listar(&c, &senha, "").unwrap();
        let nomes: Vec<&str> = itens.iter().map(|i| i.nome.as_str()).collect();
        assert!(nomes.contains(&"loja.pedidos") && nomes.contains(&"rh.pessoas"), "{nomes:?}");
        assert!(origem.starts_with("Banco: mongodb://"), "{origem}");
        let item = itens.into_iter().find(|i| i.nome == "loja.pedidos").unwrap();
        assert_eq!(item.linhas, 3);
        let (t, _) = item.ler().unwrap();
        eprintln!("{:?}\n{:?}", t.cabecalho, t.linhas);
        assert!(t.cabecalho.iter().any(|c| c == "end.cidade"), "{:?}", t.cabecalho);
        let col = |n: &str| t.cabecalho.iter().position(|c| c == n).unwrap();
        assert_eq!(t.linhas[0][col("end.cidade")], Value::Text("São Paulo".into()));
        assert_eq!(t.linhas[0][col("quando")], Value::Text("2026-12-01".into()));
        assert_eq!(t.linhas[1][col("quando")], Value::Text("2026-12-02 14:30:00".into()));
        assert_eq!(t.linhas[2][col("total")], Value::Number(7.25));
        assert_eq!(t.linhas[2][col("qtd")], Value::Number(4.0));
        // Comando escrito, com o banco no formulário.
        let c = banco::Conexao { banco: "loja".into(), ..c };
        let (itens, _) = banco::listar(&c, &senha, "db.pedidos.find({total: {$gt: 5}}, {_id: 0, cliente: 1})").unwrap();
        let (t, _) = itens.into_iter().next().unwrap().ler().unwrap();
        assert_eq!(t.cabecalho, ["cliente"]);
        assert_eq!(t.linhas.len(), 2);
        let (itens, _) = banco::listar(&c, &senha, "db.pedidos.aggregate([{$group: {_id: null, soma: {$sum: '$total'}}}])").unwrap();
        let (t, _) = itens.into_iter().next().unwrap().ler().unwrap();
        assert_eq!(t.linhas[0][1], Value::Number(20.75));
        assert!(banco::listar(&c, &senha, "db.pedidos.aggregate([{$out: 'copia'}])").is_err());
        assert!(banco::listar(&c, "errada", "").is_err() || senha.is_empty());
    }
}
