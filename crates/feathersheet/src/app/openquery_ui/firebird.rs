//! FeatherQuery ▸ Banco de dados ▸ Firebird (#70), o banco de muitos ERPs brasileiros, pelo `rsfbclient` em modo
//! Rust puro (sem a fbclient.dll/libfbclient). Login Srp do Firebird 3+ e texto em UTF-8 (o servidor converte do
//! WIN1252/ISO8859_1 das colunas). O campo Banco é o caminho do `.fdb` no servidor (`C:\ERP\DADOS.FDB`) ou o alias.
//!
//! Só leitura de verdade: a transação padrão da conexão é `READ ONLY`, e o servidor recusa qualquer gravação
//! (inclusive dentro de `EXECUTE BLOCK` ou de procedure).
use super::*;
use rsfbclient::{FbError, Row, SimpleConnection, SqlType};

pub(super) fn conectar(c: &banco::Conexao, senha: &str) -> Result<SimpleConnection, String> {
    if c.servidor.trim().is_empty() || c.usuario.trim().is_empty() { return Err(tr!("Preencha o servidor e o usuário.").into()); }
    if c.banco.trim().is_empty() { return Err(tr!("Escreva o caminho do banco Firebird no servidor (ex.: C:\\ERP\\DADOS.FDB) ou o alias.").into()); }
    if c.ssl { return Err(tr!("O Firebird não usa SSL aqui: desmarque a opção (o login já vai criptografado).").into()); }
    let mut b = rsfbclient::builder_pure_rust();
    b.host(c.servidor.trim()).port(c.porta.trim().parse().unwrap_or(3050)).db_name(c.banco.trim())
        .user(c.usuario.trim()).pass(senha).charset(rsfbclient::charset::UTF_8)
        .with_transaction(|t| t.read_only());
    // shortcut: sem tempo limite próprio na conexão (o driver não oferece); servidor que não responde espera o do sistema.
    b.connect().map(SimpleConnection::from).map_err(|e| erro(&e))
}

fn erro(e: &FbError) -> String {
    match e {
        FbError::Sql { msg, .. } => msg.clone(),
        outro => outro.to_string(),
    }
}

/// As tabelas e views do usuário: ("", nome, 0), no formato do catálogo dos outros bancos (o Firebird não tem esquema
/// nem contagem barata de linhas).
pub(super) fn catalogo(maximo: usize) -> String {
    format!("SELECT FIRST {maximo} '', TRIM(RDB$RELATION_NAME), 0 FROM RDB$RELATIONS \
             WHERE COALESCE(RDB$SYSTEM_FLAG, 0) = 0 ORDER BY 2")
}

/// Roda o SQL e devolve a tabela, parando no teto de linhas.
pub(super) fn consultar(c: &mut SimpleConnection, sql: &str, limite: usize) -> Result<Tabela, String> {
    use banco::LIMITE_LINHAS;
    let mut cabecalho = Vec::new();
    let mut linhas = Vec::new();
    {
        let lido = c.query_iter_with_columns::<(), Row>(sql, (), &mut cabecalho).map_err(|e| erro(&e))?;
        for linha in lido {
            if linhas.len() >= limite { return Err(trf!("A consulta passa de {LIMITE_LINHAS} linhas: escreva um SQL com filtro.")); }
            linhas.push(linha.map_err(|e| erro(&e))?.cols.into_iter().map(|col| valor(col.value)).collect::<Vec<_>>());
        }
    }
    if cabecalho.is_empty() { return Err(tr!("O SQL não devolveu linhas (use um SELECT).").into()); }
    Ok(Tabela { cabecalho, linhas })
}

/// Um valor do Firebird na célula. Datas como texto `aaaa-mm-dd[ hh:mm:ss]`, como nos outros bancos.
fn valor(v: SqlType) -> Value {
    let inteiro = |n: i128| if n.unsigned_abs() > 1 << 53 { Value::Text(n.to_string()) } else { Value::Number(n as f64) };
    match v {
        SqlType::Null => Value::Empty,
        SqlType::Text(t) | SqlType::TextBlob(t) => Value::Text(t),
        SqlType::Integer(n) => inteiro(n as i128),
        SqlType::Int128(n) => inteiro(n),
        SqlType::Floating(n) if n.is_finite() => Value::Number(n),
        SqlType::Floating(n) => Value::Text(n.to_string()),
        // Pelo texto, como o NUMERIC dos outros: o f64 só se não perder dígito.
        SqlType::Decimal(d) => {
            let t = d.to_string();
            match t.parse::<f64>() {
                Ok(n) if n.is_finite() && (n.abs() < 9.007_199_254_740_992e15 || t.contains('.')) => Value::Number(n),
                _ => Value::Text(t),
            }
        }
        SqlType::Boolean(b) => Value::Bool(b),
        SqlType::Timestamp(t) => Value::Text(if t.time() == chrono::NaiveTime::MIN {
            t.format("%Y-%m-%d").to_string()
        } else {
            t.format("%Y-%m-%d %H:%M:%S").to_string()
        }),
        SqlType::Binary(b) | SqlType::Octets(b) => { let len = b.len(); Value::Text(feathersheet_core::trf!("[binário, {len} bytes]")) }
        SqlType::Array(_) => Value::Text("[array]".into()),
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn valores_do_firebird_na_celula() {
        assert_eq!(valor(SqlType::Integer(42)), Value::Number(42.0));
        assert_eq!(valor(SqlType::Integer(9_007_199_254_740_993)), Value::Text("9007199254740993".into()));
        assert_eq!(valor(SqlType::Decimal(rsfbclient::FixedDecimal::new(1050, -2))), Value::Number(10.5));
        let data = chrono::NaiveDate::from_ymd_opt(2026, 12, 1).unwrap();
        assert_eq!(valor(SqlType::Timestamp(data.and_hms_opt(0, 0, 0).unwrap())), Value::Text("2026-12-01".into()));
        assert_eq!(valor(SqlType::Timestamp(data.and_hms_opt(14, 30, 0).unwrap())), Value::Text("2026-12-01 14:30:00".into()));
        assert_eq!(valor(SqlType::Boolean(true)), Value::Bool(true));
        assert_eq!(valor(SqlType::Null), Value::Empty);
        assert!(catalogo(200).starts_with("SELECT FIRST 200 "));
    }

    /// Contra um Firebird de verdade com a tabela `PEDIDOS` (2 linhas) e a view `V_PAGOS`:
    /// `FEATHERSHEET_TESTE_FB='firebird://SYSDBA@localhost:3050//var/lib/firebird/data/loja.fdb' FEATHERSHEET_TESTE_FB_SENHA=…
    /// cargo test -- --ignored firebird_de_verdade`.
    #[test]
    #[ignore]
    fn firebird_de_verdade() {
        let url = std::env::var("FEATHERSHEET_TESTE_FB").expect("FEATHERSHEET_TESTE_FB");
        let senha = std::env::var("FEATHERSHEET_TESTE_FB_SENHA").unwrap_or_default();
        let (c, _) = banco::Conexao::da_origem(&format!("Banco: {url}")).unwrap();
        assert_eq!(c.tipo, banco::Tipo::Firebird);
        let (itens, _) = banco::listar(&c, &senha, "").unwrap();
        let nomes: Vec<&str> = itens.iter().map(|i| i.nome.as_str()).collect();
        assert_eq!(nomes, ["PEDIDOS", "V_PAGOS"]);
        let (t, _) = itens.into_iter().next().unwrap().ler().unwrap();
        eprintln!("{:?}\n{:?}", t.cabecalho, t.linhas);
        assert_eq!(t.cabecalho[..3], ["ID", "CLIENTE", "TOTAL"]);
        assert_eq!(t.linhas[0][1..4], [Value::Text("João".into()), Value::Number(10.5), Value::Text("2026-12-01".into())]);
        let (itens, _) = banco::listar(&c, &senha, "SELECT CLIENTE FROM PEDIDOS WHERE TOTAL > 5").unwrap();
        let (t, _) = itens.into_iter().next().unwrap().ler().unwrap();
        assert_eq!(t.linhas, [[Value::Text("João".into())]]);
        // Resultado vazio ainda traz as colunas.
        let (itens, _) = banco::listar(&c, &senha, "SELECT CLIENTE FROM PEDIDOS WHERE 1 = 0").unwrap();
        assert_eq!(itens.into_iter().next().unwrap().ler().unwrap().0.cabecalho, ["CLIENTE"]);
        // O filtro do começo vai para o servidor e dá o mesmo resultado.
        let cab: Vec<String> = ["ID", "CLIENTE"].map(String::from).to_vec();
        let (sql, n) = banco::dobrar(c.tipo, "SELECT ID, CLIENTE FROM PEDIDOS", &cab, &[Some(true), Some(false)],
            &[Passo::Filtrar { col: 1, criterio: Value::Text("bia".into()) }]);
        assert_eq!(n, 1);
        assert_eq!(banco::ler_item(&c, &senha, &sql).unwrap().linhas, [[Value::Number(2.0), Value::Text("Bia".into())]]);
        assert_eq!(banco::ler_item(&c, &senha, &banco::sql_previa(c.tipo, "SELECT * FROM PEDIDOS", 1)).unwrap().linhas.len(), 1);
        for nao in ["INSERT INTO PEDIDOS (ID) VALUES (99)", "EXECUTE BLOCK AS BEGIN DELETE FROM PEDIDOS; END", "DELETE FROM PEDIDOS"] {
            assert!(banco::listar(&c, &senha, nao).is_err(), "só leitura: {nao}");
        }
        assert_eq!(banco::ler_item(&c, &senha, "SELECT COUNT(*) FROM PEDIDOS").unwrap().linhas, [[Value::Number(2.0)]]);
    }
}
